//! Connections to Nextcloud and GitHub, and what hangs on them. Nothing
//! here talks to another server: the operations note what is wanted, the
//! comparison in the background (see [`crate::sync`]) does it.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Nothing, accounts, boards, notes};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::util;

pub const GITHUB: &str = "https://api.github.com";

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    Nextcloud,
    Github,
}

impl Service {
    fn as_str(self) -> &'static str {
        match self {
            Self::Nextcloud => "nextcloud",
            Self::Github => "github",
        }
    }
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    Task,
    Event,
    Issue,
}

impl LinkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Event => "event",
            Self::Issue => "issue",
        }
    }
    fn service(self) -> Service {
        if self == Self::Issue { Service::Github } else { Service::Nextcloud }
    }
    fn word(self) -> &'static str {
        match self {
            Self::Task => "Aufgabe",
            Self::Event => "Termin",
            Self::Issue => "Issue",
        }
    }
}

/// Own connections; administrators also those of services.
pub fn connection_list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare(
        "SELECT c.id, c.kind, c.name, c.url, c.username, c.targets, c.state, c.error, a.id, a.name, c.stale FROM connections c JOIN accounts a ON a.id = c.account_id
         WHERE c.deleted_at IS NULL AND (a.id = ?1 OR (?2 AND a.kind = 'service')) ORDER BY c.created_at, c.id",
    )?;
    let rows: Vec<Value> = stmt
        .query_map(params![ctx.who.id, ctx.who.is_admin], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "kind": r.get::<_, String>(1)?, "name": r.get::<_, String>(2)?, "url": r.get::<_, String>(3)?,
                "username": r.get::<_, String>(4)?, "targets": serde_json::from_str::<Value>(&r.get::<_, String>(5)?).unwrap_or_default(),
                "state": r.get::<_, String>(6)?, "error": r.get::<_, Option<String>>(7)?,
                "account_id": r.get::<_, String>(8)?, "account": r.get::<_, String>(9)?, "own": r.get::<_, String>(8)? == ctx.who.id, "refreshing": r.get::<_, bool>(10)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"connections": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectionArgs {
    pub kind: Service,
    /// Name zur Unterscheidung, Vorgabe ist die Adresse
    pub name: Option<String>,
    /// Adresse der Nextcloud; bei GitHub nur für einen eigenen GitHub-Server (Adresse der API)
    pub url: Option<String>,
    /// Benutzername bei Nextcloud
    pub username: Option<String>,
    /// App-Passwort aus Nextcloud oder Token aus GitHub
    pub secret: String,
    /// Konto eines Dienstes, nur für die Verwaltung; ohne Angabe das eigene
    pub account: Option<String>,
}

/// The password goes there with every request, so only encrypted, except
/// to this computer.
pub(super) fn check_url(url: &str) -> Result<String> {
    let mut url = url.trim().trim_end_matches('/').to_owned();
    if let Some(at) = url.find("/index.php").or_else(|| url.find("/apps/")).or_else(|| url.find("/remote.php")) {
        url.truncate(at);
    }
    let local = ["http://127.0.0.1", "http://localhost"].iter().any(|l| url.strip_prefix(l).is_some_and(|r| r.is_empty() || r.starts_with([':', '/'])));
    let host = url.split_once("://").map_or("", |(_, r)| r);
    if !(url.starts_with("https://") || local) || host.is_empty() || host.contains(['@', '?', '#', ' ']) {
        return Err(CoreError::Invalid("Die Adresse muss mit https:// beginnen.".into()));
    }
    Ok(url)
}

pub fn connection_create(ctx: &Ctx, a: ConnectionArgs) -> Result<Value> {
    let account = match &a.account {
        Some(name) => accounts::find(ctx, name)?,
        None => ctx.who.id.clone(),
    };
    let service: bool = ctx.tx.query_row("SELECT kind = 'service' FROM accounts WHERE id = ?1", [&account], |r| r.get(0))?;
    if account != ctx.who.id && !(ctx.who.is_admin && service) {
        return Err(CoreError::Forbidden);
    }
    let username = a.username.as_deref().unwrap_or_default().trim().to_owned();
    let url = match (a.kind, a.url.as_deref().filter(|u| !u.trim().is_empty())) {
        (_, Some(url)) => check_url(url)?,
        (Service::Github, None) => GITHUB.into(),
        (Service::Nextcloud, None) => return Err(CoreError::Invalid("Die Adresse der Nextcloud fehlt.".into())),
    };
    if a.kind == Service::Nextcloud && username.is_empty() {
        return Err(CoreError::Invalid("Der Benutzername fehlt.".into()));
    }
    let secret = a.secret.trim();
    if secret.is_empty() || secret.len() > 1000 || !secret.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        return Err(CoreError::Invalid(if a.kind == Service::Github { "Das ist kein Token." } else { "Das ist kein App-Passwort." }.into()));
    }
    let short = if url == GITHUB { "GitHub".to_owned() } else { url.split_once("://").map_or(url.clone(), |(_, h)| h.to_owned()) };
    let name = util::check_text(a.name.as_deref().filter(|n| !n.trim().is_empty()).unwrap_or(&short), "Der Name", 120)?;
    let id = util::new_id();
    ctx.tx.execute(
        "INSERT INTO connections (id, account_id, kind, name, url, username, secret, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![id, account, a.kind.as_str(), name, url, username, ctx.vault()?.close(secret)?, util::now()],
    )?;
    ctx.wake();
    Ok(json!({"id": id}))
}

