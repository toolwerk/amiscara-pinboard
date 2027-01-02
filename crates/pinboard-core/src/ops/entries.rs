//! Contributions from people without an account. They come in through an
//! address, wait, and hang on the board once somebody has taken them.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::boards::{self, BoardArgs};
use super::notes;
use crate::auth::{self, Channel};
use crate::ctx::{Ctx, Event, Role, nudge};
use crate::error::{CoreError, Result};
use crate::{Core, util};

const MAX_LINKS: i64 = 20;
const MAX_DAYS: i64 = 3650;
/// Of one contribution, in characters
pub const MAX_TEXT: usize = 1000;
/// So many may wait on one link, and so many come in within a minute. An
/// event with a full hall stays below, a script does not.
const MAX_WAITING: i64 = 500;
const MAX_MINUTE: i64 = 60;
/// At most in one step
const MAX_AT_ONCE: usize = 200;

fn path(token: &str) -> String {
    format!("/mitmachen/{token}")
}

// ---- the addresses

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkCreateArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Überschrift der Seite, zum Beispiel „Was wünscht ihr euch fürs Fest?“
    pub title: String,
    /// Ein paar Sätze darunter
    pub intro: Option<String>,
    /// Gilt so viele Tage, 0: ohne Ende. Vorgabe 30
    pub days: Option<i64>,
    /// Ein Feld für den Namen, das leer bleiben darf. Vorgabe true
    pub ask_name: Option<bool>,
    /// Wer den Link hat, darf das Board auch ansehen
    #[serde(default)]
    pub show_board: bool,
    /// Spalte, in die Freigegebenes kommt, Id oder Titel
    pub column: Option<String>,
    /// Statt einer Spalte ein Bereich, Id oder Titel
    pub area: Option<String>,
    /// Farbe der Zettel: yellow, blue, green, pink, white
    pub color: Option<String>,
}

pub(super) fn find_area(ctx: &Ctx, board: &str, name: &str) -> Result<String> {
    let mut stmt = ctx.tx.prepare("SELECT id FROM areas WHERE board_id = ?1 AND deleted_at IS NULL AND (id = ?2 OR title = ?2 COLLATE NOCASE) LIMIT 2")?;
    let ids: Vec<String> = stmt.query_map([board, name.trim()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    match ids.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(CoreError::NotFound(format!("Den Bereich „{}“ gibt es auf diesem Board nicht.", name.trim()))),
        _ => Err(CoreError::Invalid(format!("Mehrere Bereiche heißen „{}“. Nimm die Id.", name.trim()))),
    }
}

pub fn link_create(ctx: &Ctx, a: LinkCreateArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    let days = a.days.unwrap_or(30);
    if !(0..=MAX_DAYS).contains(&days) {
        return Err(CoreError::Invalid(format!("Möglich sind 0 bis {MAX_DAYS} Tage.")));
    }
    let there: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM entry_links WHERE board_id = ?1", [&board], |r| r.get(0))?;
    if there >= MAX_LINKS {
        return Err(CoreError::Invalid(format!("Ein Board hat höchstens {MAX_LINKS} Mitmach-Links. Lösch zuerst einen alten.")));
    }
    let given = |v: &Option<String>| v.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned);
    let (column, area) = (given(&a.column), given(&a.area));
    if column.is_some() && area.is_some() {
        return Err(CoreError::Invalid("Entweder eine Spalte oder ein Bereich, nicht beides.".into()));
    }
    let column = column.map(|c| notes::find_column(ctx, &board, &c).map(|c| c.0)).transpose()?;
    let area = area.map(|x| find_area(ctx, &board, &x)).transpose()?;
    let color = a.color.unwrap_or_else(|| "yellow".into());
    notes::check_color(&color)?;
    let intro = a.intro.unwrap_or_default().trim().to_owned();
    if intro.chars().count() > 600 {
        return Err(CoreError::Invalid("Der Text darunter hat höchstens 600 Zeichen.".into()));
    }
    let (id, token, title) = (util::new_id(), util::random_secret()?, util::check_text(&a.title, "Die Überschrift", 120)?);
    let ends = (days > 0).then(|| util::unix_now() + days * 24 * 3600);
    ctx.tx.execute(
        "INSERT INTO entry_links (id, board_id, account_id, title, intro, token_hash, sealed, ask_name, show_board, column_id, area_id, color, created_at, expires_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
        params![id, board, ctx.who.id, title, intro, util::sha256_hex(&token), ctx.vault()?.close(&token)?, a.ask_name.unwrap_or(true), a.show_board, column, area, color, util::now(), ends])?;
    ctx.change_final(&board, None, format!("Mitmach-Link „{title}“ angelegt"));
    Ok(json!({"id": id, "path": path(&token)}))
}

