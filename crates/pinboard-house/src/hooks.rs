//! Sends the messages of webhooks, signed as in Standard Webhooks
//! (standardwebhooks.com): headers webhook-id, webhook-timestamp and
//! webhook-signature.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use pinboard_core::Core;
use pinboard_core::ops::hooks::{Job, host_of};
use ring::hmac;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use crate::Signal;

const EVERY: Duration = Duration::from_secs(20);

/// Whether an address lies in the internet and not in the own network, on
/// this computer or in a range with a special meaning.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4() {
                return public_v4(v4);
            }
            let s = v6.segments();
            let v4_inside = |a: u16, b: u16| public_v4(Ipv4Addr::from((u32::from(a) << 16) | u32::from(b)));
            match s {
                // Translated addresses carry one of the old kind.
                [0x64, 0xff9b, 0, 0, 0, 0, a, b] | [0x2002, a, b, ..] => v4_inside(a, b),
                [0x2001, 0xdb8 | 0, ..] => false,
                // Only what is given out for the internet.
                [first, ..] => first & 0xe000 == 0x2000 && v6 != Ipv6Addr::UNSPECIFIED,
            }
        }
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_broadcast() || ip.is_multicast() || ip.is_documentation() || ip.is_unspecified()
        || a == 0 || a >= 240 || (a == 100 && (64..128).contains(&b)) || (a == 192 && b == 0 && c == 0) || (a == 198 && (b == 18 || b == 19)))
}

/// Looks up names like any other, but gives out addresses in the own
/// network only for hosts the server allows. It is asked at the moment of
/// the connection, so a name cannot change its mind in between.
#[derive(Debug)]
struct Guarded {
    inner: DefaultResolver,
    allowed: Vec<String>,
}

impl Resolver for Guarded {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.inner.resolve(uri, config, timeout)?;
        let host = uri.host().unwrap_or_default().trim_matches(['[', ']']).to_lowercase();
        if self.allowed.contains(&host) || found.iter().all(|a| is_public(a.ip())) { Ok(found) } else { Err(ureq::Error::Other(Box::new(Inside))) }
    }
}

#[derive(Debug)]
struct Inside;

impl std::fmt::Display for Inside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the address lies in the own network")
    }
}

impl std::error::Error for Inside {}

fn agent(allowed: Vec<String>) -> ureq::Agent {
    // No proxy: it would look up the names itself.
    let config = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).http_status_as_error(false).max_redirects(0).proxy(None)
        .user_agent(concat!("Amiscara-Pinboard/", env!("CARGO_PKG_VERSION"))).build();
    ureq::Agent::with_parts(config, DefaultConnector::default(), Guarded { inner: DefaultResolver::default(), allowed })
}

fn sign(secret: &[u8], id: &str, at: u64, body: &str) -> String {
    let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, secret), format!("{id}.{at}.{body}").as_bytes());
    format!("v1,{}", STANDARD.encode(tag.as_ref()))
}

fn send(http: &ureq::Agent, job: &Job, public_url: &str) -> Result<(), String> {
    let mut payload = job.payload.clone();
    if !public_url.is_empty() {
        payload["server"] = public_url.trim_end_matches('/').into();
    }
    let body = payload.to_string();
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let answer = http
        .post(&job.url)
        .header("content-type", "application/json")
        .header("webhook-id", &job.message)
        .header("webhook-timestamp", at.to_string())
        .header("webhook-signature", sign(&job.secret, &job.message, at, &body))
        .send(&body);
    match answer {
        Ok(r) => match r.status().as_u16() {
            200..300 => Ok(()),
            300..400 => Err("Die Adresse leitet weiter. Trag das Ziel selbst ein.".into()),
            code => Err(format!("Die Gegenseite antwortet mit Status {code}.")),
        },
        Err(ureq::Error::Other(e)) if e.is::<Inside>() => Err("Die Adresse liegt im eigenen Netz. Der Server muss sie in PINBOARD_WEBHOOK_HOSTS erlauben.".into()),
        Err(ureq::Error::Timeout(_)) => Err("Die Gegenseite antwortet nicht rechtzeitig.".into()),
        Err(ureq::Error::HostNotFound) => Err("Diesen Rechner gibt es nicht.".into()),
        Err(e) => {
            // Without the address: its path may be a key.
            tracing::warn!(host = host_of(&job.url), error = %e, "webhook not delivered");
            Err("Die Gegenseite ist nicht erreichbar.".into())
        }
    }
}

pub fn run(core: &Arc<Core>, public_url: &str, rx: &Receiver<Signal>) {
    let http = agent(core.policy().hook_hosts);
    loop {
        // Until nothing is left that is due.
        loop {
            let jobs = match core.hook_jobs() {
                Ok(jobs) => jobs,
                Err(e) => {
                    tracing::error!(error = %e, "webhooks could not be read");
                    break;
                }
            };
            if jobs.is_empty() {
                break;
            }
            for job in jobs {
                let result = send(&http, &job, public_url);
                if let Err(e) = core.hook_result(job.id, result.err().as_deref()) {
                    tracing::error!(error = %e, "the result of a webhook could not be kept");
                    return;
                }
                if matches!(rx.try_recv(), Ok(Signal::Stop)) {
                    return;
                }
            }
        }
        match rx.recv_timeout(EVERY) {
            Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(Signal::Look) => {
                while let Ok(signal) = rx.try_recv() {
                    if matches!(signal, Signal::Stop) {
                        return;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_lies_in_the_own_network() {
        for inside in ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.16.0.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "::1", "::ffff:10.0.0.1", "fd00::1", "fe80::1", "64:ff9b::a00:1", "2002:a00:1::", "::", "224.0.0.1", "::7f00:1"] {
            assert!(inside.parse().is_ok_and(|ip| !is_public(ip)), "{inside}");
        }
        for outside in ["1.1.1.1", "172.32.0.1", "2606:4700::1111", "::ffff:1.1.1.1", "64:ff9b::101:101"] {
            assert!(outside.parse().is_ok_and(is_public), "{outside}");
        }
    }

    #[test]
    fn the_signature_of_the_standard() {
        // The example of the Standard Webhooks libraries.
        let secret = STANDARD.decode("MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw").unwrap_or_default();
        assert_eq!(sign(&secret, "msg_p5jXN8AQM9LWM0D4loKWxJek", 1_614_265_330, r#"{"test": 2432232314}"#), "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE=");
    }
}
