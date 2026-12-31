//! Sign-in with an outside service over OpenID Connect, made for Keycloak:
//! authorization code flow with PKCE, state and nonce.
//!
//! The ID token comes straight from the token endpoint over TLS. For that
//! case OpenID Connect Core 3.1.3.7 lets TLS stand in for the signature
//! check; that is why anything but https is refused (except this machine).

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use pinboard_core::auth::External;
use pinboard_core::error::CoreError;
use pinboard_core::util;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Clocks may differ a little.
const LEEWAY: i64 = 60;

#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    /// Text on the button
    pub name: String,
    /// Only people with this role may sign in; empty: everybody
    pub role: String,
    /// People with this role administrate; empty: nobody by role
    pub admin_role: String,
    /// Name of the claim with the groups of a person
    pub groups_claim: String,
    pub public_url: String,
}

pub struct Oidc {
    set: Settings,
    agent: ureq::Agent,
    endpoints: Mutex<Option<Endpoints>>,
}

#[derive(Clone)]
struct Endpoints {
    authorization: String,
    token: String,
}

/// What the browser keeps between the two steps.
pub struct Started {
    pub location: String,
    pub cookie: String,
}

pub enum Failure {
    /// Wrong or expired state, or the person stopped
    Aborted,
    /// The service cannot be reached or answers wrongly
    Service(String),
    NoRole,
    Core(CoreError),
}

fn safe(url: &str) -> bool {
    let local = |rest: &str| {
        let host = rest.split(['/', '?']).next().unwrap_or_default();
        let name = host.rsplit_once(':').map_or(host, |(n, _)| n);
        ["localhost", "127.0.0.1", "[::1]"].contains(&name)
    };
    url.starts_with("https://") || url.strip_prefix("http://").is_some_and(local)
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn claims(jwt: &str) -> Option<Value> {
    let body = URL_SAFE_NO_PAD.decode(jwt.split('.').nth(1)?).ok()?;
    serde_json::from_slice(&body).ok()
}

/// Keycloak: roles of the realm and of this client.
fn has_role(claims: &Value, client: &str, role: &str) -> bool {
    [&claims["realm_access"]["roles"], &claims["resource_access"][client]["roles"]]
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .any(|r| r == role)
}

/// From the ID token, or the access token if the mapper only fills that one.
/// No claim means no groups: a right must not outlive its reason.
fn groups(id: &Value, access: &Value, claim: &str) -> Vec<String> {
    let all = id[claim].as_array().or_else(|| access[claim].as_array());
    all.into_iter().flatten().filter_map(Value::as_str).take(500).map(str::to_owned).collect()
}

fn check(c: &Value, set: &Settings, nonce: &str, now: i64) -> Result<(), &'static str> {
    if c["iss"] != set.issuer.as_str() {
        return Err("issuer does not match");
    }
    let audience = match &c["aud"] {
        Value::Array(all) => all.iter().any(|a| a == set.client_id.as_str()) && c["azp"] == set.client_id.as_str(),
        one => one == set.client_id.as_str(),
    };
    if !audience {
        return Err("token is for another client");
    }
    if c["exp"].as_i64().is_none_or(|exp| exp + LEEWAY < now) {
        return Err("token has expired");
    }
    if c["nonce"] != nonce {
        return Err("nonce does not match");
    }
    if c["sub"].as_str().is_none_or(str::is_empty) {
        return Err("subject is missing");
    }
    Ok(())
}

impl Oidc {
    pub fn new(mut set: Settings) -> Result<Self, String> {
        set.public_url = set.public_url.trim_end_matches('/').to_owned();
        if set.client_id.is_empty() {
            return Err("PINBOARD_OIDC_CLIENT_ID fehlt.".into());
        }
        if set.public_url.is_empty() {
            return Err("Für die Anmeldung über OpenID Connect muss PINBOARD_PUBLIC_URL gesetzt sein.".into());
        }
        if !safe(&set.issuer) {
            return Err("PINBOARD_OIDC_ISSUER muss mit https:// beginnen.".into());
        }
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .max_redirects(0)
            .build()
            .into();
        Ok(Self { set, agent, endpoints: Mutex::default() })
    }

    pub fn name(&self) -> &str {
        if self.set.name.is_empty() { "Keycloak" } else { &self.set.name }
    }

    fn redirect_uri(&self) -> String {
        format!("{}/oidc/callback", self.set.public_url)
    }

    /// The addresses of the service, asked once and then kept.
    fn endpoints(&self) -> Result<Endpoints, Failure> {
        if let Some(e) = self.endpoints.lock().unwrap_or_else(PoisonError::into_inner).clone() {
            return Ok(e);
        }
        let url = format!("{}/.well-known/openid-configuration", self.set.issuer.trim_end_matches('/'));
        let mut r = self.agent.get(&url).call().map_err(|e| Failure::Service(format!("{url}: {e}")))?;
        if r.status() != 200 {
            return Err(Failure::Service(format!("{url} answers {}", r.status())));
        }
        let found: Value = r.body_mut().read_json().map_err(|e| Failure::Service(format!("{url}: {e}")))?;
        if found["issuer"] != self.set.issuer.as_str() {
            return Err(Failure::Service(format!("the service calls itself {}, PINBOARD_OIDC_ISSUER says {}", found["issuer"], self.set.issuer)));
        }
        let address = |name: &str| found[name].as_str().filter(|u| safe(u)).map(str::to_owned).ok_or_else(|| Failure::Service(format!("{name} is missing or not https")));
        let e = Endpoints { authorization: address("authorization_endpoint")?, token: address("token_endpoint")? };
        *self.endpoints.lock().unwrap_or_else(PoisonError::into_inner) = Some(e.clone());
        Ok(e)
    }

