//! For boards with many notes: tags, several notes at once, copies and
//! templates, notes that come again, and the archive.

use std::collections::{BTreeMap, HashMap};

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Date, Duration, Month, Weekday};

use super::{boards, draw, fields, notes, rules, talk, twins};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::{Channel, Core, util};

const MAX_NOTES: usize = 200;
const MAX_BOARDS: usize = 50;

fn count(n: usize) -> String {
    if n == 1 { "Ein Zettel".into() } else { format!("{n} Zettel") }
}

// ---- tags

/// Cleans names of tags. A name that the board knows keeps its spelling.
pub(super) fn clean(ctx: &Ctx, board: &str, tags: &[String]) -> Result<Vec<String>> {
    let known = on_board(ctx, board)?;
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t = t.trim().trim_start_matches('#').split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() {
            continue;
        }
        if t.contains(',') {
            return Err(CoreError::Invalid("Ein Schlagwort enthält kein Komma.".into()));
        }
        let t = util::check_text(&t, "Das Schlagwort", 40)?;
        let low = t.to_lowercase();
        if !out.iter().any(|o| o.to_lowercase() == low) {
            out.push(known.iter().find(|k| k.to_lowercase() == low).cloned().unwrap_or(t));
        }
    }
    if out.len() > 20 {
        return Err(CoreError::Invalid("Ein Zettel hat höchstens 20 Schlagworte.".into()));
    }
    Ok(out)
}

