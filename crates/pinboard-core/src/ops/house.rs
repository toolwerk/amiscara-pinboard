//! The server itself: backups, and boards to take away.

use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Nothing, accounts, boards, draw, ink, notes, rules, talk};
use crate::ctx::{Ctx, Role};
use crate::error::Result;
use crate::lang::Lang;
use crate::util;

pub(crate) fn value(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT value FROM house WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

pub(crate) fn set_value(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute("INSERT INTO house (key, value) VALUES (?1,?2) ON CONFLICT (key) DO UPDATE SET value = ?2", [key, value])?;
    Ok(())
}

pub fn backup_list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    accounts::admin(ctx)?;
    let state: Value = value(ctx.tx, "backup")?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({"on": false, "files": [], "error": null, "folder": ""}));
    let mut out = state;
    out["running"] = json!(value(ctx.tx, "backup_wanted")?.is_some());
    Ok(out)
}

pub fn backup_now(ctx: &Ctx, _: Nothing) -> Result<Value> {
    accounts::admin(ctx)?;
    set_value(ctx.tx, "backup_wanted", "1")?;
    ctx.quietly();
    Ok(json!({"ok": true}))
}

// ---- export

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Markdown,
    Json,
}

fn yes() -> Format {
    Format::Markdown
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// markdown zum Lesen (Vorgabe) oder json mit allen Angaben
    #[serde(default = "yes")]
    pub format: Format,
}

pub fn board_export(ctx: &Ctx, a: ExportArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    let data = collect(ctx, &board)?;
    Ok(json!({"title": data["board"]["title"], "content": match a.format {
        Format::Markdown => markdown(&data, ctx.who.lang),
        Format::Json => serde_json::to_string_pretty(&data)?,
    }}))
}

