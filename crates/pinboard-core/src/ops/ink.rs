//! Drawn by hand on the free surface.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::boards;
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::util;

/// ink is dark on a light board and light on a dark one.
const COLORS: [&str; 5] = ["ink", "red", "blue", "green", "orange"];
const MAX_POINTS: usize = 3000;
const MAX_STROKES: i64 = 3000;

pub(super) struct Stroke {
    pub color: String,
    pub width: f64,
    pub marker: bool,
    /// x, y, x, y … in lengths of the board
    pub points: Vec<f64>,
}

pub(super) fn of_board(ctx: &Ctx, board: &str) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare("SELECT id, color, width, marker, x, y, w, h, points FROM strokes WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY marker DESC, created_at, id")?;
    Ok(stmt
        .query_map([board], |r| {
            let points: Value = serde_json::from_str(&r.get::<_, String>(8)?).unwrap_or_default();
            Ok(json!({"id": r.get::<_, String>(0)?, "color": r.get::<_, String>(1)?, "width": r.get::<_, f64>(2)?, "marker": r.get::<_, bool>(3)?, "x": r.get::<_, f64>(4)?, "y": r.get::<_, f64>(5)?, "w": r.get::<_, f64>(6)?, "h": r.get::<_, f64>(7)?, "points": points}))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// Writes one down. The points are kept from its corner on.
pub(super) fn insert(ctx: &Ctx, board: &str, s: &Stroke) -> Result<String> {
    if !COLORS.contains(&s.color.as_str()) {
        return Err(CoreError::Invalid(format!("Farben für Striche: {}.", COLORS.join(", "))));
    }
    if !(1.0..=60.0).contains(&s.width) {
        return Err(CoreError::Invalid("Die Strichstärke liegt zwischen 1 und 60.".into()));
    }
    if s.points.len() < 2 || !s.points.len().is_multiple_of(2) || s.points.len() > 2 * MAX_POINTS {
        return Err(CoreError::Invalid(format!("points ist eine Liste x, y, x, y … mit höchstens {MAX_POINTS} Punkten.")));
    }
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for [x, y] in s.points.as_chunks::<2>().0 {
        // Within the same limits as a note, but not rounded to whole lengths.
        util::check_coord(*x)?;
        util::check_coord(*y)?;
        xs.push(x.clamp(-20_000.0, 20_000.0));
        ys.push(y.clamp(-20_000.0, 20_000.0));
    }
    let ends = |v: &[f64]| (v.iter().copied().fold(f64::INFINITY, f64::min).floor(), v.iter().copied().fold(f64::NEG_INFINITY, f64::max).ceil());
    let ((x, right), (y, bottom)) = (ends(&xs), ends(&ys));
    // A tenth of a point is finer than anybody draws.
    let fine = |v: f64| (v * 10.0).round() / 10.0;
    let points: Vec<f64> = xs.iter().zip(&ys).flat_map(|(a, b)| [fine(a - x), fine(b - y)]).collect();
    let there: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM strokes WHERE board_id = ?1 AND deleted_at IS NULL", [board], |r| r.get(0))?;
    if there >= MAX_STROKES {
        return Err(CoreError::Invalid(format!("Mehr als {MAX_STROKES} Striche gehen auf ein Board nicht.")));
    }
    let id = util::new_id();
    ctx.tx.execute(
        "INSERT INTO strokes (id, board_id, color, width, marker, x, y, w, h, points, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![id, board, s.color, s.width, s.marker, x, y, right - x, bottom - y, serde_json::to_string(&points)?, util::now()])?;
    ctx.created("strokes", id.clone());
    Ok(id)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Punkte auf der Tafel: x, y, x, y …
    pub points: Vec<f64>,
    /// ink (Vorgabe), red, blue, green, orange
    pub color: Option<String>,
    /// 1 bis 60, Vorgabe 3
    pub width: Option<f64>,
    /// Durchscheinend wie ein Textmarker
    #[serde(default)]
    pub marker: bool,
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    if boards::arrangement(ctx.tx, &board)? == "columns" {
        return Err(CoreError::Invalid("Zeichnen geht nur auf Boards mit freier Tafel. Stell zuerst die Anordnung um.".into()));
    }
    let id = insert(ctx, &board, &Stroke { color: a.color.unwrap_or_else(|| "ink".into()), width: a.width.unwrap_or(3.0), marker: a.marker, points: a.points })?;
    ctx.change(&board, None, "Strich gezeichnet");
    Ok(json!({"id": id}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Ids aus strokes des Boards. Ohne Angabe: alle
    pub strokes: Option<Vec<String>>,
}

pub fn delete(ctx: &Ctx, a: DeleteArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    let all = a.strokes.is_none();
    let ids = match a.strokes {
        Some(ids) => ids,
        None => ctx.tx.prepare("SELECT id FROM strokes WHERE board_id = ?1 AND deleted_at IS NULL")?.query_map([&board], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?,
    };
    let mut gone = 0;
    for id in ids {
        let there: Option<bool> = ctx.tx.query_row("SELECT deleted_at IS NULL FROM strokes WHERE id = ?1 AND board_id = ?2", [&id, &board], |r| r.get(0)).optional()?;
        // Somebody else was faster with the rubber: nothing to complain about.
        match there {
            Some(true) => {
                ctx.touch("strokes", id.clone())?;
                ctx.tx.execute("UPDATE strokes SET deleted_at = ?2 WHERE id = ?1", params![id, util::now()])?;
                gone += 1;
            }
            Some(false) => {}
            None => return Err(CoreError::NotFound("Diesen Strich gibt es nicht.".into())),
        }
    }
    if gone > 0 {
        ctx.change(&board, None, if all { "Zeichnung weggewischt".into() } else if gone == 1 { "Strich wegradiert".into() } else { format!("{gone} Striche wegradiert") });
    }
    Ok(json!({"deleted": gone}))
}
