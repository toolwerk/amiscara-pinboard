//! Addresses for calendars: whoever has one reads the notes with a date,
//! as their owner may see them, and nothing else.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Nothing, boards};
use crate::auth::{self, Channel};
use crate::ctx::Ctx;
use crate::error::{CoreError, Result};
use crate::lang::Lang;
use crate::{Core, util};

const MAX_FEEDS: i64 = 20;
const MAX_NOTES: usize = 3000;

fn path(token: &str) -> String {
    format!("/kalender/{token}.ics")
}

pub fn list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare("SELECT f.id, f.name, f.scope, f.board_id, f.sealed, f.created_at, f.last_used_at FROM feeds f WHERE f.account_id = ?1 ORDER BY f.created_at, f.id")?;
    let rows = stmt
        .query_map([&ctx.who.id], |r| {
            let (board, sealed): (Option<String>, String) = (r.get(3)?, r.get(4)?);
            // The address is a key and not for a language model.
            let open = if ctx.who.channel == Channel::Mcp { None } else { ctx.vault.and_then(|v| v.read(&sealed)).map(|t| path(&t)) };
            let gone = board.as_deref().is_some_and(|b| ctx.role(b).is_err());
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "scope": r.get::<_, String>(2)?, "board_id": board, "path": open,
                "created_at": r.get::<_, String>(5)?, "last_used_at": r.get::<_, Option<String>>(6)?, "state": if gone { "no_right" } else { "ok" }}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"feeds": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Zettel, für die du zuständig bist oder bei denen du mithilfst
    Mine,
    /// Alle Boards, die du siehst
    All,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    /// Ohne board: „mine“ nur die eigenen Zettel (Vorgabe) oder „all“ alle
    pub scope: Option<Scope>,
    /// Nur dieses Board, Id oder genauer Titel
    pub board: Option<String>,
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    let there: i64 = ctx.tx.query_row("SELECT COUNT(*) FROM feeds WHERE account_id = ?1", [&ctx.who.id], |r| r.get(0))?;
    if there >= MAX_FEEDS {
        return Err(CoreError::Invalid(format!("Mehr als {MAX_FEEDS} Abos gehen nicht. Lösch zuerst ein altes.")));
    }
    let board = a.board.as_deref().map(|b| boards::find(ctx, b)).transpose()?;
    let (scope, name) = match (&board, a.scope) {
        (Some(b), _) => ("board", ctx.tx.query_row("SELECT title FROM boards WHERE id = ?1", [b], |r| r.get::<_, String>(0))?),
        (None, Some(Scope::All)) => ("all", ctx.who.lang.say("Alle Boards")),
        (None, _) => ("mine", ctx.who.lang.say("Meine Zettel")),
    };
    let (id, token) = (util::new_id(), util::random_secret()?);
    ctx.tx.execute(
        "INSERT INTO feeds (id, account_id, scope, board_id, name, token_hash, sealed, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![id, ctx.who.id, scope, board, name, util::sha256_hex(&token), ctx.vault()?.close(&token)?, util::now()])?;
    Ok(json!({"id": id, "name": name, "path": path(&token)}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FeedArgs {
    /// Id aus feed_list
    pub feed: String,
}

pub fn delete(ctx: &Ctx, a: FeedArgs) -> Result<Value> {
    if ctx.tx.execute("DELETE FROM feeds WHERE id = ?1 AND account_id = ?2", params![a.feed, ctx.who.id])? == 0 {
        return Err(CoreError::NotFound("Dieses Abo gibt es nicht.".into()));
    }
    Ok(json!({"ok": true}))
}

// ---- what the calendar gets

pub struct Entry {
    pub id: i64,
    pub title: String,
    pub day: String,
    pub time: Option<String>,
    pub board_id: String,
    pub board: String,
    pub assignee: Option<String>,
    pub tags: Vec<String>,
    pub updated_at: String,
}

pub struct Feed {
    pub name: String,
    /// Of the person it belongs to
    pub lang: Lang,
    pub entries: Vec<Entry>,
}

impl Core {
    /// The same words for every reason, as with a read link.
    pub fn feed(&self, token: &str) -> Result<Feed> {
        let closed = || CoreError::NotFound("Dieses Abo gilt nicht mehr.".into());
        let mut conn = self.db();
        let tx = conn.transaction()?;
        type Row = (String, String, String, Option<String>, String);
        let row: Option<Row> = tx
            .query_row("SELECT id, account_id, scope, board_id, name FROM feeds WHERE token_hash = ?1", [util::sha256_hex(token)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            .optional()?;
        let (id, account, scope, board, mut name) = row.ok_or_else(closed)?;
        let who = auth::principal(&tx, &account, Channel::Web).map_err(|_| closed())?;
        if let Some(b) = &board {
            let ctx = Ctx::new(&tx, &who, "feed");
            ctx.role(b).map_err(|_| closed())?;
            name = tx.query_row("SELECT title FROM boards WHERE id = ?1", [b], |r| r.get(0))?;
        }
        let entries = {
            let mut stmt = tx.prepare(&format!(
                "SELECT n.id, n.title, n.due, n.due_time, b.id, b.title, w.name, n.tags, n.updated_at FROM notes n
                 JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL AND NOT b.template
                 JOIN access m ON m.board_id = b.id AND m.account_id = ?1 LEFT JOIN accounts w ON w.id = n.assignee_id
                 WHERE n.due IS NOT NULL AND NOT n.done AND n.deleted_at IS NULL AND n.archived_at IS NULL AND (?2 IS NULL OR b.id = ?2) AND (?2 IS NOT NULL OR {})
                   AND (?3 <> 'mine' OR n.assignee_id = ?1 OR EXISTS (SELECT 1 FROM json_each(n.helpers) WHERE value = ?1))
                 ORDER BY n.due DESC, n.id LIMIT {MAX_NOTES}", super::twins::once!("?1")))?;
            stmt.query_map(params![account, board, scope], |r| {
                Ok(Entry { id: r.get(0)?, title: r.get(1)?, day: r.get(2)?, time: r.get(3)?, board_id: r.get(4)?, board: r.get(5)?, assignee: r.get(6)?,
                    tags: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(), updated_at: r.get(8)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
        };
        // Calendars ask often; the hour is enough to know that it is in use.
        tx.execute("UPDATE feeds SET last_used_at = ?2 WHERE id = ?1 AND (last_used_at IS NULL OR substr(last_used_at, 1, 13) <> substr(?2, 1, 13))", params![id, util::now()])?;
        tx.commit()?;
        Ok(Feed { lang: who.lang, name, entries })
    }
}