fn on_board(ctx: &Ctx, board: &str) -> Result<Vec<String>> {
    let mut stmt = ctx.tx.prepare("SELECT DISTINCT t.value FROM notes n, json_each(n.tags) t WHERE n.board_id = ?1 AND n.deleted_at IS NULL")?;
    Ok(stmt.query_map([board], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

pub(super) fn tags_of(ctx: &Ctx, note: i64) -> Result<Vec<String>> {
    let text: String = ctx.tx.prepare_cached("SELECT tags FROM notes WHERE id = ?1")?.query_row([note], |r| r.get(0))?;
    Ok(serde_json::from_str(&text).unwrap_or_default())
}

/// For a note that is already touched.
pub(super) fn set_tags(ctx: &Ctx, board: &str, note: i64, tags: &[String]) -> Result<()> {
    let tags = clean(ctx, board, tags)?;
    ctx.tx.execute("UPDATE notes SET tags = ?2 WHERE id = ?1", params![note, serde_json::to_string(&tags)?])?;
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TagArgs {
    /// Id oder genauer Titel; ohne Angabe alle Boards
    pub board: Option<String>,
}

pub fn tag_list(ctx: &Ctx, a: TagArgs) -> Result<Value> {
    let board = a.board.as_deref().map(|b| boards::find(ctx, b)).transpose()?;
    let mut stmt = ctx.tx.prepare(
        "SELECT t.value, NOT n.done FROM notes n JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL
         JOIN access m ON m.board_id = b.id AND m.account_id = ?1, json_each(n.tags) t
         WHERE n.deleted_at IS NULL AND n.archived_at IS NULL AND (?2 IS NULL OR b.id = ?2)",
    )?;
    let mut all: BTreeMap<String, (String, i64, i64)> = BTreeMap::new();
    for row in stmt.query_map(params![ctx.who.id, board], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))? {
        let (name, open) = row?;
        let t = all.entry(name.to_lowercase()).or_insert((name, 0, 0));
        t.1 += 1;
        t.2 += i64::from(open);
    }
    Ok(json!({"tags": all.into_values().map(|(name, total, open)| json!({"name": name, "total": total, "open": open})).collect::<Vec<_>>()}))
}

// ---- several notes at once

/// The notes, each once, and the board they lie on.
fn same_board(ctx: &Ctx, ids: &[i64], board_of: fn(&Ctx, i64, Role) -> Result<String>) -> Result<(String, Vec<i64>)> {
    let mut seen = Vec::new();
    for id in ids {
        if !seen.contains(id) {
            seen.push(*id);
        }
    }
    if seen.len() > MAX_NOTES {
        return Err(CoreError::Invalid(format!("Höchstens {MAX_NOTES} Zettel auf einmal.")));
    }
    let first = *seen.first().ok_or_else(|| CoreError::Invalid("Nenne mindestens einen Zettel.".into()))?;
    let board = board_of(ctx, first, Role::Edit)?;
    for id in &seen {
        if board_of(ctx, *id, Role::Edit)? != board {
            return Err(CoreError::Invalid("Die Zettel liegen auf verschiedenen Boards.".into()));
        }
    }
    Ok((board, seen))
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub note: i64,
    pub x: f64,
    pub y: f64,
}

#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields, default)]
pub struct ChangeArgs {
    /// Nummern der Zettel, alle vom selben Board
    pub notes: Vec<i64>,
    pub done: Option<bool>,
    /// Id oder Titel einer Spalte
    pub column: Option<String>,
    /// Anderes Board (Id oder Titel)
    pub board: Option<String>,
    /// Frei auf die Tafel legen, jeder an seinen Platz
    pub places: Vec<Place>,
    pub color: Option<String>,
    /// JJJJ-MM-TT, auch mit Uhrzeit: 2027-01-08T15:30. Ein Tag allein lässt die Uhrzeit, leer nimmt beides weg
    pub due: Option<String>,
    /// Uhrzeit dazu, HH:MM. Leer nimmt sie weg
    pub time: Option<String>,
    /// Erinnerung so viele Minuten vor der Uhrzeit, 0 zum Zeitpunkt, -1 keine
    pub remind: Option<i64>,
    /// Id, Name, E-Mail-Adresse oder „ich“. Leer: niemand
    pub assignee: Option<String>,
    /// Wer zusätzlich mithilft: Ids, Namen oder „ich“
    pub add_helpers: Vec<String>,
    pub remove_helpers: Vec<String>,
    pub add_tags: Vec<String>,
    pub remove_tags: Vec<String>,
    /// Erledigte ins Archiv, mit false zurück auf die Tafel
    pub archived: Option<bool>,
}

pub fn change(ctx: &Ctx, a: ChangeArgs) -> Result<Value> {
    let (board, ids) = same_board(ctx, &a.notes, notes::board_of)?;
    let mut parts: Vec<String> = Vec::new();
    for id in &ids {
        let id = *id;
        ctx.touch("notes", id)?;
        if a.color.is_some() || a.due.is_some() || a.time.is_some() || a.remind.is_some() || a.assignee.is_some() {
            notes::update(ctx, notes::UpdateArgs { note: id, color: a.color.clone(), due: a.due.clone(), time: a.time.clone(), remind: a.remind, assignee: a.assignee.clone(), ..Default::default() })?;
        }
        if !a.add_tags.is_empty() || !a.remove_tags.is_empty() {
            let gone: Vec<String> = a.remove_tags.iter().map(|t| t.trim().trim_start_matches('#').to_lowercase()).collect();
            let mut tags: Vec<String> = tags_of(ctx, id)?.into_iter().filter(|t| !gone.contains(&t.to_lowercase())).collect();
            tags.extend(a.add_tags.iter().cloned());
            set_tags(ctx, &board, id, &tags)?;
        }
        if !a.add_helpers.is_empty() || !a.remove_helpers.is_empty() {
            talk::change_helpers(ctx, &board, id, &a.add_helpers, &a.remove_helpers)?;
        }
        if let Some(p) = a.places.iter().find(|p| p.note == id) {
            notes::mv(ctx, notes::MoveArgs { note: id, column: None, board: None, before: None, x: Some(p.x), y: Some(p.y) })?;
        }
        if let Some(done) = a.done {
            notes::done(ctx, notes::DoneArgs { note: id, done })?;
        }
        if let Some(on) = a.archived {
            archive_one(ctx, id, on)?;
        }
        if a.board.is_some() || a.column.is_some() {
            notes::mv(ctx, notes::MoveArgs { note: id, column: a.column.clone(), board: a.board.clone(), before: None, x: None, y: None })?;
        }
        ctx.tx.execute("UPDATE notes SET updated_at = ?2 WHERE id = ?1", params![id, util::now()])?;
    }
    let mut say = |on: bool, text: &str| if on { parts.push(text.to_owned()) };
    say(a.done == Some(true), "erledigt");
    say(a.done == Some(false), "wieder geöffnet");
    say(a.color.is_some(), "Farbe");
    say(a.due.is_some(), "Fälligkeit");
    say(a.due.is_none() && a.time.is_some(), "Uhrzeit");
    say(a.due.is_none() && a.time.is_none() && a.remind.is_some(), "Erinnerung");
    say(a.assignee.is_some(), "Zuständig");
    say(!a.add_helpers.is_empty() || !a.remove_helpers.is_empty(), "Helfer");
    say(!a.add_tags.is_empty() || !a.remove_tags.is_empty(), "Schlagworte");
    say(a.archived == Some(true), "ins Archiv");
    say(a.archived == Some(false), "aus dem Archiv geholt");
    say(!a.places.is_empty() || a.column.is_some() || a.board.is_some(), "verschoben");
    if parts.is_empty() {
        return Err(CoreError::Invalid("Nenne, was sich ändern soll.".into()));
    }
    // One line in the history and one step back for all of them.
    ctx.change(&board, None, format!("{}: {}", count(ids.len()), parts.join(", ")));
    Ok(json!({"changed": ids.len()}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotesArgs {
    /// Nummern der Zettel, alle vom selben Board
    pub notes: Vec<i64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteArgs {
    /// Nummern der Zettel, alle auf demselben Board
    pub notes: Vec<i64>,
    /// true: Ist ein Zettel ein Board, kommt es mit seinen Unterboards in den Papierkorb
    #[serde(default)]
    pub with_boards: bool,
}

pub fn delete(ctx: &Ctx, a: DeleteArgs) -> Result<Value> {
    let (board, ids) = same_board(ctx, &a.notes, notes::board_at)?;
    for id in &ids {
        notes::own_if_covered(ctx, *id)?;
    }
    let (at, mut boards, mut left) = (util::now(), 0, Vec::new());
    for id in &ids {
        let gone = notes::remove(ctx, *id, a.with_boards, &at)?;
        boards += gone.boards;
        if !gone.left.is_null() {
            left.push(gone.left);
        }
    }
    let with = match boards { 0 => String::new(), 1 => ", mit einem Board".into(), n => format!(", mit {n} Boards") };
    ctx.change(&board, None, format!("{} gelöscht{with}", count(ids.len())));
    Ok(json!({"deleted": ids.len(), "boards": boards, "left": left}))
}

// ---- copies

/// A new note with the same content: pictures are copied, the checklist is
/// open again. Comments, links and people stay with the old one.
fn copy_note(ctx: &Ctx, from: i64, board: &str, column: Option<&str>) -> Result<i64> {
    let (title, mut body, color, x, y, icon, cover, tags): (String, String, String, f64, f64, Option<String>, Option<String>, String) = ctx.tx.query_row(
        "SELECT title, body, color, x, y, icon, cover_image_id, tags FROM notes WHERE id = ?1", [from],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?;
    let id = notes::insert(ctx, board, &title, "", &color)?;
    let mut stmt = ctx.tx.prepare("SELECT id FROM images WHERE note_id = ?1")?;
    let images: Vec<String> = stmt.query_map([twins::root(ctx, from)?], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut new_cover = None;
    for old in images {
        let is_cover = cover.as_deref() == Some(old.as_str());
        if !is_cover && !body.contains(&old) {
            continue;
        }
        let new = util::new_id();
        ctx.tx.execute("INSERT INTO images (id, note_id, name, mime, bytes, created_at) SELECT ?1, ?2, name, mime, bytes, ?4 FROM images WHERE id = ?3", params![new, id, old, util::now()])?;
        body = body.replace(&old, &new);
        if is_cover {
            new_cover = Some(new);
        }
    }
    ctx.tx.execute(
        "UPDATE notes SET body = ?2, x = ?3, y = ?4, icon = ?5, cover_image_id = ?6, tags = ?7 WHERE id = ?1",
        params![id, util::uncheck(&body), x, y, icon, new_cover, tags])?;
    draw::copy_files(ctx, from, id)?;
    ctx.tx.execute("UPDATE notes SET fields = (SELECT fields FROM notes WHERE id = ?2) WHERE id = ?1 AND board_id = (SELECT board_id FROM notes WHERE id = ?2)", [id, from])?;
    if let Some(c) = column {
        ctx.tx.execute(
            "UPDATE notes SET column_id = ?2, pos = (SELECT COALESCE(MAX(pos), 0) + 1 FROM notes WHERE column_id = ?2 AND deleted_at IS NULL) WHERE id = ?1", params![id, c])?;
    }
    Ok(id)
}

/// Where an open copy of a note belongs: not among the finished ones.
pub(super) fn open_column(ctx: &Ctx, note: i64, board: &str) -> Result<Option<String>> {
    let (column, prev): (Option<String>, Option<String>) = ctx.tx.query_row("SELECT column_id, prev_column FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let done = boards::done_column(ctx.tx, board)?;
    if column.is_none() || column != done {
        return Ok(column);
    }
    let alive = |id: &str| ctx.tx.query_row("SELECT id FROM columns WHERE id = ?1 AND board_id = ?2 AND deleted_at IS NULL", [id, board], |r| r.get(0)).optional();
    match prev.as_deref() {
        Some("") => Ok(None),
        Some(id) if alive(id)?.is_some_and(|_: String| true) => Ok(Some(id.to_owned())),
        _ => Ok(ctx.tx.query_row("SELECT id FROM columns WHERE board_id = ?1 AND deleted_at IS NULL AND NOT marks_done ORDER BY x, id LIMIT 1", [board], |r| r.get(0)).optional()?),
    }
}

pub fn note_copy(ctx: &Ctx, a: notes::NoteArgs) -> Result<Value> {
    let board = notes::board_of(ctx, a.note, Role::Edit)?;
    let column = open_column(ctx, a.note, &board)?;
    let id = copy_note(ctx, a.note, &board, column.as_deref())?;
    ctx.tx.execute("UPDATE notes SET x = x + 28, y = y + 28 WHERE id = ?1", [id])?;
    ctx.change(&board, Some(id), format!("„{}“ kopiert", notes::title_of(ctx, a.note)?));
    Ok(json!({"id": id, "board_id": board}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CopyArgs {
    /// Id oder genauer Titel, auch eine Vorlage
    pub board: String,
    /// Titel des neuen Boards, ohne Angabe derselbe
    pub title: Option<String>,
    /// Board, auf dem ein Zettel zum neuen Board entsteht
    pub parent: Option<String>,
    /// Platz dieses Zettels auf der Tafel
    pub x: Option<f64>,
    pub y: Option<f64>,
}

pub fn board_copy(ctx: &Ctx, a: CopyArgs) -> Result<Value> {
    let from = boards::find(ctx, &a.board)?;
    let parent = a.parent.as_deref().map(|p| boards::find(ctx, p)).transpose()?;
    if let Some(p) = &parent {
        ctx.need(p, Role::Edit)?;
    }
    let old: String = ctx.tx.query_row("SELECT title FROM boards WHERE id = ?1", [&from], |r| r.get(0))?;
    let title = a.title.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(&old).to_owned();
    let id = copy_board(ctx, &from, &title, parent.as_deref(), &mut HashMap::new())?;
    let text = format!("Board „{title}“ aus „{old}“ angelegt");
    match parent {
        Some(p) => {
            let note = notes::insert(ctx, &p, &title, "", "blue")?;
            notes::stand_for(ctx, note, &id, a.x, a.y)?;
            ctx.change(&p, Some(note), text);
            Ok(json!({"id": id, "note": note}))
        }
        None => {
            ctx.change_final(&id, None, text);
            Ok(json!({"id": id}))
        }
    }
}

/// Columns and notes, and the boards below it that the caller may see.
fn copy_board(ctx: &Ctx, from: &str, title: &str, people: Option<&str>, made: &mut HashMap<String, String>) -> Result<String> {
    if made.len() >= MAX_BOARDS {
        return Err(CoreError::Invalid(format!("Darunter liegen mehr als {MAX_BOARDS} Boards.")));
    }
    let (arrangement, after, fade): (String, i64, i64) = ctx.tx.query_row("SELECT arrangement, archive_after, fade_after FROM boards WHERE id = ?1", [from], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let (id, _) = boards::insert(ctx.tx, ctx.who, title, &arrangement, &[])?;
    made.insert(from.to_owned(), id.clone());
    ctx.created("boards", id.clone());
    ctx.tx.execute("UPDATE boards SET archive_after = ?2, fade_after = ?3 WHERE id = ?1", params![id, after, fade])?;
    if let Some(p) = people {
        boards::copy_members(ctx, p, &id)?;
    }
    let mut columns = HashMap::new();
    let mut stmt = ctx.tx.prepare("SELECT id FROM columns WHERE board_id = ?1 AND deleted_at IS NULL")?;
    for old in stmt.query_map([from], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()? {
        let new = util::new_id();
        ctx.tx.execute(
            "INSERT INTO columns (id, board_id, title, x, y, marks_done, max_notes, created_at) SELECT ?1, ?2, title, x, y, marks_done, max_notes, ?4 FROM columns WHERE id = ?3", params![new, id, old, util::now()])?;
        ctx.created("columns", new.clone());
        columns.insert(old, new);
    }
    rules::copy(ctx, from, &id, &columns)?;
    let own = fields::copy(ctx, from, &id)?;
    let mut stmt = ctx.tx.prepare("SELECT id, child_board_id FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND archived_at IS NULL ORDER BY pos, id")?;
    let rows: Vec<(i64, Option<String>)> = stmt.query_map([from], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut copies = HashMap::new();
    for (old, child) in rows {
        let column = open_column(ctx, old, from)?.and_then(|c| columns.get(&c).cloned());
        let note = copy_note(ctx, old, &id, column.as_deref())?;
        copies.insert(old, note);
        let says: String = ctx.tx.query_row("SELECT fields FROM notes WHERE id = ?1", [old], |r| r.get(0))?;
        ctx.tx.execute("UPDATE notes SET fields = ?2 WHERE id = ?1", params![note, own.iter().fold(says, |t, (a, b)| t.replace(a, b))])?;
        let Some(child) = child.filter(|c| ctx.role(c).is_ok()) else { continue };
        let copy = match made.get(&child) {
            Some(c) => c.clone(),
            None => {
                let name: String = ctx.tx.query_row("SELECT title FROM boards WHERE id = ?1", [&child], |r| r.get(0))?;
                copy_board(ctx, &child, &name, Some(&id), made)?
            }
        };
        ctx.tx.execute("UPDATE notes SET child_board_id = ?2 WHERE id = ?1", params![note, copy])?;
    }
    for a in draw::arrows_of(ctx, from)? {
        let twin = |key: &str| a[key].as_i64().and_then(|n| copies.get(&n));
        if let (Some(f), Some(t)) = (twin("from"), twin("to")) {
            let arrow = util::new_id();
            ctx.tx.execute("INSERT INTO arrows (id, from_note, to_note, label, created_at) VALUES (?1,?2,?3,?4,?5)", params![arrow, f, t, a["label"].as_str(), util::now()])?;
            ctx.created("arrows", arrow);
        }
    }
    let mut stmt = ctx.tx.prepare("SELECT id FROM areas WHERE board_id = ?1 AND deleted_at IS NULL")?;
    for old in stmt.query_map([from], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()? {
        let area = util::new_id();
        ctx.tx.execute("INSERT INTO areas (id, board_id, title, color, x, y, w, h, created_at) SELECT ?1, ?2, title, color, x, y, w, h, ?4 FROM areas WHERE id = ?3", params![area, id, old, util::now()])?;
        ctx.created("areas", area);
    }
    let mut stmt = ctx.tx.prepare("SELECT id FROM strokes WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY created_at, id")?;
    for old in stmt.query_map([from], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()? {
        let stroke = util::new_id();
        ctx.tx.execute("INSERT INTO strokes (id, board_id, color, width, marker, x, y, w, h, points, created_at) SELECT ?1, ?2, color, width, marker, x, y, w, h, points, created_at FROM strokes WHERE id = ?3", params![stroke, id, old])?;
        ctx.created("strokes", stroke);
    }
    Ok(id)
}

// ---- notes that come again

const UNITS: [&str; 5] = ["day", "weekday", "week", "month", "year"];

pub(super) fn date(text: &str) -> Result<Date> {
    let odd = || CoreError::Invalid("Das ist kein gültiges Datum.".into());
    let p: Vec<&str> = text.split('-').collect();
    let [y, m, d] = p.as_slice() else { return Err(odd()) };
    let month = Month::try_from(m.parse::<u8>().map_err(|_| odd())?).map_err(|_| odd())?;
    Date::from_calendar_date(y.parse().map_err(|_| odd())?, month, d.parse().map_err(|_| odd())?).map_err(|_| odd())
}

pub(super) fn iso(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
}

/// Sets when a note comes again; empty: never. It needs a date for that.
pub(super) fn set_repeat(ctx: &Ctx, note: i64, rule: &str) -> Result<()> {
    let rule = rule.trim();
    if rule.is_empty() {
        ctx.tx.execute("UPDATE notes SET repeat = NULL WHERE id = ?1", [note])?;
        return Ok(());
    }
    let words: Vec<&str> = rule.split_whitespace().collect();
    let (n, unit) = match words.as_slice() {
        [unit] => (1, *unit),
        [n, unit] => (n.parse::<u32>().unwrap_or_default(), *unit),
        _ => (0, ""),
    };
    if !(1..=99).contains(&n) || !UNITS.contains(&unit) || (unit == "weekday" && n != 1) {
        return Err(CoreError::Invalid("Möglich sind day, weekday, week, month und year, auch mit einer Zahl davor, etwa „2 week“.".into()));
    }
    let due: Option<String> = ctx.tx.query_row("SELECT due FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    let due = date(&due.ok_or_else(|| CoreError::Invalid("Zum Wiederholen braucht der Zettel eine Fälligkeit.".into()))?)?;
    let rule = if matches!(unit, "month" | "year") { format!("{n} {unit} {}", due.day()) } else { format!("{n} {unit}") };
    ctx.tx.execute("UPDATE notes SET repeat = ?2 WHERE id = ?1", params![note, rule])?;
    Ok(())
}

/// As the surfaces show it: „week“ or „2 week“.
pub(super) fn shown(rule: &str) -> String {
    let words: Vec<&str> = rule.split_whitespace().take(2).collect();
    match words.as_slice() {
        ["1", unit] => (*unit).to_owned(),
        all => all.join(" "),
    }
}

/// A new date for a note that comes again counts from there.
pub(super) fn due_changed(ctx: &Ctx, note: i64) -> Result<()> {
    let (rule, due): (Option<String>, Option<String>) = ctx.tx.query_row("SELECT repeat, due FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?)))?;
    match rule {
        Some(rule) if due.is_some() => set_repeat(ctx, note, &shown(&rule)),
        Some(_) => set_repeat(ctx, note, ""),
        None => Ok(()),
    }
}

fn after(rule: &str, due: Date, today: Date) -> Option<Date> {
    let words: Vec<&str> = rule.split_whitespace().collect();
    let n: i64 = words.first()?.parse().ok()?;
    let unit = *words.get(1)?;
    let anchor: u8 = words.get(2).and_then(|d| d.parse().ok()).unwrap_or(due.day());
    let mut next = due;
    // Dates that have passed in the meantime are left out.
    for _ in 0..50_000 {
        next = match unit {
            "day" => next.checked_add(Duration::days(n))?,
            "week" => next.checked_add(Duration::weeks(n))?,
            "weekday" => {
                let mut d = next.next_day()?;
                while matches!(d.weekday(), Weekday::Saturday | Weekday::Sunday) {
                    d = d.next_day()?;
                }
                d
            }
            _ => {
                let months = i64::from(next.year()) * 12 + i64::from(u8::from(next.month())) - 1 + if unit == "year" { 12 * n } else { n };
                let (year, month) = (i32::try_from(months.div_euclid(12)).ok()?, Month::try_from(u8::try_from(months.rem_euclid(12) + 1).ok()?).ok()?);
                Date::from_calendar_date(year, month, anchor.min(month.length(year))).ok()?
            }
        };
        if next > today {
            return Some(next);
        }
    }
    None
}

/// A note that comes again has just been finished: the next one is laid
/// out, and the finished one stays as it is.
pub(super) fn come_again(ctx: &Ctx, note: i64) -> Result<()> {
    let (rule, due, board, assignee, helpers): (Option<String>, Option<String>, String, Option<String>, String) =
        ctx.tx.query_row("SELECT repeat, due, board_id, assignee_id, helpers FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
    let (Some(rule), Some(due)) = (rule, due) else { return Ok(()) };
    let Some(next) = after(&rule, date(&due)?, date(&util::now()[..10])?) else { return Ok(()) };
    let column = open_column(ctx, note, &board)?;
    let id = copy_note(ctx, note, &board, column.as_deref())?;
    let (step, child): (f64, Option<String>) = ctx.tx.query_row("SELECT CASE WHEN column_id IS NULL THEN 28.0 ELSE 0.0 END, child_board_id FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?)))?;
    ctx.tx.execute(
        "UPDATE notes SET due = ?2, repeat = ?3, assignee_id = ?4, child_board_id = ?5, x = x + ?6, y = y + ?6, helpers = ?7,
           (due_time, remind, remind_by) = (SELECT due_time, remind, remind_by FROM notes WHERE id = ?8) WHERE id = ?1", params![id, iso(next), rule, assignee, child, step, helpers, note])?;
    twins::follow_copy(ctx, note, id)?;
    ctx.touch("notes", note)?;
    ctx.tx.execute("UPDATE notes SET repeat = NULL WHERE id = ?1", [note])?;
    // Tasks and events go on in the same list. An issue is one thing only.
    let mut stmt = ctx.tx.prepare(
        "SELECT l.kind, l.connection_id, l.target FROM links l JOIN connections c ON c.id = l.connection_id AND c.deleted_at IS NULL WHERE l.note_id = ?1 AND l.deleted_at IS NULL AND l.kind <> 'issue'")?;
    let links: Vec<(String, String, String)> = stmt.query_map([note], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    for (kind, connection, target) in links {
        let link = util::new_id();
        ctx.tx.execute("INSERT INTO links (id, note_id, kind, connection_id, target, created_at) VALUES (?1,?2,?3,?4,?5,?6)", params![link, id, kind, connection, target, util::now()])?;
        ctx.created("links", link);
    }
    Ok(())
}

// ---- the archive

/// For a note that is already touched.
fn archive_one(ctx: &Ctx, note: i64, on: bool) -> Result<()> {
    let done: bool = ctx.tx.query_row("SELECT done FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    if on && !done {
        return Err(CoreError::Invalid(format!("„{}“ ist noch offen. Ins Archiv kommen nur erledigte Zettel.", notes::title_of(ctx, note)?)));
    }
    ctx.tx.execute("UPDATE notes SET archived_at = CASE WHEN ?2 THEN COALESCE(archived_at, ?3) END WHERE id = ?1", params![note, on, util::now()])?;
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Nur was seit mindestens so vielen Tagen erledigt ist
    #[serde(default)]
    pub days: i64,
}

pub fn board_archive(ctx: &Ctx, a: ArchiveArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    Ok(json!({"archived": archive_done(ctx, &board, a.days)?}))
}

fn archive_done(ctx: &Ctx, board: &str, days: i64) -> Result<usize> {
    let until = util::ago(days.clamp(0, 3650) * 24 * 3600);
    let mut stmt = ctx.tx.prepare("SELECT id FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND archived_at IS NULL AND done AND COALESCE(done_at, updated_at) <= ?2")?;
    let ids: Vec<i64> = stmt.query_map([board, &until], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    for id in &ids {
        ctx.touch("notes", *id)?;
        archive_one(ctx, *id, true)?;
    }
    if !ids.is_empty() {
        ctx.change(board, None, format!("{} ins Archiv gelegt", count(ids.len())));
    }
    Ok(ids.len())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveListArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Nur Zettel, in deren Titel oder Text das vorkommt
    pub query: Option<String>,
}

pub fn archive_list(ctx: &Ctx, a: ArchiveListArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    let like = util::like(a.query.as_deref().unwrap_or_default().trim());
    let mut stmt = ctx.tx.prepare(
        "SELECT id, title, COALESCE(done_at, archived_at), color, tags FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND archived_at IS NOT NULL
         AND (title LIKE ?2 ESCAPE '\\' OR body LIKE ?2 ESCAPE '\\' OR tags LIKE ?2 ESCAPE '\\') ORDER BY 3 DESC, id DESC LIMIT 500")?;
    let rows: Vec<Value> = stmt
        .query_map([&board, &like], |r| {
            let tags: Value = serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default();
            Ok(json!({"id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "done_at": r.get::<_, String>(2)?, "color": r.get::<_, String>(3)?, "tags": tags}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"notes": rows}))
}

impl Core {
    /// Boards that tidy up by themselves, in the name of a person who
    /// manages them.
    pub fn archive_old(&self) -> Result<()> {
        let boards: Vec<(String, i64, String)> = {
            let conn = self.db();
            let mut stmt = conn.prepare(
                "SELECT b.id, b.archive_after, (SELECT a.id FROM members m JOIN accounts a ON a.id = m.account_id AND a.disabled_at IS NULL AND a.kind = 'person'
                   WHERE m.board_id = b.id AND m.role = 'manage' ORDER BY a.id <> b.created_by, a.id LIMIT 1) AS who
                 FROM boards b WHERE b.deleted_at IS NULL AND b.archive_after > 0 AND who IS NOT NULL")?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
        };
        for (board, days, who) in boards {
            self.as_owner(&who, Channel::Auto, "board_archive", |ctx| archive_done(ctx, &board, days))?;
        }
        Ok(())
    }
}

/// Tells that something has become finished, however it happened.
pub(super) fn finished(ctx: &Ctx, note: i64, was: bool) -> Result<()> {
    let is: bool = ctx.tx.query_row("SELECT done FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    if is && !was { come_again(ctx, note) } else { Ok(()) }
}

/// What this module adds to a note as the surfaces show it.
pub(super) fn extras(ctx: &Ctx, note: i64, view: &mut Value) -> Result<()> {
    let (rule, archived): (Option<String>, bool) = ctx.tx.prepare_cached("SELECT repeat, archived_at IS NOT NULL FROM notes WHERE id = ?1")?.query_row([note], |r| Ok((r.get(0)?, r.get(1)?)))?;
    view["tags"] = json!(tags_of(ctx, note)?);
    view["helpers"] = json!(talk::helper_rows(ctx, note)?);
    view["repeat"] = json!(rule.as_deref().map(shown));
    view["archived"] = json!(archived);
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_next_date() {
        let next = |rule: &str, due: &str, today: &str| iso(after(rule, date(due).unwrap(), date(today).unwrap()).unwrap());
        assert_eq!(next("1 week", "2027-01-04", "2027-01-04"), "2027-01-11");
        assert_eq!(next("1 week", "2027-01-04", "2027-01-02"), "2027-01-11", "finished early");
        assert_eq!(next("1 week", "2027-01-04", "2027-02-02"), "2027-02-08", "what has passed is left out");
        assert_eq!(next("1 weekday", "2027-01-08", "2027-01-08"), "2027-01-11");
        assert_eq!(next("1 month 31", "2027-01-31", "2027-01-31"), "2027-02-28");
        assert_eq!(next("1 month 31", "2027-02-28", "2027-02-28"), "2027-03-31", "no drift");
        assert_eq!(next("1 year 29", "2028-02-29", "2028-03-01"), "2029-02-28");
        assert_eq!(next("3 month 15", "2026-11-15", "2026-11-15"), "2027-02-15");
    }
}
