//! Voting with dots: everybody with access sticks a few on the notes.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{boards, notes};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::util;

struct Poll {
    id: String,
    title: String,
    dots: i64,
    hidden: bool,
    running: bool,
}

/// The poll a board shows: the one that runs, or the last result.
fn current(ctx: &Ctx, board: &str) -> Result<Option<Poll>> {
    Ok(ctx
        .tx
        .query_row(
            "SELECT id, title, dots, hidden, ended_at IS NULL FROM polls WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY created_at DESC, id DESC LIMIT 1",
            [board],
            |r| Ok(Poll { id: r.get(0)?, title: r.get(1)?, dots: r.get(2)?, hidden: r.get(3)?, running: r.get(4)? }),
        )
        .optional()?)
}

fn given(ctx: &Ctx, poll: &str) -> Result<i64> {
    // Dots on a note that is gone are free again.
    Ok(ctx.tx.query_row(
        "SELECT COALESCE(SUM(v.count), 0) FROM poll_votes v JOIN notes n ON n.id = v.note_id JOIN polls p ON p.id = v.poll_id
         WHERE v.poll_id = ?1 AND v.account_id = ?2 AND n.board_id = p.board_id AND n.deleted_at IS NULL AND n.archived_at IS NULL",
        [poll, &ctx.who.id], |r| r.get(0))?)
}