/// Everything about a board that means something outside of this server.
fn collect(ctx: &Ctx, board: &str) -> Result<Value> {
    ctx.need(board, Role::Read)?;
    let (title, arrangement): (String, String) = ctx.tx.query_row("SELECT title, arrangement FROM boards WHERE id = ?1", [board], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let mut stmt = ctx.tx.prepare("SELECT id, title, x, y, marks_done, max_notes FROM columns WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY x, id")?;
    let columns: Vec<Value> = stmt
        .query_map([board], |r| Ok(json!({"id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?, "x": r.get::<_, f64>(2)?, "y": r.get::<_, f64>(3)?, "marks_done": r.get::<_, bool>(4)?, "max_notes": r.get::<_, Option<i64>>(5)?})))?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = ctx.tx.prepare("SELECT id, created_at FROM notes WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY column_id, pos, id")?;
    let ids: Vec<(i64, String)> = stmt.query_map([board], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut all = Vec::new();
    for (id, created) in ids {
        let n = notes::view(ctx, id)?;
        let comments: Vec<Value> = talk::of_note(ctx, id)?.iter().map(|c| json!({"account": c["account"], "at": c["at"], "body": c["body"]})).collect();
        let links: Vec<&Value> = n["links"].as_array().into_iter().flatten().map(|l| &l["url"]).filter(|u| u.is_string()).collect();
        all.push(json!({"id": id, "title": n["title"], "body": n["body"], "color": n["color"], "icon": n["icon"], "cover": n["cover"], "column_id": n["column_id"], "x": n["x"], "y": n["y"],
            "done": n["done"], "due": n["due"], "due_time": n["due_time"], "remind": n["remind"], "assignee": n["assignee"]["name"], "helpers": n["helpers"].as_array().into_iter().flatten().map(|h| h["name"].clone()).collect::<Vec<_>>(), "created_at": created, "updated_at": n["updated_at"], "tags": n["tags"], "fields": n["fields"], "repeat": n["repeat"], "archived": n["archived"],
            "child_board": if n["child"]["accessible"] == true { n["child"]["title"].clone() } else { Value::Null }, "child_board_id": n["child"]["id"],
            "urls": links, "files": draw::files_of(ctx, id)?, "comments": comments}));
    }
    Ok(json!({"format": "amiscara-pinboard", "version": 1, "exported_at": util::now(), "board": {"id": board, "title": title, "arrangement": arrangement}, "columns": columns, "notes": all, "arrows": draw::arrows_of(ctx, board)?, "areas": draw::areas_of(ctx, board)?, "strokes": ink::of_board(ctx, board)?, "rules": rules::plain(ctx, board)?, "fields": super::fields::plain(ctx, board)?}))
}

fn markdown(data: &Value, lang: Lang) -> String {
    let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let empty = Vec::new();
    let all = data["notes"].as_array().unwrap_or(&empty);
    let mut out = format!("# {}\n", word(&data["board"]["title"]));
    let mut part = |title: &str, rows: Vec<&Value>| {
        if rows.is_empty() {
            return;
        }
        out += &format!("\n## {title}\n");
        for n in rows {
            out += &format!("\n### {}{}\n", word(&n["title"]), if n["done"] == true { format!(" ({})", lang.say("erledigt")) } else { String::new() });
            let mut facts = Vec::new();
            for (key, name) in [("due", "Fällig"), ("assignee", "Zuständig"), ("child_board", "Eigenes Board")] {
                let time = if key == "due" && n["due_time"].is_string() { if lang == Lang::De { format!(", {} Uhr", word(&n["due_time"])) } else { format!(", {}", word(&n["due_time"])) } } else { String::new() };
                if n[key].is_string() { facts.push(format!("{}: {}{time}", lang.say(name), word(&n[key]))); }
            }
            let helpers: Vec<String> = n["helpers"].as_array().into_iter().flatten().map(&word).collect();
            if !helpers.is_empty() { facts.push(lang.say(&format!("Helfer: {}", helpers.join(", ")))); }
            let tags: Vec<String> = n["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|t| format!("#{}", t.replace(' ', "-"))).collect();
            if !tags.is_empty() { facts.push(tags.join(" ")); }
            for f in data["fields"].as_array().into_iter().flatten() {
                let v = &n["fields"][f["id"].as_str().unwrap_or_default()];
                match (v.as_f64(), v.as_str()) {
                    (Some(x), _) => facts.push(format!("{}: {} {}", word(&f["name"]), if lang == Lang::De { x.to_string().replace('.', ",") } else { x.to_string() }, word(&f["unit"])).trim_end().to_owned()),
                    (_, Some(t)) => facts.push(format!("{}: {t}", word(&f["name"]))),
                    _ => {}
                }
            }
            facts.extend(n["urls"].as_array().into_iter().flatten().map(&word));
            for a in data["arrows"].as_array().into_iter().flatten().filter(|a| a["from"] == n["id"]) {
                let to = all.iter().find(|t| t["id"] == a["to"]).map(|t| word(&t["title"])).unwrap_or_default();
                facts.push(lang.say(&if a["label"] == "" { format!("Pfeil zu „{to}“") } else { format!("Pfeil zu „{to}“ ({})", word(&a["label"])) }));
            }
            if !facts.is_empty() { out += &format!("\n{}\n", facts.join(", ")); }
            if n["cover"].is_string() { out += &format!("\n![{}](/bilder/{})\n", lang.say("Titelbild"), word(&n["cover"])); }
            if !word(&n["body"]).is_empty() { out += &format!("\n{}\n", word(&n["body"])); }
            for f in n["files"].as_array().into_iter().flatten() {
                out += &format!("\n[{}](/anhaenge/{})\n", word(&f["name"]).replace(['[', ']'], ""), word(&f["id"]));
            }
            for c in n["comments"].as_array().into_iter().flatten() {
                let at: String = word(&c["at"]).chars().take(10).collect();
                out += &format!("\n> **{}, {at}:** {}\n", word(&c["account"]), word(&c["body"]).replace('\n', "\n> "));
            }
        }
    };
    let columns = data["columns"].as_array().unwrap_or(&empty);
    let free = data["board"]["arrangement"] == "free";
    for c in columns.iter().filter(|_| !free) {
        part(&word(&c["title"]), all.iter().filter(|n| n["column_id"] == c["id"] && n["archived"] != true).collect());
    }
    part(&lang.say("Freie Zettel"), all.iter().filter(|n| n["archived"] != true && (free || !n["column_id"].is_string())).collect());
    part(&lang.say("Archiv"), all.iter().filter(|n| n["archived"] == true).collect());
    out
}

fn file_name(title: &str) -> String {
    let name: String = title.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '-' }).take(80).collect();
    let name = name.trim().trim_matches('-').trim().to_owned();
    if name.is_empty() { "Board".into() } else { name }
}

/// Files of a board, by their path.
pub struct Export {
    pub name: String,
    pub files: Vec<(String, Vec<u8>)>,
}

/// A board and the boards below it as files: one to read and one with all
/// the details for each, and the pictures.
pub(crate) fn files(ctx: &Ctx, board: &str) -> Result<Export> {
    let root = boards::find(ctx, board)?;
    let (mut open, mut seen, mut names) = (vec![root], std::collections::HashSet::new(), std::collections::HashSet::new());
    let (mut out, mut first) = (Vec::new(), String::new());
    while let Some(id) = open.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let data = collect(ctx, &id)?;
        let base = file_name(data["board"]["title"].as_str().unwrap_or_default());
        let mut name = base.clone();
        let mut n = 2;
        while !names.insert(name.to_lowercase()) {
            name = format!("{base} {n}");
            n += 1;
        }
        if first.is_empty() {
            first.clone_from(&name);
        }
        let mut pictures = Vec::new();
        let mut stmt = ctx.tx.prepare("SELECT i.id, i.mime, i.bytes FROM images i JOIN notes n ON i.note_id = COALESCE(n.twin, n.id) WHERE n.board_id = ?1 AND n.deleted_at IS NULL")?;
        for row in stmt.query_map([&id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)))? {
            let (image, mime, bytes) = row?;
            let file = format!("{image}.{}", match mime.as_str() { "image/png" => "png", "image/gif" => "gif", "image/webp" => "webp", _ => "jpg" });
            pictures.push((image, file, bytes));
        }
        let mut text = markdown(&data, ctx.who.lang);
        for (image, file, bytes) in pictures {
            text = text.replace(&format!("/bilder/{image}"), &format!("bilder/{file}"));
            out.push((format!("bilder/{file}"), bytes));
        }
        for (file, title, bytes) in draw::files_on(ctx, &id)? {
            // The id keeps two files of one name apart.
            let path = format!("anhaenge/{}-{title}", &file[..8.min(file.len())]);
            text = text.replace(&format!("(/anhaenge/{file})"), &format!("(<{path}>)"));
            out.push((path, bytes));
        }
        out.push((format!("{name}.md"), text.into_bytes()));
        out.push((format!("{name}.json"), serde_json::to_vec_pretty(&data)?));
        open.extend(data["notes"].as_array().into_iter().flatten().filter_map(|n| n["child_board_id"].as_str()).map(str::to_owned));
    }
    Ok(Export { name: first, files: out })
}

/// Which accounts a note tells when it is due: who looks after it, or who
/// has made the board.
pub(crate) fn note_due(conn: &Connection, from: &str, to: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        concat!("INSERT OR IGNORE INTO notifications (account_id, kind, note_id, actor, occasion, created_at)
         SELECT a.id, 'due', n.id, '', 'due ' || n.id || ' ' || n.due || ' ' || a.id, ?3
         FROM notes n JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL
         JOIN accounts a ON a.id = COALESCE(n.assignee_id, b.created_by) AND a.disabled_at IS NULL
         JOIN access m ON m.board_id = b.id AND m.account_id = a.id
         WHERE n.deleted_at IS NULL AND NOT n.done AND ", super::twins::once!("a.id"), " AND n.remind IS NULL AND n.due BETWEEN ?1 AND ?2 RETURNING account_id"),
    )?;
    Ok(stmt.query_map(params![from, to, util::now()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

/// Reminders whose moment lies after `from` and not after `now`, both as
/// „2027-01-08T15:30“ on the clock of the server. One that was already over
/// when it was set stays silent.
pub(crate) fn note_reminders(conn: &Connection, from: &str, now: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        concat!("INSERT OR IGNORE INTO notifications (account_id, kind, note_id, actor, occasion, created_at)
         SELECT a.id, 'remind', n.id, '', 'remind ' || n.id || ' ' || n.due || ' ' || n.due_time || ' ' || n.remind || ' ' || a.id, ?3
         FROM notes n JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL AND NOT b.template
         JOIN accounts a ON a.id = COALESCE(n.assignee_id, n.remind_by, b.created_by) AND a.disabled_at IS NULL
         JOIN access m ON m.board_id = b.id AND m.account_id = a.id
         WHERE n.deleted_at IS NULL AND NOT n.done AND ", super::twins::once!("a.id"), " AND n.remind IS NOT NULL AND n.due_time IS NOT NULL
           AND strftime('%Y-%m-%dT%H:%M', n.due || ' ' || n.due_time, '-' || n.remind || ' minutes') > ?1
           AND strftime('%Y-%m-%dT%H:%M', n.due || ' ' || n.due_time, '-' || n.remind || ' minutes') <= ?2 RETURNING account_id"),
    )?;
    Ok(stmt.query_map(params![from, now, util::now()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}
