//! Notes: text, place, done, link to a board, images, search.

use base64::Engine as _;
use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::when;
use super::boards::{self, Arrangement};
use super::{draw, fields, many, talk, twins, workshop};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::icons::ICONS;
use crate::util;

const COLORS: [&str; 5] = ["yellow", "blue", "green", "pink", "white"];
const MAX_BODY: usize = 100_000;
const MAX_IMAGE: usize = 8 * 1024 * 1024;

fn missing() -> CoreError {
    CoreError::NotFound("Diesen Zettel gibt es nicht.".into())
}

/// The board of a note, if the caller has the right. Without access the
/// note does not exist for the caller.
pub(super) fn board_of(ctx: &Ctx, note: i64, role: Role) -> Result<String> {
    let board = board_at(ctx, note, role)?;
    if role > Role::Read && workshop::author(ctx, note)?.is_some() {
        return Err(workshop::covered());
    }
    Ok(board)
}

/// The same for what may be done with an own note that lies face down.
pub(super) fn board_at(ctx: &Ctx, note: i64, role: Role) -> Result<String> {
    let board: Option<String> = ctx.tx.query_row("SELECT board_id FROM notes WHERE id = ?1 AND deleted_at IS NULL", [note], |r| r.get(0)).optional()?;
    let board = board.ok_or_else(missing)?;
    ctx.role(&board).map_err(|_| missing())?;
    ctx.need(&board, role)?;
    Ok(board)
}

pub(super) fn title_of(ctx: &Ctx, note: i64) -> Result<String> {
    Ok(ctx.tx.query_row("SELECT title FROM notes WHERE id = ?1", [note], |r| r.get(0))?)
}

