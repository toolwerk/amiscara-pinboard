//! Accounts, sessions and tokens. A person signs in with a password, a
//! service account (AI, script) only with a token.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng};
use argon2::Argon2;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::lang::Lang;
use crate::Core;
use crate::error::{CoreError, Result};
use crate::second::Entry;
use crate::util;

/// How a call came in; it is part of the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Web,
    Api,
    Cli,
    Mcp,
    /// Taken over from there by the comparison
    Nextcloud,
    Github,
    /// A mail to the board
    Mail,
    /// The server itself, such as the archive at night
    Auto,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Api => "api",
            Self::Cli => "cli",
            Self::Mcp => "mcp",
            Self::Nextcloud => "nextcloud",
            Self::Github => "github",
            Self::Mail => "mail",
            Self::Auto => "auto",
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
    /// For the names the server makes up
    #[serde(skip)]
    pub lang: Lang,
}

/// How far a sign-in with a password has come.
pub enum SignIn {
    /// Done. codes: for an emergency, only right after the set-up
    Open { session: String, codes: Vec<String> },
    /// A code of the second factor is missing
    Code,
    /// The second factor has to be set up first: what to scan
    SetUp(serde_json::Value),
}

/// A person as an outside sign-in service describes them.
#[derive(Debug, Clone)]
pub struct External {
    pub issuer: String,
    pub subject: String,
    pub name: String,
    pub email: Option<String>,
    pub email_verified: bool,
    /// None: the service does not decide who administrates
    pub admin: Option<bool>,
    /// All groups of the person over there
    pub groups: Vec<String>,
}

pub const SESSION_SECONDS: i64 = 30 * 24 * 3600;
/// Shorter with an outside service, so that a lock there soon counts here.
pub const EXTERNAL_SESSION_SECONDS: i64 = 12 * 3600;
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

pub(crate) fn principal(conn: &Connection, id: &str, channel: Channel) -> Result<Principal> {
    conn.query_row(
        "SELECT id, name, kind, is_admin, lang FROM accounts WHERE id = ?1 AND disabled_at IS NULL",
        [id],
        |r| Ok(Principal { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, is_admin: r.get(3)?, channel, lang: Lang::from_tag(&r.get::<_, String>(4)?).unwrap_or_default() }),
    )
    .optional()?
    .ok_or(CoreError::Unauthenticated)
}

const FIRST_BOARD: &str = "Übersicht";

/// Every person starts with a board of their own.
pub(crate) fn first_board(conn: &Connection, account: &str, lang: Lang) -> Result<()> {
    conn.execute("UPDATE accounts SET lang = ?2 WHERE id = ?1", [account, lang.as_str()])?;
    let who = principal(conn, account, Channel::Web)?;
    crate::ops::boards::insert(conn, &who, &lang.say(FIRST_BOARD), "mixed", &[])?;
    Ok(())
}

impl Core {
    /// True until the first account exists.
    pub fn needs_setup(&self) -> Result<bool> {
        Ok(self.db().query_row("SELECT NOT EXISTS (SELECT 1 FROM accounts)", [], |r| r.get(0))?)
    }

    /// First start: the first person becomes administrator and gets the
    /// overview board. Works exactly once.
    pub fn setup(&self, name: &str, email: &str, password: &str) -> Result<Principal> {
        self.setup_in(name, email, password, Lang::De)
    }

