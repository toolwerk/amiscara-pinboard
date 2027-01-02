//! Webhooks: what happens on a board is told to another service. Here they
//! are set up and the messages written down, in the transaction of the
//! change itself. Sending them is the work of `pinboard-house`.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::boards::{self, BoardArgs};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::{Core, util};

pub const EVENTS: [&str; 8] = ["note.created", "note.changed", "note.moved", "note.done", "note.reopened", "note.deleted", "comment.created", "board.changed"];
const MAX_HOOKS: i64 = 10;
/// More notes of one change are only counted.
const MAX_NOTES: usize = 50;
/// Waiting before the next try. After the last one it is given up.
const PAUSES: [i64; 6] = [30, 5 * 60, 30 * 60, 2 * 3600, 6 * 3600, 12 * 3600];
/// So many messages in a row that were given up, and the hook is stopped.
const MAX_FAILURES: i64 = 3;
const KEEP: i64 = 7 * 24 * 3600;
/// A hook `h` speaks for the one who has set it up, as a read link does:
/// without the right to manage the board it falls silent.
macro_rules! backed {
    () => {
        "EXISTS (SELECT 1 FROM access m JOIN accounts a ON a.id = m.account_id WHERE m.board_id = h.board_id AND m.account_id = h.created_by AND m.role = 'manage' AND a.disabled_at IS NULL)"
    };
}

/// Only https, or http to a host the server allows by name.
fn check_url(ctx: &Ctx, url: &str) -> Result<String> {
    let url = url.trim();
    let odd = || CoreError::Invalid("Die Adresse muss mit https:// beginnen.".into());
    let (scheme, rest) = url.split_once("://").ok_or_else(odd)?;
    let host = host_of(url).ok_or_else(odd)?;
    if url.len() > 2000 || rest.contains([' ', '#', '\\']) || rest.split(['/', '?']).next().is_some_and(|h| h.contains('@')) || url.chars().any(char::is_control) {
        return Err(odd());
    }
    match scheme {
        "https" => Ok(url.to_owned()),
        "http" if ctx.hook_hosts.contains(&host) => Ok(url.to_owned()),
        "http" => Err(CoreError::Invalid(format!("Ohne Verschlüsselung geht es nur zu Rechnern, die der Server in PINBOARD_WEBHOOK_HOSTS erlaubt. „{host}“ steht dort nicht."))),
        _ => Err(odd()),
    }
}

/// The host of an address, without port and in small letters.
pub fn host_of(url: &str) -> Option<String> {
    let host = url.split_once("://")?.1.split(['/', '?', '#']).next()?.to_lowercase();
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next()?.to_owned(),
        None => host.split(':').next()?.to_owned(),
    };
    (!host.is_empty()).then_some(host)
}

fn check_events(events: &[String]) -> Result<String> {
    if let Some(odd) = events.iter().find(|e| !EVENTS.contains(&e.as_str())) {
        return Err(CoreError::Invalid(format!("„{odd}“ gibt es nicht. Möglich sind {}.", EVENTS.join(", "))));
    }
    // All of them and none of them mean the same, also for new ones.
    Ok(if EVENTS.iter().all(|e| events.iter().any(|x| x == e)) { String::new() } else { events.join(" ") })
}

fn board(ctx: &Ctx, name: &str) -> Result<String> {
    let board = boards::find(ctx, name)?;
    ctx.need(&board, Role::Manage)?;
    Ok(board)
}

