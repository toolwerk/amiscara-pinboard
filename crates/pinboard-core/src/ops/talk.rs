//! Talking about a note: who looks after it, comments, and who hears of it.

use std::collections::BTreeSet;

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Nothing, accounts, links, notes, twins};
use crate::ctx::{Ctx, Role};
use crate::Channel;
use crate::error::{CoreError, Result};
use crate::util;

const MAX_COMMENT: usize = 20_000;
pub(crate) const KINDS: [&str; 7] = ["assigned", "helper", "mention", "comment", "due", "remind", "entry"];

// ---- who looks after a note

/// An account that may see the board; „ich“ is the caller.
pub(super) fn candidate(ctx: &Ctx, board: &str, who: &str) -> Result<String> {
    let id = if who.trim().eq_ignore_ascii_case("ich") { ctx.who.id.clone() } else { accounts::find(ctx, who)? };
    let sees: bool = ctx.tx.query_row("SELECT EXISTS (SELECT 1 FROM access WHERE board_id = ?1 AND account_id = ?2)", [board, &id], |r| r.get(0))?;
    if sees { Ok(id) } else { Err(CoreError::Invalid(format!("„{who}“ hat keinen Zugriff auf dieses Board. Teil es zuerst."))) }
}

/// Sets or clears the responsible account of a note that is already touched.
/// Returns whether that changed something.
pub(super) fn assign(ctx: &Ctx, board: &str, note: i64, who: &str) -> Result<bool> {
    let new = if who.trim().is_empty() { None } else { Some(candidate(ctx, board, who)?) };
    let old: Option<String> = ctx.tx.query_row("SELECT assignee_id FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    if new == old {
        return Ok(false);
    }
    ctx.tx.execute("UPDATE notes SET assignee_id = ?2 WHERE id = ?1", params![note, new])?;
    if let Some(id) = new {
        // Nobody helps himself.
        let rest: Vec<String> = helpers_of(ctx, note)?.into_iter().filter(|h| *h != id).collect();
        ctx.tx.execute("UPDATE notes SET helpers = ?2 WHERE id = ?1", params![note, serde_json::to_string(&rest)?])?;
        tell(ctx, &id, "assigned", note, None)?;
    }
    Ok(true)
}

// ---- who helps

pub(super) const MAX_HELPERS: usize = 20;

fn helpers_of(ctx: &Ctx, note: i64) -> Result<Vec<String>> {
    let text: String = ctx.tx.query_row("SELECT helpers FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    Ok(serde_json::from_str(&text).unwrap_or_default())
}

pub(super) fn helper_rows(ctx: &Ctx, note: i64) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare_cached("SELECT a.id, a.name, a.kind FROM notes n, json_each(n.helpers) h JOIN accounts a ON a.id = h.value WHERE n.id = ?1 ORDER BY h.key")?;
    Ok(stmt
        .query_map([note], |r| Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?})))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Sets all helpers of a note that is already touched. Who has helped
