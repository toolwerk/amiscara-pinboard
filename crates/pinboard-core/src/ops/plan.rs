//! Over all boards along the time: the calendar, and the look back at a
//! week.

use rusqlite::params;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use time::Duration;

use super::boards;
use super::many::{date, iso};
use crate::ctx::Ctx;
use crate::error::{CoreError, Result};
use crate::util;

/// Longer is not shown at once.
const MAX_DAYS: i64 = 400;
const MAX_ROWS: i64 = 200;
/// A note nobody has touched for so long has been left lying.
const QUIET_DAYS: i64 = 30;

/// Both days count. In the right order and not too far apart.
fn span(from: &str, to: &str) -> Result<(String, String)> {
    let (a, b) = (date(&util::check_date(from)?)?, date(&util::check_date(to)?)?);
    if b < a || (b - a).whole_days() > MAX_DAYS {
        return Err(CoreError::Invalid(format!("Der Zeitraum geht von früh nach spät und über höchstens {MAX_DAYS} Tage.")));
    }
    Ok((iso(a), iso(b)))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CalendarArgs {
    /// Erster Tag, JJJJ-MM-TT
    pub from: String,
    /// Letzter Tag, JJJJ-MM-TT
    pub to: String,
    /// Nur dieses Board, Id oder genauer Titel
    pub board: Option<String>,
    /// Nur Zettel, für die du zuständig bist oder bei denen du mithilfst
    #[serde(default)]
    pub mine: bool,
}

pub fn calendar(ctx: &Ctx, a: CalendarArgs) -> Result<Value> {
    let (from, to) = span(&a.from, &a.to)?;
    let board = a.board.as_deref().map(|b| boards::find(ctx, b)).transpose()?;
    let mut stmt = ctx.tx.prepare(
        concat!("SELECT n.id, n.title, n.due, n.done, n.color, n.icon, n.repeat IS NOT NULL, b.id, b.title, m.role, w.name, w.kind, n.due_time, n.remind IS NOT NULL
         FROM notes n JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL AND NOT b.template
         JOIN access m ON m.board_id = b.id AND m.account_id = ?1 LEFT JOIN accounts w ON w.id = n.assignee_id
         WHERE n.deleted_at IS NULL AND n.due BETWEEN ?2 AND ?3 AND (?4 IS NULL OR b.id = ?4) AND (?4 IS NOT NULL OR ", super::twins::once!("?1"), ") AND (NOT ?5 OR (n.assignee_id = ?1 OR EXISTS (SELECT 1 FROM json_each(n.helpers) WHERE value = ?1)))
         ORDER BY n.due, n.done, n.due_time, n.id LIMIT 2000"))?;
    let rows = stmt
        .query_map(params![ctx.who.id, from, to, board, a.mine], |r| {
            let who: Option<String> = r.get(10)?;
            Ok(json!({"id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "due": r.get::<_, String>(2)?, "due_time": r.get::<_, Option<String>>(12)?, "reminds": r.get::<_, bool>(13)?, "done": r.get::<_, bool>(3)?,
                "color": r.get::<_, String>(4)?, "icon": r.get::<_, Option<String>>(5)?, "repeats": r.get::<_, bool>(6)?, "board_id": r.get::<_, String>(7)?,
                "board": r.get::<_, String>(8)?, "role": r.get::<_, String>(9)?, "assignee": who.map(|name| json!({"name": name, "kind": r.get::<_, String>(11).unwrap_or_default()}))}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"from": from, "to": to, "notes": rows}))
}

#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields, default)]
pub struct ReviewArgs {
    /// Erster Tag, JJJJ-MM-TT. Ohne Angabe die letzten sieben Tage
    pub from: Option<String>,
    /// Letzter Tag, JJJJ-MM-TT
    pub to: Option<String>,
    /// Heute, JJJJ-MM-TT, wenn es nicht der Tag in UTC sein soll
    pub today: Option<String>,
    /// So viele Minuten geht die Uhr hier vor UTC, in Berlin 60 oder 120
    pub utc_offset: Option<i64>,
    /// Nur dieses Board, Id oder genauer Titel
    pub board: Option<String>,
    /// Nur Zettel, für die du zuständig bist oder bei denen du mithilfst
    pub mine: bool,
}

pub fn review(ctx: &Ctx, a: ReviewArgs) -> Result<Value> {
    let today = date(&match &a.today {
        Some(d) => util::check_date(d)?,
        None => util::now().chars().take(10).collect(),
    })?;
    let to = a.to.clone().unwrap_or_else(|| iso(today));
    let from = match &a.from {
        Some(d) => d.clone(),
        None => iso(date(&util::check_date(&to)?)?.saturating_sub(Duration::days(6))),
    };
    let (from, to) = span(&from, &to)?;
    let board = a.board.as_deref().map(|b| boards::find(ctx, b)).transpose()?;
    let offset = a.utc_offset.unwrap_or_default();
    if offset.abs() > 15 * 60 {
        return Err(CoreError::Invalid("utc_offset liegt zwischen -900 und 900 Minuten.".into()));
    }
    // A day begins here, not in UTC.
    let midnight = |d: &str, plus: i64| -> Result<String> { Ok(util::iso((date(d)? + Duration::days(plus)).midnight().assume_utc().unix_timestamp() - offset * 60)) };
    let (start, end) = (midnight(&from, 0)?, midnight(&to, 1)?);
    let now = iso(today);
    let (soon, quiet) = (iso(today + Duration::days(7)), midnight(&now, -QUIET_DAYS)?);

    // Every part looks at the same notes and adds its own condition.
    let part = |when: &str, order: &str, x: &str, y: &str| -> Result<Value> {
        let base = concat!("FROM notes n JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL AND NOT b.template
            JOIN access m ON m.board_id = b.id AND m.account_id = ?1 LEFT JOIN accounts w ON w.id = n.assignee_id
            WHERE n.deleted_at IS NULL AND (?2 IS NULL OR b.id = ?2) AND (?2 IS NOT NULL OR ", super::twins::once!("?1"), ") AND (NOT ?3 OR (n.assignee_id = ?1 OR EXISTS (SELECT 1 FROM json_each(n.helpers) WHERE value = ?1)))");
        let total: i64 = ctx.tx.query_row(&format!("SELECT COUNT(*) {base} AND {when}"), params![ctx.who.id, board, a.mine, x, y], |r| r.get(0))?;
        let mut stmt = ctx.tx.prepare(&format!("SELECT n.id, n.title, n.due, n.done_at, n.updated_at, n.icon, b.id, b.title, w.name {base} AND {when} ORDER BY {order} LIMIT {MAX_ROWS}"))?;
        let notes = stmt
            .query_map(params![ctx.who.id, board, a.mine, x, y], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "due": r.get::<_, Option<String>>(2)?, "done_at": r.get::<_, Option<String>>(3)?,
                    "updated_at": r.get::<_, String>(4)?, "icon": r.get::<_, Option<String>>(5)?, "board_id": r.get::<_, String>(6)?, "board": r.get::<_, String>(7)?, "assignee": r.get::<_, Option<String>>(8)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"total": total, "notes": notes}))
    };
    Ok(json!({
        "from": from, "to": to, "today": now,
        "done": part("n.done AND n.done_at >= ?4 AND n.done_at < ?5", "b.title, n.done_at, n.id", &start, &end)?,
        "created": part("n.created_at >= ?4 AND n.created_at < ?5", "b.title, n.id", &start, &end)?,
        "overdue": part("NOT n.done AND n.due < ?4 AND ?5 = ?5", "n.due, n.id", &now, &now)?,
        // A note that stands for a board moves with the notes on it.
        "quiet": part("NOT n.done AND n.due IS NULL AND n.child_board_id IS NULL AND n.updated_at < ?4 AND ?5 = ?5", "n.updated_at, n.id", &quiet, &quiet)?,
        "next": part("NOT n.done AND n.due >= ?4 AND n.due < ?5", "n.due, n.id", &now, &soon)?,
    }))
}
