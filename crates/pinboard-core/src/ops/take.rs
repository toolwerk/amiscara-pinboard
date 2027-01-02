//! Boards from elsewhere: the own export, Trello and Nextcloud Deck. Each
//! format is read into the same plain boards, and those are written once.

use std::collections::{HashMap, HashSet};

use rusqlite::params;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{boards, draw, fields, ink, many, notes, rules, talk, when};
use crate::auth::Principal;
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::{Core, util};

const MAX_BOARDS: usize = 50;
const MAX_NOTES: usize = 5000;
const MAX_COLUMNS: usize = 60;

#[derive(Default)]
struct Board {
    /// Its name in the file, for notes that stand for it
    key: String,
    title: String,
    arrangement: String,
    columns: Vec<Column>,
    notes: Vec<Note>,
    /// From, to and label, by the keys of the notes
    arrows: Vec<(String, String, String)>,
    /// Title, colour, x, y, width and height
    areas: Vec<(String, String, [f64; 4])>,
    strokes: Vec<ink::Stroke>,
    /// As the own export has them
    rules: Vec<Value>,
    fields: Vec<Value>,
}

struct Column {
    key: String,
    title: String,
    x: f64,
    y: f64,
    marks_done: bool,
    max_notes: Option<i64>,
}

#[derive(Default)]
struct Note {
    key: String,
    title: String,
    body: String,
    color: String,
    icon: Option<String>,
    column: Option<String>,
    at: Option<(f64, f64)>,
    done: bool,
    archived: bool,
    /// With a time after a T, if there is one
    due: Option<String>,
    remind: Option<i64>,
    repeat: Option<String>,
    tags: Vec<String>,
    /// By the ids of the fields in the file
    fields: Value,
    created_at: Option<String>,
    changed_at: Option<String>,
    people: Vec<String>,
    helpers: Vec<String>,
    /// Who, when and what
    comments: Vec<(String, String, String)>,
    child: Option<String>,
    /// Id of the picture at the top in the file
    cover: Option<String>,
    /// Id and name of files that hang on it
    files: Vec<(String, String)>,
}

/// Pictures and files that came along, by their path.
pub type Files = HashMap<String, Vec<u8>>;

fn word(v: &Value) -> &str {
    v.as_str().unwrap_or_default().trim()
}

fn list(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) => o.values().collect(),
        _ => Vec::new(),
    }
}

/// A moment in any zone, in the form of this server.
fn moment(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => n.as_i64().filter(|n| *n > 0).map(util::iso),
        Value::String(s) => OffsetDateTime::parse(s, &Rfc3339).ok().map(|t| util::iso(t.unix_timestamp())),
        _ => None,
    }
}

/// A moment on the clock of whoever imports it: „2027-01-08T15:30“.
fn minute(v: &Value, offset: i64) -> Option<String> {
    let t = OffsetDateTime::parse(v.as_str()?, &Rfc3339).ok()?;
    Some(util::iso(t.unix_timestamp() + offset * 60).chars().take(16).collect())
}

/// „Erledigt“ in the words people use for it.
fn means_done(title: &str) -> bool {
    ["erledigt", "fertig", "abgeschlossen", "done", "completed", "complete"].contains(&title.trim().to_lowercase().as_str())
}

/// Columns side by side; the first one that means it takes finished notes.
fn columns<'a>(all: impl Iterator<Item = (String, &'a str)>) -> Vec<Column> {
    let mut has_done = false;
    all.enumerate()
        .map(|(i, (key, title))| {
            let marks_done = !has_done && means_done(title);
            has_done |= marks_done;
            Column { key, title: title.to_owned(), x: 24.0 + 280.0 * i as f64, y: 24.0, marks_done, max_notes: None }
        })
        .collect()
}

fn order(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}

// ---- the own export