/// Board and name of a hook the caller may manage.
fn find(ctx: &Ctx, id: &str) -> Result<(String, String)> {
    let missing = || CoreError::NotFound("Diesen Webhook gibt es nicht.".into());
    let (board, name): (String, String) = ctx.tx.query_row("SELECT board_id, name FROM hooks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(missing)?;
    ctx.role(&board).map_err(|_| missing())?;
    ctx.need(&board, Role::Manage)?;
    Ok((board, name))
}

pub fn list(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let board = board(ctx, &a.board)?;
    let mut stmt = ctx.tx.prepare(concat!("SELECT h.id, h.name, h.url, h.events, h.enabled, h.created_at, a.name, ", backed!(), " FROM hooks h JOIN accounts a ON a.id = h.created_by WHERE h.board_id = ?1 ORDER BY h.created_at, h.id"))?;
    let mut all: Vec<Value> = stmt
        .query_map([&board], |r| {
            let (url, events): (String, String) = (r.get(2)?, r.get(3)?);
            let url = ctx.vault.and_then(|v| v.read(&url));
            // The path is often the key to the other service.
            let host = url.as_deref().and_then(host_of);
            let url = if ctx.who.channel == crate::Channel::Mcp { None } else { url };
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "url": url, "host": host, "events": events.split_whitespace().collect::<Vec<_>>(),
                "enabled": r.get::<_, bool>(4)?, "created_at": r.get::<_, String>(5)?, "account": r.get::<_, String>(6)?,
                "problem": (!r.get::<_, bool>(7)?).then_some("Wer ihn angelegt hat, verwaltet das Board nicht mehr. Ändere und speichere ihn, dann läuft er unter deinem Namen weiter.")}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = ctx.tx.prepare("SELECT message, event, created_at, tries, next_at, done_at, error FROM hook_jobs WHERE hook_id = ?1 ORDER BY id DESC LIMIT 10")?;
    for h in &mut all {
        h["deliveries"] = json!(
            stmt.query_map([h["id"].as_str()], |r| {
                let (next, done): (Option<i64>, Option<String>) = (r.get(4)?, r.get(5)?);
                let state = if done.is_some() { "ok" } else if next.is_some() { "waiting" } else { "failed" };
                Ok(json!({"id": r.get::<_, String>(0)?, "event": r.get::<_, String>(1)?, "at": r.get::<_, String>(2)?, "tries": r.get::<_, i64>(3)?,
                    "next_at": next.map(util::iso), "state": state, "error": r.get::<_, Option<String>>(6)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
        );
    }
    Ok(json!({"hooks": all}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Wofür, zum Beispiel „n8n“
    pub name: String,
    /// Adresse, an die das Pinboard seine Meldungen schickt
    pub url: String,
    /// Welche Ereignisse, ohne Angabe alle
    #[serde(default)]
    pub events: Vec<String>,
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    let board = board(ctx, &a.board)?;
    let there: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM hooks WHERE board_id = ?1", [&board], |r| r.get(0))?;
    if there >= MAX_HOOKS {
        return Err(CoreError::Invalid(format!("Ein Board hat höchstens {MAX_HOOKS} Webhooks.")));
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| CoreError::Internal(e.to_string()))?;
    let secret = format!("whsec_{}", STANDARD.encode(key));
    let (id, name, url) = (util::new_id(), util::check_text(&a.name, "Der Name", 80)?, check_url(ctx, &a.url)?);
    ctx.tx.execute(
        "INSERT INTO hooks (id, board_id, name, url, secret, events, created_by, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![id, board, name, ctx.vault()?.close(&url)?, ctx.vault()?.close(&secret)?, check_events(&a.events)?, ctx.who.id, util::now()])?;
    ctx.change_final(&board, None, format!("Webhook „{name}“ angelegt"));
    Ok(json!({"id": id, "secret": secret}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateArgs {
    /// Id aus hook_list
    pub hook: String,
    pub name: Option<String>,
    pub url: Option<String>,
    /// Alle Ereignisse, ersetzt die bisherigen. Leer: alle
    pub events: Option<Vec<String>>,
    /// false hält ihn an
    pub enabled: Option<bool>,
}

pub fn update(ctx: &Ctx, a: UpdateArgs) -> Result<Value> {
    let (board, mut name) = find(ctx, &a.hook)?;
    // Whoever changes it answers for it from now on.
    ctx.tx.execute("UPDATE hooks SET created_by = ?2 WHERE id = ?1", params![a.hook, ctx.who.id])?;
    if let Some(n) = &a.name {
        name = util::check_text(n, "Der Name", 80)?;
        ctx.tx.execute("UPDATE hooks SET name = ?2 WHERE id = ?1", params![a.hook, name])?;
    }
    if let Some(u) = &a.url {
        ctx.tx.execute("UPDATE hooks SET url = ?2, failures = 0 WHERE id = ?1", params![a.hook, ctx.vault()?.close(&check_url(ctx, u)?)?])?;
    }
    if let Some(e) = &a.events {
        ctx.tx.execute("UPDATE hooks SET events = ?2 WHERE id = ?1", params![a.hook, check_events(e)?])?;
    }
    if let Some(on) = a.enabled {
        ctx.tx.execute("UPDATE hooks SET enabled = ?2, failures = 0 WHERE id = ?1", params![a.hook, on])?;
        if !on {
            ctx.tx.execute("UPDATE hook_jobs SET next_at = NULL, error = 'Der Webhook wurde angehalten.' WHERE hook_id = ?1 AND next_at IS NOT NULL", [&a.hook])?;
        }
    }
    ctx.change_final(&board, None, format!("Webhook „{name}“ {}", match a.enabled { Some(true) => "eingeschaltet", Some(false) => "angehalten", None => "geändert" }));
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HookArgs {
    /// Id aus hook_list
    pub hook: String,
}

pub fn delete(ctx: &Ctx, a: HookArgs) -> Result<Value> {
    let (board, name) = find(ctx, &a.hook)?;
    ctx.tx.execute("DELETE FROM hooks WHERE id = ?1", [&a.hook])?;
    ctx.change_final(&board, None, format!("Webhook „{name}“ gelöscht"));
    Ok(json!({"ok": true}))
}

fn put(ctx: &Ctx, hook: &str, event: &str, payload: &Value) -> Result<String> {
    let message = format!("msg_{}", util::new_id());
    ctx.tx.execute(
        "INSERT INTO hook_jobs (message, hook_id, event, payload, created_at, next_at) VALUES (?1,?2,?3,?4,?5,?6)",
        params![message, hook, event, payload.to_string(), util::now(), util::unix_now()])?;
    Ok(message)
}

/// Sends a trial, also while the hook is stopped.
pub fn test(ctx: &Ctx, a: HookArgs) -> Result<Value> {
    let (board, name) = find(ctx, &a.hook)?;
    let able: bool = ctx.tx.query_row(concat!("SELECT ", backed!(), " FROM hooks h WHERE h.id = ?1"), [&a.hook], |r| r.get(0))?;
    if !able {
        return Err(CoreError::Conflict("Wer diesen Webhook angelegt hat, verwaltet das Board nicht mehr. Ändere und speichere ihn zuerst.".into()));
    }
    let title: String = ctx.tx.query_row("SELECT title FROM boards WHERE id = ?1", [&board], |r| r.get(0))?;
    let message = put(ctx, &a.hook, "test", &json!({"type": "test", "events": ["test"], "timestamp": util::now(), "board": {"id": board, "title": title}, "summary": format!("Probe für „{name}“")}))?;
    ctx.quietly();
    Ok(json!({"id": message}))
}

// ---- what there is to tell

/// What has happened to a note, seen from one board.
fn happened(before: Option<&Value>, now: &Value, board: &str) -> Vec<&'static str> {
    let on = |v: &Value| v["board_id"] == board && v["deleted_at"].is_null();
    let was = before.filter(|b| on(b));
    let Some(was) = was else { return if on(now) { vec!["note.created"] } else { Vec::new() } };
    if !on(now) {
        return vec![if now["deleted_at"].is_null() { "note.moved" } else { "note.deleted" }];
    }
    let mut out = Vec::new();
    if was["done"] != now["done"] {
        out.push(if now["done"] == 1 { "note.done" } else { "note.reopened" });
    }
    if ["column_id", "x", "y", "pos"].iter().any(|k| was[k] != now[k]) {
        out.push("note.moved");
    }
    let other = ["title", "body", "color", "icon", "cover_image_id", "due", "due_time", "remind", "repeat", "tags", "assignee_id", "helpers", "child_board_id", "archived_at", "fields"];
    if other.iter().any(|k| was[k] != now[k]) {
        out.push("note.changed");
    }
    out
}

/// A change as the history has it.
pub(crate) struct Told<'a> {
    pub id: i64,
    pub board: &'a str,
    pub op: &'a str,
    pub summary: &'a str,
}

/// Writes down a message for every hook that wants to hear of a change.
pub(crate) fn note_down(ctx: &Ctx, told: &Told, rows: &[Value]) -> Result<()> {
    // Setting up a hook is no news of the board.
    if told.op.starts_with("hook_") {
        return Ok(());
    }
    let mut boards = vec![told.board.to_owned()];
    boards.extend(rows.iter().filter(|r| r["table"] == "notes").filter_map(|r| r["after"]["board_id"].as_str()).map(str::to_owned));
    boards.sort();
    boards.dedup();
    for board in boards {
        let mut stmt = ctx.tx.prepare(concat!("SELECT h.id, h.events FROM hooks h WHERE h.board_id = ?1 AND h.enabled AND ", backed!()))?;
        let hooks: Vec<(String, String)> = stmt.query_map([&board], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        if hooks.is_empty() {
            continue;
        }
        let mut events: Vec<&str> = Vec::new();
        let (mut notes, mut more) = (Vec::new(), 0);
        for r in rows.iter().filter(|r| r["table"] == "notes") {
            let what = happened(Some(&r["before"]).filter(|b| !b.is_null()), &r["after"], &board);
            if what.is_empty() {
                continue;
            }
            if notes.len() < MAX_NOTES {
                let (column, who): (Option<String>, Option<String>) = ctx.tx.query_row(
                    "SELECT (SELECT title FROM columns WHERE id = n.column_id), (SELECT name FROM accounts WHERE id = n.assignee_id) FROM notes n WHERE n.id = ?1", [r["id"].as_i64()], |x| Ok((x.get(0)?, x.get(1)?)))?;
                let n = &r["after"];
                let tags: Value = n["tags"].as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
                notes.push(json!({"id": r["id"], "title": n["title"], "events": what, "done": n["done"] == 1, "due": n["due"], "due_time": n["due_time"], "column": column, "assignee": who, "tags": tags, "path": format!("/board/{board}?zettel={}", r["id"])}));
            } else {
                more += 1;
            }
            events.extend(what);
        }
        let mut comment = Value::Null;
        if told.board == board {
            if told.op == "comment_add" {
                events.push("comment.created");
                if let Some(c) = rows.iter().find(|r| r["table"] == "comments") {
                    comment = json!({"id": c["id"], "note": c["after"]["note_id"], "body": c["after"]["body"]});
                }
            } else if events.is_empty() {
                events.push("board.changed");
            }
        }
        events.sort_unstable();
        events.dedup();
        let title: String = ctx.tx.query_row("SELECT title FROM boards WHERE id = ?1", [&board], |r| r.get(0))?;
        for (hook, wanted) in hooks {
            let wanted: Vec<&str> = wanted.split_whitespace().collect();
            let Some(first) = events.iter().find(|e| wanted.is_empty() || wanted.contains(e)) else { continue };
            let mut payload = json!({"type": first, "events": events, "timestamp": util::now(), "change": told.id, "board": {"id": board, "title": title},
                "account": {"name": ctx.who.name, "kind": ctx.who.kind}, "channel": ctx.who.channel.as_str(), "summary": told.summary, "notes": notes, "more_notes": more});
            if !comment.is_null() {
                payload["comment"] = comment.clone();
            }
            put(ctx, &hook, first, &payload)?;
        }
    }
    Ok(())
}

// ---- for the one who sends

/// A message on its way. Never printed: it holds the secret.
pub struct Job {
    pub id: i64,
    pub message: String,
    pub url: String,
    pub secret: Vec<u8>,
    pub payload: Value,
}

impl Core {
    /// What is to be sent now, the oldest first.
    pub fn hook_jobs(&self) -> Result<Vec<Job>> {
        let conn = self.db();
        conn.execute("DELETE FROM hook_jobs WHERE created_at < ?1", [util::ago(KEEP)])?;
        let mut stmt = conn.prepare(concat!("SELECT j.id, j.message, h.url, h.secret, j.payload FROM hook_jobs j JOIN hooks h ON h.id = j.hook_id JOIN boards b ON b.id = h.board_id WHERE j.next_at <= ?1 AND ", backed!(), " ORDER BY j.id LIMIT 20"))?;
        let rows: Vec<(i64, String, String, String, String)> =
            stmt.query_map([util::unix_now()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
        drop(stmt);
        let mut out = Vec::new();
        for (id, message, url, secret, payload) in rows {
            let secret = self.vault.read(&secret).and_then(|s| STANDARD.decode(s.strip_prefix("whsec_")?).ok());
            match (self.vault.read(&url), secret, serde_json::from_str(&payload)) {
                (Some(url), Some(secret), Ok(payload)) => out.push(Job { id, message, url, secret, payload }),
                _ => {
                    conn.execute("UPDATE hook_jobs SET next_at = NULL, error = 'Die Schlüsseldatei des Servers passt nicht mehr. Leg den Webhook neu an.' WHERE id = ?1", [id])?;
                }
            }
        }
        Ok(out)
    }

    /// How it went. After a failure there is another try, a little later
    /// each time, and after many of them the hook is stopped.
    pub fn hook_result(&self, job: i64, error: Option<&str>) -> Result<()> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let found: Option<(String, i64)> = tx.query_row("SELECT hook_id, tries FROM hook_jobs WHERE id = ?1", [job], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let Some((hook, tries)) = found else { return Ok(()) };
        let tries = tries + 1;
        match error {
            None => {
                tx.execute("UPDATE hook_jobs SET tries = ?2, next_at = NULL, done_at = ?3, error = NULL WHERE id = ?1", params![job, tries, util::now()])?;
                tx.execute("UPDATE hooks SET failures = 0 WHERE id = ?1", [&hook])?;
            }
            Some(e) => {
                let pause = usize::try_from(tries - 1).ok().and_then(|i| PAUSES.get(i)).copied();
                tx.execute("UPDATE hook_jobs SET tries = ?2, next_at = ?3, error = ?4 WHERE id = ?1 AND next_at IS NOT NULL", params![job, tries, pause.map(|p| util::unix_now() + p), e])?;
                if pause.is_none() {
                    tx.execute("UPDATE hooks SET failures = failures + 1, enabled = enabled AND failures + 1 < ?2 WHERE id = ?1", params![hook, MAX_FAILURES])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }
}