/// before stays possible, even without access by now.
pub(super) fn set_helpers(ctx: &Ctx, board: &str, note: i64, who: &[String]) -> Result<bool> {
    let old = helpers_of(ctx, note)?;
    let assignee: Option<String> = ctx.tx.query_row("SELECT assignee_id FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    let mut new: Vec<String> = Vec::new();
    for w in who.iter().map(|w| w.trim()).filter(|w| !w.is_empty()) {
        let id = if old.iter().any(|o| o == w) { w.to_owned() } else { candidate(ctx, board, w)? };
        if !new.contains(&id) && assignee.as_ref() != Some(&id) {
            new.push(id);
        }
    }
    if new.len() > MAX_HELPERS {
        return Err(CoreError::Invalid(format!("An einem Zettel helfen höchstens {MAX_HELPERS} mit.")));
    }
    if new == old {
        return Ok(false);
    }
    ctx.tx.execute("UPDATE notes SET helpers = ?2 WHERE id = ?1", params![note, serde_json::to_string(&new)?])?;
    for id in new.iter().filter(|id| !old.contains(id)) {
        tell(ctx, id, "helper", note, None)?;
    }
    Ok(true)
}

pub(super) fn change_helpers(ctx: &Ctx, board: &str, note: i64, add: &[String], remove: &[String]) -> Result<bool> {
    let gone = remove.iter().map(|w| if w.trim().eq_ignore_ascii_case("ich") { Ok(ctx.who.id.clone()) } else { accounts::find(ctx, w) }).collect::<Result<Vec<_>>>()?;
    let mut all: Vec<String> = helpers_of(ctx, note)?.into_iter().filter(|h| !gone.contains(h)).collect();
    all.extend(add.iter().cloned());
    set_helpers(ctx, board, note, &all)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssignedArgs {
    /// Id, Name oder E-Mail-Adresse; ohne Angabe das eigene Konto
    pub account: Option<String>,
    /// Auch erledigte
    #[serde(default)]
    pub done: bool,
}

pub fn assigned_list(ctx: &Ctx, a: AssignedArgs) -> Result<Value> {
    let who = match a.account.as_deref().filter(|w| !w.trim().eq_ignore_ascii_case("ich")) {
        Some(w) => accounts::find(ctx, w)?,
        None => ctx.who.id.clone(),
    };
    let mut stmt = ctx.tx.prepare(
        concat!("SELECT n.id, n.title, n.due, n.done, b.id, b.title, c.title, n.icon, n.assignee_id IS NOT ?2, m.role, n.due_time FROM notes n JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL
         JOIN access m ON m.board_id = b.id AND m.account_id = ?1 LEFT JOIN columns c ON c.id = n.column_id
         WHERE (n.assignee_id = ?2 OR EXISTS (SELECT 1 FROM json_each(n.helpers) WHERE value = ?2)) AND n.deleted_at IS NULL AND (?3 OR NOT n.done) AND ", twins::once!("?1"), " ORDER BY n.done, n.due IS NULL, n.due, n.due_time, n.id LIMIT 500"),
    )?;
    let notes: Vec<Value> = stmt
        .query_map(params![ctx.who.id, who, a.done], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "due": r.get::<_, Option<String>>(2)?, "due_time": r.get::<_, Option<String>>(10)?, "done": r.get::<_, bool>(3)?,
                      "board_id": r.get::<_, String>(4)?, "board": r.get::<_, String>(5)?, "column": r.get::<_, Option<String>>(6)?, "icon": r.get::<_, Option<String>>(7)?, "helping": r.get::<_, bool>(8)?, "role": r.get::<_, String>(9)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"notes": notes}))
}

// ---- @Name

/// Everybody who can be called on a board: accounts and groups by name.
fn names(ctx: &Ctx, board: &str) -> Result<Vec<(String, Vec<String>)>> {
    let mut stmt = ctx.tx.prepare("SELECT a.name, a.id FROM access m JOIN accounts a ON a.id = m.account_id WHERE m.board_id = ?1 AND a.disabled_at IS NULL")?;
    let mut all: Vec<(String, Vec<String>)> =
        stmt.query_map([board], |r| Ok((r.get::<_, String>(0)?.to_lowercase(), vec![r.get(1)?])))?.collect::<rusqlite::Result<_>>()?;
    let mut stmt = ctx.tx.prepare(
        "SELECT g.name, m.account_id FROM board_groups b JOIN groups g ON g.id = b.group_id JOIN group_members m ON m.group_id = g.id WHERE b.board_id = ?1 ORDER BY g.id")?;
    for row in stmt.query_map([board], |r| Ok((r.get::<_, String>(0)?.to_lowercase(), r.get::<_, String>(1)?)))? {
        let (name, id) = row?;
        match all.last_mut() {
            Some((n, ids)) if *n == name && !ids.contains(&id) => ids.push(id),
            _ => all.push((name, vec![id])),
        }
    }
    // „Anna Berg“ before „Anna“.
    all.sort_by_key(|(n, _)| std::cmp::Reverse(n.chars().count()));
    Ok(all)
}

/// The places of „@“ that call somebody, and whom.
fn calls(names: &[(String, Vec<String>)], text: &str) -> Vec<(usize, Vec<String>)> {
    let mut found = Vec::new();
    let mut before = ' ';
    for (at, c) in text.char_indices() {
        if c == '@' && !before.is_alphanumeric() {
            let rest: String = text[at + 1..].chars().take(210).flat_map(char::to_lowercase).collect();
            let hit = names.iter().find(|(n, _)| rest.strip_prefix(n.as_str()).is_some_and(|r| !r.chars().next().is_some_and(char::is_alphanumeric)));
            if let Some((name, _)) = hit {
                // People of one name are all meant.
                let ids = names.iter().filter(|(n, _)| n == name).flat_map(|(_, ids)| ids.clone()).collect();
                found.push((at, ids));
            }
        }
        before = c;
    }
    found
}

fn mentioned(ctx: &Ctx, board: &str, text: &str) -> Result<BTreeSet<String>> {
    if !text.contains('@') {
        return Ok(BTreeSet::new());
    }
    Ok(calls(&names(ctx, board)?, text).into_iter().flat_map(|(_, ids)| ids).collect())
}

/// For GitHub: „@Anna“ means a person here. Over there it would call some
/// stranger of that name, so an invisible sign keeps the two apart.
pub(crate) fn quiet(ctx: &Ctx, board: &str, text: &str) -> Result<String> {
    let mut out = text.to_owned();
    for (at, _) in calls(&names(ctx, board)?, text).into_iter().rev() {
        out.insert(at + 1, '\u{200b}');
    }
    Ok(out)
}

/// Whoever is called in a text and was not in the one before.
pub(super) fn tell_mentioned(ctx: &Ctx, board: &str, note: i64, old: &str, new: &str) -> Result<()> {
    let known = mentioned(ctx, board, old)?;
    for id in mentioned(ctx, board, new)?.difference(&known) {
        tell(ctx, id, "mention", note, None)?;
    }
    Ok(())
}

// ---- comments

/// As the surfaces show them, the oldest first.
pub(super) fn of_note(ctx: &Ctx, note: i64) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare(
        "SELECT c.id, c.body, c.created_at, c.edited_at, a.id, a.name, a.kind, c.remote_author, c.remote_id IS NOT NULL FROM comments c JOIN accounts a ON a.id = c.account_id
         WHERE c.note_id = ?1 AND c.deleted_at IS NULL ORDER BY c.created_at, c.id",
    )?;
    Ok(stmt
        .query_map([twins::root(ctx, note)?], |r| {
            let (body, outside): (String, Option<String>) = (r.get(1)?, r.get(7)?);
            let mine = outside.is_none() && r.get::<_, String>(4)? == ctx.who.id;
            Ok(json!({"id": r.get::<_, i64>(0)?, "body_html": util::markdown(&body), "body": body, "at": r.get::<_, String>(2)?, "edited": r.get::<_, Option<String>>(3)?.is_some(),
                "account": outside.clone().unwrap_or(r.get(5)?), "account_kind": if outside.is_some() { if r.get(8)? { "github".into() } else { "mail".into() } } else { r.get::<_, String>(6)? }, "mine": mine}))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn count(ctx: &Ctx, note: i64) -> Result<i64> {
    Ok(ctx.tx.prepare_cached("SELECT COUNT(*) FROM comments WHERE note_id = ?1 AND deleted_at IS NULL")?.query_row([twins::root(ctx, note)?], |r| r.get(0))?)
}

fn check(body: &str) -> Result<String> {
    let body = body.replace("\r\n", "\n").trim().to_owned();
    if body.is_empty() {
        return Err(CoreError::Invalid("Der Kommentar ist leer.".into()));
    }
    if body.len() > MAX_COMMENT {
        return Err(CoreError::Invalid("Der Kommentar ist zu lang.".into()));
    }
    Ok(body)
}

/// Who is called hears of it, and so does everybody who is part of this:
/// who looks after the note, who helps, and who has written here before.
pub(crate) fn tell_comment(ctx: &Ctx, board: &str, note: i64, comment: i64, body: &str) -> Result<()> {
    let called = mentioned(ctx, board, body)?;
    for id in &called {
        tell(ctx, id, "mention", note, Some(comment))?;
    }
    let mut stmt = ctx.tx.prepare(
        "SELECT assignee_id FROM notes WHERE id = ?1 AND assignee_id IS NOT NULL
         UNION SELECT h.value FROM notes n, json_each(n.helpers) h WHERE n.id = ?1
         UNION SELECT account_id FROM comments WHERE note_id = (SELECT COALESCE(twin, id) FROM notes WHERE id = ?1) AND deleted_at IS NULL AND remote_author IS NULL AND id <> ?2")?;
    let part: Vec<String> = stmt.query_map(params![note, comment], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    for id in part.iter().filter(|id| !called.contains(*id)) {
        tell(ctx, id, "comment", note, Some(comment))?;
    }
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommentAddArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// Markdown. @Name benachrichtigt eine Person oder Gruppe des Boards
    pub body: String,
}

pub fn comment_add(ctx: &Ctx, a: CommentAddArgs) -> Result<Value> {
    let board = notes::board_of(ctx, a.note, Role::Comment)?;
    let body = check(&a.body)?;
    ctx.tx.execute("INSERT INTO comments (note_id, account_id, body, created_at) VALUES (?1,?2,?3,?4)", params![twins::root(ctx, a.note)?, ctx.who.id, body, util::now()])?;
    let id = ctx.tx.last_insert_rowid();
    ctx.created("comments", id);
    tell_comment(ctx, &board, a.note, id, &body)?;
    ctx.change(&board, Some(a.note), format!("„{}“ kommentiert", notes::title_of(ctx, a.note)?));
    Ok(json!({"id": id}))
}

/// From somebody without an account.
pub(super) fn comment_from(ctx: &Ctx, board: &str, note: i64, name: &str, body: &str) -> Result<()> {
    ctx.tx.execute("INSERT INTO comments (note_id, account_id, body, created_at, remote_author) VALUES (?1,?2,?3,?4,?5)", params![twins::root(ctx, note)?, ctx.who.id, body, util::now(), name])?;
    let id = ctx.tx.last_insert_rowid();
    ctx.created("comments", id);
    tell_comment(ctx, board, note, id, body)?;
    ctx.change(board, Some(note), format!("„{}“ kommentiert, per Mail von {name}", notes::title_of(ctx, note)?));
    Ok(())
}

/// Note, board and whether the caller has written it.
fn comment(ctx: &Ctx, id: i64) -> Result<(i64, String, bool, String)> {
    let missing = || CoreError::NotFound("Diesen Kommentar gibt es nicht.".into());
    let row: Option<(i64, String, bool, String)> = ctx
        .tx
        .query_row("SELECT note_id, account_id, remote_author IS NULL, body FROM comments WHERE id = ?1 AND deleted_at IS NULL", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?;
    let (note, account, here, body) = row.ok_or_else(missing)?;
    let note = twins::reach(ctx, note, Role::Comment)?;
    let board = notes::board_of(ctx, note, Role::Comment).map_err(|e| if e == CoreError::Forbidden { e } else { missing() })?;
    Ok((note, board, here && account == ctx.who.id, body))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommentUpdateArgs {
    /// Id aus comments eines Zettels
    pub comment: i64,
    /// Markdown
    pub body: String,
}

pub fn comment_update(ctx: &Ctx, a: CommentUpdateArgs) -> Result<Value> {
    let (note, board, mine, old) = comment(ctx, a.comment)?;
    if !mine {
        return Err(CoreError::Forbidden);
    }
    let body = check(&a.body)?;
    ctx.touch("comments", a.comment)?;
    ctx.tx.execute("UPDATE comments SET body = ?2, edited_at = ?3 WHERE id = ?1", params![a.comment, body, util::now()])?;
    let known = mentioned(ctx, &board, &old)?;
    for id in mentioned(ctx, &board, &body)?.difference(&known) {
        tell(ctx, id, "mention", note, Some(a.comment))?;
    }
    ctx.change(&board, Some(note), format!("Kommentar zu „{}“ geändert", notes::title_of(ctx, note)?));
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommentArgs {
    /// Id aus comments eines Zettels
    pub comment: i64,
}

pub fn comment_delete(ctx: &Ctx, a: CommentArgs) -> Result<Value> {
    let (note, board, mine, _) = comment(ctx, a.comment)?;
    if !mine {
        ctx.need(&board, Role::Manage)?;
    }
    ctx.touch("comments", a.comment)?;
    ctx.tx.execute("UPDATE comments SET deleted_at = ?2 WHERE id = ?1", params![a.comment, util::now()])?;
    ctx.change(&board, Some(note), format!("Kommentar zu „{}“ gelöscht", notes::title_of(ctx, note)?));
    Ok(json!({"ok": true}))
}

// ---- notifications

/// Notes down that somebody is to hear of something, unless it is the
/// caller or somebody who cannot see the board.
pub(crate) fn tell(ctx: &Ctx, account: &str, kind: &str, note: i64, comment: Option<i64>) -> Result<()> {
    // What the server does at night in the name of somebody is news to him.
    if account == ctx.who.id && ctx.who.channel != Channel::Auto {
        return Ok(());
    }
    let n = ctx.tx.execute(
        "INSERT INTO notifications (account_id, kind, note_id, comment_id, actor, created_at)
         SELECT a.id, ?2, n.id, ?4, ?5, ?6 FROM accounts a JOIN notes n ON n.id = (SELECT t.id FROM notes t JOIN access ta ON ta.board_id = t.board_id AND ta.account_id = ?1
           WHERE t.id = ?3 OR (t.twin = (SELECT twin FROM notes WHERE id = ?3) AND t.deleted_at IS NULL) ORDER BY t.id <> ?3, t.id LIMIT 1)
         WHERE a.id = ?1 AND a.disabled_at IS NULL",
        params![account, kind, note, comment, ctx.actor(), util::now()],
    )?;
    if n > 0 {
        ctx.notified.borrow_mut().insert(account.to_owned());
    }
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotificationArgs {
    /// Nur ungelesene
    #[serde(default)]
    pub unread: bool,
    pub limit: Option<i64>,
}

pub fn notification_list(ctx: &Ctx, a: NotificationArgs) -> Result<Value> {
    let mut stmt = ctx.tx.prepare(
        "SELECT id, kind, note_id, title, due, board_id, board, actor, text, created_at, read_at IS NULL FROM inbox
         WHERE account_id = ?1 AND (NOT ?2 OR read_at IS NULL) ORDER BY id DESC LIMIT ?3")?;
    let rows: Vec<Value> = stmt
        .query_map(params![ctx.who.id, a.unread, a.limit.unwrap_or(50).clamp(1, 200)], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "kind": r.get::<_, String>(1)?, "note": r.get::<_, i64>(2)?, "title": r.get::<_, String>(3)?, "due": r.get::<_, Option<String>>(4)?,
                "board_id": r.get::<_, String>(5)?, "board": r.get::<_, String>(6)?, "actor": r.get::<_, String>(7)?, "text": r.get::<_, Option<String>>(8)?,
                "at": r.get::<_, String>(9)?, "unread": r.get::<_, bool>(10)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let unread: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM inbox WHERE account_id = ?1 AND read_at IS NULL", [&ctx.who.id], |r| r.get(0))?;
    Ok(json!({"unread": unread, "notifications": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadArgs {
    /// Id aus notification_list
    pub notification: Option<i64>,
    /// Alle zu einem Zettel
    pub note: Option<i64>,
    // Ohne Angabe: alle
}

pub fn notification_read(ctx: &Ctx, a: ReadArgs) -> Result<Value> {
    let n = ctx.tx.execute(
        "UPDATE notifications SET read_at = ?4 WHERE account_id = ?1 AND read_at IS NULL AND (?2 IS NULL OR id = ?2) AND (?3 IS NULL OR note_id = ?3 OR note_id IN (SELECT t.id FROM notes n JOIN notes t ON t.twin = n.twin WHERE n.id = ?3))",
        params![ctx.who.id, a.notification, a.note, util::now()])?;
    if n > 0 {
        // The other windows of this person count anew.
        ctx.notified.borrow_mut().insert(ctx.who.id.clone());
        ctx.quietly();
    }
    Ok(json!({"read": n}))
}

/// This week's Monday, by the clock in UTC.
fn monday() -> Result<String> {
    let today = super::many::date(&util::now().chars().take(10).collect::<String>())?;
    Ok(super::many::iso(today - time::Duration::days(i64::from(today.weekday().number_days_from_monday()))))
}

pub fn notify_get(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let (mail, url, token, kinds, testing, result, weekly): (bool, String, bool, String, bool, Option<String>, String) = ctx
        .tx
        .query_row("SELECT mail, ntfy_url, ntfy_token <> '', kinds, test, result, weekly FROM notify_settings WHERE account_id = ?1", [&ctx.who.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))
        .optional()?
        .unwrap_or((false, String::new(), false, KINDS.join(" "), false, None, String::new()));
    let email: Option<String> = ctx.tx.query_row("SELECT email FROM accounts WHERE id = ?1", [&ctx.who.id], |r| r.get(0))?;
    let possible = super::house::value(ctx.tx, "mail")?.is_some_and(|v| v == "1");
    Ok(json!({"mail": mail, "mail_possible": possible, "email": email, "ntfy_url": url, "ntfy_has_token": token,
        "kinds": kinds.split_whitespace().collect::<Vec<_>>(), "testing": testing, "result": result, "weekly": weekly}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotifyArgs {
    /// Auch per Mail
    pub mail: Option<bool>,
    /// Adresse eines ntfy-Themas, zum Beispiel https://ntfy.sh/mein-thema. Leer: aus
    pub ntfy_url: Option<String>,
    /// Token für ein geschütztes Thema. Leer: keins
    pub ntfy_token: Option<String>,
    /// Was per Mail und ntfy kommt: assigned, helper, mention, comment, due (am Tag), remind (Erinnerung), entry (Beiträge über einen Mitmach-Link)
    pub kinds: Option<Vec<String>>,
    /// Montags ein Rückblick per Mail: mine (eigene Zettel), all (alle Boards) oder leer (nicht)
    pub weekly: Option<String>,
    /// Schickt danach eine Probe
    #[serde(default)]
    pub test: bool,
}

pub fn notify_set(ctx: &Ctx, a: NotifyArgs) -> Result<Value> {
    if ctx.who.kind != "person" {
        return Err(CoreError::Invalid("Ein Dienst liest seine Benachrichtigungen mit notification_list.".into()));
    }
    ctx.tx.execute("INSERT OR IGNORE INTO notify_settings (account_id, since, kinds) VALUES (?1,?2,?3)", params![ctx.who.id, util::now(), KINDS.join(" ")])?;
    let set = |field: &str, value: &dyn rusqlite::ToSql| ctx.tx.execute(&format!("UPDATE notify_settings SET {field} = ?2, result = NULL WHERE account_id = ?1"), params![ctx.who.id, value]);
    if let Some(on) = a.mail {
        set("mail", &on)?;
    }
    if let Some(url) = &a.ntfy_url {
        let url = if url.trim().is_empty() { String::new() } else { links::check_url(url)? };
        if !url.is_empty() && url.split_once("://").is_none_or(|(_, r)| r.split_once('/').is_none_or(|(_, topic)| topic.is_empty())) {
            return Err(CoreError::Invalid("Zur Adresse gehört das Thema, zum Beispiel https://ntfy.sh/mein-thema.".into()));
        }
        set("ntfy_url", &url)?;
    }
    if let Some(token) = a.ntfy_token.as_deref().map(str::trim) {
        if !token.chars().all(|c| c.is_ascii_graphic()) || token.len() > 500 {
            return Err(CoreError::Invalid("Das ist kein Token.".into()));
        }
        set("ntfy_token", &if token.is_empty() { String::new() } else { ctx.vault()?.close(token)? })?;
    }
    if let Some(kinds) = &a.kinds {
        if let Some(odd) = kinds.iter().find(|k| !KINDS.contains(&k.as_str())) {
            return Err(CoreError::Invalid(format!("„{odd}“ gibt es nicht. Möglich sind {}.", KINDS.join(", "))));
        }
        set("kinds", &kinds.join(" "))?;
    }
    if let Some(weekly) = &a.weekly {
        if !["", "mine", "all"].contains(&weekly.as_str()) {
            return Err(CoreError::Invalid("Möglich sind mine, all oder leer.".into()));
        }
        set("weekly", weekly)?;
        // The first one comes next Monday, not for a week that has begun.
        set("weekly_sent", &monday()?)?;
    }
    if a.test {
        set("test", &true)?;
    }
    // What happened before is not sent afterwards.
    set("since", &util::now())?;
    ctx.quietly();
    Ok(json!({"ok": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_found_where_it_is_meant() {
        let names: Vec<(String, Vec<String>)> = [("anna berg", "1"), ("anna", "2"), ("öse", "3")].map(|(n, i)| (n.to_owned(), vec![i.to_owned()])).to_vec();
        let who = |t: &str| calls(&names, t).into_iter().flat_map(|(_, i)| i).collect::<Vec<_>>().join("");
        assert_eq!(who("@Anna Berg, bitte"), "1");
        assert_eq!(who("Hallo @anna!"), "2");
        assert_eq!(who("(@Öse) und @Anna"), "32");
        assert_eq!(who("@Annabell mail@anna.de @ anna"), "");
    }
}
