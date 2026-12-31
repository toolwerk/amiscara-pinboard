//! Accounts and tokens.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::Nothing;
use crate::auth;
use crate::ctx::Ctx;
use crate::error::{CoreError, Result};
use crate::util;

fn admin(ctx: &Ctx) -> Result<()> {
    if ctx.who.is_admin { Ok(()) } else { Err(CoreError::Forbidden) }
}

/// An account by id, e-mail address or name.
pub(super) fn find(ctx: &Ctx, account: &str) -> Result<String> {
    let mut stmt = ctx.tx.prepare(
        "SELECT id FROM accounts WHERE disabled_at IS NULL AND (id = ?1 OR email = ?1 OR name = ?1 COLLATE NOCASE) LIMIT 2",
    )?;
    let ids: Vec<String> = stmt.query_map([account.trim()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    match ids.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(CoreError::NotFound(format!("Das Konto „{account}“ gibt es nicht."))),
        _ => Err(CoreError::Conflict(format!("„{account}“ passt auf mehrere Konten. Bitte die Id nehmen."))),
    }
}

pub fn list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare("SELECT id, name, kind, email, is_admin FROM accounts WHERE disabled_at IS NULL ORDER BY kind, name")?;
    let rows: Vec<Value> = stmt
        .query_map([], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
                      "email": if ctx.who.is_admin { r.get::<_, Option<String>>(3)? } else { None },
                      "is_admin": r.get::<_, bool>(4)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"accounts": rows}))
}

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    Person,
    Service,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    pub kind: AccountKind,
    pub name: String,
    pub email: Option<String>,
    pub password: Option<String>,
    #[serde(default)]
    pub is_admin: bool,
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    admin(ctx)?;
    let id = match a.kind {
        AccountKind::Person => {
            let (Some(email), Some(password)) = (&a.email, &a.password) else {
                return Err(CoreError::Invalid("Eine Person braucht E-Mail-Adresse und Passwort.".into()));
            };
            auth::insert_person(ctx.tx, &a.name, email, password, a.is_admin)?
        }
        AccountKind::Service => {
            if a.is_admin {
                return Err(CoreError::Invalid("Ein Dienst kann nicht zur Verwaltung gehören.".into()));
            }
            let id = util::new_id();
            ctx.tx.execute(
                "INSERT INTO accounts (id, kind, name, created_at) VALUES (?1,'service',?2,?3)",
                params![id, util::check_text(&a.name, "Der Name", 80)?, util::now()],
            )?;
            id
        }
    };
    Ok(json!({"id": id}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountArgs {
    /// Id, Name oder E-Mail-Adresse
    pub account: String,
}

pub fn disable(ctx: &Ctx, a: AccountArgs) -> Result<Value> {
    admin(ctx)?;
    let id = find(ctx, &a.account)?;
    if id == ctx.who.id {
        return Err(CoreError::Invalid("Das eigene Konto lässt sich nicht sperren.".into()));
    }
    ctx.tx.execute("UPDATE accounts SET disabled_at = ?2 WHERE id = ?1", params![id, util::now()])?;
    ctx.tx.execute("DELETE FROM sessions WHERE account_id = ?1", [&id])?;
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PasswordArgs {
    pub current: String,
    pub new: String,
}

pub fn password(ctx: &Ctx, a: PasswordArgs) -> Result<Value> {
    let hash: Option<String> = ctx.tx.query_row("SELECT password_hash FROM accounts WHERE id = ?1", [&ctx.who.id], |r| r.get(0))?;
    if !hash.is_some_and(|h| auth::password_matches(&a.current, &h)) {
        return Err(CoreError::Invalid("Das bisherige Passwort stimmt nicht.".into()));
    }
    ctx.tx.execute("UPDATE accounts SET password_hash = ?2 WHERE id = ?1", params![ctx.who.id, auth::hash_password(&a.new)?])?;
    Ok(json!({"ok": true}))
}

/// Own tokens; administrators also those of services, never of people.
fn may_manage_tokens(ctx: &Ctx, account: &str) -> Result<bool> {
    let kind: String = ctx.tx.query_row("SELECT kind FROM accounts WHERE id = ?1", [account], |r| r.get(0))?;
    Ok(account == ctx.who.id || (ctx.who.is_admin && kind == "service"))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TokenArgs {
    /// Wofür das Token ist, zum Beispiel „Laptop“
    pub name: String,
    /// Konto des Dienstes; ohne Angabe das eigene
    pub account: Option<String>,
}

pub fn token_create(ctx: &Ctx, a: TokenArgs) -> Result<Value> {
    let account = match &a.account {
        Some(name) => find(ctx, name)?,
        None => ctx.who.id.clone(),
    };
    if !may_manage_tokens(ctx, &account)? {
        return Err(CoreError::Forbidden);
    }
    let secret = format!("pin_{}", util::random_secret()?);
    let id = util::new_id();
    let prefix: String = secret.chars().take(10).collect();
    ctx.tx.execute(
        "INSERT INTO tokens (id, account_id, name, prefix, token_hash, created_at) VALUES (?1,?2,?3,?4,?5,?6)",
        params![id, account, util::check_text(&a.name, "Der Name", 80)?, prefix, util::sha256_hex(&secret), util::now()],
    )?;
    Ok(json!({"id": id, "token": secret}))
}

pub fn token_list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare(
        "SELECT t.id, t.name, t.prefix, t.created_at, t.last_used_at, a.id, a.name FROM tokens t JOIN accounts a ON a.id = t.account_id
         WHERE t.revoked_at IS NULL AND (a.id = ?1 OR (?2 AND a.kind = 'service')) ORDER BY t.created_at DESC",
    )?;
    let rows: Vec<Value> = stmt
        .query_map(params![ctx.who.id, ctx.who.is_admin], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "prefix": r.get::<_, String>(2)?,
                      "created_at": r.get::<_, String>(3)?, "last_used_at": r.get::<_, Option<String>>(4)?,
                      "account_id": r.get::<_, String>(5)?, "account": r.get::<_, String>(6)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"tokens": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TokenRevokeArgs {
    /// Id aus token_list
    pub token: String,
}

pub fn token_revoke(ctx: &Ctx, a: TokenRevokeArgs) -> Result<Value> {
    let account: Option<String> = ctx.tx.query_row("SELECT account_id FROM tokens WHERE id = ?1", [&a.token], |r| r.get(0)).optional()?;
    let account = account.ok_or_else(|| CoreError::NotFound("Dieses Token gibt es nicht.".into()))?;
    if !may_manage_tokens(ctx, &account)? {
        return Err(CoreError::NotFound("Dieses Token gibt es nicht.".into()));
    }
    ctx.tx.execute("UPDATE tokens SET revoked_at = ?2 WHERE id = ?1", params![a.token, util::now()])?;
    Ok(json!({"ok": true}))
}