fn own(v: &Value) -> Result<Board> {
    if v["version"].as_i64().is_none_or(|n| n > 1) {
        return Err(CoreError::Invalid("Diese Datei stammt aus einer neueren Version des Pinboards.".into()));
    }
    let id = |v: &Value| v.as_i64().map(|n| n.to_string()).unwrap_or_default();
    let num = |v: &Value| v.as_f64().unwrap_or_default();
    Ok(Board {
        key: word(&v["board"]["id"]).into(),
        title: word(&v["board"]["title"]).into(),
        arrangement: word(&v["board"]["arrangement"]).into(),
        columns: list(&v["columns"]).iter().map(|c| Column { key: word(&c["id"]).into(), title: word(&c["title"]).into(), x: num(&c["x"]), y: num(&c["y"]), marks_done: c["marks_done"] == true, max_notes: c["max_notes"].as_i64().filter(|m| (1..=999).contains(m)) }).collect(),
        notes: list(&v["notes"])
            .iter()
            .map(|n| Note {
                key: id(&n["id"]),
                title: word(&n["title"]).into(),
                body: word(&n["body"]).into(),
                color: word(&n["color"]).into(),
                icon: n["icon"].as_str().map(Into::into),
                column: n["column_id"].as_str().map(Into::into),
                at: Some((num(&n["x"]), num(&n["y"]))),
                done: n["done"] == true,
                archived: n["archived"] == true,
                due: when::joined(n["due"].as_str().map(Into::into), n["due_time"].as_str().map(Into::into)),
                remind: n["remind"].as_i64(),
                repeat: n["repeat"].as_str().map(Into::into),
                fields: n["fields"].clone(),
                tags: list(&n["tags"]).iter().map(|t| word(t).to_owned()).collect(),
                created_at: moment(&n["created_at"]),
                changed_at: moment(&n["updated_at"]),
                people: n["assignee"].as_str().map(Into::into).into_iter().collect(),
                helpers: list(&n["helpers"]).iter().map(|h| word(h).to_owned()).collect(),
                comments: list(&n["comments"]).iter().filter_map(|c| Some((word(&c["account"]).to_owned(), moment(&c["at"])?, word(&c["body"]).to_owned()))).collect(),
                child: n["child_board_id"].as_str().map(Into::into),
                cover: n["cover"].as_str().map(Into::into),
                files: list(&n["files"]).iter().map(|f| (word(&f["id"]).to_owned(), word(&f["name"]).to_owned())).collect(),
            })
            .collect(),
        arrows: list(&v["arrows"]).iter().map(|a| (id(&a["from"]), id(&a["to"]), word(&a["label"]).to_owned())).collect(),
        strokes: list(&v["strokes"]).iter().map(|s| {
            let at = [num(&s["x"]), num(&s["y"])];
            ink::Stroke { color: word(&s["color"]).to_owned(), width: num(&s["width"]), marker: s["marker"] == true, points: list(&s["points"]).iter().enumerate().map(|(i, p)| num(p) + at[i % 2]).collect() }
        }).collect(),
        areas: list(&v["areas"]).iter().map(|a| (word(&a["title"]).to_owned(), word(&a["color"]).to_owned(), [num(&a["x"]), num(&a["y"]), num(&a["w"]), num(&a["h"])])).collect(),
        rules: list(&v["rules"]).into_iter().cloned().collect(),
        fields: list(&v["fields"]).into_iter().cloned().collect(),
    })
}

// ---- Trello

/// The nearest of the five colours here. Trello has names, with _dark and
/// _light behind them.
fn trello_color(name: &str) -> &'static str {
    match name.split('_').next().unwrap_or_default() {
        "green" | "lime" => "green",
        "blue" | "sky" => "blue",
        "red" | "pink" | "purple" => "pink",
        "black" => "white",
        _ => "yellow",
    }
}

