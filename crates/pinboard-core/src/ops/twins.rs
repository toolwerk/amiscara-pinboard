//! One note on several boards. Every place is a row in `notes` with its own
//! column and position; the content is kept equal at the end of each
//! operation. So everything else can go on thinking of one note on one
//! board, and rights work by themselves: who may change one of the places
//! changes the note.

use rusqlite::types::Value as Sql;
use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{boards, notes};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::util;

const MAX: i64 = 20;
/// What is the same everywhere. Column, place, archive and the own fields
/// of a board are not.
const SHARED: [&str; 16] = ["title", "body", "color", "icon", "cover_image_id", "tags", "due", "due_time", "remind", "remind_by", "repeat", "done", "assignee_id", "helpers", "child_board_id", "updated_at"];

/// In a list over several boards a note appears once: in the first place
/// the account (a parameter) can see.
macro_rules! once {
    ($who:literal) => {
        concat!("(n.twin IS NULL OR NOT EXISTS (SELECT 1 FROM notes t JOIN boards tb ON tb.id = t.board_id AND tb.deleted_at IS NULL JOIN access ta ON ta.board_id = t.board_id AND ta.account_id = ", $who,
            " WHERE t.twin = n.twin AND t.id < n.id AND t.deleted_at IS NULL AND (t.archived_at IS NULL OR n.archived_at IS NOT NULL)))")
    };
}
pub(super) use once;

/// The row that comments, files and pictures hang on.
pub(crate) fn root(ctx: &Ctx, note: i64) -> Result<i64> {
    Ok(ctx.tx.prepare_cached("SELECT COALESCE(twin, id) FROM notes WHERE id = ?1")?.query_row([note], |r| r.get(0))?)
}

