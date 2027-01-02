//! For rounds in which everybody first writes alone: a clock all can see,
//! and notes that lie face down until they are turned over.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::boards::{self, BoardArgs};
use super::notes;
use crate::auth::Channel;
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::{Core, util};

pub(super) const STANDIN: &str = "Verdeckter Zettel";
const MAX_MINUTES: f64 = 8.0 * 60.0;

struct Workshop {
    title: String,
    ends_at: Option<i64>,
    covert: bool,
    reveal: bool,
}

fn current(ctx: &Ctx, board: &str) -> Result<Option<Workshop>> {
    Ok(ctx.tx.query_row("SELECT title, ends_at, covert, reveal FROM workshops WHERE board_id = ?1", [board], |r| Ok(Workshop { title: r.get(0)?, ends_at: r.get(1)?, covert: r.get(2)?, reveal: r.get(3)? })).optional()?)
}

/// What the board shows. `left` is in seconds: clocks differ.
pub(super) fn of_board(ctx: &Ctx, board: &str) -> Result<Value> {
    let Some(w) = current(ctx, board)? else { return Ok(Value::Null) };
    let veiled: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM veiled v JOIN notes n ON n.id = v.note_id WHERE n.board_id = ?1 AND n.deleted_at IS NULL", [board], |r| r.get(0))?;
    Ok(json!({"title": w.title, "left": w.ends_at.map(|t| (t - util::unix_now()).max(0)), "covert": w.covert, "reveal": w.reveal, "veiled": veiled}))
}

pub(super) fn is_covert(ctx: &Ctx, board: &str) -> Result<bool> {
    Ok(current(ctx, board)?.is_some_and(|w| w.covert))
}

/// Who has written a note that still lies face down.
pub(super) fn author(ctx: &Ctx, note: i64) -> Result<Option<String>> {
    Ok(ctx.tx.prepare_cached("SELECT account_id FROM veiled WHERE note_id = ?1")?.query_row([note], |r| r.get(0)).optional()?)
}

/// A new note, face down.
pub(super) fn lay(ctx: &Ctx, board: &str, title: &str, body: &str, color: &str) -> Result<i64> {
    let title = util::check_text(title, "Der Titel", 200)?;
    let id = notes::insert(ctx, board, STANDIN, "", color)?;
    ctx.tx.execute("INSERT INTO veiled (note_id, account_id, title, body) VALUES (?1,?2,?3,?4)", params![id, ctx.who.id, title, body])?;
    Ok(id)
}