    pub fn start(&self) -> Result<Started, Failure> {
        let e = self.endpoints()?;
        let secret = || util::random_secret().map_err(Failure::Core);
        let (state, nonce, verifier) = (secret()?, secret()?, secret()?);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
        let query = [
            ("response_type", "code"), ("client_id", &self.set.client_id), ("redirect_uri", &self.redirect_uri()),
            ("scope", "openid profile email"), ("state", &state), ("nonce", &nonce),
            ("code_challenge", &challenge), ("code_challenge_method", "S256"),
        ]
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .join("&");
        let sign = if e.authorization.contains('?') { '&' } else { '?' };
        Ok(Started { location: format!("{}{sign}{query}", e.authorization), cookie: format!("{state}.{nonce}.{verifier}") })
    }

    /// Second step: the code for the token, the token for a person.
    pub fn finish(&self, cookie: &str, state: &str, code: &str) -> Result<External, Failure> {
        let parts: Vec<&str> = cookie.split('.').collect();
        let [known, nonce, verifier] = parts[..] else { return Err(Failure::Aborted) };
        if known.is_empty() || known != state || code.is_empty() {
            return Err(Failure::Aborted);
        }
        let e = self.endpoints()?;
        let redirect = self.redirect_uri();
        let mut form = vec![
            ("grant_type", "authorization_code"), ("code", code), ("redirect_uri", &redirect),
            ("client_id", &self.set.client_id), ("code_verifier", verifier),
        ];
        if !self.set.client_secret.is_empty() {
            form.push(("client_secret", &self.set.client_secret));
        }
        let mut r = self.agent.post(&e.token).send_form(form).map_err(|e| Failure::Service(e.to_string()))?;
        let status = r.status();
        let answer: Value = r.body_mut().read_json().map_err(|e| Failure::Service(e.to_string()))?;
        if status != 200 {
            return Err(Failure::Service(format!("token endpoint answers {status}: {} {}", answer["error"], answer["error_description"])));
        }
        let id = answer["id_token"].as_str().and_then(claims).ok_or_else(|| Failure::Service("no readable id_token".into()))?;
        check(&id, &self.set, nonce, util::unix_now()).map_err(|e| Failure::Service(e.into()))?;
        // Keycloak puts roles into the access token unless told otherwise.
        let access = answer["access_token"].as_str().and_then(claims).filter(|a| a["iss"] == id["iss"] && a["sub"] == id["sub"]).unwrap_or(Value::Null);
        let has = |role: &str| has_role(&id, &self.set.client_id, role) || has_role(&access, &self.set.client_id, role);
        let admin = (!self.set.admin_role.is_empty()).then(|| has(&self.set.admin_role));
        if !self.set.role.is_empty() && !has(&self.set.role) && admin != Some(true) {
            return Err(Failure::NoRole);
        }
        let text = |name: &str| id[name].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned);
        Ok(External {
            issuer: self.set.issuer.clone(),
            subject: text("sub").unwrap_or_default(),
            name: text("name").or_else(|| text("preferred_username")).or_else(|| text("email")).unwrap_or_else(|| "Ohne Namen".into()),
            email: text("email"),
            email_verified: id["email_verified"] == true,
            admin,
            groups: groups(&id, &access, &self.set.groups_claim),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_fresh_token_for_this_client_counts() {
        let set = Settings { issuer: "https://id.example.org/realms/a".into(), client_id: "pinboard".into(), ..Settings::default() };
        let good = json!({"iss": set.issuer, "aud": "pinboard", "exp": 1000, "nonce": "n", "sub": "1"});
        assert!(check(&good, &set, "n", 900).is_ok());
        for (key, value) in [("iss", json!("https://evil.example")), ("aud", json!("other")), ("aud", json!(["pinboard", "other"])),
                             ("exp", json!(800)), ("exp", Value::Null), ("nonce", json!("x")), ("sub", json!(""))] {
            let mut bad = good.clone();
            bad[key] = value;
            assert!(check(&bad, &set, "n", 900).is_err(), "{bad}");
        }
    }

    #[test]
    fn unencrypted_services_are_refused_except_on_this_machine() {
        assert!(safe("https://id.example.org") && safe("http://localhost:8080/realms/a") && safe("http://127.0.0.1"));
        assert!(!safe("http://id.example.org") && !safe("http://localhost.evil.example") && !safe("http://127.0.0.1.evil.example/") && !safe(""));
    }
}
