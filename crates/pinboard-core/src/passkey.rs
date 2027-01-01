//! Signing in with a passkey (WebAuthn): the device holds a private key and
//! signs a challenge, here lies only the public half.
//!
//! Attestation is not asked for, because it would only tell the make of
//! the device. So the browser may hand over the key in the common form
//! (SPKI) and nothing here has to read CBOR.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ring::{digest, hmac, signature};
use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::{Channel, Principal};
use crate::ctx::Ctx;
use crate::error::{CoreError, Result};
use crate::ops::Nothing;
use crate::{Core, util};

const CHALLENGE_SECONDS: i64 = 300;
const MAX_PASSKEYS: i64 = 20;
const ES256: i64 = -7;
const EDDSA: i64 = -8;
const RS256: i64 = -257;

/// Where the browser is. A passkey belongs to this address for ever.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// The host without a port
    pub id: String,
    /// Scheme, host and port as the browser writes them
    pub origin: String,
}

impl Site {
    /// Browsers allow passkeys on HTTPS with a name, and on localhost.
    pub fn of(address: &str) -> Option<Self> {
        let (scheme, rest) = address.trim().split_once("://")?;
        let host = rest.split(['/', '?', '#']).next()?.to_lowercase();
        let name = host.rsplit_once(':').map_or(host.as_str(), |(name, port)| if port.bytes().all(|b| b.is_ascii_digit()) { name } else { host.as_str() });
        let local = name == "localhost" || name.ends_with(".localhost");
        let named = !name.is_empty() && name.parse::<std::net::Ipv4Addr>().is_err() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b));
        let standard = match scheme {
            "https" => ":443",
            "http" if local => ":80",
            _ => return None,
        };
        named.then(|| Self { id: name.to_owned(), origin: format!("{scheme}://{}", host.strip_suffix(standard).unwrap_or(&host)) })
    }
}

/// The challenges carry their own proof, so asking for many costs nothing.
pub(crate) struct Challenges {
    key: hmac::Key,
    /// Those that have worked, until their time is over: each only once.
    used: Mutex<HashMap<String, i64>>,
}

impl Challenges {
    pub(crate) fn new() -> Result<Self> {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| CoreError::Internal(e.to_string()))?;
        Ok(Self { key: hmac::Key::new(hmac::HMAC_SHA256, &seed), used: Mutex::default() })
    }

    fn proof(&self, purpose: &str, head: &[u8]) -> hmac::Tag {
        hmac::sign(&self.key, &[head, purpose.as_bytes()].concat())
    }

    fn make(&self, purpose: &str) -> Result<String> {
        let mut head = vec![0u8; 24];
        getrandom::fill(&mut head).map_err(|e| CoreError::Internal(e.to_string()))?;
        head.extend((util::unix_now() + CHALLENGE_SECONDS).to_be_bytes());
        let tag = self.proof(purpose, &head);
        Ok(B64.encode([&head, tag.as_ref()].concat()))
    }

    /// Takes a challenge once; false if it is foreign, old or used.
    fn take(&self, purpose: &str, challenge: &str) -> bool {
        let Ok(bytes) = B64.decode(challenge) else { return false };
        let (Some(head), Some(tag)) = (bytes.get(..32), bytes.get(32..)) else { return false };
        let ends = <[u8; 8]>::try_from(&head[24..]).map(i64::from_be_bytes).unwrap_or_default();
        let now = util::unix_now();
        if hmac::verify(&self.key, &[head, purpose.as_bytes()].concat(), tag).is_err() || ends <= now {
            return false;
        }
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.retain(|_, ends| *ends > now);
        used.insert(challenge.to_owned(), ends).is_none()
    }
}

/// What the browser answers, everything in base64url.
#[derive(Deserialize)]
pub struct Answer {
    pub id: String,
    pub client_data: String,
    pub authenticator_data: String,
    /// Only when signing in
    pub signature: Option<String>,
    /// Only for a new passkey
    pub public_key: Option<String>,
    pub algorithm: Option<i64>,
    pub name: Option<String>,
}

fn bytes(text: &str) -> Option<Vec<u8>> {
    B64.decode(text.trim_end_matches('=')).ok()
}

