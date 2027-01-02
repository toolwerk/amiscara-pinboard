//! What lies between and around the notes: arrows and areas. And files
//! that hang on a note.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{boards, notes, twins};
use crate::auth::Principal;
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::{Core, util};

pub const MAX_FILE: usize = 25 * 1024 * 1024;
const MAX_FILES: i64 = 50;
/// So much of a text is given out as text.
const MAX_TEXT: usize = 200_000;

// ---- arrows

pub(super) fn arrows_of(ctx: &Ctx, board: &str) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare(
        "SELECT a.id, a.from_note, a.to_note, a.label FROM arrows a JOIN notes f ON f.id = a.from_note JOIN notes t ON t.id = a.to_note
         WHERE a.deleted_at IS NULL AND f.board_id = ?1 AND t.board_id = ?1 AND f.deleted_at IS NULL AND t.deleted_at IS NULL
           AND f.archived_at IS NULL AND t.archived_at IS NULL ORDER BY a.created_at, a.id")?;
    Ok(stmt
        .query_map([board], |r| Ok(json!({"id": r.get::<_, String>(0)?, "from": r.get::<_, i64>(1)?, "to": r.get::<_, i64>(2)?, "label": r.get::<_, String>(3)?})))?
        .collect::<rusqlite::Result<_>>()?)
}