/// The connection of a call, if it belongs to the caller.
fn own(ctx: &Ctx, id: &str, manage: bool) -> Result<(String, String)> {
    ctx.tx
        .query_row(
            "SELECT c.kind, c.targets FROM connections c JOIN accounts a ON a.id = c.account_id
             WHERE c.id = ?1 AND c.deleted_at IS NULL AND (a.id = ?2 OR (?3 AND a.kind = 'service'))",
            params![id, ctx.who.id, manage && ctx.who.is_admin],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Diese Verbindung gibt es nicht.".into()))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectionId {
    /// Id aus connection_list
    pub connection: String,
}

pub fn connection_check(ctx: &Ctx, a: ConnectionId) -> Result<Value> {
    own(ctx, &a.connection, true)?;
    ctx.tx.execute("UPDATE connections SET state = 'new', error = NULL WHERE id = ?1", [&a.connection])?;
    ctx.wake();
    Ok(json!({"ok": true}))
}

/// Lists younger than this are fresh enough, in seconds.
const FRESH: i64 = 5;

/// Somebody is about to choose a calendar or a repository.
pub fn connection_refresh(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let n = ctx.tx.execute(
        "UPDATE connections SET stale = 1 WHERE account_id = ?1 AND deleted_at IS NULL AND state = 'ok' AND seen_at < ?2",
        params![ctx.who.id, util::ago(FRESH)],
    )?;
    if n > 0 {
        ctx.look();
    }
    Ok(json!({"refreshing": n > 0}))
}

/// Forgets the password. Without it nothing can be removed over there, so
/// everything there stays.
pub fn connection_remove(ctx: &Ctx, a: ConnectionId) -> Result<Value> {
    own(ctx, &a.connection, true)?;
    let now = util::now();
    ctx.tx.execute("UPDATE connections SET secret = '', deleted_at = ?2 WHERE id = ?1", params![a.connection, now])?;
    let boards: Vec<String> = {
        let mut stmt = ctx.tx.prepare(
            "SELECT DISTINCT n.board_id FROM links l JOIN notes n ON n.id = l.note_id WHERE l.connection_id = ?1 AND l.deleted_at IS NULL
             UNION SELECT board_id FROM board_repos WHERE connection_id = ?1",
        )?;
        stmt.query_map([&a.connection], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    ctx.tx.execute("UPDATE links SET deleted_at = COALESCE(deleted_at, ?2), remote = NULL WHERE connection_id = ?1", params![a.connection, now])?;
    ctx.tx.execute("DELETE FROM board_repos WHERE connection_id = ?1", [&a.connection])?;
    ctx.tx.execute("DELETE FROM repo_cursors WHERE connection_id = ?1", [&a.connection])?;
    ctx.nudge(&boards)?;
    Ok(json!({"ok": true}))
}

fn check_repo(repo: &str) -> Result<String> {
    let repo = repo.trim().trim_start_matches("https://github.com/").trim_end_matches('/').trim_end_matches(".git");
    let part = |p: &str| !p.is_empty() && p.len() <= 100 && !p.starts_with('.') && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    match repo.split_once('/') {
        Some((owner, name)) if part(owner) && part(name) => Ok(repo.to_owned()),
        _ => Err(CoreError::Invalid("Das Repo braucht die Form besitzer/name.".into())),
    }
}

/// The connection to use: the named one, or the only one of this kind.
fn choose(ctx: &Ctx, named: Option<&str>, service: Service) -> Result<(String, Value)> {
    let id = match named {
        Some(id) => id.to_owned(),
        None => {
            let mut stmt = ctx.tx.prepare("SELECT id FROM connections WHERE account_id = ?1 AND kind = ?2 AND deleted_at IS NULL")?;
            let all: Vec<String> = stmt.query_map([&ctx.who.id, service.as_str()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            match all.as_slice() {
                [one] => one.clone(),
                [] => return Err(CoreError::Invalid(format!("Du hast noch keine Verbindung zu {}. Lege sie unter Einstellungen, Verbindungen an.", if service == Service::Github { "GitHub" } else { "Nextcloud" }))),
                _ => return Err(CoreError::Invalid("Du hast mehrere Verbindungen. Nenne connection.".into())),
            }
        }
    };
    let (kind, targets) = own(ctx, &id, false)?;
    if kind != service.as_str() {
        return Err(CoreError::Invalid("Diese Verbindung passt nicht dazu.".into()));
    }
    Ok((id, serde_json::from_str(&targets)?))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkCreateArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// task: Aufgabe in Nextcloud, event: ganztägiger Termin in Nextcloud, issue: Issue bei GitHub
    pub kind: LinkKind,
    /// Id aus connection_list; ohne Angabe die einzige eigene
    pub connection: Option<String>,
    /// Nextcloud: Name oder Adresse des Kalenders. GitHub: Repo als besitzer/name
    pub target: Option<String>,
    /// Nummer eines vorhandenen Issues; ohne Angabe entsteht ein neues
    pub issue: Option<i64>,
    /// Nur bei issue: auch Kommentare abgleichen. Achtung: In einem öffentlichen Repo liest sie jeder
    #[serde(default)]
    pub comments: bool,
}

pub fn link_create(ctx: &Ctx, a: LinkCreateArgs) -> Result<Value> {
    let board = notes::board_of(ctx, a.note, Role::Edit)?;
    let (title, due): (String, Option<String>) = ctx.tx.query_row("SELECT title, due FROM notes WHERE id = ?1", [a.note], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let word = a.kind.word();
    let has: bool = ctx.tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM links l JOIN connections c ON c.id = l.connection_id WHERE l.note_id = ?1 AND l.kind = ?2 AND l.deleted_at IS NULL AND c.deleted_at IS NULL)", params![a.note, a.kind.as_str()], |r| r.get(0))?;
    if has {
        return Err(CoreError::Conflict(format!("Der Zettel ist schon verknüpft ({word}).")));
    }
    if a.kind == LinkKind::Event && due.is_none() {
        return Err(CoreError::Invalid("Für einen Termin braucht der Zettel eine Fälligkeit.".into()));
    }
    if a.issue.is_some() && a.kind != LinkKind::Issue {
        return Err(CoreError::Invalid("issue gibt es nur bei GitHub.".into()));
    }
    let (connection, targets) = choose(ctx, a.connection.as_deref(), a.kind.service())?;
    let target = if a.kind == LinkKind::Issue {
        let repo: Option<String> = ctx.tx.query_row("SELECT repo FROM board_repos WHERE board_id = ?1", [&board], |r| r.get(0)).optional()?;
        check_repo(a.target.as_deref().or(repo.as_deref()).ok_or_else(|| CoreError::Invalid("Nenne das Repo als target, Form besitzer/name.".into()))?)?
    } else {
        let field = if a.kind == LinkKind::Task { "tasks" } else { "events" };
        let empty = Vec::new();
        let fit: Vec<&Value> = targets.as_array().unwrap_or(&empty).iter().filter(|t| t[field] == true)
            .filter(|t| a.target.as_deref().is_none_or(|n| t["id"] == n || t["name"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(n.trim())))).collect();
        match fit.as_slice() {
            [one] => one["id"].as_str().unwrap_or_default().to_owned(),
            [] => return Err(CoreError::NotFound("Diesen Kalender gibt es in der Verbindung nicht, oder er nimmt das nicht auf.".into())),
            _ => return Err(CoreError::Invalid("Nenne den Kalender als target, es gibt mehrere.".into())),
        }
    };
    if let Some(n) = a.issue {
        let other: Option<i64> = ctx.tx.query_row(
            "SELECT note_id FROM links WHERE connection_id = ?1 AND target = ?2 COLLATE NOCASE AND remote_id = ?3 AND deleted_at IS NULL", params![connection, target, n.to_string()], |r| r.get(0)).optional()?;
        if let Some(other) = other {
            return Err(CoreError::Conflict(format!("Issue {n} gehört schon zu Zettel {other}.")));
        }
    }
    let id = util::new_id();
    ctx.tx.execute(
        "INSERT INTO links (id, note_id, kind, connection_id, target, remote_id, created_at, comments, comments_since) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?7)",
        params![id, a.note, a.kind.as_str(), connection, target, a.issue.map(|n| n.to_string()), util::now(), a.comments && a.kind == LinkKind::Issue],
    )?;
    ctx.created("links", id.clone());
    let what = match (a.kind, a.issue) {
        (LinkKind::Issue, Some(n)) => format!("Issue {n} in {target}"),
        (LinkKind::Issue, None) => format!("neues Issue in {target}"),
        _ => format!("{word} in Nextcloud"),
    };
    ctx.change(&board, Some(a.note), format!("„{title}“ verknüpft: {what}"));
    Ok(json!({"id": id}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkCommentsArgs {
    /// Id aus links eines Zettels
    pub link: String,
    pub comments: bool,
}

pub fn link_comments(ctx: &Ctx, a: LinkCommentsArgs) -> Result<Value> {
    let missing = || CoreError::NotFound("Dieses Issue gibt es nicht.".into());
    let note: Option<i64> = ctx.tx.query_row("SELECT note_id FROM links WHERE id = ?1 AND kind = 'issue' AND deleted_at IS NULL", [&a.link], |r| r.get(0)).optional()?;
    let note = note.ok_or_else(missing)?;
    let board = notes::board_of(ctx, note, Role::Edit).map_err(|e| if e == CoreError::Forbidden { e } else { missing() })?;
    ctx.touch("links", a.link.clone())?;
    // Only what is written from now on goes out.
    ctx.tx.execute("UPDATE links SET comments = ?2, comments_since = ?3, comments_seen = 0 WHERE id = ?1 AND comments <> ?2", params![a.link, a.comments, util::now()])?;
    ctx.ask.set(a.comments);
    ctx.change(&board, Some(note), format!("Kommentare von „{}“ {}", notes::title_of(ctx, note)?, if a.comments { "gehen jetzt mit GitHub mit" } else { "bleiben jetzt hier" }));
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkRemoveArgs {
    /// Id aus links eines Zettels
    pub link: String,
}

pub fn link_remove(ctx: &Ctx, a: LinkRemoveArgs) -> Result<Value> {
    let row: Option<(i64, String)> = ctx.tx.query_row("SELECT note_id, kind FROM links WHERE id = ?1 AND deleted_at IS NULL", [&a.link], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    let missing = || CoreError::NotFound("Diese Verknüpfung gibt es nicht.".into());
    let (note, kind) = row.ok_or_else(missing)?;
    let board = notes::board_of(ctx, note, Role::Edit).map_err(|e| if e == CoreError::Forbidden { e } else { missing() })?;
    ctx.touch("links", a.link.clone())?;
    ctx.tx.execute("UPDATE links SET deleted_at = ?2 WHERE id = ?1", params![a.link, util::now()])?;
    let word = match kind.as_str() { "task" => "Aufgabe", "event" => "Termin", _ => "Issue" };
    ctx.change(&board, Some(note), format!("Verknüpfung von „{}“ gelöst: {word}", notes::title_of(ctx, note)?));
    Ok(json!({"ok": true}))
}

/// What the surfaces show of the links of a note.
pub(super) fn of_note(ctx: &Ctx, note: i64) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare_cached(
        "SELECT l.id, l.kind, l.target, l.remote_id, l.url, l.state, l.error, a.name, c.name, c.targets, l.comments FROM links l JOIN connections c ON c.id = l.connection_id
         JOIN accounts a ON a.id = c.account_id WHERE l.note_id = ?1 AND l.deleted_at IS NULL AND c.deleted_at IS NULL ORDER BY l.created_at, l.id",
    )?;
    Ok(stmt
        .query_map([note], |r| {
            let (kind, target): (String, String) = (r.get(1)?, r.get(2)?);
            let place = if kind == "issue" {
                target.clone()
            } else {
                let all: Value = serde_json::from_str(&r.get::<_, String>(9)?).unwrap_or_default();
                all.as_array().and_then(|t| t.iter().find(|t| t["id"] == target.as_str())).and_then(|t| t["name"].as_str()).unwrap_or("Kalender").to_owned()
            };
            Ok(json!({"id": r.get::<_, String>(0)?, "kind": kind, "place": place,
                "number": if kind == "issue" { r.get::<_, Option<String>>(3)?.and_then(|n| n.parse::<i64>().ok()) } else { None },
                "url": r.get::<_, Option<String>>(4)?, "state": r.get::<_, String>(5)?, "error": r.get::<_, Option<String>>(6)?,
                "account": r.get::<_, String>(7)?, "connection": r.get::<_, String>(8)?, "comments": r.get::<_, bool>(10)?}))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoardRepoArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// besitzer/name
    pub repo: String,
    /// Id aus connection_list; ohne Angabe die einzige eigene
    pub connection: Option<String>,
    /// Neue Zettel auf diesem Board auch als Issue anlegen. Achtung: In einem öffentlichen Repo liest sie jeder
    #[serde(default)]
    pub create_issues: bool,
    /// Auch Kommentare abgleichen. Achtung: In einem öffentlichen Repo liest sie jeder
    #[serde(default)]
    pub comments: bool,
}

pub fn board_repo_set(ctx: &Ctx, a: BoardRepoArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    let (connection, _) = choose(ctx, a.connection.as_deref(), Service::Github)?;
    let repo = check_repo(&a.repo)?;
    // The same repository again only changes what happens with new notes.
    ctx.tx.execute(
        "INSERT INTO board_repos (board_id, connection_id, repo, create_issues, created_at, comments) VALUES (?1,?2,?3,?4,?5,?6)
         ON CONFLICT (board_id) DO UPDATE SET imported = imported AND connection_id = ?2 AND repo = ?3 COLLATE NOCASE,
           created_at = CASE WHEN create_issues = ?4 AND repo = ?3 COLLATE NOCASE THEN created_at ELSE ?5 END,
           connection_id = ?2, repo = ?3, create_issues = ?4, comments = ?6, error = NULL",
        params![board, connection, repo, a.create_issues, util::now(), a.comments],
    )?;
    ctx.tx.execute(
        "UPDATE links SET comments = ?4, comments_since = ?5, comments_seen = 0 WHERE kind = 'issue' AND connection_id = ?2 AND target = ?3 COLLATE NOCASE AND deleted_at IS NULL AND comments <> ?4
         AND note_id IN (SELECT id FROM notes WHERE board_id = ?1)",
        params![board, connection, repo, a.comments, util::now()],
    )?;
    ctx.ask.set(true);
    ctx.change_final(&board, None, format!("Board mit {repo} verbunden{}", if a.create_issues { ", neue Zettel werden zu Issues" } else { "" }));
    Ok(json!({"ok": true}))
}

pub fn board_repo_remove(ctx: &Ctx, a: boards::BoardArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    let repo: Option<String> = ctx.tx.query_row("DELETE FROM board_repos WHERE board_id = ?1 RETURNING repo", [&board], |r| r.get(0)).optional()?;
    let repo = repo.ok_or_else(|| CoreError::NotFound("Dieses Board ist mit keinem Repo verbunden.".into()))?;
    ctx.change_final(&board, None, format!("Verbindung mit {repo} gelöst"));
    Ok(json!({"ok": true}))
}

pub(super) fn of_board(ctx: &Ctx, board: &str) -> Result<Value> {
    Ok(ctx
        .tx
        .query_row(
            "SELECT b.repo, b.create_issues, b.imported, COALESCE(b.error, c.error), a.name, b.comments FROM board_repos b JOIN connections c ON c.id = b.connection_id
             JOIN accounts a ON a.id = c.account_id WHERE b.board_id = ?1",
            [board],
            |r| {
                Ok(json!({"repo": r.get::<_, String>(0)?, "create_issues": r.get::<_, bool>(1)?, "imported": r.get::<_, bool>(2)?,
                    "error": r.get::<_, Option<String>>(3)?, "account": r.get::<_, String>(4)?, "comments": r.get::<_, bool>(5)?}))
            },
        )
        .optional()?
        .unwrap_or(Value::Null))
}

pub fn sync_now(ctx: &Ctx, _: Nothing) -> Result<Value> {
    ctx.wake();
    Ok(json!({"ok": true}))
}