fn trello(v: &Value, offset: i64) -> Board {
    let mut lists = list(&v["lists"]);
    lists.sort_by(|a, b| order(&a["pos"]).total_cmp(&order(&b["pos"])));
    let (closed, open): (Vec<&Value>, Vec<&Value>) = lists.into_iter().partition(|l| l["closed"] == true);
    let gone: HashSet<&str> = closed.iter().map(|l| word(&l["id"])).collect();
    let columns = columns(open.iter().map(|l| (word(&l["id"]).to_owned(), word(&l["name"]))));
    let members: HashMap<&str, &str> = list(&v["members"]).iter().map(|m| (word(&m["id"]), word(&m["fullName"]))).collect();
    let mut cards = list(&v["cards"]);
    cards.sort_by(|a, b| order(&a["pos"]).total_cmp(&order(&b["pos"])));
    let notes = cards
        .into_iter()
        .filter(|c| c["isTemplate"] != true)
        .map(|c| {
            let id = word(&c["id"]);
            let mut body = word(&c["desc"]).to_owned();
            let mut checks: Vec<&Value> = list(&v["checklists"]).into_iter().filter(|l| word(&l["idCard"]) == id).collect();
            checks.sort_by(|a, b| order(&a["pos"]).total_cmp(&order(&b["pos"])));
            for l in checks {
                let mut items = list(&l["checkItems"]);
                items.sort_by(|a, b| order(&a["pos"]).total_cmp(&order(&b["pos"])));
                body += &format!("\n\n**{}**\n\n", word(&l["name"]));
                body += &items.iter().map(|i| format!("- [{}] {}", if i["state"] == "complete" { 'x' } else { ' ' }, word(&i["name"]))).collect::<Vec<_>>().join("\n");
            }
            let links: Vec<String> = list(&c["attachments"]).iter().filter(|a| word(&a["url"]).starts_with("http")).map(|a| format!("- [{}]({})", word(&a["name"]).replace(['[', ']'], ""), word(&a["url"]))).collect();
            if !links.is_empty() {
                body += &format!("\n\nAnhänge bei Trello:\n\n{}", links.join("\n"));
            }
            let archived = c["closed"] == true || gone.contains(word(&c["idList"]));
            let labels = list(&c["labels"]);
            let mut comments: Vec<_> = list(&v["actions"])
                .iter()
                .filter(|a| a["type"] == "commentCard" && word(&a["data"]["card"]["id"]) == id)
                .filter_map(|a| Some((word(&a["memberCreator"]["fullName"]).to_owned(), moment(&a["date"])?, word(&a["data"]["text"]).to_owned())))
                .collect();
            comments.sort_by(|a, b| a.1.cmp(&b.1));
            Note {
                key: id.into(),
                title: word(&c["name"]).into(),
                body,
                color: labels.first().map_or("yellow", |l| trello_color(word(&l["color"]))).into(),
                column: Some(word(&c["idList"]).into()),
                // Only what is done lies in the archive here.
                done: archived || c["dueComplete"] == true,
                archived,
                due: minute(&c["due"], offset),
                tags: labels.iter().map(|l| word(&l["name"]).to_owned()).collect(),
                // The first eight digits of an id are the time it was made.
                created_at: id.get(..8).and_then(|h| i64::from_str_radix(h, 16).ok()).map(util::iso),
                changed_at: moment(&c["dateLastActivity"]),
                people: list(&c["idMembers"]).iter().filter_map(|m| members.get(word(m))).map(|n| (*n).to_owned()).collect(),
                comments,
                ..Note::default()
            }
        })
        .collect();
    Board { key: word(&v["id"]).into(), title: word(&v["name"]).into(), arrangement: "mixed".into(), columns, notes, ..Board::default() }
}

// ---- Nextcloud Deck

/// The nearest colour to a free one, by its hue.
fn deck_color(hex: &str) -> &'static str {
    let part = |i: usize| hex.get(i..i + 2).and_then(|h| i32::from_str_radix(h, 16).ok());
    let (Some(r), Some(g), Some(b)) = (part(0), part(2), part(4)) else { return "yellow" };
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    if high - low < 30 {
        return "white";
    }
    let d = f64::from(high - low);
    let hue = 60.0 * if high == r { (f64::from(g - b) / d).rem_euclid(6.0) } else if high == g { f64::from(b - r) / d + 2.0 } else { f64::from(r - g) / d + 4.0 };
    match hue {
        h if (25.0..70.0).contains(&h) => "yellow",
        h if (70.0..170.0).contains(&h) => "green",
        h if (170.0..265.0).contains(&h) => "blue",
        _ => "pink",
    }
}