/// The browser's own account of what it has signed for whom.
fn client_data(raw: &[u8], kind: &str, site: &Site) -> Option<String> {
    let v: Value = serde_json::from_slice(raw).ok()?;
    let good = v["type"] == kind && v["origin"] == site.origin.as_str() && v["crossOrigin"] != true;
    good.then(|| v["challenge"].as_str().map(str::to_owned)).flatten()
}

const PRESENT: u8 = 0x01;
const VERIFIED: u8 = 0x04;
const WITH_KEY: u8 = 0x40;

/// Checks that the device speaks of this site and has checked the person,
/// by finger, face or code. Gives the counter of the device.
fn device(data: &[u8], site: &Site, flags: u8) -> Option<u32> {
    let here = digest::digest(&digest::SHA256, site.id.as_bytes());
    let good = data.len() >= 37 && data[..32] == *here.as_ref() && data[32] & flags == flags;
    good.then(|| u32::from_be_bytes([data[33], data[34], data[35], data[36]]))
}

/// One step into DER: the tag must be this one, the rest is left over.
fn der(data: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
    let (head, rest) = (data.get(..2)?, data.get(2..)?);
    if head[0] != tag {
        return None;
    }
    let (len, rest) = match head[1] {
        n @ 0..=0x7f => (usize::from(n), rest),
        0x81 => (usize::from(*rest.first()?), rest.get(1..)?),
        0x82 => (usize::from(u16::from_be_bytes([*rest.first()?, *rest.get(1)?])), rest.get(2..)?),
        _ => return None,
    };
    Some((rest.get(..len)?, rest.get(len..)?))
}

/// The bare key out of SPKI, if it is of the kind the algorithm needs.
fn bare_key(spki: &[u8], algorithm: i64) -> Option<(&'static dyn signature::VerificationAlgorithm, Vec<u8>)> {
    const P256: &[u8] = &[0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
    const ED25519: &[u8] = &[0x06, 0x03, 0x2b, 0x65, 0x70];
    const RSA: &[u8] = &[0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01, 0x05, 0x00];
    let (all, after) = der(spki, 0x30)?;
    let (kind, rest) = der(all, 0x30)?;
    let (bits, end) = der(rest, 0x03)?;
    let (&0, key) = bits.split_first()? else { return None };
    if !after.is_empty() || !end.is_empty() {
        return None;
    }
    let how: &'static dyn signature::VerificationAlgorithm = match algorithm {
        ES256 if kind == P256 && key.len() == 65 && key[0] == 4 => &signature::ECDSA_P256_SHA256_ASN1,
        EDDSA if kind == ED25519 && key.len() == 32 => &signature::ED25519,
        RS256 if kind == RSA => &signature::RSA_PKCS1_2048_8192_SHA256,
        _ => return None,
    };
    Some((how, key.to_vec()))
}

fn refused() -> CoreError {
    CoreError::Invalid("Mit diesem Passkey geht es nicht. Bitte versuch es noch einmal oder nimm das Passwort.".into())
}

pub fn list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    let mut stmt = ctx.tx.prepare("SELECT id, name, created_at, last_used_at FROM passkeys WHERE account_id = ?1 ORDER BY created_at, id")?;
    let rows = stmt
        .query_map([&ctx.who.id], |r| Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "created_at": r.get::<_, String>(2)?, "last_used_at": r.get::<_, Option<String>>(3)?})))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"passkeys": rows}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PasskeyArgs {
    /// Id aus passkey_list
    pub passkey: String,
}

pub fn delete(ctx: &Ctx, a: PasskeyArgs) -> Result<Value> {
    let n = ctx.tx.execute("DELETE FROM passkeys WHERE id = ?1 AND account_id = ?2", [&a.passkey, &ctx.who.id])?;
    if n == 0 { Err(CoreError::NotFound("Diesen Passkey gibt es nicht.".into())) } else { Ok(json!({"ok": true})) }
}

