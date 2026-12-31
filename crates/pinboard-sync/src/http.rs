//! Requests to other servers: with a time limit, without following a
//! redirect (the password must not end up elsewhere), and with errors that
//! people understand.

use std::time::Duration;

use ureq::http::{Request, Response};
use ureq::{Agent, Body};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// It is not there (any more)
    Missing,
    /// Somebody was faster; look again
    Changed,
    /// Ask again after so many seconds
    Wait(u64, String),
    /// The password does not count: do not knock again and again, or the
    /// service locks this address
    Refused(String),
    /// Text for people
    Other(String),
}

impl Problem {
    pub fn text(&self) -> String {
        match self {
            Self::Missing => "Dort nicht gefunden.".into(),
            Self::Changed => "Dort wurde gerade etwas geändert, der nächste Abgleich versucht es wieder.".into(),
            Self::Wait(_, t) | Self::Refused(t) | Self::Other(t) => t.clone(),
        }
    }
}

pub type Answer<T> = Result<T, Problem>;

pub fn agent() -> Agent {
    Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .max_redirects(0)
        .allow_non_standard_methods(true)
        .user_agent(concat!("Amiscara-Pinboard/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

pub fn send(agent: &Agent, service: &str, request: Request<String>) -> Answer<(u16, Response<Body>)> {
    let response = agent.run(request).map_err(|e| {
        tracing::info!(service, error = %e, "request failed");
        Problem::Other(match e {
            ureq::Error::Timeout(_) => format!("{service} antwortet zu langsam."),
            ureq::Error::HostNotFound => format!("Die Adresse von {service} gibt es nicht."),
            _ => format!("{service} ist nicht erreichbar."),
        })
    })?;
    let status = response.status().as_u16();
    if (300..400).contains(&status) {
        return Err(Problem::Other(format!("{service} leitet auf eine andere Adresse um. Bitte die endgültige Adresse eintragen.")));
    }
    Ok((status, response))
}

pub fn text(service: &str, mut response: Response<Body>) -> Answer<String> {
    response.body_mut().read_to_string().map_err(|_| Problem::Other(format!("{service} hat keine lesbare Antwort gegeben.")))
}

pub fn header(response: &Response<Body>, name: &str) -> Option<String> {
    response.headers().get(name)?.to_str().ok().map(str::to_owned)
}