fn deck(v: &Value, offset: i64) -> Board {
    let mut stacks = list(&v["stacks"]);
    stacks.sort_by(|a, b| order(&a["order"]).total_cmp(&order(&b["order"])));
    let id = |v: &Value| v.as_i64().map(|n| n.to_string()).unwrap_or_default();
    let columns = columns(stacks.iter().map(|s| (id(&s["id"]), word(&s["title"]))));
    let mut notes = Vec::new();
    for s in &stacks {
        let mut cards = list(&s["cards"]);
        cards.sort_by(|a, b| order(&a["order"]).total_cmp(&order(&b["order"])));
        for c in cards {
            let labels = list(&c["labels"]);
            let archived = c["archived"] == true;
            notes.push(Note {
                key: id(&c["id"]),
                title: word(&c["title"]).into(),
                body: word(&c["description"]).into(),
                color: labels.first().map_or("yellow", |l| deck_color(word(&l["color"]))).into(),
                column: Some(id(&s["id"])),
                done: archived || !matches!(c["done"], Value::Null | Value::Bool(false)),
                archived,
                due: minute(&c["duedate"], offset),
                tags: labels.iter().map(|l| word(&l["title"]).to_owned()).collect(),
                created_at: moment(&c["createdAt"]),
                changed_at: moment(&c["done"]).or_else(|| moment(&c["lastModified"])),
                people: list(&c["assignedUsers"]).iter().map(|u| word(&u["participant"]["displayname"]).to_owned()).filter(|n| !n.is_empty()).collect(),
                comments: list(&c["comments"]).iter().filter_map(|m| Some((word(&m["actorDisplayName"]).to_owned(), moment(&m["creationDateTime"])?, word(&m["message"]).to_owned()))).collect(),
                ..Note::default()
            });
        }
    }
    Board { key: id(&v["id"]), title: word(&v["title"]).into(), arrangement: "mixed".into(), columns, notes, ..Board::default() }
}

/// Finds out what a file is.
fn read(v: &Value, offset: i64) -> Result<Vec<Board>> {
    if v["format"] == "amiscara-pinboard" {
        return Ok(vec![own(v)?]);
    }
    if v["lists"].is_array() && v["cards"].is_array() {
        return Ok(vec![trello(v, offset)]);
    }
    // All boards of a person, with the version above them or without.
    let all = if v["boards"].is_null() { list(v) } else { list(&v["boards"]) };
    let found: Vec<Board> = all.iter().filter(|b| b["title"].is_string() && !b["stacks"].is_null() && b["deletedAt"].as_i64().unwrap_or_default() == 0).map(|b| deck(b, offset)).collect();
    if v["title"].is_string() && !v["stacks"].is_null() {
        return Ok(vec![deck(v, offset)]);
    }
    if found.is_empty() {
        return Err(CoreError::Invalid("Diese Datei kenne ich nicht. Möglich sind der Export des Pinboards (ZIP oder JSON), von Trello (JSON) und von Nextcloud Deck (JSON).".into()));
    }
    Ok(found)
}

// ---- writing

fn short(text: &str, max: usize) -> String {
    text.chars().take(max).collect::<String>().trim().to_owned()
}

/// Names of tags as they are allowed here.
fn tags(all: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in all {
        let t = short(&t.replace(',', " ").split_whitespace().collect::<Vec<_>>().join(" "), 40);
        if !t.is_empty() && out.len() < 20 && !out.iter().any(|o| o.to_lowercase() == t.to_lowercase()) {
            out.push(t);
        }
    }
    out
}

struct Writer<'a> {
    ctx: &'a Ctx<'a>,
    files: &'a Files,
    parent: Option<&'a str>,
    /// Keys of the boards in the file → ids here
    made: HashMap<String, String>,
    notes: usize,
    strangers: HashSet<String>,
    missing: usize,
    /// Notes that stand for a board, by its key
    stand: Vec<(i64, String)>,
}

