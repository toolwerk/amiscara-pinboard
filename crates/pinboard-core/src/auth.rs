//! Accounts, sessions and tokens. A person signs in with a password, a
//! service account (AI, script) only with a token.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng};
use argon2::Argon2;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::Core;
use crate::error::{CoreError, Result};
use crate::util;

/// How a call came in; it is part of the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Web,
    Api,
    Cli,
    Mcp,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Api => "api",
            Self::Cli => "cli",
            Self::Mcp => "mcp",
        }
    }
}

/// Who calls.
#[derive(Debug, Clone, Serialize)]
pub struct Principal {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub is_admin: bool,
    #[serde(skip)]
    pub channel: Channel,
}

const SESSION_SECONDS: i64 = 30 * 24 * 3600;
const MAX_FAILURES: u32 = 5;
const LOCK_SECONDS: i64 = 60;
pub const MIN_PASSWORD: usize = 10;

pub(crate) fn hash_password(password: &str) -> Result<String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(CoreError::Invalid(format!(
            "Das Passwort braucht mindestens {MIN_PASSWORD} Zeichen."
        )));
    }
    Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|h| h.to_string())
        .map_err(|e| CoreError::Internal(e.to_string()))
}

pub(crate) fn password_matches(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

pub(crate) fn check_email(email: &str) -> Result<String> {
    let email = email.trim();
    let valid = email.len() <= 200
        && !email.contains(char::is_whitespace)
        && email.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.'));
    if valid {
        Ok(email.to_lowercase())
    } else {
        Err(CoreError::Invalid("Das ist keine gültige E-Mail-Adresse.".into()))
    }
}

pub(crate) fn insert_person(conn: &Connection, name: &str, email: &str, password: &str, admin: bool) -> Result<String> {
    let name = util::check_text(name, "Der Name", 80)?;
    let email = check_email(email)?;
    let hash = hash_password(password)?;
    let taken: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM accounts WHERE email = ?1)", [&email], |r| r.get(0))?;
    if taken {
        return Err(CoreError::Conflict("Für diese E-Mail-Adresse gibt es schon ein Konto.".into()));
    }
    let id = util::new_id();
    conn.execute(
        "INSERT INTO accounts (id, kind, name, email, password_hash, is_admin, created_at) VALUES (?1,'person',?2,?3,?4,?5,?6)",
        params![id, name, email, hash, admin, util::now()],
    )?;
    Ok(id)
}

fn principal(conn: &Connection, id: &str, channel: Channel) -> Result<Principal> {
    conn.query_row(
        "SELECT id, name, kind, is_admin FROM accounts WHERE id = ?1 AND disabled_at IS NULL",
        [id],
        |r| Ok(Principal { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, is_admin: r.get(3)?, channel }),
    )
    .optional()?
    .ok_or(CoreError::Unauthenticated)
}

impl Core {
    /// True until the first account exists.
    pub fn needs_setup(&self) -> Result<bool> {
        Ok(self.db().query_row("SELECT NOT EXISTS (SELECT 1 FROM accounts)", [], |r| r.get(0))?)
    }

    /// First start: the first person becomes administrator and gets the
    /// overview board. Works exactly once.
    pub fn setup(&self, name: &str, email: &str, password: &str) -> Result<Principal> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let empty: bool = tx.query_row("SELECT NOT EXISTS (SELECT 1 FROM accounts)", [], |r| r.get(0))?;
        if !empty {
            return Err(CoreError::Conflict("Pinboard ist schon eingerichtet.".into()));
        }
        let id = insert_person(&tx, name, email, password, true)?;
        let who = principal(&tx, &id, Channel::Web)?;
        crate::ops::boards::insert(&tx, &who, "Übersicht", "mixed", &[])?;
        tx.commit()?;
        Ok(who)
    }

    /// Checks e-mail and password and opens a session. Returns its secret.
    pub fn login(&self, email: &str, password: &str) -> Result<String> {
        let key = email.trim().to_lowercase();
        let now = util::unix_now();
        {
            let map = self.failures.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if map.get(&key).is_some_and(|(n, at)| *n >= MAX_FAILURES && now - at < LOCK_SECONDS) {
                return Err(CoreError::RateLimited);
            }
        }
        let found: Option<(String, String)> = self
            .db()
            .query_row(
                "SELECT id, password_hash FROM accounts WHERE email = ?1 AND password_hash IS NOT NULL AND disabled_at IS NULL",
                [&key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        // The hash is checked without the lock on the database: it takes
        // time on purpose. Unknown addresses cost the same.
        let ok = match &found {
            Some((_, hash)) => password_matches(password, hash),
            None => {
                let _ = hash_password("ein-passwort-das-niemand-hat");
                false
            }
        };
        let mut map = self.failures.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (true, Some((id, _))) = (ok, found) else {
            map.retain(|_, (_, at)| now - *at < LOCK_SECONDS);
            let entry = map.entry(key).or_insert((0, now));
            *entry = (entry.0 + 1, now);
            return Err(CoreError::Invalid("E-Mail-Adresse oder Passwort stimmt nicht.".into()));
        };
        map.remove(&key);
        drop(map);
        self.open_session(&id)
    }

    pub fn open_session(&self, account: &str) -> Result<String> {
        let secret = util::random_secret()?;
        let conn = self.db();
        conn.execute("DELETE FROM sessions WHERE expires_at < ?1", [util::unix_now()])?;
        conn.execute(
            "INSERT INTO sessions (token_hash, account_id, created_at, expires_at) VALUES (?1,?2,?3,?4)",
            params![util::sha256_hex(&secret), account, util::now(), util::unix_now() + SESSION_SECONDS],
        )?;
        Ok(secret)
    }

    pub fn session(&self, secret: &str) -> Result<Principal> {
        let conn = self.db();
        let id: Option<String> = conn
            .query_row(
                "SELECT account_id FROM sessions WHERE token_hash = ?1 AND expires_at > ?2",
                params![util::sha256_hex(secret), util::unix_now()],
                |r| r.get(0),
            )
            .optional()?;
        principal(&conn, &id.ok_or(CoreError::Unauthenticated)?, Channel::Web)
    }

    pub fn logout(&self, secret: &str) -> Result<()> {
        self.db().execute("DELETE FROM sessions WHERE token_hash = ?1", [util::sha256_hex(secret)])?;
        Ok(())
    }

    /// A token of the command line, a script or an AI.
    pub fn token(&self, secret: &str, channel: Channel) -> Result<Principal> {
        let conn = self.db();
        let row: Option<(String, String)> = conn
            .query_row(
                "SELECT id, account_id FROM tokens WHERE token_hash = ?1 AND revoked_at IS NULL",
                [util::sha256_hex(secret)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (token, account) = row.ok_or(CoreError::Unauthenticated)?;
        let who = principal(&conn, &account, channel)?;
        conn.execute("UPDATE tokens SET last_used_at = ?2 WHERE id = ?1", params![token, util::now()])?;
        Ok(who)
    }

    /// New password from the command line of the server, for a lost one.
    pub fn reset_password(&self, email: &str, password: &str) -> Result<()> {
        let hash = hash_password(password)?;
        let conn = self.db();
        let n = conn.execute("UPDATE accounts SET password_hash = ?2 WHERE email = ?1", params![check_email(email)?, hash])?;
        if n == 0 {
            return Err(CoreError::NotFound("Zu dieser E-Mail-Adresse gibt es kein Konto.".into()));
        }
        conn.execute("DELETE FROM sessions WHERE account_id = (SELECT id FROM accounts WHERE email = ?1)", [check_email(email)?])?;
        Ok(())
    }
}
