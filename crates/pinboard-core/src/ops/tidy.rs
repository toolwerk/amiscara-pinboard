//! Brings order into loose notes: side by side, or sorted into groups.

use std::collections::HashMap;

use rusqlite::params;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{boards, draw, many, notes};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};

const WIDE: f64 = 236.0;
const GAP: f64 = 20.0;
const HEAD: f64 = 44.0;

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum By {
    /// Nebeneinander, in der Reihenfolge, in der sie jetzt liegen
    #[default]
    Grid,
    /// Nach Farbe
    Color,
    /// Nach dem ersten Schlagwort
    Tag,
    /// Nach zuständiger Person
    Person,
    /// Nebeneinander, das Fälligste zuerst
    Due,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Size {
    pub note: i64,
    pub h: f64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TidyArgs {
    /// Id oder genauer Titel
    pub board: String,
    #[serde(default)]
    pub by: By,
    /// Nur diese Zettel, ohne Angabe alle freien
    #[serde(default)]
    pub notes: Vec<i64>,
    /// Nur dieser Bereich, Id oder Titel
    pub area: Option<String>,
    /// Wie hoch die Zettel gezeigt werden. Ohne Angabe wird es geschätzt
    #[serde(default)]
    pub sizes: Vec<Size>,
}

struct One {
    id: i64,
    x: f64,
    y: f64,
    h: f64,
    key: (i64, String),
}

type Rect = (f64, f64, f64, f64);

fn meet(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// How high a note is about, from what stands on it.
fn guess(n: &Value) -> f64 {
    let lines = |t: &str, wide: usize, most: usize| t.lines().filter(|l| !l.trim().is_empty()).map(|l| l.chars().count() / wide + 1).sum::<usize>().min(most) as f64;
    let mut h = 58.0 + lines(n["title"].as_str().unwrap_or_default(), 22, 8) * 20.0 + lines(n["body"].as_str().unwrap_or_default(), 30, 8) * 20.0;
    h += if n["tags"].as_array().is_some_and(|t| !t.is_empty()) { 28.0 } else { 0.0 } + if n["due"].is_string() { 22.0 } else { 0.0 };
    h + if n["cover"].is_string() { 120.0 } else { 0.0 } + if n["child"].is_object() { 70.0 } else { 0.0 }
}

/// Columns of the same width, each note under the shortest one. Notes that
/// were side by side stay so. Gives places and the size of the whole.
fn flow(list: &[&One], across: usize) -> (Vec<(i64, f64, f64)>, f64, f64) {
    let (mut out, mut y, mut wide) = (Vec::new(), 0.0, 0.0);
    for row in list.chunks(across.max(1)) {
        for (i, n) in row.iter().enumerate() {
            let x = i as f64 * (WIDE + GAP);
            out.push((n.id, x, y));
            wide = f64::max(wide, x + WIDE);
        }
        y += row.iter().map(|n| n.h).fold(0.0, f64::max) + GAP;
    }
    (out, wide, y - GAP)
}

/// Every group a block of its own, side by side.
fn blocks(list: &[&One]) -> (Vec<(i64, f64, f64)>, f64, f64) {
    let (mut out, mut x, mut high) = (Vec::new(), 0.0, 0.0);
    for group in list.chunk_by(|a, b| a.key == b.key) {
        let (places, w, h) = flow(group, group.len().div_ceil(5));
        out.extend(places.into_iter().map(|(id, px, py)| (id, px + x, py)));
        x += w + 3.0 * GAP;
        high = f64::max(high, h);
    }
    (out, x - 3.0 * GAP, high)
}

pub fn tidy(ctx: &Ctx, a: TidyArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    let free = boards::arrangement(ctx.tx, &board)? == "free";
    let mut stmt = ctx.tx.prepare("SELECT id FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND archived_at IS NULL AND (?2 OR column_id IS NULL) ORDER BY id")?;
    let ids: Vec<i64> = stmt.query_map(params![board, free], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    if let Some(odd) = a.notes.iter().find(|n| !ids.contains(n)) {
        return Err(CoreError::Invalid(format!("Zettel {odd} liegt nicht frei auf diesem Board.")));
    }
    let sizes: HashMap<i64, f64> = a.sizes.iter().filter(|s| (20.0..4000.0).contains(&s.h)).map(|s| (s.note, s.h)).collect();
    let mut all = Vec::new();
    for id in ids {
        let n = notes::view(ctx, id)?;
        let last = i64::MAX;
        let key = match a.by {
            By::Grid => (0, String::new()),
            By::Color => (["yellow", "blue", "green", "pink", "white"].iter().position(|c| n["color"] == *c).unwrap_or(9) as i64, String::new()),
            By::Tag => many::tags_of(ctx, id)?.first().map_or((last, String::new()), |t| (0, t.to_lowercase())),
            By::Person => n["assignee"]["name"].as_str().map_or((last, String::new()), |t| (0, t.to_lowercase())),
            By::Due => n["due"].as_str().map_or((last, String::new()), |d| (0, format!("{d} {}", n["due_time"].as_str().unwrap_or("99")))),
        };
        all.push(One { id, x: n["x"].as_f64().unwrap_or_default(), y: n["y"].as_f64().unwrap_or_default(), h: sizes.get(&id).copied().unwrap_or_else(|| guess(&n)), key });
    }
    // As one reads them: rows first, though nobody lays them down exactly.
    all.sort_by(|a, b| a.y.total_cmp(&b.y));
    let (mut rows, mut top) = (Vec::new(), f64::NEG_INFINITY);
    for n in &all {
        if n.y > top + 90.0 {
            top = n.y;
            rows.push(Vec::new());
        }
        if let Some(r) = rows.last_mut() {
            r.push(n);
        }
    }
    let mut order: Vec<&One> = rows.into_iter().flat_map(|mut r| { r.sort_by(|a, b| a.x.total_cmp(&b.x)); r }).collect();
    order.sort_by(|a, b| a.key.cmp(&b.key));
    let arrange = |list: &[&One], across: usize| if matches!(a.by, By::Grid | By::Due) { flow(list, across) } else { blocks(list) };

    let areas: Vec<(String, Rect)> = draw::areas_of(ctx, &board)?.iter().map(|z| {
        let [x, y, w, h] = ["x", "y", "w", "h"].map(|k| z[k].as_f64().unwrap_or_default());
        (z["id"].as_str().unwrap_or_default().to_owned(), (x, y, w, h))
    }).collect();
    // The smallest area around a note is the one it belongs to.
    let home = |n: &One| areas.iter().enumerate().filter(|(_, (_, r))| n.x >= r.0 && n.x < r.0 + r.2 && n.y >= r.1 && n.y < r.1 + r.3).min_by(|(_, (_, a)), (_, (_, b))| (a.2 * a.3).total_cmp(&(b.2 * b.3))).map(|(i, _)| i);
    let mut places = Vec::new();
    let mut grown: Vec<(String, f64)> = Vec::new();
    let corner = |list: &[&One]| (list.iter().map(|n| n.x).fold(f64::INFINITY, f64::min), list.iter().map(|n| n.y).fold(f64::INFINITY, f64::min));
    let across = |n: usize| ((n as f64 * 1.6).sqrt().ceil() as usize).clamp(1, 8);
    if a.notes.is_empty() {
        let only = a.area.as_deref().map(|z| super::entries::find_area(ctx, &board, z)).transpose()?;
        for (i, (id, r)) in areas.iter().enumerate().filter(|(_, (id, _))| only.as_ref().is_none_or(|o| o == id)) {
            let inside: Vec<&One> = order.iter().copied().filter(|n| home(n) == Some(i)).collect();
            if inside.is_empty() {
                continue;
            }
            // In an area there is no room for blocks: groups follow each other.
            let (spots, _, h) = flow(&inside, ((r.2 - GAP) / (WIDE + GAP)).floor() as usize);
            places.extend(spots.into_iter().map(|(n, x, y)| (n, r.0 + GAP + x, r.1 + HEAD + y)));
            let holds_others = areas.iter().any(|(o, s)| o != id && s.2 * s.3 < r.2 * r.3 && meet(*s, *r));
            if HEAD + h + GAP > r.3 && !holds_others {
                grown.push((id.clone(), HEAD + h + GAP));
            }
        }
        let outside: Vec<&One> = order.iter().copied().filter(|n| home(n).is_none() && only.is_none()).collect();
        if !outside.is_empty() {
            let (spots, w, h) = arrange(&outside, across(outside.len()));
            let mut full: Vec<Rect> = areas.iter().map(|(id, r)| (r.0, r.1, r.2, grown.iter().find(|(g, _)| g == id).map_or(r.3, |(_, h)| *h))).collect();
            if !free {
                let mut stmt = ctx.tx.prepare("SELECT x, y, (SELECT COUNT(*) FROM notes n WHERE n.column_id = c.id AND n.deleted_at IS NULL AND n.archived_at IS NULL) FROM columns c WHERE board_id = ?1 AND deleted_at IS NULL")?;
                let columns: Vec<Rect> = stmt.query_map([&board], |r| Ok((r.get(0)?, r.get(1)?, 262.0, f64::max(420.0, 60.0 + 160.0 * r.get::<_, f64>(2)?))))?.collect::<rusqlite::Result<_>>()?;
                full.extend(columns);
            }
            // Where they are, if nothing else is there; else beside it all.
            let (mut x, mut y) = corner(&outside);
            if full.iter().any(|r| meet((x, y, w, h), (r.0 - GAP, r.1 - GAP, r.2 + 2.0 * GAP, r.3 + 2.0 * GAP))) {
                x = full.iter().map(|r| r.0 + r.2).fold(f64::NEG_INFINITY, f64::max) + 2.0 * GAP;
                y = full.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
            }
            places.extend(spots.into_iter().map(|(n, px, py)| (n, x + px, y + py)));
        }
    } else {
        let some: Vec<&One> = order.iter().copied().filter(|n| a.notes.contains(&n.id)).collect();
        let (x, y) = corner(&some);
        places.extend(arrange(&some, across(some.len())).0.into_iter().map(|(n, px, py)| (n, x + px, y + py)));
    }
    let mut moved = 0;
    for (id, x, y) in places {
        let (x, y) = (crate::util::check_coord(x)?, crate::util::check_coord(y)?);
        if all.iter().any(|n| n.id == id && (n.x != x || n.y != y)) {
            ctx.touch("notes", id)?;
            ctx.tx.execute("UPDATE notes SET x = ?2, y = ?3 WHERE id = ?1", params![id, x, y])?;
            moved += 1;
        }
    }
    if moved > 0 {
        for (id, h) in grown {
            ctx.touch("areas", id.clone())?;
            ctx.tx.execute("UPDATE areas SET h = ?2 WHERE id = ?1", params![id, h])?;
        }
        ctx.change(&board, None, match a.by { By::Grid => "Tafel aufgeräumt", By::Color => "Nach Farbe aufgeräumt", By::Tag => "Nach Schlagwort aufgeräumt", By::Person => "Nach Person aufgeräumt", By::Due => "Nach Fälligkeit aufgeräumt" });
    }
    Ok(json!({"moved": moved}))
}