impl Writer<'_> {
    fn board(&mut self, b: &Board) -> Result<String> {
        let ctx = self.ctx;
        let arrangement = if ["mixed", "columns", "free"].contains(&b.arrangement.as_str()) { &b.arrangement } else { "mixed" };
        let title = short(if b.title.is_empty() { "Ohne Titel" } else { &b.title }, 120);
        let (id, _) = boards::insert(ctx.tx, ctx.who, &title, arrangement, &[])?;
        ctx.created("boards", id.clone());
        if let Some(p) = self.parent {
            boards::copy_members(ctx, p, &id)?;
        }
        let mut columns = HashMap::new();
        let mut done_column = None;
        for c in b.columns.iter().take(MAX_COLUMNS) {
            let new = util::new_id();
            let marks = c.marks_done && done_column.is_none();
            ctx.tx.execute(
                "INSERT INTO columns (id, board_id, title, x, y, marks_done, created_at, max_notes) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![new, id, short(if c.title.is_empty() { "Ohne Titel" } else { &c.title }, 80), util::check_coord(c.x)?, util::check_coord(c.y)?, marks, util::now(), c.max_notes])?;
            ctx.created("columns", new.clone());
            if marks {
                done_column = Some(new.clone());
            }
            columns.insert(c.key.as_str(), new);
        }
        let own = fields::bring(ctx, &id, &b.fields)?;
        let mut twins = HashMap::new();
        for (i, n) in b.notes.iter().enumerate() {
            self.notes += 1;
            if self.notes > MAX_NOTES {
                return Err(CoreError::Invalid(format!("Auf einmal gehen höchstens {MAX_NOTES} Zettel.")));
            }
            let column = n.column.as_deref().and_then(|c| columns.get(c)).cloned();
            let note = self.note(&id, n, column.as_deref(), done_column.as_deref(), i)?;
            let says = n.fields.as_object().into_iter().flatten().filter_map(|(k, v)| own.get(k).map(|k| (k.clone(), v.clone()))).collect();
            // A value that does not fit is no reason to refuse the board.
            match fields::set(ctx, &id, note, &says) {
                Ok(()) | Err(CoreError::Invalid(_)) => {}
                Err(e) => return Err(e),
            }
            twins.insert(n.key.as_str(), note);
        }
        for (from, to, label) in &b.arrows {
            if let (Some(f), Some(t)) = (twins.get(from.as_str()), twins.get(to.as_str())) && f != t {
                let arrow = util::new_id();
                ctx.tx.execute("INSERT INTO arrows (id, from_note, to_note, label, created_at) VALUES (?1,?2,?3,?4,?5)", params![arrow, f, t, short(label, 60), util::now()])?;
                ctx.created("arrows", arrow);
            }
        }
        for (title, color, [x, y, w, h]) in &b.areas {
            let area = util::new_id();
            let color = if notes::check_color(color).is_ok() { color } else { "white" };
            ctx.tx.execute(
                "INSERT INTO areas (id, board_id, title, color, x, y, w, h, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![area, id, short(if title.is_empty() { "Ohne Titel" } else { title }, 80), color, util::check_coord(*x)?, util::check_coord(*y)?, w.clamp(80.0, 20_000.0), h.clamp(80.0, 20_000.0), util::now()])?;
            ctx.created("areas", area);
        }
        for s in &b.strokes {
            // One that makes no sense is no reason to refuse the whole board.
            match ink::insert(ctx, &id, s) {
                Ok(_) | Err(CoreError::Invalid(_)) => {}
                Err(e) => return Err(e),
            }
        }
        for r in &b.rules {
            rules::bring(ctx, &id, r, &columns)?;
        }
        self.made.insert(b.key.clone(), id.clone());
        Ok(id)
    }

    fn note(&mut self, board: &str, n: &Note, column: Option<&str>, done_column: Option<&str>, place: usize) -> Result<i64> {
        let ctx = self.ctx;
        let title = if n.title.is_empty() { "Ohne Titel" } else { &n.title };
        let color = if notes::check_color(&n.color).is_ok() { n.color.as_str() } else { "yellow" };
        let id = notes::insert(ctx, board, &short(title, 200), "", color)?;
        let mut body = if title.chars().count() > 200 { format!("{title}\n\n{}", n.body) } else { n.body.clone() };

        // Who is known here and may see the board stays in charge; the rest
        // is written down, so that nothing is lost.
        let mut assignee = None;
        let mut others = Vec::new();
        let mut helpers: Vec<String> = Vec::new();
        for (name, main) in n.people.iter().map(|p| (p, true)).chain(n.helpers.iter().map(|p| (p, false))) {
            let mut stmt = ctx.tx.prepare("SELECT a.id FROM accounts a JOIN access m ON m.account_id = a.id AND m.board_id = ?1 WHERE a.name = ?2 COLLATE NOCASE AND a.disabled_at IS NULL LIMIT 2")?;
            let ids: Vec<String> = stmt.query_map([board, name], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            match ids.as_slice() {
                [one] if main && assignee.is_none() => assignee = Some(one.clone()),
                [one] if assignee.as_ref() == Some(one) || helpers.contains(one) => {}
                [one] if helpers.len() < talk::MAX_HELPERS => helpers.push(one.clone()),
                _ => others.push(name.clone()),
            }
        }
        if !others.is_empty() {
            body = format!("{}\n\nZuständig beim Import: {}", body.trim_end(), others.join(", ")).trim().to_owned();
            self.strangers.extend(others);
        }

        let mut cover = None;
        for (path, bytes) in self.files.iter().filter(|(p, _)| p.starts_with("bilder/")) {
            let old = path["bilder/".len()..].split('.').next().unwrap_or_default();
            let is_cover = n.cover.as_deref() == Some(old);
            if old.len() < 8 || (!is_cover && !body.contains(&format!("/bilder/{old}"))) {
                continue;
            }
            let Some(mime) = notes::image_type(bytes) else { continue };
            let new = util::new_id();
            ctx.tx.execute("INSERT INTO images (id, note_id, name, mime, bytes, created_at) VALUES (?1,?2,'Bild',?3,?4,?5)", params![new, id, mime, bytes, util::now()])?;
            body = body.replace(&format!("/bilder/{old}"), &format!("/bilder/{new}"));
            if is_cover {
                cover = Some(new);
            }
        }
        for (old, name) in &n.files {
            let start = format!("anhaenge/{}-", old.chars().take(8).collect::<String>());
            let found = self.files.iter().find(|(p, _)| p.starts_with(&start) && p[start.len()..] == *name);
            match found {
                Some((_, bytes)) if bytes.len() <= draw::MAX_FILE => draw::hang(ctx, id, name, bytes)?,
                _ => self.missing += 1,
            }
        }

        // What lies among the finished ones is finished.
        let done = n.done || (column.is_some() && column == done_column);
        let column = if n.archived || !done || column.is_none() { column } else { done_column.or(column) };
        let now = util::now();
        let (x, y) = n.at.unwrap_or((40.0 + (place % 5) as f64 * 250.0, 40.0 + (place / 5) as f64 * 120.0));
        let (due, due_time) = n.due.as_deref().and_then(|d| when::split(d).ok()).unzip();
        let due_time = due_time.flatten();
        let remind = n.remind.filter(|m| due_time.is_some() && (0..=20160).contains(m));
        let changed = n.changed_at.clone().unwrap_or_else(|| now.clone());
        let icon = n.icon.as_deref().filter(|i| notes::check_icon(Some(i)).is_ok());
        ctx.tx.execute(
            "UPDATE notes SET body = ?2, x = ?3, y = ?4, icon = ?5, cover_image_id = ?6, tags = ?7, due = ?8, column_id = ?9, pos = ?10, done = ?11, assignee_id = ?12, created_at = ?13, updated_at = ?14, helpers = ?15, due_time = ?16, remind = ?17, remind_by = CASE WHEN ?17 IS NOT NULL THEN ?18 END WHERE id = ?1",
            params![id, notes::cut_body(&body), util::check_coord(x)?, util::check_coord(y)?, icon, cover, serde_json::to_string(&tags(&n.tags))?, due, column, place as f64 + 1.0, done, assignee, n.created_at.as_ref().unwrap_or(&now), changed, serde_json::to_string(&helpers)?, due_time, remind, ctx.who.id])?;
        if done {
            // It was finished then and not by the import: the look back at
            // this week must not count it.
            ctx.tx.execute("UPDATE notes SET done_at = ?2, archived_at = CASE WHEN ?3 THEN ?2 END WHERE id = ?1", params![id, changed, n.archived])?;
        } else if let Some(rule) = n.repeat.as_deref().filter(|_| due.is_some()) {
            many::set_repeat(ctx, id, rule)?;
        }
        for (who, at, text) in n.comments.iter().filter(|c| !c.2.is_empty()) {
            let day = at.get(..10).unwrap_or_default();
            ctx.tx.execute("INSERT INTO comments (note_id, account_id, body, created_at) VALUES (?1,?2,?3,?4)", params![id, ctx.who.id, notes::cut_body(&format!("**{who}, {day}:** {text}")), at])?;
            ctx.created("comments", ctx.tx.last_insert_rowid());
        }
        if let Some(child) = &n.child {
            self.stand.push((id, child.clone()));
        }
        Ok(id)
    }
}

pub(crate) struct Place<'a> {
    pub parent: Option<&'a str>,
    pub utc_offset: i64,
}

fn write(ctx: &Ctx, sources: &[Value], files: &Files, to: &Place) -> Result<Value> {
    let parent = to.parent.map(|p| boards::find(ctx, p)).transpose()?;
    if let Some(p) = &parent {
        ctx.need(p, Role::Edit)?;
    }
    if to.utc_offset.abs() > 15 * 60 {
        return Err(CoreError::Invalid("utc_offset liegt zwischen -900 und 900 Minuten.".into()));
    }
    let mut all = Vec::new();
    for v in sources {
        all.extend(read(v, to.utc_offset)?);
    }
    if all.len() > MAX_BOARDS {
        return Err(CoreError::Invalid(format!("Auf einmal gehen höchstens {MAX_BOARDS} Boards.")));
    }
    let mut w = Writer { ctx, files, parent: parent.as_deref(), made: HashMap::new(), notes: 0, strangers: HashSet::new(), missing: 0, stand: Vec::new() };
    let mut ids = Vec::new();
    for b in &all {
        ids.push(w.board(b)?);
    }
    // Now every board is there: the notes that stand for one find it.
    let mut below = HashSet::new();
    for (note, child) in &w.stand {
        let Some(child) = w.made.get(child) else { continue };
        ctx.tx.execute("UPDATE notes SET child_board_id = ?2 WHERE id = ?1 AND board_id <> ?2", params![note, child])?;
        below.insert(child.clone());
    }
    // To take it back it is enough that the boards go to the trash.
    ctx.remember_only("boards");
    let mut out = Vec::new();
    for (b, id) in all.iter().zip(&ids) {
        out.push(json!({"id": id, "title": short(if b.title.is_empty() { "Ohne Titel" } else { &b.title }, 120), "notes": b.notes.len(), "top": !below.contains(id)}));
    }
    // All of them in a ring: then the first one is at the top.
    if out.iter().all(|b| b["top"] == false) && let Some(first) = out.first_mut() {
        first["top"] = json!(true);
    }
    let count = if out.len() == 1 { format!("Board „{}“", out[0]["title"].as_str().unwrap_or_default()) } else { format!("{} Boards", out.len()) };
    match &parent {
        Some(p) => {
            for b in out.iter().filter(|b| b["top"] == true) {
                let note = notes::insert(ctx, p, b["title"].as_str().unwrap_or_default(), "", "blue")?;
                notes::stand_for(ctx, note, b["id"].as_str().unwrap_or_default(), None, None)?;
            }
            ctx.change(p, None, format!("{count} importiert"));
        }
        None => {
            if let Some(id) = out.iter().find(|b| b["top"] == true).and_then(|b| b["id"].as_str()) {
                ctx.change_final(id, None, format!("{count} importiert"));
            }
        }
    }
    let mut strangers: Vec<String> = w.strangers.into_iter().collect();
    strangers.sort();
    Ok(json!({"boards": out, "notes": w.notes, "unknown_people": strangers, "missing_files": w.missing}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportArgs {
    /// Inhalt der JSON-Datei als Text
    pub content: String,
    /// Board, auf dem Zettel zu den neuen Boards entstehen
    pub parent: Option<String>,
    /// So viele Minuten geht die Uhr hier vor UTC, in Berlin 60 oder 120
    #[serde(default)]
    pub utc_offset: i64,
}

fn parse(bytes: &[u8]) -> Result<Value> {
    // Some programs put a mark in front.
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    serde_json::from_slice(bytes).map_err(|_| CoreError::Invalid("Die Datei ist kein lesbares JSON.".into()))
}

pub fn board_import(ctx: &Ctx, a: ImportArgs) -> Result<Value> {
    write(ctx, &[parse(a.content.as_bytes())?], &Files::new(), &Place { parent: a.parent.as_deref(), utc_offset: a.utc_offset })
}

impl Core {
    /// An export with pictures and files: every JSON file in it is a board.
    pub fn import(&self, who: &Principal, files: Files, parent: Option<&str>, utc_offset: i64) -> Result<Value> {
        let mut names: Vec<&String> = files.keys().filter(|n| n.ends_with(".json") && !n.contains('/')).collect();
        names.sort();
        if names.is_empty() {
            return Err(CoreError::Invalid("In dieser Datei ist kein Board.".into()));
        }
        let sources = names.into_iter().map(|n| parse(&files[n])).collect::<Result<Vec<_>>>()?;
        self.run(who, "board_import", |ctx| write(ctx, &sources, &files, &Place { parent, utc_offset }))
    }
}