/// A place of this note where the caller has the right, the given one
/// first. If there is none, the given one, which then fails as usual.
pub(super) fn reach(ctx: &Ctx, note: i64, role: Role) -> Result<i64> {
    let mut stmt = ctx.tx.prepare_cached("SELECT id, board_id FROM notes WHERE (id = ?1 OR twin = (SELECT twin FROM notes WHERE id = ?1)) AND deleted_at IS NULL ORDER BY id <> ?1, id")?;
    let all: Vec<(i64, String)> = stmt.query_map([note], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(all.iter().find(|(_, b)| ctx.role(b).is_ok_and(|r| r >= role)).map_or(note, |(id, _)| *id))
}

/// The other places that the caller may see. Of the rest nothing is said.
pub(super) fn others(ctx: &Ctx, note: i64) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare_cached(
        "SELECT t.id, b.id, b.title FROM notes n JOIN notes t ON t.twin = n.twin AND t.id <> n.id AND t.deleted_at IS NULL JOIN boards b ON b.id = t.board_id AND b.deleted_at IS NULL
         JOIN access m ON m.board_id = b.id AND m.account_id = ?2 WHERE n.id = ?1 ORDER BY b.title, t.id")?;
    Ok(stmt.query_map(params![note, ctx.who.id], |r| Ok(json!({"note": r.get::<_, i64>(0)?, "board_id": r.get::<_, String>(1)?, "board": r.get::<_, String>(2)?})))?.collect::<rusqlite::Result<_>>()?)
}

/// Whether the note already hangs on this board, in another row.
pub(super) fn there(ctx: &Ctx, note: i64, board: &str) -> Result<bool> {
    Ok(ctx.tx.query_row("SELECT EXISTS (SELECT 1 FROM notes n JOIN notes t ON t.twin = n.twin AND t.id <> n.id WHERE n.id = ?1 AND t.board_id = ?2 AND t.deleted_at IS NULL)", params![note, board], |r| r.get(0))?)
}

/// Hangs a note on one more board. Both rows are then part of one note.
fn hang(ctx: &Ctx, note: i64, board: &str) -> Result<i64> {
    ctx.touch("notes", note)?;
    ctx.tx.execute("UPDATE notes SET twin = COALESCE(twin, id) WHERE id = ?1", [note])?;
    let (title, done): (String, bool) = ctx.tx.query_row("SELECT title, done FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let id = notes::insert(ctx, board, &title, "", "yellow")?;
    ctx.tx.execute("UPDATE notes SET twin = (SELECT twin FROM notes WHERE id = ?2) WHERE id = ?1", [id, note])?;
    take_over(ctx, note, id)?;
    if done && boards::arrangement(ctx.tx, board)? != "free" && let Some(column) = boards::done_column(ctx.tx, board)? {
        notes::to_column(ctx, board, id, &column, None)?;
    }
    Ok(id)
}

fn take_over(ctx: &Ctx, from: i64, to: i64) -> Result<()> {
    let names = SHARED.join(", ");
    ctx.tx.execute(&format!("UPDATE notes SET ({names}) = (SELECT {names} FROM notes WHERE id = ?1) WHERE id = ?2"), [from, to])?;
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AlsoArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// Auf diesem Board (Id oder Titel) hängt er danach auch
    pub board: String,
    /// Spalte dort, Id oder Titel
    pub column: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
}

pub fn also(ctx: &Ctx, a: AlsoArgs) -> Result<Value> {
    let from = notes::board_of(ctx, a.note, Role::Edit)?;
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    if board == from || there(ctx, a.note, &board)? {
        return Err(CoreError::Conflict("Der Zettel hängt schon auf diesem Board.".into()));
    }
    let (places, child, archived): (i64, Option<String>, bool) = ctx.tx.query_row(
        "SELECT (SELECT COUNT(*) FROM notes t WHERE t.twin = n.twin AND t.deleted_at IS NULL), child_board_id, archived_at IS NOT NULL FROM notes n WHERE id = ?1", [a.note], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    if places >= MAX {
        return Err(CoreError::Invalid(format!("Ein Zettel hängt auf höchstens {MAX} Boards.")));
    }
    if child.as_deref() == Some(board.as_str()) {
        return Err(CoreError::Invalid("Ein Zettel kann nicht auf dem Board liegen, auf das er zeigt.".into()));
    }
    if archived {
        return Err(CoreError::Invalid("Der Zettel liegt im Archiv. Hol ihn zuerst zurück.".into()));
    }
    let id = hang(ctx, a.note, &board)?;
    if let Some(column) = &a.column {
        let done: bool = ctx.tx.query_row("SELECT done FROM notes WHERE id = ?1", [id], |r| r.get(0))?;
        notes::to_column(ctx, &board, id, column, None)?;
        let now: bool = ctx.tx.query_row("SELECT done FROM notes WHERE id = ?1", [id], |r| r.get(0))?;
        if done != now {
            return Err(CoreError::Invalid("Diese Spalte passt nicht dazu, ob der Zettel erledigt ist.".into()));
        }
    } else if let (Some(x), Some(y)) = (a.x, a.y) {
        ctx.tx.execute("UPDATE notes SET x = ?2, y = ?3 WHERE id = ?1", params![id, util::check_coord(x)?, util::check_coord(y)?])?;
    } else if boards::arrangement(ctx.tx, &board)? != "free" && ctx.tx.query_row("SELECT column_id IS NULL FROM notes WHERE id = ?1", [id], |r| r.get(0))? {
        let first: Option<String> = ctx.tx.query_row("SELECT id FROM columns WHERE board_id = ?1 AND deleted_at IS NULL AND NOT marks_done ORDER BY x, id LIMIT 1", [&board], |r| r.get(0)).optional()?;
        if let Some(c) = first {
            notes::to_column(ctx, &board, id, &c, None)?;
        }
    }
    // In the history of the board it is now on as well; there it can be
    // taken back.
    ctx.change(&board, Some(id), format!("„{}“ auch hierher gehängt", notes::title_of(ctx, id)?));
    Ok(json!({"id": id, "board_id": board}))
}

/// A note that comes again does so wherever the old one hangs.
pub(super) fn follow_copy(ctx: &Ctx, old: i64, new: i64) -> Result<()> {
    let mut stmt = ctx.tx.prepare("SELECT t.id, t.board_id, t.x, t.y FROM notes n JOIN notes t ON t.twin = n.twin AND t.id <> n.id WHERE n.id = ?1 AND t.deleted_at IS NULL AND t.archived_at IS NULL")?;
    let all: Vec<(i64, String, f64, f64)> = stmt.query_map([old], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    for (place, board, x, y) in all {
        let id = hang(ctx, new, &board)?;
        ctx.tx.execute("UPDATE notes SET x = ?2, y = ?3 WHERE id = ?1", params![id, x + 28.0, y + 28.0])?;
        if let Some(column) = super::many::open_column(ctx, place, &board)?.filter(|_| boards::arrangement(ctx.tx, &board).is_ok_and(|a| a != "free")) {
            notes::to_column(ctx, &board, id, &column, None)?;
        }
    }
    Ok(())
}

/// Another place of a note this operation has changed.
pub(crate) struct Spread {
    pub note: i64,
    pub board: String,
    pub before: Value,
}

/// Brings the other places up to date. A note that has just come back from
/// the trash learns instead what has happened meanwhile.
pub(crate) fn spread(ctx: &Ctx, touched: &[(i64, Option<Value>)]) -> Result<Vec<Spread>> {
    let mut out: Vec<Spread> = Vec::new();
    for (note, before) in touched {
        let Some(now) = ctx.row("notes", &Sql::Integer(*note))? else { continue };
        if now["twin"].is_null() || !now["deleted_at"].is_null() {
            continue;
        }
        let mut stmt = ctx.tx.prepare_cached("SELECT id FROM notes WHERE twin = ?1 AND id <> ?2 AND deleted_at IS NULL ORDER BY id")?;
        let places: Vec<i64> = stmt.query_map(params![now["twin"].as_i64(), note], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        if before.as_ref().is_some_and(|b| !b["deleted_at"].is_null()) {
            if let Some(other) = places.first() {
                take_over(ctx, *other, *note)?;
                follow(ctx, *note, now["done"] == 1)?;
            }
            continue;
        }
        for other in places {
            let Some(was) = ctx.row("notes", &Sql::Integer(other))? else { continue };
            if SHARED.iter().filter(|k| **k != "updated_at").all(|k| was[*k] == now[*k]) {
                continue;
            }
            take_over(ctx, *note, other)?;
            follow(ctx, other, was["done"] == 1)?;
            out.push(Spread { note: other, board: was["board_id"].as_str().unwrap_or_default().to_owned(), before: was });
        }
    }
    Ok(out)
}

/// Where finished notes have a column, this one goes there too.
fn follow(ctx: &Ctx, note: i64, was: bool) -> Result<()> {
    let (done, board): (bool, String) = ctx.tx.query_row("SELECT done, board_id FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if done != was && boards::arrangement(ctx.tx, &board)? != "free" && let Some(column) = boards::done_column(ctx.tx, &board)? {
        notes::follow_done(ctx, note, done, &column)?;
    }
    if !done {
        ctx.tx.execute("UPDATE notes SET archived_at = NULL WHERE id = ?1", [note])?;
    }
    Ok(())
}

/// The boards that show one of these notes as well, for a comment or a file.
pub(crate) fn boards_of(ctx: &Ctx, note: i64) -> Result<Vec<(i64, String)>> {
    let mut stmt = ctx.tx.prepare_cached("SELECT t.id, t.board_id FROM notes n JOIN notes t ON t.twin = n.twin AND t.id <> n.id AND t.deleted_at IS NULL WHERE n.id = ?1 ORDER BY t.id")?;
    Ok(stmt.query_map([note], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
}
