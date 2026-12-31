//! Groups of accounts. A board shared with a group is open to everybody
//! who belongs to it at that moment.

use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Nothing, accounts};
use crate::ctx::Ctx;
use crate::error::{CoreError, Result};
use crate::util;

/// A group by id or name.
pub(super) fn find(ctx: &Ctx, group: &str) -> Result<String> {
    let mut stmt = ctx.tx.prepare("SELECT id FROM groups WHERE id = ?1 OR name = ?1 LIMIT 2")?;
    let ids: Vec<String> = stmt.query_map([group.trim()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    match ids.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(CoreError::NotFound(format!("Die Gruppe „{group}“ gibt es nicht."))),
        _ => Err(CoreError::Conflict(format!("„{group}“ gibt es hier und im Anmeldedienst. Bitte die Id nehmen."))),
    }
}

pub(super) fn name_of(ctx: &Ctx, id: &str) -> Result<String> {
    Ok(ctx.tx.query_row("SELECT name FROM groups WHERE id = ?1", [id], |r| r.get(0))?)
}

pub(super) fn people(ctx: &Ctx, group: &str) -> Result<Vec<Value>> {
    let mut stmt = ctx.tx.prepare(
        "SELECT a.id, a.name, a.kind, MAX(m.source = 'oidc') FROM group_members m JOIN accounts a ON a.id = m.account_id
         WHERE m.group_id = ?1 AND a.disabled_at IS NULL GROUP BY a.id ORDER BY a.kind, a.name",
    )?;
    Ok(stmt
        .query_map([group], |r| Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?, "external": r.get::<_, bool>(3)?})))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare("SELECT id, name, source = 'oidc' FROM groups ORDER BY name")?;
    let rows: Vec<(String, String, bool)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
    let groups = rows
        .into_iter()
        .map(|(id, name, external)| Ok(json!({"members": people(ctx, &id)?, "id": id, "name": name, "external": external})))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"groups": groups}))
}

fn free_name(ctx: &Ctx, name: &str, except: &str) -> Result<String> {
    let name = util::check_text(name, "Der Name", 200)?;
    let taken: bool = ctx.tx.query_row("SELECT EXISTS (SELECT 1 FROM groups WHERE source = 'local' AND name = ?1 AND id <> ?2)", [&name, except], |r| r.get(0))?;
    if taken { Err(CoreError::Conflict(format!("Die Gruppe „{name}“ gibt es schon."))) } else { Ok(name) }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    pub name: String,
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    accounts::admin(ctx)?;
    let name = free_name(ctx, &a.name, "")?;
    let id = util::new_id();
    ctx.tx.execute("INSERT INTO groups (id, source, name, created_at) VALUES (?1,'local',?2,?3)", params![id, name, util::now()])?;
    Ok(json!({"id": id}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameArgs {
    /// Id oder Name
    pub group: String,
    pub name: String,
}

pub fn rename(ctx: &Ctx, a: RenameArgs) -> Result<Value> {
    accounts::admin(ctx)?;
    let id = find(ctx, &a.group)?;
    let external: bool = ctx.tx.query_row("SELECT source = 'oidc' FROM groups WHERE id = ?1", [&id], |r| r.get(0))?;
    if external {
        return Err(CoreError::Invalid("Diese Gruppe kommt aus dem Anmeldedienst und wird dort umbenannt.".into()));
    }
    ctx.tx.execute("UPDATE groups SET name = ?2 WHERE id = ?1", params![id, free_name(ctx, &a.name, &id)?])?;
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GroupArgs {
    /// Id oder Name
    pub group: String,
}

pub fn delete(ctx: &Ctx, a: GroupArgs) -> Result<Value> {
    accounts::admin(ctx)?;
    ctx.tx.execute("DELETE FROM groups WHERE id = ?1", [find(ctx, &a.group)?])?;
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemberArgs {
    /// Id oder Name
    pub group: String,
    /// Id, Name oder E-Mail-Adresse
    pub account: String,
}

pub fn member_add(ctx: &Ctx, a: MemberArgs) -> Result<Value> {
    accounts::admin(ctx)?;
    ctx.tx.execute(
        "INSERT OR IGNORE INTO group_members (group_id, account_id, source) VALUES (?1,?2,'local')",
        params![find(ctx, &a.group)?, accounts::find(ctx, &a.account)?],
    )?;
    Ok(json!({"ok": true}))
}

pub fn member_remove(ctx: &Ctx, a: MemberArgs) -> Result<Value> {
    accounts::admin(ctx)?;
    let (group, account) = (find(ctx, &a.group)?, accounts::find(ctx, &a.account)?);
    ctx.tx.execute("DELETE FROM group_members WHERE group_id = ?1 AND account_id = ?2 AND source = 'local'", params![group, account])?;
    let rest: bool = ctx.tx.query_row("SELECT EXISTS (SELECT 1 FROM group_members WHERE group_id = ?1 AND account_id = ?2)", params![group, account], |r| r.get(0))?;
    if rest {
        return Err(CoreError::Invalid("Diese Mitgliedschaft kommt aus dem Anmeldedienst und wird dort beendet.".into()));
    }
    Ok(json!({"ok": true}))
}

/// At every sign-in the service says to which groups a person belongs.
pub(crate) fn follow_service(conn: &Connection, account: &str, names: &[String]) -> Result<()> {
    conn.execute("DELETE FROM group_members WHERE account_id = ?1 AND source = 'oidc'", [account])?;
    for name in names {
        // Keycloak writes the path of a group with a slash in front.
        let name: String = name.trim().trim_start_matches('/').chars().filter(|c| !c.is_control()).take(200).collect();
        if name.is_empty() {
            continue;
        }
        let known: Option<String> = conn.query_row("SELECT id FROM groups WHERE source = 'oidc' AND name = ?1", [&name], |r| r.get(0)).optional()?;
        let id = match known {
            Some(id) => id,
            None => {
                let id = util::new_id();
                conn.execute("INSERT INTO groups (id, source, name, created_at) VALUES (?1,'oidc',?2,?3)", params![id, name, util::now()])?;
                id
            }
        };
        conn.execute("INSERT OR IGNORE INTO group_members (group_id, account_id, source) VALUES (?1,?2,'oidc')", params![id, account])?;
    }
    Ok(())
}