    pub fn setup_in(&self, name: &str, email: &str, password: &str, lang: Lang) -> Result<Principal> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let empty: bool = tx.query_row("SELECT NOT EXISTS (SELECT 1 FROM accounts)", [], |r| r.get(0))?;
        if !empty {
            return Err(CoreError::Conflict("Pinboard ist schon eingerichtet.".into()));
        }
        let id = insert_person(&tx, name, email, password, true)?;
        first_board(&tx, &id, lang)?;
        let who = principal(&tx, &id, Channel::Web)?;
        tx.commit()?;
        Ok(who)
    }

    /// Checks e-mail and password and opens a session. Returns its secret.
    /// Only for accounts without a second factor.
    pub fn login(&self, email: &str, password: &str) -> Result<String> {
        match self.sign_in(email, password, None)? {
            SignIn::Open { session, .. } => Ok(session),
            _ => Err(CoreError::Invalid("Es fehlt der zweite Faktor.".into())),
        }
    }

    /// The same with a second factor, if the account or the server wants
    /// one. Without a code the answer says what is missing.
    pub fn sign_in(&self, email: &str, password: &str, code: Option<&str>) -> Result<SignIn> {
        let account = self.check_password(email, password, "E-Mail-Adresse oder Passwort stimmt nicht.")?;
        let codes = match self.second_entry(&account, code)? {
            Entry::Open => Vec::new(),
            Entry::Ready(codes) => codes,
            Entry::Code => return Ok(SignIn::Code),
            Entry::SetUp(offer) => return Ok(SignIn::SetUp(offer)),
        };
        Ok(SignIn::Open { session: self.open_session(&account)?, codes })
    }

    /// Whoever is in with a password alone signs in anew, once the server
    /// wants a second factor.
    pub fn second_enforce(&self) -> Result<()> {
        if self.policy().second_required {
            self.db().execute(
                "DELETE FROM sessions WHERE account_id IN (SELECT id FROM accounts WHERE password_hash IS NOT NULL AND second IS NULL
                   AND NOT EXISTS (SELECT 1 FROM identities i WHERE i.account_id = accounts.id) AND NOT EXISTS (SELECT 1 FROM passkeys p WHERE p.account_id = accounts.id))", [])?;
        }
        Ok(())
    }

    /// The account of an address with its password, with a pause after many
    /// wrong ones.
    pub(crate) fn check_password(&self, email: &str, password: &str, wrong: &str) -> Result<String> {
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
            return Err(CoreError::Invalid(wrong.into()));
        };
        map.remove(&key);
        Ok(id)
    }

    /// Signs in a person from an outside service and returns the secret of
    /// the session. The first time the account is found by a confirmed
    /// e-mail address or created.
    pub fn login_external(&self, e: &External) -> Result<String> {
        self.login_external_in(e, Lang::De)
    }

    pub fn login_external_in(&self, e: &External, lang: Lang) -> Result<String> {
        let account = {
            let mut conn = self.db();
            let tx = conn.transaction()?;
            let known: Option<String> = tx
                .query_row("SELECT account_id FROM identities WHERE issuer = ?1 AND subject = ?2", [&e.issuer, &e.subject], |r| r.get(0))
                .optional()?;
            let id = match known {
                Some(id) => id,
                None => {
                    let email = e.email.as_deref().and_then(|m| check_email(m).ok());
                    let same: Option<String> = match &email {
                        Some(m) => tx.query_row("SELECT id FROM accounts WHERE email = ?1", [m], |r| r.get(0)).optional()?,
                        None => None,
                    };
                    let id = match same {
                        // Anybody could type a foreign address over there.
                        Some(_) if !e.email_verified => {
                            return Err(CoreError::Conflict("Für diese E-Mail-Adresse gibt es schon ein Konto, sie ist aber im Anmeldedienst nicht bestätigt.".into()));
                        }
                        Some(id) => id,
                        None => {
                            let id = util::new_id();
                            let name: String = e.name.chars().filter(|c| !c.is_control()).take(80).collect();
                            tx.execute(
                                "INSERT INTO accounts (id, kind, name, email, created_at) VALUES (?1,'person',?2,?3,?4)",
                                params![id, util::check_text(&name, "Der Name", 80)?, email, util::now()],
                            )?;
                            first_board(&tx, &id, lang)?;
                            id
                        }
                    };
                    tx.execute("INSERT INTO identities (issuer, subject, account_id, created_at) VALUES (?1,?2,?3,?4)", params![e.issuer, e.subject, id, util::now()])?;
                    id
                }
            };
            principal(&tx, &id, Channel::Web).map_err(|_| CoreError::Forbidden)?;
            if let Some(admin) = e.admin {
                // An account with an own password keeps what it was given here.
                tx.execute("UPDATE accounts SET is_admin = CASE WHEN password_hash IS NULL THEN ?2 ELSE max(is_admin, ?2) END WHERE id = ?1", params![id, admin])?;
            }
            crate::ops::groups::follow_service(&tx, &id, &e.groups)?;
            tx.commit()?;
            id
        };
        self.open_session_for(&account, EXTERNAL_SESSION_SECONDS)
    }

    /// The language somebody uses in the browser; mails then come in it too.
    /// Somebody else has made the account: on the first visit its board gets
    /// its name in the language of the person.
    pub fn speaks(&self, who: &Principal) -> Result<()> {
        let conn = self.db();
        let before: String = conn.query_row("SELECT lang FROM accounts WHERE id = ?1", [&who.id], |r| r.get(0))?;
        if before == who.lang.as_str() {
            return Ok(());
        }
        if before.is_empty() {
            let names = [Lang::De, Lang::En].map(|l| l.say(FIRST_BOARD));
            conn.execute("UPDATE boards SET title = ?2 WHERE created_by = ?1 AND title IN (?3, ?4)", [&who.id, &who.lang.say(FIRST_BOARD), &names[0], &names[1]])?;
        }
        conn.execute("UPDATE accounts SET lang = ?2 WHERE id = ?1", [&who.id, who.lang.as_str()])?;
        Ok(())
    }

    /// Whether the account can sign in without an outside service.
    pub fn has_password(&self, account: &str) -> Result<bool> {
        Ok(self.db().query_row("SELECT password_hash IS NOT NULL FROM accounts WHERE id = ?1", [account], |r| r.get(0))?)
    }

    pub fn open_session(&self, account: &str) -> Result<String> {
        self.open_session_for(account, SESSION_SECONDS)
    }

    fn open_session_for(&self, account: &str, seconds: i64) -> Result<String> {
        let secret = util::random_secret()?;
        let conn = self.db();
        conn.execute("DELETE FROM sessions WHERE expires_at < ?1", [util::unix_now()])?;
        conn.execute(
            "INSERT INTO sessions (token_hash, account_id, created_at, expires_at) VALUES (?1,?2,?3,?4)",
            params![util::sha256_hex(&secret), account, util::now(), util::unix_now() + seconds],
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
        // A fresh start: whoever was in must prove themselves anew.
        for table in ["sessions", "passkeys"] {
            conn.execute(&format!("DELETE FROM {table} WHERE account_id = (SELECT id FROM accounts WHERE email = ?1)"), [check_email(email)?])?;
        }
        let id: String = conn.query_row("SELECT id FROM accounts WHERE email = ?1", [check_email(email)?], |r| r.get(0))?;
        crate::second::clear(&conn, &id)?;
        Ok(())
    }
}
