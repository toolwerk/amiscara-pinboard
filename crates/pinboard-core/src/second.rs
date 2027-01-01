//! A second factor for the sign-in with a password: codes of an
//! authenticator app (TOTP, RFC 6238) and a few for an emergency.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ring::hmac;
use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::{Channel, Principal};
use crate::ctx::Ctx;
use crate::error::{CoreError, Result};
use crate::{Core, util};

const STEP: i64 = 30;
const CODES: usize = 10;
/// A code has only six digits: after a few wrong ones there is a long pause.
const MAX_WRONG: u32 = 5;
const PAUSE: i64 = 15 * 60;
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|e| CoreError::Internal(e.to_string()))?;
    Ok(bytes)
}

fn base32(bytes: &[u8]) -> String {
    let (mut out, mut held, mut bits) = (String::new(), 0u32, 0);
    for b in bytes {
        held = (held << 8) | u32::from(*b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(ALPHABET[((held >> bits) & 31) as usize]));
        }
        held &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(char::from(ALPHABET[((held << (5 - bits)) & 31) as usize]));
    }
    out
}

fn totp(secret: &[u8], step: i64) -> String {
    let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret), &step.to_be_bytes());
    let tag = tag.as_ref();
    let at = usize::from(tag[tag.len() - 1] & 15);
    let n = u32::from_be_bytes([tag[at] & 127, tag[at + 1], tag[at + 2], tag[at + 3]]);
    format!("{:06}", n % 1_000_000)
}

/// The step a code belongs to, if it is one of now, a little before or
/// after, and later than the last one used.
fn step_of(secret: &[u8], code: &str, last: i64) -> Option<i64> {
    let now = util::unix_now() / STEP;
    // All are looked at, so the time tells nothing.
    (now - 1..=now + 1).filter(|s| *s > last && totp(secret, *s).bytes().zip(code.bytes()).fold(code.len() == 6, |same, (a, b)| same & (a == b))).max()
}

/// A picture for the app to scan, as the path of an SVG with square dots.
pub fn picture(text: &str) -> Result<Value> {
    let code = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).map_err(|e| CoreError::Internal(format!("{e:?}")))?;
    let path: String = (0..code.size()).flat_map(|y| (0..code.size()).map(move |x| (x, y))).filter(|(x, y)| code.get_module(*x, *y)).map(|(x, y)| format!("M{x} {y}h1v1h-1z")).collect();
    Ok(json!({"size": code.size(), "path": path}))
}

pub(crate) enum Entry {
    /// Nothing more is asked
    Open,
    /// A code is asked for and was not given
    Code,
    /// The server wants a second factor, and there is none yet
    SetUp(Value),
    /// The first code has worked: these are for an emergency
    Ready(Vec<String>),
}

