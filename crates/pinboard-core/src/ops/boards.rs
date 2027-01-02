//! Boards, columns, members, history and undo.

use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ai, fields, workshop, Nothing, accounts, draw, entries, groups, ink, links, notes, poll, rules};
use crate::auth::Principal;
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::lang::Lang;
use crate::util;

pub const DEFAULT_COLUMNS: [&str; 3] = ["Offen", "In Arbeit", "Erledigt"];
const COLUMN_STEP: f64 = 280.0;

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Arrangement {
    Mixed,
    Columns,
    Free,
}

impl Arrangement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mixed => "mixed",
            Self::Columns => "columns",
            Self::Free => "free",
        }
    }
}

/// A board by id or exact title, among those the caller may see. Of
/// several with one title the own one is meant: everybody has an overview.
pub(super) fn find(ctx: &Ctx, board: &str) -> Result<String> {
    let board = board.trim();
    let mut stmt = ctx.tx.prepare(
        "SELECT b.id, b.created_by = ?2 FROM boards b JOIN access m ON m.board_id = b.id AND m.account_id = ?2
         WHERE b.deleted_at IS NULL AND (b.id = ?1 OR b.title = ?1 COLLATE NOCASE)",
    )?;
    let all: Vec<(String, bool)> = stmt.query_map(params![board, ctx.who.id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let own: Vec<&String> = all.iter().filter(|(_, own)| *own).map(|(id, _)| id).collect();
    match (all.as_slice(), own.as_slice()) {
        ([(one, _)], _) => Ok(one.clone()),
        (_, [one]) => Ok((*one).clone()),
        ([], _) => Err(CoreError::NotFound(format!("Das Board „{board}“ gibt es nicht."))),
        _ => Err(CoreError::Conflict(format!("„{board}“ passt auf mehrere Boards. Bitte die Id nehmen."))),
    }
}

/// Creates a board with its columns; the caller may manage it. The last of
/// the default columns, or one called „Erledigt“, takes finished notes.
pub(crate) fn insert(conn: &Connection, who: &Principal, title: &str, arrangement: &str, columns: &[String]) -> Result<(String, Vec<String>)> {
    let title = util::check_text(title, "Der Titel", 120)?;
    let (id, now) = (util::new_id(), util::now());
    conn.execute(
        "INSERT INTO boards (id, title, arrangement, created_by, created_at) VALUES (?1,?2,?3,?4,?5)",
        params![id, title, arrangement, who.id, now],
    )?;
    conn.execute("INSERT INTO members (board_id, account_id, role) VALUES (?1,?2,'manage')", params![id, who.id])?;
    let mut ids = Vec::new();
    let mut has_done = false;
    for (i, name) in columns.iter().enumerate() {
        let name = util::check_text(name, "Der Titel der Spalte", 80)?;
        let done = !has_done && name.eq_ignore_ascii_case("erledigt");
        has_done |= done;
        let column = util::new_id();
        conn.execute(
            "INSERT INTO columns (id, board_id, title, x, y, marks_done, created_at) VALUES (?1,?2,?3,?4,24,?5,?6)",
            params![column, id, name, 24.0 + COLUMN_STEP * i as f64, done, now],
        )?;
        ids.push(column);
    }
    Ok((id, ids))
}

pub(super) fn default_columns(columns: Option<Vec<String>>, arrangement: Arrangement, lang: Lang) -> Result<Vec<String>> {
    let columns = columns.unwrap_or_else(|| {
        if arrangement == Arrangement::Free { Vec::new() } else { DEFAULT_COLUMNS.map(|c| lang.say(c)).to_vec() }
    });
    if columns.len() > 20 {
        return Err(CoreError::Invalid("Ein Board hat höchstens 20 Spalten.".into()));
    }
    Ok(columns)
}

pub(super) fn done_column(conn: &Connection, board: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT id FROM columns WHERE board_id = ?1 AND marks_done AND deleted_at IS NULL", [board], |r| r.get(0))
        .optional()?)
}

pub(super) fn arrangement(conn: &Connection, board: &str) -> Result<String> {
    Ok(conn.query_row("SELECT arrangement FROM boards WHERE id = ?1", [board], |r| r.get(0))?)
}

pub fn list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare(
        "SELECT b.id, b.title, b.arrangement, m.role, b.created_by = ?1,
           (SELECT COUNT(*) FROM notes n WHERE n.board_id = b.id AND n.deleted_at IS NULL AND n.done),
           (SELECT COUNT(*) FROM notes n WHERE n.board_id = b.id AND n.deleted_at IS NULL),
           (SELECT n.board_id FROM notes n JOIN access pm ON pm.board_id = n.board_id AND pm.account_id = ?1
              JOIN boards p ON p.id = n.board_id AND p.deleted_at IS NULL
              WHERE n.child_board_id = b.id AND n.deleted_at IS NULL ORDER BY n.id LIMIT 1),
           b.template,
           (SELECT n.icon FROM notes n JOIN access im ON im.board_id = n.board_id AND im.account_id = ?1
              WHERE n.child_board_id = b.id AND n.deleted_at IS NULL AND n.icon IS NOT NULL ORDER BY n.id LIMIT 1)
         FROM boards b JOIN access m ON m.board_id = b.id AND m.account_id = ?1
         WHERE b.deleted_at IS NULL ORDER BY b.created_at, b.id",
    )?;
    let rows: Vec<Value> = stmt
        .query_map([&ctx.who.id], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?, "arrangement": r.get::<_, String>(2)?,
                      "role": r.get::<_, String>(3)?, "own": r.get::<_, bool>(4)?, "done": r.get::<_, i64>(5)?,
                      "total": r.get::<_, i64>(6)?, "parent_id": r.get::<_, Option<String>>(7)?, "template": r.get::<_, bool>(8)?, "icon": r.get::<_, Option<String>>(9)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"boards": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetArgs {
    /// Id oder genauer Titel
    pub board: String,
    pub known_version: Option<i64>,
}

pub fn get(ctx: &Ctx, a: GetArgs) -> Result<Value> {
    let id = find(ctx, &a.board)?;
    let (title, arrangement, version, template, archive_after, fade_after): (String, String, i64, bool, i64, i64) = ctx.tx.query_row(
        "SELECT title, arrangement, version, template, archive_after, fade_after FROM boards WHERE id = ?1",
        [&id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    )?;
    if a.known_version == Some(version) {
        return Ok(json!({"unchanged": true, "version": version}));
    }
    let role: String = ctx.tx.query_row("SELECT role FROM access WHERE board_id = ?1 AND account_id = ?2", params![id, ctx.who.id], |r| r.get(0))?;
    let mut stmt = ctx.tx.prepare("SELECT id, title, x, y, marks_done, max_notes FROM columns WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY x, id")?;
    let columns: Vec<Value> = stmt
        .query_map([&id], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?, "x": r.get::<_, f64>(2)?,
                      "y": r.get::<_, f64>(3)?, "marks_done": r.get::<_, bool>(4)?, "max_notes": r.get::<_, Option<i64>>(5)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = ctx.tx.prepare("SELECT id FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND archived_at IS NULL ORDER BY pos, id")?;
    let ids: Vec<i64> = stmt.query_map([&id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut notes = ids.into_iter().map(|n| notes::view(ctx, n)).collect::<Result<Vec<_>>>()?;
    let poll = poll::show(ctx, &id, &mut notes)?;
    let fields = fields::of_board(ctx, &id, &notes)?;
    let archived: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND archived_at IS NOT NULL", [&id], |r| r.get(0))?;
    let archived = usize::try_from(archived).unwrap_or_default();
    // What lies in the archive is done and still counts.
    let done = notes.iter().filter(|n| n["done"] == true).count() + archived;
    Ok(json!({"id": id, "title": title, "arrangement": arrangement, "version": version, "role": role,
              "done": done, "total": notes.len() + archived, "archived": archived, "template": template, "archive_after": archive_after, "fade_after": fade_after, "columns": columns, "notes": notes,
              "arrows": draw::arrows_of(ctx, &id)?, "areas": draw::areas_of(ctx, &id)?, "strokes": ink::of_board(ctx, &id)?, "entries": entries::waiting(ctx, &id)?, "ai": ai::of_board(ctx, &id)?, "fields": fields, "workshop": workshop::of_board(ctx, &id)?,
              "members": member_rows(ctx, &id, "access")?, "repo": links::of_board(ctx, &id)?, "poll": poll, "rules": rules::count(ctx, &id)?}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    pub title: String,
    pub arrangement: Option<Arrangement>,
    pub columns: Option<Vec<String>>,
    /// Board, auf dem ein Zettel zum neuen Board entsteht
    pub parent: Option<String>,
    /// Platz dieses Zettels auf der Tafel
    pub x: Option<f64>,
    pub y: Option<f64>,
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    let arrangement = a.arrangement.unwrap_or(Arrangement::Mixed);
    let columns = default_columns(a.columns, arrangement, ctx.who.lang)?;
    let parent = a.parent.as_deref().map(|p| find(ctx, p)).transpose()?;
    if let Some(p) = &parent {
        ctx.need(p, Role::Edit)?;
    }
    let (id, ids) = insert(ctx.tx, ctx.who, &a.title, arrangement.as_str(), &columns)?;
    ctx.created("boards", id.clone());
    for c in ids {
        ctx.created("columns", c);
    }
    let title = a.title.trim();
    match parent {
        Some(p) => {
            copy_members(ctx, &p, &id)?;
            let note = notes::insert(ctx, &p, title, "", "blue")?;
            notes::stand_for(ctx, note, &id, a.x, a.y)?;
            ctx.change(&p, Some(note), format!("Board „{title}“ angelegt"));
            Ok(json!({"id": id, "note": note}))
        }
        None => {
            ctx.change_final(&id, None, format!("Board „{title}“ angelegt"));
            Ok(json!({"id": id}))
        }
    }
}

/// A new board below another one starts with the same people.
pub(super) fn copy_members(ctx: &Ctx, from: &str, to: &str) -> Result<()> {
    ctx.tx.execute(
        "INSERT OR IGNORE INTO members (board_id, account_id, role) SELECT ?2, account_id, role FROM members WHERE board_id = ?1",
        params![from, to],
    )?;
    ctx.tx.execute("INSERT OR IGNORE INTO board_groups (board_id, group_id, role) SELECT ?2, group_id, role FROM board_groups WHERE board_id = ?1", params![from, to])?;
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateArgs {
    pub board: String,
    pub title: Option<String>,
    pub arrangement: Option<Arrangement>,
    /// true: eine Vorlage, aus der board_copy neue Boards macht
    pub template: Option<bool>,
    /// Erledigte Zettel nach so vielen Tagen ins Archiv legen, 0: nicht von selbst
    pub archive_after: Option<i64>,
    /// Offene Zettel, an denen so viele Tage nichts geschehen ist, verblassen, 0: nie
    pub fade_after: Option<i64>,
    /// Knöpfe für die KI auf diesem Board. Inhalte gehen dann an den Dienst, den der Server eingestellt hat. Braucht manage
    pub ai: Option<bool>,
}

pub fn update(ctx: &Ctx, a: UpdateArgs) -> Result<Value> {
    let id = find(ctx, &a.board)?;
    ctx.need(&id, Role::Edit)?;
    ctx.touch("boards", id.clone())?;
    let mut summary = Vec::new();
    if let Some(title) = &a.title {
        let title = util::check_text(title, "Der Titel", 120)?;
        ctx.tx.execute("UPDATE boards SET title = ?2 WHERE id = ?1", params![id, title])?;
        summary.push(format!("Board in „{title}“ umbenannt"));
    }
    if let Some(new) = a.arrangement {
        let old = arrangement(ctx.tx, &id)?;
        if old != new.as_str() {
            ctx.tx.execute("UPDATE boards SET arrangement = ?2 WHERE id = ?1", params![id, new.as_str()])?;
            rearrange(ctx, &id, &old, new)?;
            summary.push(match new {
                Arrangement::Mixed => "Anordnung: gemischt".into(),
                Arrangement::Columns => "Anordnung: nur Spalten".into(),
                Arrangement::Free => "Anordnung: nur frei".into(),
            });
        }
    }
    if let Some(on) = a.template {
        ctx.tx.execute("UPDATE boards SET template = ?2 WHERE id = ?1", params![id, on])?;
        summary.push(if on { "Board ist jetzt eine Vorlage".into() } else { "Board ist keine Vorlage mehr".into() });
    }
    if let Some(days) = a.archive_after {
        if !(0..=3650).contains(&days) {
            return Err(CoreError::Invalid("Möglich sind 0 bis 3650 Tage.".into()));
        }
        ctx.tx.execute("UPDATE boards SET archive_after = ?2 WHERE id = ?1", params![id, days])?;
        summary.push(if days > 0 { format!("Erledigtes geht nach {days} Tagen ins Archiv") } else { "Erledigtes bleibt auf der Tafel".into() });
    }
    if let Some(days) = a.fade_after {
        if !(0..=3650).contains(&days) {
            return Err(CoreError::Invalid("Möglich sind 0 bis 3650 Tage.".into()));
        }
        ctx.tx.execute("UPDATE boards SET fade_after = ?2 WHERE id = ?1", params![id, days])?;
        summary.push(match days { 0 => "Zettel verblassen nicht mehr".into(), 1 => "Zettel verblassen nach einem Tag ohne Änderung".into(), n => format!("Zettel verblassen nach {n} Tagen ohne Änderung") });
    }
    if let Some(on) = a.ai {
        ctx.need(&id, Role::Manage)?;
        ctx.tx.execute("UPDATE boards SET ai = ?2 WHERE id = ?1", params![id, on])?;
        summary.push(if on { "KI für dieses Board eingeschaltet".into() } else { "KI für dieses Board ausgeschaltet".into() });
    }
    if !summary.is_empty() {
        // Who may edit must not switch it on again by taking a step back.
        if a.ai.is_some() { ctx.change_final(&id, None, summary.join(", ")) } else { ctx.change(&id, None, summary.join(", ")) }
    }
    Ok(json!({"ok": true}))
}

/// A note in a column keeps the column while the board shows none, so the
/// way back is exact. It gets a place where its column was. Coming back,
/// notes finished in the meantime go to the column for finished ones.
fn rearrange(ctx: &Ctx, board: &str, old: &str, new: Arrangement) -> Result<()> {
    if new == Arrangement::Free {
        let mut stmt = ctx.tx.prepare(
            "SELECT n.id, c.x, c.y, ROW_NUMBER() OVER (PARTITION BY n.column_id ORDER BY n.pos, n.id) - 1
             FROM notes n JOIN columns c ON c.id = n.column_id WHERE n.board_id = ?1 AND n.deleted_at IS NULL",
        )?;
        let rows: Vec<(i64, f64, f64, i64)> =
            stmt.query_map([board], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        for (id, x, y, i) in rows {
            ctx.touch("notes", id)?;
            ctx.tx.execute("UPDATE notes SET x = ?2, y = ?3 WHERE id = ?1", params![id, x + 16.0, y + 56.0 + 120.0 * i as f64])?;
        }
    } else if old == "free"
        && let Some(done) = done_column(ctx.tx, board)? {
            let mut stmt = ctx.tx.prepare(
                "SELECT id, done FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND (done <> (column_id IS ?2))",
            )?;
            let rows: Vec<(i64, bool)> = stmt.query_map(params![board, done], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            for (id, is_done) in rows {
                notes::follow_done(ctx, id, is_done, &done)?;
            }
        }
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoardArgs {
    /// Id oder genauer Titel
    pub board: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdArgs {
    pub id: String,
}

pub fn delete(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let id = find(ctx, &a.board)?;
    ctx.need(&id, Role::Manage)?;
    let gone = to_trash(ctx, &id, &util::now())?;
    ctx.change_final(&id, None, if gone > 1 { format!("Board gelöscht, mit {}", boards_below(gone - 1)) } else { "Board gelöscht".into() });
    Ok(json!({"ok": true, "id": id, "boards": gone}))
}

pub(super) fn boards_below(n: usize) -> String {
    if n == 1 { "einem Unterboard".into() } else { format!("{n} Unterboards") }
}

/// Whether a note that is still there, on a board that is still there,
/// stands for this board.
pub(super) fn has_a_place(ctx: &Ctx, board: &str) -> Result<bool> {
    Ok(ctx.tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM notes n JOIN boards b ON b.id = n.board_id WHERE n.child_board_id = ?1 AND n.deleted_at IS NULL AND b.deleted_at IS NULL AND b.id <> ?1)", [board], |r| r.get(0))?)
}

/// Puts a board into the trash, and with it the boards on its notes that
/// would lie about without a place. What somebody else manages stays. All
/// get the same time: by it they find back together. Returns how many.
pub(super) fn to_trash(ctx: &Ctx, id: &str, at: &str) -> Result<usize> {
    let (mut open, mut gone) = (vec![id.to_owned()], 0);
    while let Some(b) = open.pop() {
        ctx.touch("boards", b.clone())?;
        ctx.tx.execute("UPDATE boards SET deleted_at = ?2 WHERE id = ?1", params![b, at])?;
        ctx.moved.borrow_mut().push(b.clone());
        gone += 1;
        let mut stmt = ctx.tx.prepare("SELECT DISTINCT child_board_id FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND child_board_id IS NOT NULL")?;
        let below: Vec<String> = stmt.query_map([&b], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for c in below {
            if ctx.role(&c).is_ok_and(|r| r == Role::Manage) && !open.contains(&c) && !has_a_place(ctx, &c)? {
                open.push(c);
            }
        }
    }
    Ok(gone)
}

pub fn trash(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare(
        "SELECT b.id, b.title, b.deleted_at FROM boards b JOIN access m ON m.board_id = b.id AND m.account_id = ?1 AND m.role = 'manage'
         WHERE b.deleted_at IS NOT NULL ORDER BY b.deleted_at DESC",
    )?;
    let rows: Vec<Value> = stmt
        .query_map([&ctx.who.id], |r| Ok(json!({"id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?, "deleted_at": r.get::<_, String>(2)?})))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"boards": rows}))
}

pub fn restore(ctx: &Ctx, a: IdArgs) -> Result<Value> {
    let mine = |id: &str| -> Result<Option<String>> {
        Ok(ctx.tx.query_row(
            "SELECT deleted_at FROM boards WHERE id = ?1 AND deleted_at IS NOT NULL AND EXISTS (SELECT 1 FROM access WHERE board_id = ?1 AND account_id = ?2 AND role = 'manage')",
            params![id, ctx.who.id], |r| r.get(0)).optional()?)
    };
    let at = mine(&a.id)?.ok_or_else(|| CoreError::NotFound("Dieses Board liegt nicht in deinem Papierkorb.".into()))?;
    // What went with it comes back with it.
    let (mut open, mut back) = (vec![a.id.clone()], 0);
    while let Some(b) = open.pop() {
        ctx.tx.execute("UPDATE boards SET deleted_at = NULL WHERE id = ?1", [&b])?;
        ctx.moved.borrow_mut().push(b.clone());
        back += 1;
        let mut stmt = ctx.tx.prepare("SELECT DISTINCT child_board_id FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND child_board_id IS NOT NULL")?;
        for c in stmt.query_map([&b], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()? {
            if mine(&c)?.as_ref() == Some(&at) && !open.contains(&c) {
                open.push(c);
            }
        }
    }
    // And the note it was deleted with.
    let note: Option<(i64, String)> = ctx.tx.query_row("SELECT id, board_id FROM notes WHERE child_board_id = ?1 AND deleted_at = ?2 ORDER BY id LIMIT 1", params![a.id, at], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if let Some((n, on)) = note.filter(|(_, on)| ctx.need(on, Role::Edit).is_ok()) {
        ctx.tx.execute("UPDATE notes SET deleted_at = NULL WHERE id = ?1", [n])?;
        ctx.moved.borrow_mut().push(on);
    }
    ctx.change_final(&a.id, None, if back > 1 { format!("Board wiederhergestellt, mit {}", boards_below(back - 1)) } else { "Board wiederhergestellt".into() });
    Ok(json!({"ok": true, "boards": back}))
}

// ---- columns

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ColumnCreateArgs {
    pub board: String,
    pub title: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    #[serde(default)]
    pub marks_done: bool,
}

pub fn column_create(ctx: &Ctx, a: ColumnCreateArgs) -> Result<Value> {
    let board = find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    if arrangement(ctx.tx, &board)? == "free" {
        return Err(CoreError::Invalid("Dieses Board hat keine Spalten. Stell zuerst die Anordnung um.".into()));
    }
    let count: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM columns WHERE board_id = ?1 AND deleted_at IS NULL", [&board], |r| r.get(0))?;
    if count >= 20 {
        return Err(CoreError::Invalid("Ein Board hat höchstens 20 Spalten.".into()));
    }
    let next: f64 = ctx.tx.query_row(
        "SELECT COALESCE(MAX(x) + ?2, 24) FROM columns WHERE board_id = ?1 AND deleted_at IS NULL",
        params![board, COLUMN_STEP],
        |r| r.get(0),
    )?;
    let title = util::check_text(&a.title, "Der Titel der Spalte", 80)?;
    let id = util::new_id();
    ctx.tx.execute(
        "INSERT INTO columns (id, board_id, title, x, y, created_at) VALUES (?1,?2,?3,?4,?5,?6)",
        params![id, board, title, util::check_coord(a.x.unwrap_or(next))?, util::check_coord(a.y.unwrap_or(24.0))?, util::now()],
    )?;
    ctx.created("columns", id.clone());
    if a.marks_done {
        set_done_column(ctx, &board, &id, true)?;
    }
    ctx.change(&board, None, format!("Spalte „{title}“ angelegt"));
    Ok(json!({"id": id}))
}

fn set_done_column(ctx: &Ctx, board: &str, column: &str, on: bool) -> Result<()> {
    if on
        && let Some(old) = done_column(ctx.tx, board)? {
            ctx.touch("columns", old.clone())?;
            ctx.tx.execute("UPDATE columns SET marks_done = 0 WHERE id = ?1", [old])?;
        }
    ctx.touch("columns", column.to_owned())?;
    ctx.tx.execute("UPDATE columns SET marks_done = ?2 WHERE id = ?1", params![column, on])?;
    if on {
        // Both sides agree from the start: what lies here is done, what is
        // done lies here.
        let mut stmt = ctx.tx.prepare("SELECT id, column_id IS ?2 FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND (done <> (column_id IS ?2))")?;
        let rows: Vec<(i64, bool)> = stmt.query_map(params![board, column], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        for (id, inside) in rows {
            if inside {
                ctx.touch("notes", id)?;
                ctx.tx.execute("UPDATE notes SET done = 1 WHERE id = ?1", [id])?;
            } else {
                notes::follow_done(ctx, id, true, column)?;
            }
        }
    }
    Ok(())
}

fn column_board(ctx: &Ctx, column: &str) -> Result<String> {
    let board: Option<String> = ctx.tx.query_row("SELECT board_id FROM columns WHERE id = ?1 AND deleted_at IS NULL", [column], |r| r.get(0)).optional()?;
    let missing = || CoreError::NotFound("Diese Spalte gibt es nicht.".into());
    let board = board.ok_or_else(missing)?;
    ctx.role(&board).map_err(|_| missing())?;
    ctx.need(&board, Role::Edit)?;
    Ok(board)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ColumnUpdateArgs {
    /// Id der Spalte
    pub column: String,
    pub title: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub marks_done: Option<bool>,
    /// So viele Zettel soll die Spalte höchstens haben, 0 hebt das auf. Mehr gehen trotzdem, die Spalte fällt dann auf
    pub max_notes: Option<i64>,
}

pub fn column_update(ctx: &Ctx, a: ColumnUpdateArgs) -> Result<Value> {
    let board = column_board(ctx, &a.column)?;
    ctx.touch("columns", a.column.clone())?;
    if let Some(t) = &a.title {
        ctx.tx.execute("UPDATE columns SET title = ?2 WHERE id = ?1", params![a.column, util::check_text(t, "Der Titel der Spalte", 80)?])?;
    }
    for (name, value) in [("x", a.x), ("y", a.y)] {
        if let Some(v) = value {
            ctx.tx.execute(&format!("UPDATE columns SET {name} = ?2 WHERE id = ?1"), params![a.column, util::check_coord(v)?])?;
        }
    }
    if let Some(on) = a.marks_done {
        set_done_column(ctx, &board, &a.column, on)?;
    }
    if let Some(max) = a.max_notes {
        if !(0..=999).contains(&max) {
            return Err(CoreError::Invalid("Die Höchstzahl liegt zwischen 1 und 999, 0 hebt sie auf.".into()));
        }
        ctx.tx.execute("UPDATE columns SET max_notes = NULLIF(?2, 0) WHERE id = ?1", params![a.column, max])?;
    }
    let title: String = ctx.tx.query_row("SELECT title FROM columns WHERE id = ?1", [&a.column], |r| r.get(0))?;
    ctx.change(&board, None, format!("Spalte „{title}“ geändert"));
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ColumnArgs {
    /// Id der Spalte
    pub column: String,
}

pub fn column_delete(ctx: &Ctx, a: ColumnArgs) -> Result<Value> {
    let board = column_board(ctx, &a.column)?;
    let (title, x, y): (String, f64, f64) = ctx.tx.query_row("SELECT title, x, y FROM columns WHERE id = ?1", [&a.column], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let mut stmt = ctx.tx.prepare("SELECT id FROM notes WHERE column_id = ?1 AND deleted_at IS NULL ORDER BY pos, id")?;
    let ids: Vec<i64> = stmt.query_map([&a.column], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    for (i, id) in ids.into_iter().enumerate() {
        ctx.touch("notes", id)?;
        ctx.tx.execute(
            "UPDATE notes SET column_id = NULL, prev_column = NULL, x = ?2, y = ?3 WHERE id = ?1",
            params![id, x + 16.0, y + 56.0 + 120.0 * i as f64],
        )?;
    }
    ctx.touch("columns", a.column.clone())?;
    ctx.tx.execute("UPDATE columns SET deleted_at = ?2 WHERE id = ?1", params![a.column, util::now()])?;
    ctx.change(&board, None, format!("Spalte „{title}“ gelöscht"));
    Ok(json!({"ok": true}))
}

// ---- members

/// `source` is `members` for own rights or `access` for all that count.
fn member_rows(ctx: &Ctx, board: &str, source: &str) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare(&format!(
        "SELECT a.id, a.name, a.kind, m.role FROM {source} m JOIN accounts a ON a.id = m.account_id
         WHERE m.board_id = ?1 AND a.disabled_at IS NULL ORDER BY a.kind, a.name",
    ))?;
    Ok(stmt
        .query_map([board], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?, "role": r.get::<_, String>(3)?}))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn members(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let board = find(ctx, &a.board)?;
    let mut stmt = ctx.tx.prepare(
        "SELECT g.id, g.name, g.source = 'oidc', b.role FROM board_groups b JOIN groups g ON g.id = b.group_id WHERE b.board_id = ?1 ORDER BY g.name",
    )?;
    let rows: Vec<(String, String, bool, String)> =
        stmt.query_map([&board], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    let shared = rows
        .into_iter()
        .map(|(id, name, external, role)| Ok(json!({"people": groups::people(ctx, &id)?, "id": id, "name": name, "external": external, "role": role})))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"members": member_rows(ctx, &board, "members")?, "groups": shared}))
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RoleArg {
    Read,
    /// Ansehen, abstimmen und Kommentare schreiben
    Comment,
    Edit,
    Manage,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemberArgs {
    pub board: String,
    /// Id, Name oder E-Mail-Adresse einer Person oder eines Dienstes
    pub account: Option<String>,
    /// Statt account: Id oder Name einer Gruppe
    pub group: Option<String>,
    pub role: RoleArg,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemberRemoveArgs {
    pub board: String,
    /// Id, Name oder E-Mail-Adresse einer Person oder eines Dienstes
    pub account: Option<String>,
    /// Statt account: Id oder Name einer Gruppe
    pub group: Option<String>,
}

enum Share {
    Account(String),
    Group(String),
}

fn share(ctx: &Ctx, account: Option<&str>, group: Option<&str>) -> Result<Share> {
    match (account, group) {
        (Some(a), None) => Ok(Share::Account(accounts::find(ctx, a)?)),
        (None, Some(g)) => Ok(Share::Group(groups::find(ctx, g)?)),
        _ => Err(CoreError::Invalid("Nenne entweder account oder group.".into())),
    }
}

/// A board always keeps an active person who may manage it.
fn keep_manager(ctx: &Ctx, board: &str) -> Result<()> {
    let ok: bool = ctx.tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM members m JOIN accounts a ON a.id = m.account_id
         WHERE m.board_id = ?1 AND m.role = 'manage' AND a.kind = 'person' AND a.disabled_at IS NULL)",
        [board],
        |r| r.get(0),
    )?;
    if ok { Ok(()) } else { Err(CoreError::Conflict("Mindestens eine Person muss das Board verwalten.".into())) }
}

pub fn member_set(ctx: &Ctx, a: MemberArgs) -> Result<Value> {
    let board = find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    let to = share(ctx, a.account.as_deref(), a.group.as_deref())?;
    let role = match a.role {
        RoleArg::Read => "read",
        RoleArg::Comment => "comment",
        RoleArg::Edit => "edit",
        RoleArg::Manage => "manage",
    };
    let name = match &to {
        Share::Account(id) => {
            ctx.tx.execute(
                "INSERT INTO members (board_id, account_id, role) VALUES (?1,?2,?3) ON CONFLICT (board_id, account_id) DO UPDATE SET role = ?3",
                params![board, id, role],
            )?;
            keep_manager(ctx, &board)?;
            ctx.tx.query_row("SELECT name FROM accounts WHERE id = ?1", [id], |r| r.get(0))?
        }
        Share::Group(id) => {
            ctx.tx.execute(
                "INSERT INTO board_groups (board_id, group_id, role) VALUES (?1,?2,?3) ON CONFLICT (board_id, group_id) DO UPDATE SET role = ?3",
                params![board, id, role],
            )?;
            format!("Gruppe {}", groups::name_of(ctx, id)?)
        }
    };
    let word = match a.role {
        RoleArg::Read => "Lesen",
        RoleArg::Comment => "Kommentieren",
        RoleArg::Edit => "Bearbeiten",
        RoleArg::Manage => "Verwalten",
    };
    ctx.change_final(&board, None, format!("Recht für {name}: {word}"));
    Ok(json!({"ok": true}))
}

pub fn member_remove(ctx: &Ctx, a: MemberRemoveArgs) -> Result<Value> {
    let board = find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    let name = match share(ctx, a.account.as_deref(), a.group.as_deref())? {
        Share::Account(id) => {
            ctx.tx.execute("DELETE FROM members WHERE board_id = ?1 AND account_id = ?2", params![board, id])?;
            keep_manager(ctx, &board)?;
            ctx.tx.query_row("SELECT name FROM accounts WHERE id = ?1", [&id], |r| r.get(0))?
        }
        Share::Group(id) => {
            ctx.tx.execute("DELETE FROM board_groups WHERE board_id = ?1 AND group_id = ?2", params![board, id])?;
            format!("Gruppe {}", groups::name_of(ctx, &id)?)
        }
    };
    ctx.change_final(&board, None, format!("Zugriff für {name} entfernt"));
    Ok(json!({"ok": true}))
}

// ---- history and undo

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryArgs {
    pub board: String,
    /// Höchstens so viele Einträge, Vorgabe 50, höchstens 200
    pub limit: Option<i64>,
}

pub(super) fn history_rows(ctx: &Ctx, board: &str, note: Option<i64>, limit: i64) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare(
        "SELECT c.id, c.created_at, a.name, a.kind, c.channel, c.op, c.summary, c.note_id, c.undoable AND c.undone_at IS NULL AND (c.op NOT LIKE 'comment_%' OR c.account_id = ?4), c.undone_at IS NOT NULL
         FROM changes c JOIN accounts a ON a.id = c.account_id
         WHERE c.board_id = ?1 AND (?2 IS NULL OR c.note_id = ?2) ORDER BY c.id DESC LIMIT ?3",
    )?;
    Ok(stmt
        .query_map(params![board, note, limit.clamp(1, 200), ctx.who.id], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "at": r.get::<_, String>(1)?, "account": r.get::<_, String>(2)?,
                      "account_kind": r.get::<_, String>(3)?, "channel": r.get::<_, String>(4)?, "op": r.get::<_, String>(5)?,
                      "summary": r.get::<_, String>(6)?, "note": r.get::<_, Option<i64>>(7)?,
                      "undoable": r.get::<_, bool>(8)?, "undone": r.get::<_, bool>(9)?}))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn history(ctx: &Ctx, a: HistoryArgs) -> Result<Value> {
    let board = find(ctx, &a.board)?;
    Ok(json!({"changes": history_rows(ctx, &board, None, a.limit.unwrap_or(50))?}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoArgs {
    pub board: String,
    /// Id aus history; ohne Angabe die letzte eigene Änderung
    pub change: Option<i64>,
}

pub fn undo(ctx: &Ctx, a: UndoArgs) -> Result<Value> {
    let board = find(ctx, &a.board)?;
    ctx.need(&board, Role::Comment)?;
    let found: Option<(i64, Option<i64>, String, String, bool, bool)> = ctx
        .tx
        .query_row(
            "SELECT id, note_id, summary, rows, account_id <> ?3 AND op LIKE 'comment_%', op LIKE 'comment_%' FROM changes WHERE board_id = ?1 AND undoable AND undone_at IS NULL
             AND CASE WHEN ?2 IS NULL THEN account_id = ?3 ELSE id = ?2 END ORDER BY id DESC LIMIT 1",
            params![board, a.change, ctx.who.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?;
    let (id, note, summary, rows, foreign, comment) = found.ok_or_else(|| CoreError::NotFound("Hier gibt es nichts zurückzunehmen.".into()))?;
    if !comment {
        ctx.need(&board, Role::Edit)?;
    }
    // Nobody puts words back into the mouth of somebody else.
    if foreign {
        return Err(CoreError::Forbidden);
    }
    ctx.restore(&serde_json::from_str(&rows)?)?;
    ctx.tx.execute("UPDATE changes SET undone_at = ?2 WHERE id = ?1", params![id, util::now()])?;
    ctx.change_final(&board, note, format!("Zurückgenommen: {summary}"));
    Ok(json!({"ok": true, "undone": summary}))
}