impl Core {
    /// Begins a new passkey. Asks for the password once more: who finds an
    /// open browser must not leave a key of their own behind.
    pub fn passkey_start(&self, who: &Principal, site: &Site, password: &str) -> Result<Value> {
        // With a token there is no browser that could hold a passkey.
        if who.channel != Channel::Web {
            return Err(CoreError::Forbidden);
        }
        let email: Option<String> = self.db().query_row("SELECT email FROM accounts WHERE id = ?1 AND password_hash IS NOT NULL", [&who.id], |r| r.get(0)).optional()?.flatten();
        let Some(email) = email else {
            return Err(CoreError::Invalid("Passkeys gibt es nur für Konten mit eigenem Passwort. Dein Konto kommt aus dem Anmeldedienst.".into()));
        };
        if self.check_password(&email, password, "Das Passwort stimmt nicht.")? != who.id {
            return Err(CoreError::Forbidden);
        }
        let conn = self.db();
        let mut stmt = conn.prepare("SELECT credential_id FROM passkeys WHERE account_id = ?1")?;
        let known: Vec<String> = stmt.query_map([&who.id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(json!({"challenge": self.challenges.make(&format!("create {}", who.id))?, "rp": {"id": site.id, "name": "Pinboard"},
            "user": {"id": B64.encode(&who.id), "name": email, "displayName": who.name}, "known": known, "algorithms": [ES256, EDDSA, RS256]}))
    }

    pub fn passkey_finish(&self, who: &Principal, site: &Site, a: &Answer) -> Result<Value> {
        if who.channel != Channel::Web {
            return Err(CoreError::Forbidden);
        }
        let bad = || CoreError::Invalid("Der Passkey ließ sich nicht anlegen. Bitte versuch es noch einmal.".into());
        let (client, data, key) = (bytes(&a.client_data), bytes(&a.authenticator_data), a.public_key.as_deref().and_then(bytes));
        let (Some(client), Some(data), Some(key)) = (client, data, key) else { return Err(bad()) };
        let challenge = client_data(&client, "webauthn.create", site).ok_or_else(bad)?;
        let counter = device(&data, site, PRESENT | VERIFIED | WITH_KEY).ok_or_else(bad)?;
        // Behind the 16 bytes for the make come the length and the id.
        let length = data.get(53..55).map(|l| usize::from(u16::from_be_bytes([l[0], l[1]]))).ok_or_else(bad)?;
        let id = data.get(55..55 + length).filter(|id| !id.is_empty() && id.len() <= 1023).ok_or_else(bad)?;
        let algorithm = a.algorithm.unwrap_or_default();
        if bytes(&a.id).as_deref() != Some(id) || bare_key(&key, algorithm).is_none() || !self.challenges.take(&format!("create {}", who.id), &challenge) {
            return Err(bad());
        }
        let name = util::check_text(a.name.as_deref().filter(|n| !n.trim().is_empty()).unwrap_or("Passkey"), "Der Name", 80)?;
        let conn = self.db();
        let (there, known): (i64, bool) = conn.query_row(
            "SELECT (SELECT COUNT(*) FROM passkeys WHERE account_id = ?1), EXISTS (SELECT 1 FROM passkeys WHERE credential_id = ?2)", params![who.id, B64.encode(id)], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if known {
            return Err(CoreError::Conflict("Diesen Passkey gibt es schon.".into()));
        }
        if there >= MAX_PASSKEYS {
            return Err(CoreError::Invalid(format!("Ein Konto hat höchstens {MAX_PASSKEYS} Passkeys.")));
        }
        let own = util::new_id();
        conn.execute(
            "INSERT INTO passkeys (id, account_id, credential_id, public_key, algorithm, counter, name, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![own, who.id, B64.encode(id), B64.encode(&key), algorithm, counter, name, util::now()])?;
        Ok(json!({"id": own}))
    }

    /// The challenge for signing in. Says nothing about which accounts exist.
    pub fn passkey_ask(&self, site: &Site) -> Result<Value> {
        Ok(json!({"challenge": self.challenges.make("login")?, "rp_id": site.id}))
    }

    /// Checks the signature and opens a session. Returns its secret.
    pub fn passkey_login(&self, site: &Site, a: &Answer) -> Result<String> {
        let (client, data, sign, id) = (bytes(&a.client_data), bytes(&a.authenticator_data), a.signature.as_deref().and_then(bytes), bytes(&a.id));
        let (Some(client), Some(data), Some(sign), Some(id)) = (client, data, sign, id) else { return Err(refused()) };
        let challenge = client_data(&client, "webauthn.get", site).ok_or_else(refused)?;
        let counter = device(&data, site, PRESENT | VERIFIED).ok_or_else(refused)?;
        let account = {
            let conn = self.db();
            let row: Option<(String, String, String, i64, u32)> = conn
                .query_row(
                    "SELECT p.id, p.account_id, p.public_key, p.algorithm, p.counter FROM passkeys p JOIN accounts a ON a.id = p.account_id
                     WHERE p.credential_id = ?1 AND a.disabled_at IS NULL AND a.password_hash IS NOT NULL",
                    [B64.encode(&id)],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .optional()?;
            let (own, account, key, algorithm, before) = row.ok_or_else(refused)?;
            let (how, key) = bytes(&key).and_then(|k| bare_key(&k, algorithm)).ok_or_else(refused)?;
            let signed = [data.as_slice(), digest::digest(&digest::SHA256, &client).as_ref()].concat();
            signature::UnparsedPublicKey::new(how, key).verify(&signed, &sign).map_err(|_| refused())?;
            // Most passkeys do not count. One that does and falls back is a copy.
            if (counter > 0 || before > 0) && counter <= before {
                return Err(refused());
            }
            if !self.challenges.take("login", &challenge) {
                return Err(refused());
            }
            conn.execute("UPDATE passkeys SET counter = ?2, last_used_at = ?3 WHERE id = ?1", params![own, counter, util::now()])?;
            account
        };
        self.open_session(&account)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};

    use super::*;

    const PW: &str = "ein-langes-passwort";

    /// A device in software.
    struct Device {
        key: EcdsaKeyPair,
        id: Vec<u8>,
        counter: u32,
    }

    impl Device {
        fn new() -> Self {
            let random = SystemRandom::new();
            let pair = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random).unwrap();
            let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pair.as_ref(), &random).unwrap();
            Self { key, id: vec![7; 20], counter: 0 }
        }

        fn data(&self, site: &str, flags: u8) -> Vec<u8> {
            [digest::digest(&digest::SHA256, site.as_bytes()).as_ref(), &[flags], &self.counter.to_be_bytes()].concat()
        }

        fn create(&self, site: &Site, ask: &Value) -> Answer {
            let spki = [&[0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00], self.key.public_key().as_ref()].concat();
            let data = [self.data(&site.id, 0x45), vec![0; 16], vec![0, 20], self.id.clone(), vec![0xa5]].concat();
            Answer {
                id: B64.encode(&self.id),
                client_data: B64.encode(json!({"type": "webauthn.create", "challenge": ask["challenge"], "origin": site.origin}).to_string()),
                authenticator_data: B64.encode(data),
                signature: None,
                public_key: Some(B64.encode(spki)),
                algorithm: Some(ES256),
                name: Some("Laptop".into()),
            }
        }

        fn sign(&self, site: &str, flags: u8, client: &Value) -> Answer {
            let (client, data) = (client.to_string(), self.data(site, flags));
            let signed = [data.as_slice(), digest::digest(&digest::SHA256, client.as_bytes()).as_ref()].concat();
            let sign = self.key.sign(&SystemRandom::new(), &signed).unwrap();
            Answer { id: B64.encode(&self.id), client_data: B64.encode(client), authenticator_data: B64.encode(data), signature: Some(B64.encode(sign)), public_key: None, algorithm: None, name: None }
        }
    }

    fn site() -> Site {
        Site::of("https://pinboard.example.org/").unwrap()
    }

    fn with_passkey() -> (Core, Principal, Device) {
        let core = Core::in_memory().unwrap();
        let who = core.setup("Alex Beispiel", "alex@example.org", PW).unwrap();
        let device = Device::new();
        let ask = core.passkey_start(&who, &site(), PW).unwrap();
        core.passkey_finish(&who, &site(), &device.create(&site(), &ask)).unwrap();
        (core, who, device)
    }

    fn login(core: &Core) -> Value {
        json!({"type": "webauthn.get", "challenge": core.passkey_ask(&site()).unwrap()["challenge"], "origin": site().origin})
    }

    #[test]
    fn which_addresses_can_have_passkeys() {
        let of = |a: &str| Site::of(a).map(|s| (s.id, s.origin));
        assert_eq!(of("https://Pinboard.example.org:443/x"), Some(("pinboard.example.org".into(), "https://pinboard.example.org".into())));
        assert_eq!(of("https://pinboard.example.org:8443"), Some(("pinboard.example.org".into(), "https://pinboard.example.org:8443".into())));
        assert_eq!(of("http://localhost:8080"), Some(("localhost".into(), "http://localhost:8080".into())));
        for no in ["", "http://pinboard.example.org", "https://192.168.1.5", "https://[::1]:8080", "localhost:8080", "https://", "http://localhost.evil.example"] {
            assert_eq!(of(no), None, "{no}");
        }
    }

    /// Keys and signatures of „pinboard“, made with OpenSSL.
    #[test]
    fn the_three_kinds_of_keys() {
        let made = [
            (RS256, "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAzomx7uiK0Akoetblpn9AhhMZfs4Bb7y6sZzvHpx2EYeQj3p6grmwd0z05Uqaatb6uu-NYEQJxtlURxiJZ7FI0Q8LQD9gD5Qn-U_l9M_yFDsibwkByisOwuJoeh7Y5I8ehgQadUCG0F-WdEkXkxBSsaiFrmXj8K99Kseall-I7eChOrv3mP6LtHosujL0vrxXdn75AhdTvhvocje3JDgGrDLs1E8Q5A0jwUCq82OjbySiZPgsDtLpaSUv-_kLSdRolcSDmqdvYcTdVzenYgs45iec76kEqt2WcVdwQlnqod7cNfmrp-qfr6Dfg2-5WIiuUQt9if9Aejokrj7_9n_RMQIDAQAB", "RaPuNUExLXgftaIx2lhwFl4fKJrlFKltMmsOCsAic9k5gXRZU7GtHyNmk5GbDOrcc8ntr0aynE9J9OX4yxyng4c8ul28Q_rrHjyQe0Kyg-RG9Qsuz9lFKX3y_hWFRKmyR8_6G3un8wp5FhILVM6WK3LuzZmw342skvbe5YtLDDjcPxcDghR6chszTZl4R7x-_yJvMMHOzOFrNpxUzmEywIUPwS4txZ7rER_Yb7h2k0GLNaVuRQzZCqIeaKJdrr177iHStsGQOqU7WsSvtvWsrLp3GOOeKzbhMg1hHk-_JJnjNY0JkaW7tDVg2usSWTRVbT7Pkkog1YCMFGJNID-lSw"),
            (EDDSA, "MCowBQYDK2VwAyEAzRmsyVRYVeeY9T-KKuCS1OiW1ECC7GVDU6OudWJc_l8", "PliA3QQn72EaHaa0iGeIO4oOOfA9CBhJRQaa4cLjBBLWuriS2g0xE-Z0JnWd80c8Q7YckqERwMyrC6d59ywuDg"),
            (ES256, "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEzLm9VGuTaaubUFJ4s9nZsogBJ_vPpYeXlUAg3UfjxezvBPkFs0vwfp_LNKLLu5aqj_irsPwz4_ATf5txiXmmOA", "MEUCIQDvM6FvjewB7JF2WhoshaF2KFFCZ-dz8cGxjx_a2yHdMwIgWAfgpMAHiDENhgHyKL4IVr5RRSdvDxLoOrxjRXochSE"),
        ];
        for (algorithm, key, sign) in made {
            let (key, sign) = (bytes(key).unwrap(), bytes(sign).unwrap());
            let (how, bare) = bare_key(&key, algorithm).unwrap();
            let public = signature::UnparsedPublicKey::new(how, bare);
            assert!(public.verify(b"pinboard", &sign).is_ok(), "{algorithm}");
            assert!(public.verify(b"Pinboard", &sign).is_err(), "{algorithm}");
            for other in [ES256, EDDSA, RS256, 0].into_iter().filter(|o| *o != algorithm) {
                assert!(bare_key(&key, other).is_none());
            }
            for cut in 0..key.len() {
                assert!(bare_key(&key[..cut], algorithm).is_none());
            }
        }
    }

    #[test]
    fn a_passkey_signs_in() {
        let (core, who, device) = with_passkey();
        let secret = core.passkey_login(&site(), &device.sign("pinboard.example.org", 5, &login(&core))).unwrap();
        assert_eq!(core.session(&secret).unwrap().id, who.id);
    }

    #[test]
    fn nothing_else_signs_in() {
        let (core, who, mut device) = with_passkey();
        let here = "pinboard.example.org";
        let no = |a: &Answer, why: &str| assert!(core.passkey_login(&site(), a).is_err(), "{why}");

        let client = login(&core);
        core.passkey_login(&site(), &device.sign(here, 5, &client)).unwrap();
        no(&device.sign(here, 5, &client), "a challenge works once");

        no(&device.sign("evil.example", 5, &login(&core)), "signed for another site");
        no(&device.sign(here, 1, &login(&core)), "the person was not checked");
        let mut c = login(&core);
        c["origin"] = json!("https://evil.example");
        no(&device.sign(here, 5, &c), "another origin");
        let mut c = login(&core);
        c["crossOrigin"] = json!(true);
        no(&device.sign(here, 5, &c), "inside a foreign page");
        let mut c = login(&core);
        c["type"] = json!("webauthn.create");
        no(&device.sign(here, 5, &c), "another purpose");
        let mut c = login(&core);
        c["challenge"] = core.passkey_start(&who, &site(), PW).unwrap()["challenge"].clone();
        no(&device.sign(here, 5, &c), "a challenge for something else");
        c["challenge"] = json!(B64.encode([0u8; 64]));
        no(&device.sign(here, 5, &c), "a challenge made up");
        c["challenge"] = Core::in_memory().unwrap().passkey_ask(&site()).unwrap()["challenge"].clone();
        no(&device.sign(here, 5, &c), "a challenge of another server");

        let mut a = device.sign(here, 5, &login(&core));
        a.client_data = B64.encode(login(&core).to_string());
        no(&a, "the signature is for other data");
        let mut other = Device::new();
        no(&other.sign(here, 5, &login(&core)), "another key with the same id");
        other.id = vec![8; 20];
        no(&other.sign(here, 5, &login(&core)), "an unknown id");

        device.counter = 9;
        core.passkey_login(&site(), &device.sign(here, 5, &login(&core))).unwrap();
        no(&device.sign(here, 5, &login(&core)), "the counter stands still");

        core.reset_password("alex@example.org", "ein-neues-passwort").unwrap();
        device.counter = 10;
        no(&device.sign(here, 5, &login(&core)), "a reset takes the passkeys away");
    }

    #[test]
    fn a_new_passkey_needs_the_password_and_a_browser() {
        let core = Core::in_memory().unwrap();
        let who = core.setup("Alex Beispiel", "alex@example.org", PW).unwrap();
        assert!(core.passkey_start(&who, &site(), "falsch-und-lang").is_err());
        let token = Principal { channel: Channel::Api, ..who.clone() };
        assert_eq!(core.passkey_start(&token, &site(), PW), Err(CoreError::Forbidden));
        let device = Device::new();
        let ask = core.passkey_start(&who, &site(), PW).unwrap();
        let mut wrong = device.create(&site(), &ask);
        wrong.id = B64.encode([1; 20]);
        assert!(core.passkey_finish(&who, &site(), &wrong).is_err(), "the id must be the one of the device");
        let mut wrong = device.create(&site(), &ask);
        wrong.algorithm = Some(RS256);
        assert!(core.passkey_finish(&who, &site(), &wrong).is_err(), "the key must fit");
        core.passkey_finish(&who, &site(), &device.create(&site(), &ask)).unwrap();
        assert!(core.passkey_finish(&who, &site(), &device.create(&site(), &ask)).is_err(), "only once");
        let list = core.execute(&who, "passkey_list", Value::Null).unwrap();
        assert_eq!(list["passkeys"][0]["name"], "Laptop");
        core.execute(&who, "passkey_delete", json!({"passkey": list["passkeys"][0]["id"]})).unwrap();
        assert!(core.passkey_login(&site(), &device.sign("pinboard.example.org", 5, &login(&core))).is_err());
    }
}