pub fn link_list(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    let mut stmt = ctx.tx.prepare(
        "SELECT l.id, l.title, l.intro, l.ask_name, l.show_board, l.created_at, l.expires_at, l.last_entry_at, l.sealed, a.name,
           a.disabled_at IS NULL AND EXISTS (SELECT 1 FROM access m WHERE m.board_id = l.board_id AND m.account_id = a.id AND m.role = 'manage'),
           (SELECT COUNT(*) FROM entries e WHERE e.link_id = l.id AND e.deleted_at IS NULL), (SELECT title FROM columns c WHERE c.id = l.column_id AND c.deleted_at IS NULL), (SELECT title FROM areas z WHERE z.id = l.area_id AND z.deleted_at IS NULL)
         FROM entry_links l JOIN accounts a ON a.id = l.account_id WHERE l.board_id = ?1 ORDER BY l.created_at DESC, l.id DESC")?;
    let rows = stmt
        .query_map([&board], |r| {
            let (ends, sealed, backed): (Option<i64>, String, bool) = (r.get(6)?, r.get(8)?, r.get(10)?);
            let state = if ends.is_some_and(|e| e <= util::unix_now()) { "expired" } else if backed { "ok" } else { "no_right" };
            // The address may show the board and is not for a language model.
            let open = if ctx.who.channel == Channel::Mcp { None } else { ctx.vault.and_then(|v| v.read(&sealed)).map(|t| path(&t)) };
            Ok(json!({"id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?, "intro": r.get::<_, String>(2)?, "ask_name": r.get::<_, bool>(3)?, "show_board": r.get::<_, bool>(4)?,
                "created_at": r.get::<_, String>(5)?, "expires_at": ends.map(util::iso), "last_entry_at": r.get::<_, Option<String>>(7)?, "account": r.get::<_, String>(9)?,
                "entries": r.get::<_, i64>(11)?, "column": r.get::<_, Option<String>>(12)?, "area": r.get::<_, Option<String>>(13)?, "state": state, "path": open}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"entry_links": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkArgs {
    /// Id aus entry_link_list
    pub entry_link: String,
}

pub fn link_delete(ctx: &Ctx, a: LinkArgs) -> Result<Value> {
    let missing = || CoreError::NotFound("Diesen Mitmach-Link gibt es nicht.".into());
    let (board, title): (String, String) =
        ctx.tx.query_row("SELECT board_id, title FROM entry_links WHERE id = ?1", [&a.entry_link], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(missing)?;
    ctx.role(&board).map_err(|_| missing())?;
    ctx.need(&board, Role::Manage)?;
    ctx.tx.execute("DELETE FROM entry_links WHERE id = ?1", [&a.entry_link])?;
    ctx.change_final(&board, None, format!("Mitmach-Link „{title}“ gelöscht"));
    Ok(json!({"ok": true}))
}

// ---- what waits

/// How many wait, for people who may take them.
pub(super) fn waiting(ctx: &Ctx, board: &str) -> Result<i64> {
    if ctx.role(board)? < Role::Edit {
        return Ok(0);
    }
    Ok(ctx.tx.query_row("SELECT COUNT(*) FROM entries WHERE board_id = ?1 AND status = 'new' AND deleted_at IS NULL", [board], |r| r.get(0))?)
}

pub fn list(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    let mut stmt = ctx.tx.prepare(
        "SELECT e.id, e.text, e.name, e.link, e.created_at, (SELECT title FROM columns c WHERE c.id = e.column_id AND c.deleted_at IS NULL), (SELECT title FROM areas z WHERE z.id = e.area_id AND z.deleted_at IS NULL)
         FROM entries e WHERE e.board_id = ?1 AND e.status = 'new' AND e.deleted_at IS NULL ORDER BY e.id")?;
    let rows = stmt
        .query_map([&board], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "text": r.get::<_, String>(1)?, "name": r.get::<_, String>(2)?, "link": r.get::<_, String>(3)?, "at": r.get::<_, String>(4)?,
                "column": r.get::<_, Option<String>>(5)?, "area": r.get::<_, Option<String>>(6)?}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"entries": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DecideArgs {
    /// Ids aus entry_list, alle vom selben Board
    pub entries: Vec<i64>,
}

struct Entry {
    id: i64,
    text: String,
    name: String,
    column: Option<String>,
    area: Option<String>,
    color: String,
}

fn chosen(ctx: &Ctx, ids: &[i64]) -> Result<(String, Vec<Entry>)> {
    let missing = || CoreError::NotFound("Diesen Beitrag gibt es nicht, oder er ist schon entschieden.".into());
    if ids.is_empty() || ids.len() > MAX_AT_ONCE {
        return Err(CoreError::Invalid(format!("Möglich sind 1 bis {MAX_AT_ONCE} Beiträge auf einmal.")));
    }
    let (mut board, mut all) = (None, Vec::new());
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    for id in ids {
        let (home, e) = ctx
            .tx
            .query_row("SELECT board_id, text, name, column_id, area_id, color FROM entries WHERE id = ?1 AND status = 'new' AND deleted_at IS NULL", [id], |r| {
                Ok((r.get::<_, String>(0)?, Entry { id, text: r.get(1)?, name: r.get(2)?, column: r.get(3)?, area: r.get(4)?, color: r.get(5)? }))
            })
            .optional()?
            .ok_or_else(missing)?;
        ctx.role(&home).map_err(|_| missing())?;
        if board.get_or_insert_with(|| home.clone()) != &home {
            return Err(CoreError::Invalid("Alle Beiträge müssen vom selben Board sein.".into()));
        }
        all.push(e);
    }
    let board = board.ok_or_else(missing)?;
    ctx.need(&board, Role::Edit)?;
    Ok((board, all))
}

/// Whoever has dealt with it has heard of it, and everybody, once nothing
/// waits any more.
fn heard(ctx: &Ctx, board: &str) -> Result<()> {
    let empty = waiting(ctx, board)? == 0;
    let mut stmt = ctx.tx.prepare("UPDATE notifications SET read_at = ?3 WHERE board_id = ?1 AND kind = 'entry' AND read_at IS NULL AND (?4 OR account_id = ?2) RETURNING account_id")?;
    let who = stmt.query_map(params![board, ctx.who.id, util::now(), empty], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    ctx.notified.borrow_mut().extend(who);
    Ok(())
}

fn decide(ctx: &Ctx, entry: i64, status: &str, note: Option<i64>) -> Result<()> {
    ctx.touch("entries", entry)?;
    ctx.tx.execute("UPDATE entries SET status = ?2, note_id = ?3, decided_at = ?4 WHERE id = ?1", params![entry, status, note, util::now()])?;
    Ok(())
}

/// A short text is the title. A long one begins in the title and stands in
/// full below.
fn split(text: &str) -> (String, String) {
    let text = text.trim();
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    if first.chars().count() <= 90 {
        return (first.trim().to_owned(), rest.trim().to_owned());
    }
    let cut: String = first.chars().take(80).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    (format!("{cut} …"), text.to_owned())
}

/// Gives a new note its place. One that is gone by now does not matter:
/// then it lies there like any other.
pub(super) fn land(ctx: &Ctx, board: &str, note: i64, column: Option<&str>, area: Option<&str>) -> Result<()> {
    let kind = boards::arrangement(ctx.tx, board)?;
    let first = || -> Result<Option<String>> { Ok(ctx.tx.query_row("SELECT id FROM columns WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY x, id LIMIT 1", [board], |r| r.get(0)).optional()?) };
    let column = match column {
        Some(c) if kind != "free" && ctx.tx.query_row("SELECT EXISTS (SELECT 1 FROM columns WHERE id = ?1 AND board_id = ?2 AND deleted_at IS NULL)", [c, board], |r| r.get(0))? => Some(c.to_owned()),
        _ if kind == "columns" => first()?,
        _ => None,
    };
    if let Some(c) = column {
        notes::to_column(ctx, board, note, &c, None)?;
    } else if let Some((x, y)) = area.map(|z| spot(ctx, board, z)).transpose()?.flatten() {
        ctx.tx.execute("UPDATE notes SET x = ?2, y = ?3 WHERE id = ?1", params![note, x, y])?;
    }
    Ok(())
}

/// The first free place in an area, row by row. A full one fills again from
/// the start, a little to the side.
fn spot(ctx: &Ctx, board: &str, area: &str) -> Result<Option<(f64, f64)>> {
    let at: Option<[f64; 4]> = ctx.tx.query_row("SELECT x, y, w, h FROM areas WHERE id = ?1 AND board_id = ?2 AND deleted_at IS NULL", [area, board], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?])).optional()?;
    let Some([x, y, w, h]) = at else { return Ok(None) };
    let mut stmt = ctx.tx.prepare("SELECT x, y FROM notes WHERE board_id = ?1 AND deleted_at IS NULL AND archived_at IS NULL AND x >= ?2 - 232 AND x < ?2 + ?4 AND y >= ?3 - 140 AND y < ?3 + ?5")?;
    let there: Vec<(f64, f64)> = stmt.query_map(params![board, x, y, w, h], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let (cols, rows) = (((w - 24.0) / 252.0).floor().max(1.0) as i64, ((h - 60.0) / 150.0).floor().max(1.0) as i64);
    for shift in 0..8 {
        for i in 0..cols * rows {
            let (nx, ny) = (x + 20.0 + (i % cols) as f64 * 252.0 + shift as f64 * 14.0, y + 56.0 + (i / cols) as f64 * 150.0 + shift as f64 * 14.0);
            let near = if shift == 0 { (232.0, 130.0) } else { (10.0, 10.0) };
            if !there.iter().any(|(tx, ty)| (tx - nx).abs() < near.0 && (ty - ny).abs() < near.1) {
                return Ok(Some((nx.round(), ny.round())));
            }
        }
    }
    Ok(Some((x + 20.0, y + 56.0)))
}

pub fn accept(ctx: &Ctx, a: DecideArgs) -> Result<Value> {
    let (board, all) = chosen(ctx, &a.entries)?;
    let mut made = Vec::new();
    for e in &all {
        let (title, body) = split(&e.text);
        let body = if e.name.is_empty() { body } else { format!("{body}\n\n{}", ctx.who.lang.say(&format!("Von {}", e.name))).trim().to_owned() };
        // Nobody is called by an @ that somebody unknown has written.
        let note = notes::insert(ctx, &board, &title, &body, &e.color)?;
        land(ctx, &board, note, e.column.as_deref(), e.area.as_deref())?;
        decide(ctx, e.id, "taken", Some(note))?;
        made.push(note);
    }
    heard(ctx, &board)?;
    let text = if let [one] = all.as_slice() { format!("Beitrag „{}“ freigegeben", split(&one.text).0) } else { format!("{} Beiträge freigegeben", all.len()) };
    ctx.change(&board, made.first().copied().filter(|_| made.len() == 1), text);
    Ok(json!({"notes": made}))
}

pub fn refuse(ctx: &Ctx, a: DecideArgs) -> Result<Value> {
    let (board, all) = chosen(ctx, &a.entries)?;
    for e in &all {
        decide(ctx, e.id, "refused", None)?;
    }
    heard(ctx, &board)?;
    ctx.change(&board, None, if all.len() == 1 { "Einen Beitrag abgelehnt".into() } else { format!("{} Beiträge abgelehnt", all.len()) });
    Ok(json!({"refused": all.len()}))
}

// ---- without an account

/// What the page shows.
pub struct Call {
    pub title: String,
    pub intro: String,
    pub ask_name: bool,
    pub show_board: bool,
}

struct Open {
    id: String,
    board: String,
    account: String,
    column: Option<String>,
    area: Option<String>,
    color: String,
    call: Call,
}

/// The same words for every reason.
fn closed() -> CoreError {
    CoreError::NotFound("Dieser Link gilt nicht mehr.".into())
}

impl Core {
    fn entry_link(conn: &rusqlite::Transaction, token: &str) -> Result<Open> {
        let open = conn
            .query_row(
                "SELECT id, board_id, account_id, column_id, area_id, color, title, intro, ask_name, show_board FROM entry_links WHERE token_hash = ?1 AND (expires_at IS NULL OR expires_at > ?2)",
                params![util::sha256_hex(token), util::unix_now()],
                |r| Ok(Open { id: r.get(0)?, board: r.get(1)?, account: r.get(2)?, column: r.get(3)?, area: r.get(4)?, color: r.get(5)?, call: Call { title: r.get(6)?, intro: r.get(7)?, ask_name: r.get(8)?, show_board: r.get(9)? } }),
            )
            .optional()?
            .ok_or_else(closed)?;
        // As with a read link: it lasts as long as somebody stands behind it.
        let host = auth::principal(conn, &open.account, Channel::Web).map_err(|_| closed())?;
        if matches!(Ctx::new(conn, &host, "entry").role(&open.board), Ok(Role::Manage)) { Ok(open) } else { Err(closed()) }
    }

    pub fn entry_call(&self, token: &str) -> Result<Call> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        Ok(Self::entry_link(&tx, token)?.call)
    }

    pub fn entry_add(&self, token: &str, text: &str, name: &str) -> Result<()> {
        let event = {
            let mut conn = self.db();
            let tx = conn.transaction()?;
            let to = Self::entry_link(&tx, token)?;
            let clean = |t: &str| t.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || !c.is_control()).collect::<String>().trim().to_owned();
            let (text, name) = (clean(text), if to.call.ask_name { clean(name).replace('\n', " ") } else { String::new() });
            if text.is_empty() {
                return Err(CoreError::Invalid("Schreib bitte etwas hinein.".into()));
            }
            if text.chars().count() > MAX_TEXT || name.chars().count() > 60 {
                return Err(CoreError::Invalid(format!("Das ist zu lang. Möglich sind {MAX_TEXT} Zeichen, für den Namen 60.")));
            }
            // Sent twice, such as by an impatient finger: once is enough.
            let twice: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM entries WHERE link_id = ?1 AND text = ?2 AND name = ?3 AND created_at > ?4)", params![to.id, text, name, util::ago(600)], |r| r.get(0))?;
            if twice {
                return Ok(());
            }
            let (waiting, minute): (i64, i64) = tx.query_row(
                "SELECT COUNT(*) FILTER (WHERE status = 'new' AND deleted_at IS NULL), COUNT(*) FILTER (WHERE created_at > ?2) FROM entries WHERE link_id = ?1", params![to.id, util::ago(60)], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if waiting >= MAX_WAITING || minute >= MAX_MINUTE {
                return Err(CoreError::RateLimited);
            }
            let now = util::now();
            tx.execute("INSERT INTO entries (board_id, link_id, link, text, name, column_id, area_id, color, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![to.board, to.id, to.call.title, text, name, to.column, to.area, to.color, now])?;
            tx.execute("UPDATE entry_links SET last_entry_at = ?2 WHERE id = ?1", params![to.id, now])?;
            // One message as long as it is unread, however many come.
            let told = tx.execute(
                "INSERT INTO notifications (account_id, kind, board_id, actor, created_at) SELECT ?1, 'entry', ?2, '', ?3
                 WHERE NOT EXISTS (SELECT 1 FROM notifications WHERE account_id = ?1 AND board_id = ?2 AND kind = 'entry' AND read_at IS NULL)", params![to.account, to.board, now])?;
            let mut event: Event = nudge(&tx, std::slice::from_ref(&to.board))?;
            if told > 0 {
                event.notify.push(to.account);
            }
            tx.commit()?;
            event
        };
        self.tell(Some(event));
        Ok(())
    }

    /// What was refused is kept for a while, for an undo, and then goes.
    pub fn entries_tidy(&self) -> Result<()> {
        self.db().execute("DELETE FROM entries WHERE status = 'refused' AND decided_at < ?1", [util::ago(30 * 24 * 3600)])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_long_line_stays_whole_below() {
        assert_eq!(split("Mehr Bänke"), ("Mehr Bänke".into(), String::new()));
        assert_eq!(split("Mehr Bänke\n\nam Weiher"), ("Mehr Bänke".into(), "am Weiher".into()));
        let long = "Wort ".repeat(40);
        let (title, body) = split(&long);
        assert!(title.chars().count() <= 82 && title.ends_with("Wort …") && body == long.trim());
    }
}