/// Its author goes on seeing what it says. Nobody else, and nothing that
/// acts for others in the name of the author.
pub(super) fn show(ctx: &Ctx, note: i64, view: &mut Value) -> Result<()> {
    let row: Option<(String, String, String)> = ctx.tx.prepare_cached("SELECT account_id, title, body FROM veiled WHERE note_id = ?1")?.query_row([note], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let Some((who, title, body)) = row else { return Ok(()) };
    let mine = who == ctx.who.id && matches!(ctx.op, "board_get" | "note_get" | "note_create" | "note_update" | "note_move");
    view["veiled"] = json!(if mine { "mine" } else { "other" });
    if mine {
        view["title"] = json!(title);
        view["checklist"] = util::checklist(&body).map_or(Value::Null, |(d, t)| json!({"done": d, "total": t}));
        view["body"] = json!(body);
    }
    Ok(())
}

/// Title and text of an own note. Nothing of it goes into the history.
pub(super) fn write(ctx: &Ctx, board: &str, a: &notes::UpdateArgs) -> Result<Value> {
    if author(ctx, a.note)?.as_deref() != Some(ctx.who.id.as_str()) {
        return Err(covered());
    }
    let other = a.due.is_some() || a.time.is_some() || a.remind.is_some() || a.icon.is_some() || a.cover.is_some() || a.assignee.is_some() || a.helpers.is_some() || a.tags.is_some() || a.repeat.is_some();
    if other {
        return Err(CoreError::Invalid("Solange der Zettel verdeckt ist, lassen sich nur Titel, Text und Farbe ändern.".into()));
    }
    if let Some(t) = &a.title {
        ctx.tx.execute("UPDATE veiled SET title = ?2 WHERE note_id = ?1", params![a.note, util::check_text(t, "Der Titel", 200)?])?;
    }
    if let Some(b) = &a.body {
        notes::check_body(b)?;
        let now: String = ctx.tx.query_row("SELECT body FROM veiled WHERE note_id = ?1", [a.note], |r| r.get(0))?;
        if a.expected_body.as_ref().is_some_and(|e| now != *e && now != *b) {
            return Err(CoreError::Conflict("Der Text wurde inzwischen an anderer Stelle geändert.".into()));
        }
        ctx.tx.execute("UPDATE veiled SET body = ?2 WHERE note_id = ?1", params![a.note, b])?;
    }
    if let Some(c) = &a.color {
        notes::check_color(c)?;
        ctx.tx.execute("UPDATE notes SET color = ?2 WHERE id = ?1", params![a.note, c])?;
    }
    ctx.nudge(&[board.to_owned()])?;
    Ok(json!({"ok": true}))
}

pub(super) fn covered() -> CoreError {
    CoreError::Invalid("Der Zettel ist noch verdeckt.".into())
}

fn reveal(ctx: &Ctx, board: &str) -> Result<usize> {
    let mut stmt = ctx.tx.prepare("SELECT v.note_id, v.title, v.body FROM veiled v JOIN notes n ON n.id = v.note_id WHERE n.board_id = ?1 ORDER BY v.note_id")?;
    let all: Vec<(i64, String, String)> = stmt.query_map([board], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    for (id, title, body) in &all {
        ctx.touch("notes", *id)?;
        ctx.tx.execute("UPDATE notes SET title = ?2, body = ?3, updated_at = ?4 WHERE id = ?1", params![id, title, body, util::now()])?;
        ctx.tx.execute("DELETE FROM veiled WHERE note_id = ?1", [id])?;
    }
    Ok(all.len())
}

fn minutes(m: f64) -> Result<i64> {
    if !(0.1..=MAX_MINUTES).contains(&m) {
        return Err(CoreError::Invalid("Die Uhr läuft höchstens acht Stunden.".into()));
    }
    Ok((m * 60.0).round() as i64)
}

fn said(m: f64) -> String {
    if (m - 1.0).abs() < 0.01 { "eine Minute".into() } else { format!("{} Minuten", ((m * 10.0).round() / 10.0).to_string().replace('.', ",")) }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Worum es in dieser Runde geht
    pub title: Option<String>,
    /// So viele Minuten läuft die Uhr. Ohne Angabe: keine Uhr
    pub minutes: Option<f64>,
    /// Neue Zettel liegen verdeckt: Was darauf steht, sieht bis zum Aufdecken nur, wer sie geschrieben hat
    #[serde(default)]
    pub covert: bool,
    /// Deckt von selbst auf, wenn die Zeit um ist
    #[serde(default)]
    pub reveal: bool,
}

pub fn start(ctx: &Ctx, a: StartArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    if a.minutes.is_none() && !a.covert {
        return Err(CoreError::Invalid("Nenne minutes für eine Uhr oder covert, um verdeckt zu schreiben.".into()));
    }
    if current(ctx, &board)?.is_some() {
        return Err(CoreError::Conflict("Auf diesem Board läuft schon eine Runde. Beende sie zuerst.".into()));
    }
    let title = match a.title.as_deref().map(str::trim) {
        None | Some("") => "Workshop".to_owned(),
        Some(t) => util::check_text(t, "Das Thema", 120)?,
    };
    let ends = a.minutes.map(minutes).transpose()?.map(|s| util::unix_now() + s);
    ctx.tx.execute("INSERT INTO workshops (board_id, account_id, title, ends_at, covert, reveal, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![board, ctx.who.id, title, ends, a.covert, a.reveal && a.covert && ends.is_some(), util::now()])?;
    let what = [a.minutes.map(said), a.covert.then(|| "verdeckt".to_owned())].into_iter().flatten().collect::<Vec<_>>().join(", ");
    ctx.change_final(&board, None, format!("Runde „{title}“ begonnen: {what}"));
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// So viele Minuten mehr
    pub minutes: f64,
}

pub fn add(ctx: &Ctx, a: AddArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    current(ctx, &board)?.ok_or_else(none)?;
    let more = minutes(a.minutes)?;
    // Over already: then from now on.
    ctx.tx.execute("UPDATE workshops SET ends_at = MAX(COALESCE(ends_at, 0), ?2) + ?3 WHERE board_id = ?1", params![board, util::unix_now(), more])?;
    ctx.change_final(&board, None, format!("Uhr verlängert: {}", said(a.minutes)));
    Ok(json!({"ok": true}))
}

fn none() -> CoreError {
    CoreError::NotFound("Auf diesem Board läuft keine Runde.".into())
}

pub fn end(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    let w = current(ctx, &board)?.ok_or_else(none)?;
    let n = reveal(ctx, &board)?;
    ctx.tx.execute("DELETE FROM workshops WHERE board_id = ?1", [&board])?;
    ctx.change_final(&board, None, format!("Runde „{}“ beendet{}", w.title, turned(n)));
    Ok(json!({"revealed": n}))
}

fn turned(n: usize) -> String {
    match n { 0 => String::new(), 1 => ", ein Zettel aufgedeckt".into(), n => format!(", {n} Zettel aufgedeckt") }
}

impl Core {
    /// Turns over what is due. Gives the seconds until the next one.
    pub fn workshops_due(&self) -> Result<Option<i64>> {
        let now = util::unix_now();
        let due: Vec<(String, String)> = {
            let conn = self.db();
            let mut stmt = conn.prepare("SELECT board_id, account_id FROM workshops WHERE reveal AND covert AND ends_at <= ?1")?;
            stmt.query_map([now], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?
        };
        for (board, who) in due {
            // Whoever has begun may be gone by now: then it waits for
            // somebody to end the round.
            let done = self.as_owner(&who, Channel::Auto, "workshop_reveal", |ctx| {
                let n = reveal(ctx, &board)?;
                // From here on notes lie open; the round itself goes on.
                ctx.tx.execute("UPDATE workshops SET covert = 0, reveal = 0 WHERE board_id = ?1", [&board])?;
                ctx.change_final(&board, None, format!("Zeit um{}", turned(n)));
                Ok(n)
            });
            if done.is_err() {
                self.db().execute("UPDATE workshops SET reveal = 0 WHERE board_id = ?1", [&board])?;
            }
        }
        Ok(self.db().query_row("SELECT MIN(ends_at) - ?1 FROM workshops WHERE reveal AND covert", [now], |r| r.get(0))?)
    }
}
