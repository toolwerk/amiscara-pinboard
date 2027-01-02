//! Read links: a board for people without an account. What a guest gets is
//! put together field by field, so nothing new slips out by itself.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::boards::{self, BoardArgs, GetArgs};
use super::{draw, notes, talk};
use crate::auth::{self, Channel, Principal};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::{Core, util};

const MAX_LINKS: i64 = 20;
const MAX_DAYS: i64 = 3650;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Für wen oder wofür, zum Beispiel „Nachbarn“
    pub name: String,
    /// Gilt so viele Tage, 0: ohne Ende. Vorgabe 30
    pub days: Option<i64>,
    /// Auch angehängte Dateien zum Herunterladen
    #[serde(default)]
    pub files: bool,
    /// Auch Zuständige und Kommentare, mit Namen
    #[serde(default)]
    pub people: bool,
}

fn path(token: &str) -> String {
    format!("/lesen/{token}")
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    let days = a.days.unwrap_or(30);
    if !(0..=MAX_DAYS).contains(&days) {
        return Err(CoreError::Invalid(format!("Möglich sind 0 bis {MAX_DAYS} Tage.")));
    }
    let there: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM read_links WHERE board_id = ?1", [&board], |r| r.get(0))?;
    if there >= MAX_LINKS {
        return Err(CoreError::Invalid(format!("Ein Board hat höchstens {MAX_LINKS} Lese-Links. Lösch zuerst einen alten.")));
    }
    let (id, token, name) = (util::new_id(), util::random_secret()?, util::check_text(&a.name, "Der Name", 80)?);
    let ends = (days > 0).then(|| util::unix_now() + days * 24 * 3600);
    ctx.tx.execute(
        "INSERT INTO read_links (id, board_id, account_id, name, token_hash, sealed, files, people, created_at, expires_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![id, board, ctx.who.id, name, util::sha256_hex(&token), ctx.vault()?.close(&token)?, a.files, a.people, util::now(), ends])?;
    ctx.change_final(&board, None, format!("Lese-Link „{name}“ angelegt"));
    Ok(json!({"id": id, "path": path(&token)}))
}

pub fn list(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    let mut stmt = ctx.tx.prepare(
        "SELECT l.id, l.name, l.files, l.people, l.created_at, l.expires_at, l.last_used_at, l.sealed, a.name,
           a.disabled_at IS NULL AND EXISTS (SELECT 1 FROM access m WHERE m.board_id = l.board_id AND m.account_id = a.id AND m.role = 'manage')
         FROM read_links l JOIN accounts a ON a.id = l.account_id WHERE l.board_id = ?1 ORDER BY l.created_at DESC, l.id DESC")?;
    let rows = stmt
        .query_map([&board], |r| {
            let (ends, sealed, backed): (Option<i64>, String, bool) = (r.get(5)?, r.get(7)?, r.get(9)?);
            let state = if ends.is_some_and(|e| e <= util::unix_now()) { "expired" } else if backed { "ok" } else { "no_right" };
            // The address is a key to the board and not for a language model.
            let open = if ctx.who.channel == Channel::Mcp { None } else { ctx.vault.and_then(|v| v.read(&sealed)).map(|t| path(&t)) };
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "files": r.get::<_, bool>(2)?, "people": r.get::<_, bool>(3)?,
                "created_at": r.get::<_, String>(4)?, "expires_at": ends.map(util::iso), "last_used_at": r.get::<_, Option<String>>(6)?,
                "account": r.get::<_, String>(8)?, "state": state, "path": open}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"read_links": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkArgs {
    /// Id aus read_link_list
    pub read_link: String,
}

pub fn delete(ctx: &Ctx, a: LinkArgs) -> Result<Value> {
    let missing = || CoreError::NotFound("Diesen Lese-Link gibt es nicht.".into());
    let (board, name): (String, String) =
        ctx.tx.query_row("SELECT board_id, name FROM read_links WHERE id = ?1", [&a.read_link], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(missing)?;
    ctx.role(&board).map_err(|_| missing())?;
    ctx.need(&board, Role::Manage)?;
    ctx.tx.execute("DELETE FROM read_links WHERE id = ?1", [&a.read_link])?;
    ctx.change_final(&board, None, format!("Lese-Link „{name}“ gelöscht"));
    Ok(json!({"ok": true}))
}

// ---- the guest

struct Guest {
    link: String,
    board: String,
    files: bool,
    people: bool,
    /// The guest sees with the eyes of the person who made the link.
    host: Principal,
}

/// The same words for every reason, so that nobody learns which it was.
fn closed() -> CoreError {
    CoreError::NotFound("Dieser Link gilt nicht mehr.".into())
}

fn only(from: &Value, fields: &[&str]) -> Map<String, Value> {
    fields.iter().map(|f| ((*f).to_owned(), from[*f].clone())).collect()
}

/// A note for a guest: no history, no links to other services, no names
/// unless the link says so, and of a board behind it only that it is there.
fn note_for(note: &Value, g: &Guest) -> Value {
    let mut out = only(note, &["id", "title", "body", "color", "x", "y", "column_id", "pos", "done", "due", "due_time", "icon", "cover", "checklist", "tags", "repeat", "fields", "veiled"]);
    out.insert("child".into(), if note["child"].is_null() { Value::Null } else { json!({"accessible": false}) });
    out.insert("links".into(), json!([]));
    out.insert("files".into(), if g.files { note["files"].clone() } else { json!(0) });
    out.insert("comments".into(), if g.people { note["comments"].clone() } else { json!(0) });
    let who = if g.people && !note["assignee"].is_null() { Value::Object(only(&note["assignee"], &["name", "kind"])) } else { Value::Null };
    out.insert("assignee".into(), who);
    let helpers: Vec<Value> = if g.people { note["helpers"].as_array().into_iter().flatten().map(|h| Value::Object(only(h, &["name", "kind"]))).collect() } else { Vec::new() };
    out.insert("helpers".into(), json!(helpers));
    Value::Object(out)
}

/// Whether a note hangs on the board of the link, in sight.
fn on_board(ctx: &Ctx, g: &Guest, note: i64) -> Result<()> {
    let there: bool = ctx.tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM notes WHERE (id = ?1 OR twin = ?1) AND board_id = ?2 AND deleted_at IS NULL AND archived_at IS NULL)", params![note, g.board], |r| r.get(0))?;
    if there { Ok(()) } else { Err(CoreError::NotFound("Diesen Zettel gibt es hier nicht.".into())) }
}

impl Core {
    fn as_guest<T>(&self, token: &str, run: impl FnOnce(&Ctx, &Guest) -> Result<T>) -> Result<T> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let row: Option<(String, String, String, bool, bool)> = tx
            .query_row(
                "SELECT id, board_id, account_id, files, people FROM read_links WHERE token_hash = ?1 AND (expires_at IS NULL OR expires_at > ?2)",
                params![util::sha256_hex(token), util::unix_now()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        // A link to take part shows the board too, if it was made that way.
        let row = match row {
            None => tx.query_row("SELECT id, board_id, account_id, 0, 0 FROM entry_links WHERE token_hash = ?1 AND show_board AND (expires_at IS NULL OR expires_at > ?2)",
                params![util::sha256_hex(token), util::unix_now()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).optional()?,
            found => found,
        };
        let (link, board, account, files, people) = row.ok_or_else(closed)?;
        let host = auth::principal(&tx, &account, Channel::Web).map_err(|_| closed())?;
        let g = Guest { link, board, files, people, host };
        let out = {
            let ctx = Ctx::new(&tx, &g.host, "guest");
            // Who may not share the board any more does not share it any more.
            if !matches!(ctx.role(&g.board), Ok(Role::Manage)) {
                return Err(closed());
            }
            run(&ctx, &g)?
        };
        tx.commit()?;
        Ok(out)
    }

    /// Whether a read link still opens something. Notes that it was used.
    pub fn guest_enter(&self, token: &str) -> Result<()> {
        self.as_guest(token, |ctx, g| {
            ctx.tx.execute("UPDATE read_links SET last_used_at = ?2 WHERE id = ?1", params![g.link, util::now()])?;
            Ok(())
        })
    }

    pub fn guest_board(&self, token: &str, known_version: Option<i64>) -> Result<Value> {
        self.as_guest(token, |ctx, g| {
            let full = boards::get(ctx, GetArgs { board: g.board.clone(), known_version })?;
            if full["unchanged"] == true {
                return Ok(full);
            }
            let mut out = only(&full, &["title", "arrangement", "version", "done", "total", "columns", "arrows", "areas", "strokes", "fields", "workshop"]);
            let notes: Vec<Value> = full["notes"].as_array().into_iter().flatten().map(|n| note_for(n, g)).collect();
            out.extend([("id".to_owned(), json!("lesen")), ("role".into(), json!("read")), ("archived".into(), json!(0)), ("template".into(), json!(false)),
                ("members".into(), json!([])), ("repo".into(), Value::Null), ("notes".into(), json!(notes))]);
            Ok(Value::Object(out))
        })
    }

    pub fn guest_note(&self, token: &str, note: i64) -> Result<Value> {
        self.as_guest(token, |ctx, g| {
            on_board(ctx, g, note)?;
            let full = notes::view(ctx, note)?;
            let mut out = note_for(&full, g);
            // Pictures come through the link as well, there is no session.
            let home = format!("src=\"{}/bilder/", path(token));
            let html = |text: &Value| util::markdown(text.as_str().unwrap_or_default()).replace("src=\"/bilder/", &home);
            out["body_html"] = json!(html(&full["body"]));
            let files = if g.files { draw::files_of(ctx, note)? } else { Vec::new() };
            let fields: &[&str] = if g.people { &["id", "name", "size", "account"] } else { &["id", "name", "size"] };
            out["file_list"] = files.iter().map(|f| Value::Object(only(f, fields))).collect();
            let comments = if g.people { talk::of_note(ctx, note)? } else { Vec::new() };
            out["comment_list"] = comments
                .iter()
                .map(|c| {
                    let mut c = Value::Object(only(c, &["id", "body", "at", "edited", "account", "account_kind"]));
                    c["body_html"] = json!(html(&c["body"]));
                    c["mine"] = json!(false);
                    c
                })
                .collect();
            out["history"] = json!([]);
            Ok(out)
        })
    }

    pub fn guest_image(&self, token: &str, id: &str) -> Result<(String, Vec<u8>)> {
        self.as_guest(token, |ctx, g| {
            let note: Option<i64> = ctx.tx.query_row("SELECT note_id FROM images WHERE id = ?1", [id], |r| r.get(0)).optional()?;
            on_board(ctx, g, note.unwrap_or_default())?;
            notes::image(ctx, id)
        })
    }

    pub fn guest_file(&self, token: &str, id: &str) -> Result<(String, Vec<u8>)> {
        self.as_guest(token, |ctx, g| {
            let note: Option<i64> = ctx.tx.query_row("SELECT note_id FROM files WHERE id = ?1 AND deleted_at IS NULL", [id], |r| r.get(0)).optional()?;
            on_board(ctx, g, note.filter(|_| g.files).unwrap_or_default())?;
            draw::read(ctx, id)
        })
    }
}
