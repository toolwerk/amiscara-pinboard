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

pub(crate) fn admin(ctx: &Ctx) -> Result<()> {
    if ctx.who.is_admin { Ok(()) } else { Err(CoreError::Forbidden) }
}

/// An account by id, e-mail address or name.
pub(crate) fn find(ctx: &Ctx, account: &str) -> Result<String> {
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

pub fn whoami(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare("SELECT DISTINCT g.name FROM group_members m JOIN groups g ON g.id = m.group_id WHERE m.account_id = ?1 ORDER BY g.name")?;
    let groups: Vec<String> = stmt.query_map([&ctx.who.id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let email: Option<String> = ctx.tx.query_row("SELECT email FROM accounts WHERE id = ?1", [&ctx.who.id], |r| r.get(0))?;
    Ok(json!({"id": ctx.who.id, "name": ctx.who.name, "email": email, "kind": ctx.who.kind, "is_admin": ctx.who.is_admin, "groups": groups}))
}

/// Everybody sees the names, to share boards; the rest only administrators.
pub fn list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare(
        "SELECT a.id, a.name, a.kind, a.email, a.is_admin, a.disabled_at IS NOT NULL, a.password_hash IS NOT NULL, a.second IS NOT NULL,
           EXISTS (SELECT 1 FROM identities i WHERE i.account_id = a.id),
           (SELECT json_group_array(name) FROM (SELECT DISTINCT g.name FROM group_members m JOIN groups g ON g.id = m.group_id WHERE m.account_id = a.id ORDER BY g.name))
         FROM accounts a WHERE a.disabled_at IS NULL OR ?1 ORDER BY a.kind, a.name",
    )?;
    let rows: Vec<Value> = stmt
        .query_map([ctx.who.is_admin], |r| {
            let mut row = json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
                "is_admin": r.get::<_, bool>(4)?, "disabled": r.get::<_, bool>(5)?});
            if ctx.who.is_admin {
                row["email"] = json!(r.get::<_, Option<String>>(3)?);
                row["has_password"] = json!(r.get::<_, bool>(6)?);
                row["external"] = json!(r.get::<_, bool>(8)?);
                row["second_factor"] = json!(r.get::<_, bool>(7)?);
                row["groups"] = serde_json::from_str(&r.get::<_, String>(9)?).unwrap_or_default();
            }
            Ok(row)
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({"accounts": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateArgs {
    /// Id, Name oder E-Mail-Adresse
    pub account: String,
    pub name: Option<String>,
    pub email: Option<String>,
    /// Gehört zur Verwaltung
    pub is_admin: Option<bool>,
}

pub fn update(ctx: &Ctx, a: UpdateArgs) -> Result<Value> {
    admin(ctx)?;
    let id = find(ctx, &a.account)?;
    let service: bool = ctx.tx.query_row("SELECT kind = 'service' FROM accounts WHERE id = ?1", [&id], |r| r.get(0))?;
    if let Some(name) = &a.name {
        ctx.tx.execute("UPDATE accounts SET name = ?2 WHERE id = ?1", params![id, util::check_text(name, "Der Name", 80)?])?;
    }
    if service && (a.email.is_some() || a.is_admin == Some(true)) {
        return Err(CoreError::Invalid("Ein Dienst hat keine E-Mail-Adresse und gehört nicht zur Verwaltung.".into()));
    }
    if let Some(email) = &a.email {
        let email = auth::check_email(email)?;
        let taken: bool = ctx.tx.query_row("SELECT EXISTS (SELECT 1 FROM accounts WHERE email = ?1 AND id <> ?2)", [&email, &id], |r| r.get(0))?;
        if taken {
            return Err(CoreError::Conflict("Für diese E-Mail-Adresse gibt es schon ein Konto.".into()));
        }
        ctx.tx.execute("UPDATE accounts SET email = ?2 WHERE id = ?1", params![id, email])?;
    }
    if let Some(on) = a.is_admin {
        // So there is always somebody left who administrates.
        if !on && id == ctx.who.id {
            return Err(CoreError::Invalid("Die eigene Verwaltung kann nur jemand anderes aus der Verwaltung beenden.".into()));
        }
        ctx.tx.execute("UPDATE accounts SET is_admin = ?2 WHERE id = ?1", params![id, on])?;
    }
    Ok(json!({"ok": true}))
}

pub fn enable(ctx: &Ctx, a: AccountArgs) -> Result<Value> {
    admin(ctx)?;
    let n = ctx.tx.execute(
        "UPDATE accounts SET disabled_at = NULL WHERE disabled_at IS NOT NULL AND id = (SELECT id FROM accounts
         WHERE disabled_at IS NOT NULL AND (id = ?1 OR email = ?1 OR name = ?1 COLLATE NOCASE) LIMIT 1)",
        [a.account.trim()],
    )?;
    if n == 0 { Err(CoreError::NotFound(format!("Ein gesperrtes Konto „{}“ gibt es nicht.", a.account))) } else { Ok(json!({"ok": true})) }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetArgs {
    /// Id, Name oder E-Mail-Adresse
    pub account: String,
    pub password: String,
}

/// A new password for somebody who has lost theirs. Ends all sessions and takes
/// the passkeys and the second factor away.
pub fn password_reset(ctx: &Ctx, a: ResetArgs) -> Result<Value> {
    admin(ctx)?;
    let id = find(ctx, &a.account)?;
    let able: bool = ctx.tx.query_row("SELECT kind = 'person' AND email IS NOT NULL FROM accounts WHERE id = ?1", [&id], |r| r.get(0))?;
    if !able {
        return Err(CoreError::Invalid("Ein Passwort braucht eine Person mit E-Mail-Adresse.".into()));
    }
    ctx.tx.execute("UPDATE accounts SET password_hash = ?2 WHERE id = ?1", params![id, auth::hash_password(&a.password)?])?;
    ctx.tx.execute("DELETE FROM sessions WHERE account_id = ?1", [&id])?;
    ctx.tx.execute("DELETE FROM passkeys WHERE account_id = ?1", [&id])?;
    crate::second::clear(ctx.tx, &id)?;
    Ok(json!({"ok": true}))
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
            let id = auth::insert_person(ctx.tx, &a.name, email, password, a.is_admin)?;
            auth::first_board(ctx.tx, &id, ctx.who.lang)?;
            ctx.tx.execute("UPDATE accounts SET lang = '' WHERE id = ?1", [&id])?;
            id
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