/// Writes what the board shows of its poll, also on its notes. Who has
/// voted for what is never said, and while it is hidden no sums either.
pub(super) fn show(ctx: &Ctx, board: &str, all: &mut [Value]) -> Result<Value> {
    let Some(p) = current(ctx, board)? else { return Ok(Value::Null) };
    let secret = p.running && p.hidden;
    for n in all.iter_mut() {
        let (sum, mine): (i64, i64) = ctx.tx.prepare_cached("SELECT COALESCE(SUM(count), 0), COALESCE(SUM(count) FILTER (WHERE account_id = ?3), 0) FROM poll_votes WHERE poll_id = ?1 AND note_id = ?2")?.query_row(params![p.id, n["id"].as_i64(), ctx.who.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        n["votes"] = json!({"mine": mine, "total": if secret { Value::Null } else { json!(sum) }});
    }
    let voters: i64 = ctx.tx.prepare_cached("SELECT COUNT(DISTINCT account_id) FROM poll_votes WHERE poll_id = ?1")?.query_row([&p.id], |r| r.get(0))?;
    Ok(json!({"id": p.id, "title": p.title, "dots": p.dots, "hidden": p.hidden, "running": p.running, "voters": voters, "left": (p.dots - given(ctx, &p.id)?).max(0)}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Worum es geht
    pub title: Option<String>,
    /// Punkte je Person, 1 bis 20, ohne Angabe 3
    pub dots: Option<i64>,
    /// Zeigt die Stimmen der anderen erst am Ende
    #[serde(default)]
    pub hidden: bool,
}

pub fn start(ctx: &Ctx, a: StartArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    let dots = a.dots.unwrap_or(3);
    if !(1..=20).contains(&dots) {
        return Err(CoreError::Invalid("Jede Person hat 1 bis 20 Punkte.".into()));
    }
    let title = match a.title.as_deref().map(str::trim) {
        None | Some("") => ctx.who.lang.say("Abstimmung"),
        Some(t) => util::check_text(t, "Die Frage", 120)?,
    };
    if let Some(old) = current(ctx, &board)? {
        if old.running {
            return Err(CoreError::Conflict(format!("Auf diesem Board läuft schon eine Abstimmung: „{}“.", old.title)));
        }
        // The last result makes room.
        ctx.touch("polls", old.id.clone())?;
        ctx.tx.execute("UPDATE polls SET deleted_at = ?2 WHERE id = ?1", params![old.id, util::now()])?;
    }
    let id = util::new_id();
    ctx.tx.execute("INSERT INTO polls (id, board_id, title, dots, hidden, created_by, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7)", params![id, board, title, dots, a.hidden, ctx.who.id, util::now()])?;
    ctx.created("polls", id.clone());
    ctx.change(&board, None, format!("Abstimmung „{title}“ begonnen"));
    Ok(json!({"id": id}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoteArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// So viele eigene Punkte liegen danach auf ihm, 0 nimmt sie weg
    pub dots: i64,
}

pub fn vote(ctx: &Ctx, a: VoteArgs) -> Result<Value> {
    let board = notes::board_of(ctx, a.note, Role::Read)?;
    let Some(p) = current(ctx, &board)?.filter(|p| p.running) else {
        return Err(CoreError::Conflict("Auf diesem Board läuft keine Abstimmung.".into()));
    };
    let away: bool = ctx.tx.query_row("SELECT archived_at IS NOT NULL FROM notes WHERE id = ?1", [a.note], |r| r.get(0))?;
    if away {
        return Err(CoreError::Invalid("Der Zettel liegt im Archiv.".into()));
    }
    let mine: i64 = ctx.tx.query_row("SELECT COALESCE(SUM(count), 0) FROM poll_votes WHERE poll_id = ?1 AND note_id = ?2 AND account_id = ?3", params![p.id, a.note, ctx.who.id], |r| r.get(0))?;
    let free = p.dots - given(ctx, &p.id)? + mine;
    if a.dots < 0 || a.dots > free {
        return Err(CoreError::Invalid(match free {
            0 => "Du hast keine Punkte mehr. Nimm erst einen weg.".into(),
            1 => "Für diesen Zettel hast du höchstens einen Punkt.".into(),
            n => format!("Für diesen Zettel hast du höchstens {n} Punkte."),
        }));
    }
    if a.dots == 0 {
        ctx.tx.execute("DELETE FROM poll_votes WHERE poll_id = ?1 AND note_id = ?2 AND account_id = ?3", params![p.id, a.note, ctx.who.id])?;
    } else {
        ctx.tx.execute("INSERT INTO poll_votes (poll_id, note_id, account_id, count) VALUES (?1,?2,?3,?4) ON CONFLICT DO UPDATE SET count = excluded.count", params![p.id, a.note, ctx.who.id, a.dots])?;
    }
    // Not in the history: that would tell who has voted for what.
    ctx.nudge(&[board])?;
    Ok(json!({"left": free - a.dots}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PollArgs {
    /// Id oder genauer Titel
    pub board: String,
}

fn shown(ctx: &Ctx, board: &str) -> Result<(String, Poll)> {
    let board = boards::find(ctx, board)?;
    ctx.need(&board, Role::Edit)?;
    let p = current(ctx, &board)?.ok_or_else(|| CoreError::NotFound("Auf diesem Board gibt es keine Abstimmung.".into()))?;
    Ok((board, p))
}

pub fn end(ctx: &Ctx, a: PollArgs) -> Result<Value> {
    let (board, p) = shown(ctx, &a.board)?;
    if !p.running {
        return Err(CoreError::Conflict("Die Abstimmung ist schon beendet.".into()));
    }
    ctx.touch("polls", p.id.clone())?;
    ctx.tx.execute("UPDATE polls SET ended_at = ?2 WHERE id = ?1", params![p.id, util::now()])?;
    ctx.change(&board, None, format!("Abstimmung „{}“ beendet", p.title));
    let mut stmt = ctx.tx.prepare(
        "SELECT n.id, n.title, SUM(v.count) FROM poll_votes v JOIN notes n ON n.id = v.note_id
         WHERE v.poll_id = ?1 AND n.board_id = ?2 AND n.deleted_at IS NULL AND n.archived_at IS NULL GROUP BY n.id ORDER BY 3 DESC, n.id")?;
    let rows: Vec<Value> = stmt.query_map([&p.id, &board], |r| Ok(json!({"note": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "votes": r.get::<_, i64>(2)?})))?.collect::<rusqlite::Result<_>>()?;
    Ok(json!({"title": p.title, "result": rows}))
}

pub fn clear(ctx: &Ctx, a: PollArgs) -> Result<Value> {
    let (board, p) = shown(ctx, &a.board)?;
    ctx.touch("polls", p.id.clone())?;
    ctx.tx.execute("UPDATE polls SET deleted_at = ?2 WHERE id = ?1", params![p.id, util::now()])?;
    ctx.change(&board, None, format!("Abstimmung „{}“ weggenommen", p.title));
    Ok(json!({"ok": true}))
}

struct Spot {
    id: i64,
    votes: i64,
    x: f64,
    y: f64,
    pos: f64,
    column: Option<String>,
}

/// The column, or the area for loose notes.
type Key = (Option<String>, Option<usize>);

/// Notes in the order one reads them: row by row, and what lies at nearly
/// the same height is one row.
fn read_order(spots: &mut [Spot]) {
    spots.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut from = 0;
    while from < spots.len() {
        let top = spots[from].y;
        let to = spots[from..].iter().position(|s| s.y > top + 48.0).map_or(spots.len(), |n| from + n);
        spots[from..to].sort_by(|a, b| a.x.total_cmp(&b.x).then(a.id.cmp(&b.id)));
        from = to;
    }
}

pub fn sort(ctx: &Ctx, a: PollArgs) -> Result<Value> {
    let (board, p) = shown(ctx, &a.board)?;
    if p.running {
        return Err(CoreError::Conflict("Die Abstimmung läuft noch. Beende sie zuerst.".into()));
    }
    let free = boards::arrangement(ctx.tx, &board)? == "free";
    let mut stmt = ctx.tx.prepare(
        "SELECT n.id, COALESCE((SELECT SUM(count) FROM poll_votes WHERE poll_id = ?2 AND note_id = n.id), 0), n.x, n.y, n.pos, n.column_id
         FROM notes n WHERE n.board_id = ?1 AND n.deleted_at IS NULL AND n.archived_at IS NULL ORDER BY n.pos, n.id")?;
    let all: Vec<Spot> = stmt
        .query_map([&board, &p.id], |r| Ok(Spot { id: r.get(0)?, votes: r.get(1)?, x: r.get(2)?, y: r.get(3)?, pos: r.get(4)?, column: r.get(5)? }))?
        .collect::<rusqlite::Result<_>>()?;
    let areas = super::draw::areas_of(ctx, &board)?;
    let inside = |s: &Spot| {
        // The smallest one around it comes last.
        areas.iter().rposition(|a| {
            let [x, y, w, h] = ["x", "y", "w", "h"].map(|k| a[k].as_f64().unwrap_or_default());
            s.x >= x && s.x < x + w && s.y >= y && s.y < y + h
        })
    };
    // A group is a column, or the loose notes in one area.
    let mut groups: Vec<(Key, Vec<Spot>)> = Vec::new();
    for s in all {
        let key = match &s.column {
            Some(c) if !free => (Some(c.clone()), None),
            _ => (None, inside(&s)),
        };
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, g)) => g.push(s),
            None => groups.push((key, vec![s])),
        }
    }
    let mut moved = 0;
    for ((column, _), mut g) in groups {
        if column.is_none() {
            read_order(&mut g);
        }
        // They swap their places; whoever has the same number stays in order.
        let places: Vec<(f64, f64, f64)> = g.iter().map(|s| (s.x, s.y, s.pos)).collect();
        g.sort_by_key(|s| std::cmp::Reverse(s.votes));
        for (s, (x, y, pos)) in g.iter().zip(places) {
            let (x, y) = if column.is_some() { (s.x, s.y) } else { (x, y) };
            if (s.x, s.y, s.pos) != (x, y, pos) {
                ctx.touch("notes", s.id)?;
                ctx.tx.execute("UPDATE notes SET x = ?2, y = ?3, pos = ?4 WHERE id = ?1", params![s.id, x, y, pos])?;
                moved += 1;
            }
        }
    }
    if moved > 0 {
        ctx.change(&board, None, "Nach dem Ergebnis der Abstimmung sortiert");
    }
    Ok(json!({"moved": moved}))
}