impl Core {
    /// What to scan, and the secret to type. Stays the same until the first
    /// code has worked.
    fn second_offer(&self, account: &str) -> Result<Value> {
        let conn = self.db();
        let (email, waiting): (String, Option<String>) = conn.query_row("SELECT COALESCE(email, name), second_new FROM accounts WHERE id = ?1", [account], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let known = waiting.and_then(|w| self.vault.read(&w)).and_then(|w| STANDARD.decode(w).ok());
        let secret = match known {
            Some(s) => s,
            None => {
                let s = random::<20>()?.to_vec();
                conn.execute("UPDATE accounts SET second_new = ?2 WHERE id = ?1", params![account, self.vault.close(&STANDARD.encode(&s))?])?;
                s
            }
        };
        let text = base32(&secret);
        let label: String = email.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.@".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        let uri = format!("otpauth://totp/Pinboard:{label}?secret={text}&issuer=Pinboard");
        Ok(json!({"secret": text, "uri": uri, "qr": picture(&uri)?}))
    }

    fn second_guarded(&self, account: &str, check: impl FnOnce() -> Result<bool>) -> Result<()> {
        let now = util::unix_now();
        let lock = || self.wrong_codes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if lock().get(account).is_some_and(|(n, at)| *n >= MAX_WRONG && now - at < PAUSE) {
            return Err(CoreError::Invalid("Zu viele falsche Codes. Versuch es in einer Viertelstunde noch einmal.".into()));
        }
        if check()? {
            lock().remove(account);
            return Ok(());
        }
        let mut map = lock();
        map.retain(|_, (_, at)| now - *at < PAUSE);
        let entry = map.entry(account.to_owned()).or_insert((0, now));
        *entry = (entry.0 + 1, now);
        Err(CoreError::Invalid("Der Code stimmt nicht. Jeder gilt nur einmal und nur kurz.".into()))
    }

    /// Whether a code of the app or one for an emergency is right. Both are
    /// used up by that.
    fn second_matches(&self, account: &str, code: &str) -> Result<bool> {
        let code: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase();
        let conn = self.db();
        if code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) {
            let (sealed, last): (Option<String>, i64) = conn.query_row("SELECT second, second_step FROM accounts WHERE id = ?1", [account], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let Some(secret) = sealed.and_then(|s| self.vault.read(&s)).and_then(|s| STANDARD.decode(s).ok()) else {
                tracing_unreadable(account);
                return Err(CoreError::Conflict("Die Schlüsseldatei des Servers passt nicht mehr. Nimm einen Notfallcode oder wende dich an die Verwaltung.".into()));
            };
            let Some(step) = step_of(&secret, &code, last) else { return Ok(false) };
            conn.execute("UPDATE accounts SET second_step = ?2 WHERE id = ?1", params![account, step])?;
            return Ok(true);
        }
        Ok(conn.execute("DELETE FROM second_codes WHERE account_id = ?1 AND code_hash = ?2", params![account, util::sha256_hex(&code)])? > 0)
    }

    fn second_new_codes(&self, account: &str) -> Result<Vec<String>> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM second_codes WHERE account_id = ?1", [account])?;
        let mut out = Vec::new();
        for _ in 0..CODES {
            // 50 bits each: no need for a slow hash.
            let text: String = base32(&random::<7>()?).chars().take(10).collect();
            tx.execute("INSERT INTO second_codes (account_id, code_hash) VALUES (?1,?2)", params![account, util::sha256_hex(&text)])?;
            out.push(format!("{}-{}", &text[..5], &text[5..]));
        }
        tx.commit()?;
        Ok(out)
    }

    /// Takes the offered secret, if this code belongs to it.
    fn second_accept(&self, account: &str, code: &str) -> Result<Vec<String>> {
        let code: String = code.chars().filter(char::is_ascii_digit).collect();
        self.second_guarded(account, || {
            let conn = self.db();
            let sealed: Option<String> = conn.query_row("SELECT second_new FROM accounts WHERE id = ?1", [account], |r| r.get(0))?;
            let Some(secret) = sealed.as_deref().and_then(|s| self.vault.read(s)).and_then(|s| STANDARD.decode(s).ok()) else { return Ok(false) };
            let Some(step) = step_of(&secret, &code, 0) else { return Ok(false) };
            conn.execute("UPDATE accounts SET second = second_new, second_new = NULL, second_step = ?2 WHERE id = ?1", params![account, step])?;
            Ok(true)
        })?;
        self.second_new_codes(account)
    }

    /// After the right password: what else the sign-in needs.
    pub(crate) fn second_entry(&self, account: &str, code: Option<&str>) -> Result<Entry> {
        let on: bool = self.db().query_row("SELECT second IS NOT NULL FROM accounts WHERE id = ?1", [account], |r| r.get(0))?;
        let code = code.map(str::trim).filter(|c| !c.is_empty());
        match (on, code) {
            (true, None) => Ok(Entry::Code),
            (true, Some(c)) => self.second_guarded(account, || self.second_matches(account, c)).map(|()| Entry::Open),
            (false, _) if !self.policy().second_required => Ok(Entry::Open),
            (false, None) => self.second_offer(account).map(Entry::SetUp),
            (false, Some(c)) => self.second_accept(account, c).map(Entry::Ready),
        }
    }