pub(super) fn find_column(ctx: &Ctx, board: &str, column: &str) -> Result<(String, String, bool)> {
    let mut stmt = ctx.tx.prepare(
        "SELECT id, title, marks_done FROM columns WHERE board_id = ?1 AND deleted_at IS NULL AND (id = ?2 OR title = ?2 COLLATE NOCASE) LIMIT 2",
    )?;
    let rows: Vec<(String, String, bool)> =
        stmt.query_map(params![board, column.trim()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    match rows.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(CoreError::NotFound(format!("Die Spalte „{column}“ gibt es auf diesem Board nicht."))),
        _ => Err(CoreError::Conflict(format!("„{column}“ passt auf mehrere Spalten. Bitte die Id nehmen."))),
    }
}

/// A place at the end of a column (or of the loose notes), or before a note.
fn place(ctx: &Ctx, board: &str, column: Option<&str>, before: Option<i64>, note: i64) -> Result<f64> {
    if let Some(b) = before.filter(|b| *b != note) {
        let next: Option<f64> = ctx
            .tx
            .query_row("SELECT pos FROM notes WHERE id = ?1 AND board_id = ?2 AND column_id IS ?3 AND deleted_at IS NULL", params![b, board, column], |r| r.get(0))
            .optional()?;
        let next = next.ok_or_else(|| CoreError::Invalid("Der Zettel aus before liegt nicht in dieser Spalte.".into()))?;
        let prev: Option<f64> = ctx.tx.query_row(
            "SELECT MAX(pos) FROM notes WHERE board_id = ?1 AND column_id IS ?2 AND deleted_at IS NULL AND pos < ?3 AND id <> ?4",
            params![board, column, next, note],
            |r| r.get(0),
        )?;
        return Ok(prev.map_or(next - 1.0, |p| (p + next) / 2.0));
    }
    Ok(ctx.tx.query_row(
        "SELECT COALESCE(MAX(pos), 0) + 1 FROM notes WHERE board_id = ?1 AND column_id IS ?2 AND deleted_at IS NULL AND id <> ?3",
        params![board, column, note],
        |r| r.get(0),
    )?)
}

/// Moves a note into the column for finished notes, or back to where it was.
pub(super) fn follow_done(ctx: &Ctx, note: i64, done: bool, done_column: &str) -> Result<()> {
    ctx.touch("notes", note)?;
    let (board, column, prev): (String, Option<String>, Option<String>) =
        ctx.tx.query_row("SELECT board_id, column_id, prev_column FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let inside = column.as_deref() == Some(done_column);
    let (target, remember): (Option<String>, Option<String>) = match (done, inside) {
        (true, true) | (false, false) => return Ok(()),
        (true, false) => (Some(done_column.to_owned()), Some(column.unwrap_or_default())),
        (false, true) => {
            let alive = |id: &str| -> Result<bool> {
                Ok(ctx.tx.query_row("SELECT EXISTS (SELECT 1 FROM columns WHERE id = ?1 AND board_id = ?2 AND deleted_at IS NULL)", [id, &board], |r| r.get(0))?)
            };
            let first = || -> Result<Option<String>> {
                Ok(ctx.tx.query_row(
                    "SELECT id FROM columns WHERE board_id = ?1 AND deleted_at IS NULL AND id <> ?2 ORDER BY x, id LIMIT 1",
                    [&board, done_column], |r| r.get(0)).optional()?)
            };
            let target = match prev.as_deref() {
                Some("") => None,
                Some(id) if alive(id)? => Some(id.to_owned()),
                _ => first()?,
            };
            (target, None)
        }
    };
    let pos = place(ctx, &board, target.as_deref(), None, note)?;
    ctx.tx.execute("UPDATE notes SET column_id = ?2, prev_column = ?3, pos = ?4 WHERE id = ?1", params![note, target, remember, pos])?;
    Ok(())
}

/// A note as the surfaces show it.
pub(super) fn view(ctx: &Ctx, id: i64) -> Result<Value> {
    let (mut note, body, child, assignee): (Value, String, Option<String>, Option<String>) = ctx.tx.prepare_cached("SELECT id, title, body, color, x, y, column_id, pos, done, due, child_board_id, updated_at, board_id, icon, cover_image_id, assignee_id, due_time, remind, MAX(updated_at, COALESCE((SELECT MAX(created_at) FROM comments WHERE note_id = COALESCE(notes.twin, notes.id) AND deleted_at IS NULL), '')) FROM notes WHERE id = ?1")?.query_row([id],
        |r| {
            let body: String = r.get(2)?;
            Ok((
                json!({"id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "body": body, "color": r.get::<_, String>(3)?,
                       "x": r.get::<_, f64>(4)?, "y": r.get::<_, f64>(5)?, "column_id": r.get::<_, Option<String>>(6)?,
                       "pos": r.get::<_, f64>(7)?, "done": r.get::<_, bool>(8)?, "due": r.get::<_, Option<String>>(9)?, "due_time": r.get::<_, Option<String>>(16)?, "remind": r.get::<_, Option<i64>>(17)?, "touched_at": r.get::<_, String>(18)?,
                       "updated_at": r.get::<_, String>(11)?, "board_id": r.get::<_, String>(12)?,
                       "icon": r.get::<_, Option<String>>(13)?, "cover": r.get::<_, Option<String>>(14)?}),
                body,
                r.get(10)?,
                r.get(15)?,
            ))
        },
    )?;
    note["checklist"] = util::checklist(&body).map_or(Value::Null, |(d, t)| json!({"done": d, "total": t}));
    note["child"] = match child {
        // No access or in the trash: say that there is a board, not which.
        Some(c) if ctx.role(&c).is_err() => json!({"accessible": false}),
        Some(c) => {
            let (title, done, total): (String, i64, i64) = ctx.tx.prepare_cached("SELECT b.title, (SELECT COUNT(*) FROM notes WHERE board_id = b.id AND deleted_at IS NULL AND done),
                        (SELECT COUNT(*) FROM notes WHERE board_id = b.id AND deleted_at IS NULL) FROM boards b WHERE b.id = ?1")?.query_row([&c],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            let mut stmt = ctx.tx.prepare_cached(
                "SELECT (SELECT COUNT(*) FROM notes n WHERE n.column_id = c.id AND n.deleted_at IS NULL AND n.archived_at IS NULL) FROM columns c
                 WHERE c.board_id = ?1 AND c.deleted_at IS NULL ORDER BY c.x, c.id LIMIT 4",
            )?;
            let counts: Vec<i64> = stmt.query_map([&c], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            json!({"accessible": true, "id": c, "title": title, "done": done, "total": total, "columns": counts})
        }
        None => Value::Null,
    };
    note["links"] = json!(super::links::of_note(ctx, id)?);
    note["comments"] = json!(talk::count(ctx, id)?);
    note["files"] = json!(draw::file_count(ctx, id)?);
    many::extras(ctx, id, &mut note)?;
    let (own, twin): (String, bool) = ctx.tx.prepare_cached("SELECT fields, twin IS NOT NULL FROM notes WHERE id = ?1")?.query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    note["fields"] = fields::of_note(ctx, note["board_id"].as_str().unwrap_or_default(), &own)?;
    note["also"] = if twin { json!(twins::others(ctx, id)?) } else { json!([]) };
    workshop::show(ctx, id, &mut note)?;
    note["assignee"] = match assignee {
        Some(a) => ctx.tx.prepare_cached("SELECT id, name, kind FROM accounts WHERE id = ?1")?.query_row([a], |r| Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?})))?,
        None => Value::Null,
    };
    Ok(note)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteArgs {
    /// Nummer des Zettels
    pub note: i64,
}

pub fn get(ctx: &Ctx, a: NoteArgs) -> Result<Value> {
    let board = board_of(ctx, a.note, Role::Read)?;
    let mut note = view(ctx, a.note)?;
    note["body_html"] = json!(util::markdown(note["body"].as_str().unwrap_or_default()));
    note["file_list"] = json!(draw::files_of(ctx, a.note)?);
    note["comment_list"] = json!(talk::of_note(ctx, a.note)?);
    note["history"] = json!(boards::history_rows(ctx, &board, Some(a.note), 20)?);
    Ok(note)
}

pub(crate) fn insert(ctx: &Ctx, board: &str, title: &str, body: &str, color: &str) -> Result<i64> {
    let title = util::check_text(title, "Der Titel", 200)?;
    // Loose notes fan out a little, so a new one does not cover the last.
    let n: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM notes WHERE board_id = ?1", [board], |r| r.get(0))?;
    let offset = (n % 8) as f64 * 28.0;
    let now = util::now();
    ctx.tx.execute(
        "INSERT INTO notes (board_id, title, body, color, x, y, pos, created_at, updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",
        params![board, title, body, color, 40.0 + offset, 40.0 + offset, place(ctx, board, None, None, 0)?, now],
    )?;
    let id = ctx.tx.last_insert_rowid();
    ctx.created("notes", id);
    Ok(id)
}

/// A note that was just made shows a board, at its place if one is given.
pub(super) fn stand_for(ctx: &Ctx, note: i64, child: &str, x: Option<f64>, y: Option<f64>) -> Result<()> {
    let (x, y) = (x.map(util::check_coord).transpose()?, y.map(util::check_coord).transpose()?);
    ctx.tx.execute("UPDATE notes SET child_board_id = ?2, x = COALESCE(?3, x), y = COALESCE(?4, y) WHERE id = ?1", params![note, child, x, y])?;
    Ok(())
}

/// For texts from elsewhere, which nobody can shorten first.
pub(super) fn cut_body(body: &str) -> String {
    let mut end = body.len().min(MAX_BODY);
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    body[..end].to_owned()
}

pub(super) fn check_body(body: &str) -> Result<()> {
    if body.len() > MAX_BODY {
        return Err(CoreError::Invalid("Der Text ist zu lang.".into()));
    }
    Ok(())
}

pub(super) fn check_color(color: &str) -> Result<()> {
    if COLORS.contains(&color) {
        Ok(())
    } else {
        Err(CoreError::Invalid(format!("Als Farbe gibt es {}.", COLORS.join(", "))))
    }
}

pub(super) fn check_icon(icon: Option<&str>) -> Result<()> {
    match icon {
        Some(i) if !ICONS.iter().any(|(name, _)| *name == i) => Err(CoreError::Invalid(format!("Das Icon „{i}“ gibt es nicht. Alle Namen zeigt icon_list."))),
        _ => Ok(()),
    }
}

pub fn icon_list(_: &Ctx, _: super::Nothing) -> Result<Value> {
    Ok(json!({"icons": ICONS.iter().map(|(name, label)| json!({"name": name, "label": label})).collect::<Vec<_>>()}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    pub board: String,
    pub title: String,
    /// Markdown
    pub body: Option<String>,
    pub color: Option<String>,
    pub column: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    /// JJJJ-MM-TT, auch mit Uhrzeit: 2027-01-08T15:30
    pub due: Option<String>,
    /// Erinnerung so viele Minuten vor der Uhrzeit, -1: keine. Ohne Angabe zum Zeitpunkt
    pub remind: Option<i64>,
    /// Name aus icon_list
    pub icon: Option<String>,
    /// Wer zuständig ist: Id, Name, E-Mail-Adresse oder „ich“
    pub assignee: Option<String>,
    /// Wer mithilft: Ids, Namen, E-Mail-Adressen oder „ich“
    pub helpers: Option<Vec<String>>,
    /// Schlagworte
    pub tags: Option<Vec<String>>,
    /// Kommt nach dem Erledigen wieder: day, weekday, week, month oder year, auch „2 week“. Braucht due
    pub repeat: Option<String>,
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    let body = a.body.unwrap_or_default();
    check_body(&body)?;
    let color = a.color.unwrap_or_else(|| "yellow".into());
    check_color(&color)?;
    let covert = workshop::is_covert(ctx, &board)?;
    if covert && (a.due.is_some() || a.icon.is_some() || a.assignee.is_some() || a.helpers.is_some() || a.tags.is_some() || a.repeat.is_some()) {
        return Err(CoreError::Invalid("Solange hier verdeckt geschrieben wird, hat ein neuer Zettel nur Titel, Text und Farbe.".into()));
    }
    let id = if covert { workshop::lay(ctx, &board, &a.title, &body, &color)? } else { insert(ctx, &board, &a.title, &body, &color)? };
    if let Some(due) = a.due.as_deref().filter(|d| !d.is_empty()) {
        when::set(ctx, id, &when::Wish { due: Some(due), remind: a.remind, ..Default::default() })?;
    }
    if let Some(icon) = a.icon.as_deref().map(str::trim).filter(|i| !i.is_empty()) {
        check_icon(Some(icon))?;
        ctx.tx.execute("UPDATE notes SET icon = ?2 WHERE id = ?1", params![id, icon])?;
    }
    if let Some(who) = &a.assignee {
        talk::assign(ctx, &board, id, who)?;
    }
    if let Some(who) = &a.helpers {
        talk::set_helpers(ctx, &board, id, who)?;
    }
    if let Some(tags) = &a.tags {
        many::set_tags(ctx, &board, id, tags)?;
    }
    if let Some(rule) = &a.repeat {
        many::set_repeat(ctx, id, rule)?;
    }
    if !covert {
        talk::tell_mentioned(ctx, &board, id, "", &body)?;
    }
    if let Some(column) = &a.column {
        to_column(ctx, &board, id, column, None)?;
    } else if let (Some(x), Some(y)) = (a.x, a.y) {
        ctx.tx.execute("UPDATE notes SET x = ?2, y = ?3 WHERE id = ?1", params![id, util::check_coord(x)?, util::check_coord(y)?])?;
    }
    ctx.change(&board, Some(id), if covert { "Verdeckten Zettel angelegt".into() } else { format!("Zettel „{}“ angelegt", a.title.trim()) });
    Ok(json!({"id": id, "board_id": board}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OneOfMany {
    pub title: String,
    /// Markdown
    #[serde(default)]
    pub body: String,
    /// Schlagworte
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateManyArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Höchstens 100
    pub notes: Vec<OneOfMany>,
    pub color: Option<String>,
    /// Spalte, Id oder Titel
    pub column: Option<String>,
    /// Statt einer Spalte ein Bereich, Id oder Titel
    pub area: Option<String>,
}

/// Several at once: one step in the history, one step back.
pub fn create_many(ctx: &Ctx, a: CreateManyArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    if a.notes.is_empty() || a.notes.len() > 100 {
        return Err(CoreError::Invalid("Möglich sind 1 bis 100 Zettel auf einmal.".into()));
    }
    let color = a.color.unwrap_or_else(|| "yellow".into());
    check_color(&color)?;
    let column = a.column.as_deref().map(|c| find_column(ctx, &board, c).map(|c| c.0)).transpose()?;
    let area = a.area.as_deref().map(|z| super::entries::find_area(ctx, &board, z)).transpose()?;
    // Loose ones lie in rows below what is there.
    let below: f64 = ctx.tx.query_row("SELECT COALESCE(MAX(y) + 190, 60) FROM notes WHERE board_id = ?1 AND column_id IS NULL AND deleted_at IS NULL AND archived_at IS NULL", [&board], |r| r.get(0))?;
    // Beside the columns, if there are any.
    let left: f64 = match boards::arrangement(ctx.tx, &board)?.as_str() {
        "mixed" => ctx.tx.query_row("SELECT COALESCE(MAX(x) + 310, 60) FROM columns WHERE board_id = ?1 AND deleted_at IS NULL", [&board], |r| r.get(0))?,
        _ => 60.0,
    };
    let covert = workshop::is_covert(ctx, &board)?;
    let mut made = Vec::new();
    for (i, n) in a.notes.iter().enumerate() {
        check_body(&n.body)?;
        let id = if covert { workshop::lay(ctx, &board, &n.title, &n.body, &color)? } else { insert(ctx, &board, &n.title, &n.body, &color)? };
        if !n.tags.is_empty() && !covert {
            many::set_tags(ctx, &board, id, &n.tags)?;
        }
        ctx.tx.execute("UPDATE notes SET x = ?2, y = ?3 WHERE id = ?1", params![id, left + (i % 4) as f64 * 256.0, util::check_coord(below + (i / 4) as f64 * 170.0)?])?;
        super::entries::land(ctx, &board, id, column.as_deref(), area.as_deref())?;
        if !covert {
            talk::tell_mentioned(ctx, &board, id, "", &n.body)?;
        }
        made.push(id);
    }
    ctx.change(&board, made.first().copied().filter(|_| made.len() == 1), if made.len() == 1 && !covert { format!("Zettel „{}“ angelegt", a.notes[0].title.trim()) } else { format!("{} Zettel angelegt", made.len()) });
    Ok(json!({"notes": made}))
}

#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct UpdateArgs {
    /// Nummer des Zettels
    pub note: i64,
    pub title: Option<String>,
    /// Markdown
    pub body: Option<String>,
    /// Der Text, von dem die Änderung ausgeht. Steht dort inzwischen ein
    /// anderer, wird nichts geändert und es kommt conflict zurück
    pub expected_body: Option<String>,
    pub color: Option<String>,
    /// JJJJ-MM-TT, auch mit Uhrzeit: 2027-01-08T15:30. Ein Tag allein lässt die Uhrzeit, leer nimmt beides weg
    pub due: Option<String>,
    /// Uhrzeit dazu, HH:MM in der Zeitzone des Servers. Leer nimmt sie weg
    pub time: Option<String>,
    /// Erinnerung so viele Minuten vor der Uhrzeit, 0 zum Zeitpunkt, -1 keine
    pub remind: Option<i64>,
    /// Name aus icon_list, leer nimmt das Icon weg
    pub icon: Option<String>,
    /// Id eines Bildes dieses Zettels, leer nimmt das Titelbild weg
    pub cover: Option<String>,
    /// Wer zuständig ist: Id, Name, E-Mail-Adresse oder „ich“. Leer: niemand
    pub assignee: Option<String>,
    /// Alle, die mithelfen, ersetzt die bisherigen: Ids, Namen, E-Mail-Adressen oder „ich“
    pub helpers: Option<Vec<String>>,
    /// Alle Schlagworte, ersetzt die bisherigen
    pub tags: Option<Vec<String>>,
    /// Kommt nach dem Erledigen wieder: day, weekday, week, month oder year, auch „2 week“. Leer: nicht
    pub repeat: Option<String>,
}

pub fn update(ctx: &Ctx, a: UpdateArgs) -> Result<Value> {
    let board = board_at(ctx, a.note, Role::Edit)?;
    if workshop::author(ctx, a.note)?.is_some() {
        return workshop::write(ctx, &board, &a);
    }
    ctx.touch("notes", a.note)?;
    let mut parts = Vec::new();
    if let Some(t) = &a.title {
        ctx.tx.execute("UPDATE notes SET title = ?2 WHERE id = ?1", params![a.note, util::check_text(t, "Der Titel", 200)?])?;
        parts.push("Titel");
    }
    if let Some(b) = &a.body {
        check_body(b)?;
        let now: String = ctx.tx.query_row("SELECT body FROM notes WHERE id = ?1", [a.note], |r| r.get(0))?;
        if a.expected_body.as_ref().is_some_and(|expected| now != *expected && now != *b) {
            return Err(CoreError::Conflict("Der Text wurde inzwischen von jemand anderem geändert.".into()));
        }
        ctx.tx.execute("UPDATE notes SET body = ?2 WHERE id = ?1", params![a.note, b])?;
        talk::tell_mentioned(ctx, &board, a.note, &now, b)?;
        parts.push("Text");
    }
    if let Some(c) = &a.color {
        check_color(c)?;
        ctx.tx.execute("UPDATE notes SET color = ?2 WHERE id = ?1", params![a.note, c])?;
        parts.push("Farbe");
    }
    if a.due.is_some() || a.time.is_some() || a.remind.is_some() {
        parts.extend(when::set(ctx, a.note, &when::Wish { due: a.due.as_deref(), time: a.time.as_deref(), remind: a.remind })?);
    }
    if let Some(rule) = &a.repeat {
        many::set_repeat(ctx, a.note, rule)?;
        parts.push("Wiederholung");
    }
    if let Some(tags) = &a.tags {
        many::set_tags(ctx, &board, a.note, tags)?;
        parts.push("Schlagworte");
    }
    if let Some(i) = &a.icon {
        let icon = Some(i.trim()).filter(|i| !i.is_empty());
        check_icon(icon)?;
        ctx.tx.execute("UPDATE notes SET icon = ?2 WHERE id = ?1", params![a.note, icon])?;
        parts.push("Icon");
    }
    if let Some(c) = &a.cover {
        let cover = Some(c.trim()).filter(|c| !c.is_empty());
        if let Some(c) = cover {
            let own: bool = ctx.tx.query_row("SELECT EXISTS (SELECT 1 FROM images WHERE id = ?1 AND note_id = ?2)", params![c, twins::root(ctx, a.note)?], |r| r.get(0))?;
            if !own {
                return Err(CoreError::Invalid("Dieses Bild gehört nicht zu diesem Zettel.".into()));
            }
        }
        ctx.tx.execute("UPDATE notes SET cover_image_id = ?2 WHERE id = ?1", params![a.note, cover])?;
        parts.push("Titelbild");
    }
    if let Some(who) = &a.assignee
        && talk::assign(ctx, &board, a.note, who)? {
            parts.push("Zuständig");
        }
    if let Some(who) = &a.helpers
        && talk::set_helpers(ctx, &board, a.note, who)? {
            parts.push("Helfer");
        }
    if !parts.is_empty() {
        ctx.tx.execute("UPDATE notes SET updated_at = ?2 WHERE id = ?1", params![a.note, util::now()])?;
        ctx.change(&board, Some(a.note), format!("„{}“ geändert: {}", title_of(ctx, a.note)?, parts.join(", ")));
    }
    Ok(json!({"ok": true}))
}

/// Puts a note into a column. On a board with a column for finished notes
/// the place decides whether the note is done.
pub(crate) fn to_column(ctx: &Ctx, board: &str, note: i64, column: &str, before: Option<i64>) -> Result<String> {
    if boards::arrangement(ctx.tx, board)? == "free" {
        return Err(CoreError::Invalid("Dieses Board hat keine Spalten.".into()));
    }
    let (id, title, marks_done) = find_column(ctx, board, column)?;
    let old: Option<String> = ctx.tx.query_row("SELECT column_id FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    let pos = place(ctx, board, Some(&id), before, note)?;
    if boards::done_column(ctx.tx, board)?.is_some() {
        // Inside its column a note only changes the order.
        let remember = if marks_done && old.as_deref() != Some(id.as_str()) { Some(old.unwrap_or_default()) } else { None };
        ctx.tx.execute(
            "UPDATE notes SET column_id = ?2, pos = ?3, done = ?4, prev_column = CASE WHEN column_id IS ?2 THEN prev_column ELSE ?5 END WHERE id = ?1",
            params![note, id, pos, marks_done, remember],
        )?;
    } else {
        ctx.tx.execute("UPDATE notes SET column_id = ?2, pos = ?3 WHERE id = ?1", params![note, id, pos])?;
    }
    Ok(title)
}

fn to_surface(ctx: &Ctx, board: &str, note: i64, x: Option<f64>, y: Option<f64>) -> Result<()> {
    let done = boards::done_column(ctx.tx, board)?;
    let free = boards::arrangement(ctx.tx, board)? == "free";
    let old: Option<String> = ctx.tx.query_row("SELECT column_id FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    let left_done = !free && old.is_some() && old == done;
    let pos = place(ctx, board, None, None, note)?;
    ctx.tx.execute(
        "UPDATE notes SET column_id = NULL, prev_column = NULL, pos = ?2, x = COALESCE(?3, x), y = COALESCE(?4, y),
         done = CASE WHEN ?5 THEN 0 ELSE done END WHERE id = ?1",
        params![note, pos, x.map(util::check_coord).transpose()?, y.map(util::check_coord).transpose()?, left_done],
    )?;
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// Id oder Titel der Spalte
    pub column: Option<String>,
    /// Nummer des Zettels, vor dem er liegen soll
    pub before: Option<i64>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    /// Anderes Board (Id oder Titel)
    pub board: Option<String>,
}

/// A note that lies face down is moved and thrown away only by its author.
pub(super) fn own_if_covered(ctx: &Ctx, note: i64) -> Result<()> {
    if workshop::author(ctx, note)?.is_some_and(|w| w != ctx.who.id) { Err(workshop::covered()) } else { Ok(()) }
}

pub fn mv(ctx: &Ctx, a: MoveArgs) -> Result<Value> {
    let source = board_at(ctx, a.note, Role::Edit)?;
    own_if_covered(ctx, a.note)?;
    ctx.touch("notes", a.note)?;
    let title = title_of(ctx, a.note)?;
    let was: bool = ctx.tx.query_row("SELECT done FROM notes WHERE id = ?1", [a.note], |r| r.get(0))?;
    let mut board = source.clone();
    if let Some(other) = &a.board {
        let target = boards::find(ctx, other)?;
        ctx.need(&target, Role::Edit)?;
        if target != source {
            if workshop::author(ctx, a.note)?.is_some() {
                return Err(workshop::covered());
            }
            if twins::there(ctx, a.note, &target)? {
                return Err(CoreError::Conflict("Der Zettel hängt schon auf diesem Board.".into()));
            }
            let child: Option<String> = ctx.tx.query_row("SELECT child_board_id FROM notes WHERE id = ?1", [a.note], |r| r.get(0))?;
            if child.as_deref() == Some(target.as_str()) {
                return Err(CoreError::Invalid("Ein Zettel kann nicht auf dem Board liegen, auf das er zeigt.".into()));
            }
            ctx.tx.execute("UPDATE notes SET board_id = ?2, column_id = NULL, prev_column = NULL WHERE id = ?1", params![a.note, target])?;
            fields::carry(ctx, a.note, &source, &target)?;
            ctx.tx.execute("UPDATE boards SET version = version + 1 WHERE id = ?1", [&target])?;
            ctx.moved.borrow_mut().push(target.clone());
            board = target;
        }
    }
    let summary = if let Some(column) = &a.column {
        let name = to_column(ctx, &board, a.note, column, a.before)?;
        format!("„{title}“ nach „{name}“ verschoben")
    } else if a.x.is_some() || a.y.is_some() || board != source {
        to_surface(ctx, &board, a.note, a.x, a.y)?;
        if board != source {
            // A finished note stays visible in the right column over there.
            let is_done: bool = ctx.tx.query_row("SELECT done FROM notes WHERE id = ?1", [a.note], |r| r.get(0))?;
            if let Some(done) = boards::done_column(ctx.tx, &board)?.filter(|_| is_done) {
                follow_done(ctx, a.note, true, &done)?;
            }
        }
        format!("„{title}“ verschoben")
    } else {
        return Err(CoreError::Invalid("Nenne column, x und y oder board.".into()));
    };
    many::finished(ctx, a.note, was)?;
    ctx.tx.execute("UPDATE notes SET updated_at = ?2 WHERE id = ?1", params![a.note, util::now()])?;
    let summary = if board == source {
        summary
    } else {
        let name: String = ctx.tx.query_row("SELECT title FROM boards WHERE id = ?1", [&board], |r| r.get(0))?;
        format!("{summary}, auf Board „{name}“")
    };
    ctx.change(&source, Some(a.note), summary);
    view(ctx, a.note)
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DoneArgs {
    /// Nummer des Zettels
    pub note: i64,
    #[serde(default = "yes")]
    pub done: bool,
}

pub fn done(ctx: &Ctx, a: DoneArgs) -> Result<Value> {
    let board = board_of(ctx, a.note, Role::Edit)?;
    let was: bool = ctx.tx.query_row("SELECT done FROM notes WHERE id = ?1", [a.note], |r| r.get(0))?;
    if was != a.done {
        ctx.touch("notes", a.note)?;
        ctx.tx.execute("UPDATE notes SET done = ?2, updated_at = ?3 WHERE id = ?1", params![a.note, a.done, util::now()])?;
        if boards::arrangement(ctx.tx, &board)? != "free"
            && let Some(column) = boards::done_column(ctx.tx, &board)? {
                follow_done(ctx, a.note, a.done, &column)?;
            }
        many::finished(ctx, a.note, was)?;
        let title = title_of(ctx, a.note)?;
        ctx.change(&board, Some(a.note), if a.done { format!("„{title}“ erledigt") } else { format!("„{title}“ wieder geöffnet") });
    }
    view(ctx, a.note)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ToBoardArgs {
    /// Nummer des Zettels
    pub note: i64,
    pub arrangement: Option<Arrangement>,
    pub columns: Option<Vec<String>>,
}

pub fn to_board(ctx: &Ctx, a: ToBoardArgs) -> Result<Value> {
    let parent = board_of(ctx, a.note, Role::Edit)?;
    let child: Option<String> = ctx.tx.query_row("SELECT child_board_id FROM notes WHERE id = ?1", [a.note], |r| r.get(0))?;
    if child.is_some() {
        return Err(CoreError::Conflict("Dieser Zettel zeigt schon auf ein Board.".into()));
    }
    let title: String = title_of(ctx, a.note)?.chars().take(120).collect();
    let arrangement = a.arrangement.unwrap_or(Arrangement::Mixed);
    let columns = boards::default_columns(a.columns, arrangement, ctx.who.lang)?;
    let (id, ids) = boards::insert(ctx.tx, ctx.who, &title, arrangement.as_str(), &columns)?;
    ctx.created("boards", id.clone());
    for c in ids {
        ctx.created("columns", c);
    }
    boards::copy_members(ctx, &parent, &id)?;
    ctx.touch("notes", a.note)?;
    ctx.tx.execute("UPDATE notes SET child_board_id = ?2, updated_at = ?3 WHERE id = ?1", params![a.note, id, util::now()])?;
    ctx.change(&parent, Some(a.note), format!("Aus „{title}“ ein Board gemacht"));
    Ok(json!({"id": id, "note": a.note}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// Board (Id oder Titel); ohne Angabe wird der Verweis gelöst
    pub board: Option<String>,
}

pub fn link_board(ctx: &Ctx, a: LinkArgs) -> Result<Value> {
    let parent = board_of(ctx, a.note, Role::Edit)?;
    let target = a.board.as_deref().map(|b| boards::find(ctx, b)).transpose()?;
    if target.as_deref() == Some(parent.as_str()) {
        return Err(CoreError::Invalid("Ein Zettel kann nicht auf sein eigenes Board zeigen.".into()));
    }
    if let Some(t) = &target && twins::there(ctx, a.note, t)? {
        return Err(CoreError::Invalid("Ein Zettel kann nicht auf ein Board zeigen, auf dem er selbst hängt.".into()));
    }
    ctx.touch("notes", a.note)?;
    ctx.tx.execute("UPDATE notes SET child_board_id = ?2, updated_at = ?3 WHERE id = ?1", params![a.note, target, util::now()])?;
    let title = title_of(ctx, a.note)?;
    ctx.change(&parent, Some(a.note), if target.is_some() { format!("„{title}“ mit einem Board verknüpft") } else { format!("Verweis von „{title}“ gelöst") });
    view(ctx, a.note)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// true: Ist der Zettel ein Board, kommt es mit seinen Unterboards in den Papierkorb
    #[serde(default)]
    pub with_board: bool,
}

pub fn delete(ctx: &Ctx, a: DeleteArgs) -> Result<Value> {
    let board = board_at(ctx, a.note, Role::Edit)?;
    own_if_covered(ctx, a.note)?;
    let gone = remove(ctx, a.note, a.with_board, &util::now())?;
    ctx.change(&board, Some(a.note), format!("„{}“ gelöscht{}", title_of(ctx, a.note)?, if gone.boards > 0 { ", mit Board" } else { "" }));
    Ok(json!({"ok": true, "board_id": board, "boards": gone.boards, "left": gone.left}))
}

pub(super) struct Gone {
    /// So many boards went into the trash
    pub boards: usize,
    /// The board behind the note, if it has no place any more
    pub left: Value,
}

pub(super) fn remove(ctx: &Ctx, note: i64, with_board: bool, at: &str) -> Result<Gone> {
    let child: Option<String> = ctx.tx.query_row("SELECT child_board_id FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    ctx.touch("notes", note)?;
    ctx.tx.execute("UPDATE notes SET deleted_at = ?2 WHERE id = ?1", params![note, at])?;
    let mut out = Gone { boards: 0, left: Value::Null };
    // Without access nobody learns anything about it. Another note that
    // stands for it keeps it where it is.
    let Some((c, role)) = child.and_then(|c| ctx.role(&c).ok().map(|r| (c, r))) else { return Ok(out) };
    if boards::has_a_place(ctx, &c)? {
        return Ok(out);
    }
    if !with_board {
        let title: String = ctx.tx.query_row("SELECT title FROM boards WHERE id = ?1", [&c], |r| r.get(0))?;
        out.left = json!({"id": c, "title": title});
        return Ok(out);
    }
    if role < Role::Manage {
        return Err(CoreError::Invalid("Das Board hinter dem Zettel verwaltet jemand anderes. Lösche nur den Zettel.".into()));
    }
    out.boards = boards::to_trash(ctx, &c, at)?;
    Ok(out)
}

// ---- images

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImageArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// Beschreibung oder Dateiname
    pub name: String,
    pub content_base64: String,
    /// true: als Titelbild oben auf den Zettel statt in den Text
    #[serde(default)]
    pub cover: bool,
}

/// The type comes from the content, never from the caller.
pub(super) fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

/// Writes an image down, at the end of the text or as the cover.
fn put_image(ctx: &Ctx, note: i64, name: &str, mime: &str, bytes: &[u8], cover: bool) -> Result<(String, String)> {
    let name: String = util::check_text(name, "Der Name", 200)?.chars().filter(|c| !"[]()<>\n\r".contains(*c)).collect();
    let id = util::new_id();
    ctx.touch("notes", note)?;
    ctx.tx.execute("INSERT INTO images (id, note_id, name, mime, bytes, created_at) VALUES (?1,?2,?3,?4,?5,?6)", params![id, twins::root(ctx, note)?, name, mime, bytes, util::now()])?;
    if cover {
        ctx.tx.execute("UPDATE notes SET cover_image_id = ?2, updated_at = ?3 WHERE id = ?1", params![note, id, util::now()])?;
    } else {
        ctx.tx.execute("UPDATE notes SET body = TRIM(body || char(10,10) || ?2, char(10)), updated_at = ?3 WHERE id = ?1", params![note, format!("![{name}](/bilder/{id})"), util::now()])?;
    }
    Ok((id, name))
}

pub(super) fn hang_image(ctx: &Ctx, note: i64, name: &str, bytes: &[u8]) -> Result<()> {
    let Some(mime) = image_type(bytes) else { return Ok(()) };
    let name: String = name.chars().take(200).collect();
    put_image(ctx, note, &name, mime, bytes, false).map(|_| ())
}

pub fn image_add(ctx: &Ctx, a: ImageArgs) -> Result<Value> {
    let board = board_of(ctx, a.note, Role::Edit)?;
    if a.content_base64.len() > MAX_IMAGE / 3 * 4 + 4 {
        return Err(CoreError::Invalid("Das Bild ist größer als 8 MB.".into()));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(a.content_base64.trim())
        .map_err(|_| CoreError::Invalid("Der Inhalt ist kein gültiges Base64.".into()))?;
    let mime = image_type(&bytes).ok_or_else(|| CoreError::Invalid("Das Bild muss PNG, JPEG, GIF oder WebP sein.".into()))?;
    let (id, _) = put_image(ctx, a.note, &a.name, mime, &bytes, a.cover)?;
    let title = title_of(ctx, a.note)?;
    ctx.change(&board, Some(a.note), if a.cover { format!("„{title}“ hat ein neues Titelbild") } else { format!("Bild an „{title}“ gehängt") });
    Ok(json!({"id": id, "url": format!("/bilder/{id}")}))
}

pub(crate) fn image(ctx: &Ctx, id: &str) -> Result<(String, Vec<u8>)> {
    let missing = || CoreError::NotFound("Dieses Bild gibt es nicht.".into());
    let row: Option<(i64, String, Vec<u8>)> =
        ctx.tx.query_row("SELECT note_id, mime, bytes FROM images WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let (note, mime, bytes) = row.ok_or_else(missing)?;
    board_of(ctx, twins::reach(ctx, note, Role::Read)?, Role::Read).map_err(|_| missing())?;
    Ok((mime, bytes))
}

// ---- search

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchArgs {
    pub query: String,
}

pub fn search(ctx: &Ctx, a: SearchArgs) -> Result<Value> {
    let q = util::check_text(&a.query, "Der Suchtext", 200)?;
    // „#Garten“ means the tag and nothing else.
    let tag = q.strip_prefix('#').map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
    let like = util::like(tag.as_deref().unwrap_or(&q));
    let mut stmt = ctx.tx.prepare(
        concat!("SELECT n.id, n.title, n.done, b.id, b.title, n.archived_at IS NOT NULL FROM notes n JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL
         JOIN access m ON m.board_id = b.id AND m.account_id = ?1
         WHERE n.deleted_at IS NULL AND ", twins::once!("?1"), " AND (EXISTS (SELECT 1 FROM json_each(n.tags) t WHERE t.value LIKE ?2 ESCAPE '\\') OR (NOT ?3 AND (n.title LIKE ?2 ESCAPE '\\' OR n.body LIKE ?2 ESCAPE '\\')))
         ORDER BY n.done, n.title LIKE ?2 ESCAPE '\\' DESC, n.updated_at DESC LIMIT 30"),
    )?;
    let notes: Vec<Value> = stmt
        .query_map(params![ctx.who.id, like, tag.is_some()], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "done": r.get::<_, bool>(2)?,
                      "board_id": r.get::<_, String>(3)?, "board": r.get::<_, String>(4)?, "archived": r.get::<_, bool>(5)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = ctx.tx.prepare(
        "SELECT b.id, b.title FROM boards b JOIN access m ON m.board_id = b.id AND m.account_id = ?1
         WHERE b.deleted_at IS NULL AND b.title LIKE ?2 ESCAPE '\\' ORDER BY b.title LIMIT 10",
    )?;
    let boards: Vec<Value> = stmt
        .query_map(params![ctx.who.id, if tag.is_some() { String::new() } else { like }], |r| Ok(json!({"id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?})))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"boards": boards, "notes": notes}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DueArgs {
    /// JJJJ-MM-TT
    pub until: Option<String>,
}

pub fn due_list(ctx: &Ctx, a: DueArgs) -> Result<Value> {
    let until = match &a.until {
        Some(d) => util::check_date(d)?,
        None => util::now().chars().take(10).collect(),
    };
    let mut stmt = ctx.tx.prepare(
        concat!("SELECT n.id, n.title, n.due, b.id, b.title, n.due_time FROM notes n JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL
         JOIN access m ON m.board_id = b.id AND m.account_id = ?1
         WHERE n.deleted_at IS NULL AND ", twins::once!("?1"), " AND NOT n.done AND n.due <= ?2 ORDER BY n.due, n.due_time, n.id"),
    )?;
    let notes: Vec<Value> = stmt
        .query_map(params![ctx.who.id, until], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "due": r.get::<_, String>(2)?, "due_time": r.get::<_, Option<String>>(5)?,
                      "board_id": r.get::<_, String>(3)?, "board": r.get::<_, String>(4)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"until": until, "notes": notes}))
}