fn label(text: &str) -> Result<String> {
    if text.trim().is_empty() { Ok(String::new()) } else { util::check_text(text, "Die Beschriftung", 60) }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArrowCreateArgs {
    /// Nummer des Zettels, von dem der Pfeil ausgeht
    pub from: i64,
    /// Nummer des Zettels, auf den er zeigt, auf demselben Board
    pub to: i64,
    pub label: Option<String>,
}

pub fn arrow_create(ctx: &Ctx, a: ArrowCreateArgs) -> Result<Value> {
    let board = notes::board_of(ctx, a.from, Role::Edit)?;
    if a.from == a.to {
        return Err(CoreError::Invalid("Ein Pfeil führt von einem Zettel zu einem anderen.".into()));
    }
    if notes::board_of(ctx, a.to, Role::Edit)? != board {
        return Err(CoreError::Invalid("Beide Zettel müssen auf demselben Board liegen.".into()));
    }
    let there: bool = ctx.tx.query_row("SELECT EXISTS (SELECT 1 FROM arrows WHERE from_note = ?1 AND to_note = ?2 AND deleted_at IS NULL)", [a.from, a.to], |r| r.get(0))?;
    if there {
        return Err(CoreError::Conflict("Diesen Pfeil gibt es schon.".into()));
    }
    let id = util::new_id();
    ctx.tx.execute("INSERT INTO arrows (id, from_note, to_note, label, created_at) VALUES (?1,?2,?3,?4,?5)", params![id, a.from, a.to, label(a.label.as_deref().unwrap_or_default())?, util::now()])?;
    ctx.created("arrows", id.clone());
    ctx.change(&board, Some(a.from), format!("Pfeil von „{}“ zu „{}“", notes::title_of(ctx, a.from)?, notes::title_of(ctx, a.to)?));
    Ok(json!({"id": id}))
}

/// Board and both notes of an arrow the caller may change.
fn arrow(ctx: &Ctx, id: &str) -> Result<(String, i64, i64)> {
    let missing = || CoreError::NotFound("Diesen Pfeil gibt es nicht.".into());
    let (from, to): (i64, i64) = ctx.tx.query_row("SELECT from_note, to_note FROM arrows WHERE id = ?1 AND deleted_at IS NULL", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(missing)?;
    let board = notes::board_of(ctx, from, Role::Edit).map_err(|e| if e == CoreError::Forbidden { e } else { missing() })?;
    Ok((board, from, to))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArrowUpdateArgs {
    /// Id aus arrows eines Boards
    pub arrow: String,
    /// Leer: ohne Beschriftung
    pub label: Option<String>,
    /// Dreht die Richtung um
    #[serde(default)]
    pub flip: bool,
}

pub fn arrow_update(ctx: &Ctx, a: ArrowUpdateArgs) -> Result<Value> {
    let (board, from, to) = arrow(ctx, &a.arrow)?;
    ctx.touch("arrows", a.arrow.clone())?;
    if let Some(text) = &a.label {
        ctx.tx.execute("UPDATE arrows SET label = ?2 WHERE id = ?1", params![a.arrow, label(text)?])?;
    }
    if a.flip {
        ctx.tx.execute("UPDATE arrows SET from_note = ?2, to_note = ?3 WHERE id = ?1", params![a.arrow, to, from])?;
    }
    ctx.change(&board, Some(from), format!("Pfeil zwischen „{}“ und „{}“ geändert", notes::title_of(ctx, from)?, notes::title_of(ctx, to)?));
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArrowArgs {
    /// Id aus arrows eines Boards
    pub arrow: String,
}

pub fn arrow_delete(ctx: &Ctx, a: ArrowArgs) -> Result<Value> {
    let (board, from, to) = arrow(ctx, &a.arrow)?;
    ctx.touch("arrows", a.arrow.clone())?;
    ctx.tx.execute("UPDATE arrows SET deleted_at = ?2 WHERE id = ?1", params![a.arrow, util::now()])?;
    ctx.change(&board, Some(from), format!("Pfeil von „{}“ zu „{}“ gelöscht", notes::title_of(ctx, from)?, notes::title_of(ctx, to)?));
    Ok(json!({"ok": true}))
}

// ---- areas

pub(super) fn areas_of(ctx: &Ctx, board: &str) -> Result<Vec<Value>> {
    // The large ones first, so that a small one inside lies on top.
    let mut stmt = ctx.tx.prepare("SELECT id, title, color, x, y, w, h FROM areas WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY w * h DESC, id")?;
    Ok(stmt
        .query_map([board], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?, "color": r.get::<_, String>(2)?, "x": r.get::<_, f64>(3)?, "y": r.get::<_, f64>(4)?, "w": r.get::<_, f64>(5)?, "h": r.get::<_, f64>(6)?}))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn side(value: f64) -> Result<f64> {
    if value.is_finite() && (80.0..=20_000.0).contains(&value) { Ok(value.round()) } else { Err(CoreError::Invalid("Breite und Höhe liegen zwischen 80 und 20000.".into())) }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AreaCreateArgs {
    /// Id oder genauer Titel
    pub board: String,
    pub title: String,
    pub x: f64,
    pub y: f64,
    /// Breite
    pub w: f64,
    /// Höhe
    pub h: f64,
    pub color: Option<String>,
}

pub fn area_create(ctx: &Ctx, a: AreaCreateArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    if boards::arrangement(ctx.tx, &board)? == "columns" {
        return Err(CoreError::Invalid("Bereiche gibt es nur auf Boards mit freier Tafel. Stell zuerst die Anordnung um.".into()));
    }
    let color = a.color.unwrap_or_else(|| "white".into());
    notes::check_color(&color)?;
    let (id, title) = (util::new_id(), util::check_text(&a.title, "Der Titel", 80)?);
    ctx.tx.execute(
        "INSERT INTO areas (id, board_id, title, color, x, y, w, h, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![id, board, title, color, util::check_coord(a.x)?, util::check_coord(a.y)?, side(a.w)?, side(a.h)?, util::now()])?;
    ctx.created("areas", id.clone());
    ctx.change(&board, None, format!("Bereich „{title}“ angelegt"));
    Ok(json!({"id": id}))
}

fn area(ctx: &Ctx, id: &str) -> Result<(String, String)> {
    let missing = || CoreError::NotFound("Diesen Bereich gibt es nicht.".into());
    let (board, title): (String, String) = ctx.tx.query_row("SELECT board_id, title FROM areas WHERE id = ?1 AND deleted_at IS NULL", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(missing)?;
    ctx.role(&board).map_err(|_| missing())?;
    ctx.need(&board, Role::Edit)?;
    Ok((board, title))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AreaUpdateArgs {
    /// Id aus areas eines Boards
    pub area: String,
    pub title: Option<String>,
    pub color: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub w: Option<f64>,
    pub h: Option<f64>,
    /// Beim Verschieben auch alles mitnehmen, was darin liegt
    #[serde(default)]
    pub with_content: bool,
}

pub fn area_update(ctx: &Ctx, a: AreaUpdateArgs) -> Result<Value> {
    let (board, _) = area(ctx, &a.area)?;
    ctx.touch("areas", a.area.clone())?;
    if let Some(t) = &a.title {
        ctx.tx.execute("UPDATE areas SET title = ?2 WHERE id = ?1", params![a.area, util::check_text(t, "Der Titel", 80)?])?;
    }
    if let Some(c) = &a.color {
        notes::check_color(c)?;
        ctx.tx.execute("UPDATE areas SET color = ?2 WHERE id = ?1", params![a.area, c])?;
    }
    let (x, y, w, h): (f64, f64, f64, f64) = ctx.tx.query_row("SELECT x, y, w, h FROM areas WHERE id = ?1", [&a.area], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    let (nx, ny) = (util::check_coord(a.x.unwrap_or(x))?, util::check_coord(a.y.unwrap_or(y))?);
    if a.with_content && (nx != x || ny != y) {
        carry(ctx, &board, &a.area, (x, y, w, h), nx - x, ny - y)?;
    }
    ctx.tx.execute("UPDATE areas SET x = ?2, y = ?3, w = ?4, h = ?5 WHERE id = ?1", params![a.area, nx, ny, side(a.w.unwrap_or(w))?, side(a.h.unwrap_or(h))?])?;
    let title: String = ctx.tx.query_row("SELECT title FROM areas WHERE id = ?1", [&a.area], |r| r.get(0))?;
    let moved = a.title.is_none() && a.color.is_none();
    ctx.change(&board, None, format!("Bereich „{title}“ {}", if moved { "verschoben" } else { "geändert" }));
    Ok(json!({"ok": true}))
}

/// Loose notes, columns and smaller areas whose corner lies inside.
fn carry(ctx: &Ctx, board: &str, own: &str, (x, y, w, h): (f64, f64, f64, f64), dx: f64, dy: f64) -> Result<()> {
    let free = boards::arrangement(ctx.tx, board)? == "free";
    let inside = "x >= ?2 AND x < ?2 + ?4 AND y >= ?3 AND y < ?3 + ?5";
    let mut stmt = ctx.tx.prepare(&format!("SELECT id FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND archived_at IS NULL AND (?6 OR column_id IS NULL) AND {inside}"))?;
    for id in stmt.query_map(params![board, x, y, w, h, free], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()? {
        ctx.touch("notes", id)?;
        ctx.tx.execute("UPDATE notes SET x = x + ?2, y = y + ?3 WHERE id = ?1", params![id, dx, dy])?;
    }
    for table in if free { &["areas", "strokes"][..] } else { &["areas", "strokes", "columns"][..] } {
        if *table == "strokes" {
            // What was drawn has no corner anybody sees: its middle counts.
            let mut stmt = ctx.tx.prepare("SELECT id FROM strokes WHERE board_id = ?1 AND deleted_at IS NULL AND x + w / 2 >= ?2 AND x + w / 2 < ?2 + ?4 AND y + h / 2 >= ?3 AND y + h / 2 < ?3 + ?5")?;
            for id in stmt.query_map(params![board, x, y, w, h], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()? {
                ctx.touch("strokes", id.clone())?;
                ctx.tx.execute("UPDATE strokes SET x = x + ?2, y = y + ?3 WHERE id = ?1", params![id, dx, dy])?;
            }
            continue;
        }
        // A larger area around this one stays where it is.
        let smaller = if *table == "areas" { "AND w * h < ?4 * ?5" } else { "" };
        let mut stmt = ctx.tx.prepare(&format!("SELECT id FROM {table} WHERE board_id = ?1 AND deleted_at IS NULL AND id <> ?6 {smaller} AND {inside}"))?;
        for id in stmt.query_map(params![board, x, y, w, h, own], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()? {
            ctx.touch(table, id.clone())?;
            ctx.tx.execute(&format!("UPDATE {table} SET x = x + ?2, y = y + ?3 WHERE id = ?1"), params![id, dx, dy])?;
        }
    }
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AreaArgs {
    /// Id aus areas eines Boards
    pub area: String,
}

pub fn area_delete(ctx: &Ctx, a: AreaArgs) -> Result<Value> {
    let (board, title) = area(ctx, &a.area)?;
    ctx.touch("areas", a.area.clone())?;
    ctx.tx.execute("UPDATE areas SET deleted_at = ?2 WHERE id = ?1", params![a.area, util::now()])?;
    ctx.change(&board, None, format!("Bereich „{title}“ gelöscht"));
    Ok(json!({"ok": true}))
}

// ---- files

pub(super) fn files_of(ctx: &Ctx, note: i64) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare("SELECT f.id, f.name, f.size, f.created_at, a.name FROM files f JOIN accounts a ON a.id = f.account_id WHERE f.note_id = ?1 AND f.deleted_at IS NULL ORDER BY f.created_at, f.id")?;
    Ok(stmt
        .query_map([twins::root(ctx, note)?], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "size": r.get::<_, i64>(2)?, "at": r.get::<_, String>(3)?, "account": r.get::<_, String>(4)?}))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn file_count(ctx: &Ctx, note: i64) -> Result<i64> {
    Ok(ctx.tx.prepare_cached("SELECT COUNT(*) FROM files WHERE note_id = ?1 AND deleted_at IS NULL")?.query_row([twins::root(ctx, note)?], |r| r.get(0))?)
}

/// A name without a path, for people and for file systems.
fn file_name(name: &str) -> Result<String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last.chars().filter(|c| !c.is_control() && !"<>:\"|?*".contains(*c)).collect();
    util::check_text(clean.trim_start_matches('.'), "Der Dateiname", 200)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileAddArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// Dateiname mit Endung
    pub name: String,
    pub content_base64: String,
}

/// Writes a file down and gives its id and its name.
fn keep(ctx: &Ctx, note: i64, name: &str, bytes: &[u8]) -> Result<(String, String)> {
    let (id, name) = (util::new_id(), file_name(name)?);
    let sum: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    let size = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
    ctx.tx.execute("INSERT OR IGNORE INTO file_data (sha256, bytes) VALUES (?1,?2)", params![sum, bytes])?;
    ctx.tx.execute("INSERT INTO files (id, note_id, account_id, name, size, sha256, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7)", params![id, twins::root(ctx, note)?, ctx.who.id, name, size, sum, util::now()])?;
    ctx.created("files", id.clone());
    Ok((id, name))
}

pub(super) fn hang(ctx: &Ctx, note: i64, name: &str, bytes: &[u8]) -> Result<()> {
    keep(ctx, note, name, bytes).map(|_| ())
}

pub fn file_add(ctx: &Ctx, a: FileAddArgs) -> Result<Value> {
    let board = notes::board_of(ctx, a.note, Role::Edit)?;
    let big = || CoreError::Invalid("Die Datei ist größer als 25 MB.".into());
    if a.content_base64.len() > MAX_FILE / 3 * 4 + 8 {
        return Err(big());
    }
    let bytes = STANDARD.decode(a.content_base64.trim()).map_err(|_| CoreError::Invalid("Der Inhalt ist kein gültiges Base64.".into()))?;
    if bytes.len() > MAX_FILE {
        return Err(big());
    }
    if file_count(ctx, a.note)? >= MAX_FILES {
        return Err(CoreError::Invalid(format!("An einem Zettel hängen höchstens {MAX_FILES} Dateien.")));
    }
    let (id, name) = keep(ctx, a.note, &a.name, &bytes)?;
    ctx.change(&board, Some(a.note), format!("„{name}“ an „{}“ gehängt", notes::title_of(ctx, a.note)?));
    Ok(json!({"id": id, "url": format!("/anhaenge/{id}")}))
}

fn file(ctx: &Ctx, id: &str, role: Role) -> Result<(String, i64, String)> {
    let missing = || CoreError::NotFound("Diese Datei gibt es nicht.".into());
    let (note, name): (i64, String) = ctx.tx.query_row("SELECT note_id, name FROM files WHERE id = ?1 AND deleted_at IS NULL", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(missing)?;
    let note = twins::reach(ctx, note, role)?;
    let board = notes::board_of(ctx, note, role).map_err(|e| if e == CoreError::Forbidden { e } else { missing() })?;
    Ok((board, note, name))
}

fn content(ctx: &Ctx, id: &str) -> Result<Vec<u8>> {
    Ok(ctx.tx.query_row("SELECT d.bytes FROM files f JOIN file_data d ON d.sha256 = f.sha256 WHERE f.id = ?1", [id], |r| r.get(0))?)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileArgs {
    /// Id aus file_list eines Zettels
    pub file: String,
}

pub fn file_get(ctx: &Ctx, a: FileArgs) -> Result<Value> {
    let (_, note, name) = file(ctx, &a.file, Role::Read)?;
    let bytes = content(ctx, &a.file)?;
    if bytes.len() <= MAX_TEXT && !bytes.contains(&0) && let Ok(text) = std::str::from_utf8(&bytes) {
        return Ok(json!({"note": note, "name": name, "text": text}));
    }
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(CoreError::Invalid("Die Datei ist zu groß dafür. Lade sie unter /anhaenge/ und ihrer Id herunter.".into()));
    }
    Ok(json!({"note": note, "name": name, "content_base64": STANDARD.encode(bytes)}))
}

pub fn file_delete(ctx: &Ctx, a: FileArgs) -> Result<Value> {
    let (board, note, name) = file(ctx, &a.file, Role::Edit)?;
    ctx.touch("files", a.file.clone())?;
    ctx.tx.execute("UPDATE files SET deleted_at = ?2 WHERE id = ?1", params![a.file, util::now()])?;
    ctx.change(&board, Some(note), format!("„{name}“ von „{}“ gelöscht", notes::title_of(ctx, note)?));
    Ok(json!({"ok": true}))
}

/// The copies share the content.
pub(super) fn copy_files(ctx: &Ctx, from: i64, to: i64) -> Result<()> {
    let mut stmt = ctx.tx.prepare("SELECT id FROM files WHERE note_id = ?1 AND deleted_at IS NULL")?;
    for old in stmt.query_map([twins::root(ctx, from)?], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()? {
        let id = util::new_id();
        ctx.tx.execute("INSERT INTO files (id, note_id, account_id, name, size, sha256, created_at) SELECT ?1, ?2, account_id, name, size, sha256, ?4 FROM files WHERE id = ?3", params![id, to, old, util::now()])?;
        ctx.created("files", id);
    }
    Ok(())
}

/// For the export of a board: id, name and content.
pub(super) fn files_on(ctx: &Ctx, board: &str) -> Result<Vec<(String, String, Vec<u8>)>> {
    let mut stmt = ctx.tx.prepare("SELECT f.id, f.name, d.bytes FROM files f JOIN file_data d ON d.sha256 = f.sha256 JOIN notes n ON f.note_id = COALESCE(n.twin, n.id) WHERE n.board_id = ?1 AND n.deleted_at IS NULL AND f.deleted_at IS NULL")?;
    Ok(stmt.query_map([board], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?)
}

pub(super) fn read(ctx: &Ctx, id: &str) -> Result<(String, Vec<u8>)> {
    let (_, _, name) = file(ctx, id, Role::Read)?;
    Ok((name, content(ctx, id)?))
}

impl Core {
    /// A file to download: name and content.
    pub fn file(&self, who: &Principal, id: &str) -> Result<(String, Vec<u8>)> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let ctx = Ctx::new(&tx, who, "file");
        read(&ctx, id)
    }
}