    /// With the password once more, as with a passkey.
    fn second_self(&self, who: &Principal, password: &str) -> Result<()> {
        if who.channel != Channel::Web {
            return Err(CoreError::Forbidden);
        }
        let email: Option<String> = self.db().query_row("SELECT email FROM accounts WHERE id = ?1 AND password_hash IS NOT NULL", [&who.id], |r| r.get(0)).optional()?.flatten();
        let Some(email) = email else {
            return Err(CoreError::Invalid("Einen zweiten Faktor gibt es nur für Konten mit eigenem Passwort. Dein Konto kommt aus dem Anmeldedienst.".into()));
        };
        if self.check_password(&email, password, "Das Passwort stimmt nicht.")? == who.id { Ok(()) } else { Err(CoreError::Forbidden) }
    }

    pub fn second_start(&self, who: &Principal, password: &str) -> Result<Value> {
        self.second_self(who, password)?;
        let on: bool = self.db().query_row("SELECT second IS NOT NULL FROM accounts WHERE id = ?1", [&who.id], |r| r.get(0))?;
        if on {
            return Err(CoreError::Conflict("Der zweite Faktor ist schon eingerichtet. Schalte ihn zuerst aus.".into()));
        }
        self.second_offer(&who.id)
    }

    pub fn second_finish(&self, who: &Principal, code: &str) -> Result<Value> {
        if who.channel != Channel::Web {
            return Err(CoreError::Forbidden);
        }
        Ok(json!({"codes": self.second_accept(&who.id, code)?}))
    }

    /// New codes for an emergency; the old ones are gone.
    pub fn second_renew(&self, who: &Principal, password: &str) -> Result<Value> {
        self.second_self(who, password)?;
        let on: bool = self.db().query_row("SELECT second IS NOT NULL FROM accounts WHERE id = ?1", [&who.id], |r| r.get(0))?;
        if !on {
            return Err(CoreError::Conflict("Der zweite Faktor ist nicht eingerichtet.".into()));
        }
        Ok(json!({"codes": self.second_new_codes(&who.id)?}))
    }

    pub fn second_off(&self, who: &Principal, password: &str, code: &str) -> Result<Value> {
        self.second_self(who, password)?;
        if self.policy().second_required {
            return Err(CoreError::Invalid("Dieser Server verlangt einen zweiten Faktor.".into()));
        }
        self.second_guarded(&who.id, || self.second_matches(&who.id, code))?;
        clear(&self.db(), &who.id)?;
        Ok(json!({"ok": true}))
    }
}

fn tracing_unreadable(account: &str) {
    eprintln!("the second factor of {account} cannot be read: pinboard.key is another one");
}

pub(crate) fn clear(conn: &rusqlite::Connection, account: &str) -> Result<()> {
    conn.execute("UPDATE accounts SET second = NULL, second_new = NULL, second_step = 0 WHERE id = ?1", [account])?;
    conn.execute("DELETE FROM second_codes WHERE account_id = ?1", [account])?;
    Ok(())
}

pub(crate) fn state(ctx: &Ctx, _: crate::ops::Nothing) -> Result<Value> {
    let (on, left): (bool, i64) = ctx.tx.query_row("SELECT second IS NOT NULL, (SELECT COUNT(*) FROM second_codes WHERE account_id = a.id) FROM accounts a WHERE id = ?1", [&ctx.who.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(json!({"on": on, "codes_left": left, "required": ctx.second_required}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetArgs {
    /// Id, Name oder E-Mail-Adresse
    pub account: String,
}

/// For somebody who has lost the phone and the codes.
pub(crate) fn reset(ctx: &Ctx, a: ResetArgs) -> Result<Value> {
    crate::ops::accounts::admin(ctx)?;
    let id = crate::ops::accounts::find(ctx, &a.account)?;
    clear(ctx.tx, &id)?;
    Ok(json!({"ok": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_as_in_the_rfc() {
        // RFC 6238, appendix B, the last six digits.
        let secret = b"12345678901234567890";
        for (at, code) in [(59, "287082"), (1_111_111_109, "081804"), (1_234_567_890, "005924"), (20_000_000_000, "353130")] {
            assert_eq!(totp(secret, at / STEP), code);
        }
        assert_eq!(base32(secret), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(base32(b"fo"), "MZXQ");
    }
}
