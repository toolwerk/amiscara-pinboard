//! Notifications outside of the browser: mail and ntfy.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use lettre::message::{Mailbox, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Message, SmtpTransport, Transport};
use pinboard_core::Core;
use pinboard_core::post::{Item, Letter};
use serde_json::json;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Security {
    /// Plain at first, then encrypted, usually port 587
    Starttls,
    /// Encrypted from the start, usually port 465
    Tls,
    /// Only for a mail server on the same computer or network
    None,
}

#[derive(Clone)]
pub struct Mail {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub from: String,
    pub security: Security,
}

/// After a failure the same way rests for so long.
const REST: Duration = Duration::from_secs(300);

pub struct Post {
    mail: Option<Mail>,
    public_url: String,
    http: ureq::Agent,
    rest: HashMap<(String, bool), Instant>,
}

fn day(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if let [y, m, d] = p.as_slice() { format!("{}.{}.{y}", d.trim_start_matches('0'), m.trim_start_matches('0')) } else { iso.to_owned() }
}

fn line(i: &Item) -> String {
    match i.kind.as_str() {
        "assigned" => format!("{} hat dir „{}“ gegeben", i.actor, i.title),
        "mention" => format!("{} hat dich bei „{}“ erwähnt", i.actor, i.title),
        "comment" => format!("{} hat „{}“ kommentiert", i.actor, i.title),
        _ => format!("„{}“ ist am {} fällig", i.title, i.due.as_deref().map(day).unwrap_or_default()),
    }
}

fn excerpt(text: &str) -> String {
    let text = text.replace(['*', '`'], "");
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() > 300 { format!("{} …", words.chars().take(300).collect::<String>()) } else { words }
}

impl Post {
    pub fn new(mail: Option<Mail>, public_url: String) -> Self {
        let http = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).max_redirects(0)
            .user_agent(concat!("Amiscara-Pinboard/", env!("CARGO_PKG_VERSION"))).build().into();
        Self { mail, public_url: public_url.trim_end_matches('/').to_owned(), http, rest: HashMap::new() }
    }

    fn link(&self, i: &Item) -> String {
        if self.public_url.is_empty() { String::new() } else { format!("{}/board/{}?zettel={}", self.public_url, i.board_id, i.note) }
    }

    pub fn deliver(&mut self, core: &Core) -> pinboard_core::error::Result<()> {
        self.rest.retain(|_, until| *until > Instant::now());
        for letter in core.notify_letters()? {
            let mut trouble = None;
            if !letter.email.is_empty() && (letter.test || (!letter.by_mail.is_empty() && !self.rest.contains_key(&(letter.account.clone(), true)))) {
                match self.by_mail(&letter) {
                    Ok(()) => core.notify_sent(&letter.by_mail, true)?,
                    Err(e) => {
                        self.rest.insert((letter.account.clone(), true), Instant::now() + REST);
                        trouble = Some(e);
                    }
                }
            }
            if !letter.ntfy_url.is_empty() && (letter.test || (!letter.by_ntfy.is_empty() && !self.rest.contains_key(&(letter.account.clone(), false)))) {
                if letter.test && let Err(e) = self.by_ntfy(&letter, "Pinboard", "Die Probe ist angekommen.", "") {
                    trouble = Some(e);
                }
                for i in &letter.by_ntfy {
                    match self.by_ntfy(&letter, &line(i), &i.text.as_deref().map_or_else(|| format!("Board: {}", i.board), excerpt), &self.link(i)) {
                        Ok(()) => core.notify_sent(std::slice::from_ref(i), false)?,
                        Err(e) => {
                            self.rest.insert((letter.account.clone(), false), Instant::now() + REST);
                            trouble = Some(e);
                            break;
                        }
                    }
                }
            }
            if letter.test || trouble.is_some() {
                if letter.test && letter.email.is_empty() && letter.ntfy_url.is_empty() {
                    trouble = Some("Es ist weder Mail noch ntfy eingestellt.".into());
                }
                core.notify_result(&letter.account, letter.test, trouble.as_deref())?;
            }
        }
        Ok(())
    }

    fn by_mail(&self, letter: &Letter) -> Result<(), String> {
        let Some(mail) = &self.mail else { return Err("Der Server hat keinen Mailversand eingerichtet.".into()) };
        let to: Mailbox = Mailbox::new(Some(letter.name.clone()), letter.email.parse().map_err(|_| "Deine E-Mail-Adresse ist nicht gültig.".to_owned())?);
        let from: Mailbox = mail.from.parse().map_err(|_| "Die Absenderadresse des Servers ist nicht gültig.".to_owned())?;
        let subject = match letter.by_mail.as_slice() {
            [] => "Probe vom Pinboard".to_owned(),
            [one] => line(one),
            many => format!("{} Neuigkeiten im Pinboard", many.len()),
        };
        let mut text = if letter.by_mail.is_empty() { "Die Probe ist angekommen.\n".to_owned() } else { String::new() };
        for i in &letter.by_mail {
            text += &format!("{}\nBoard: {}\n", line(i), i.board);
            if let Some(t) = &i.text {
                text += &format!("\n  {}\n", excerpt(t));
            }
            let link = self.link(i);
            text += &if link.is_empty() { "\n".to_owned() } else { format!("\n{link}\n\n") };
        }
        text += "--\nWelche Nachrichten kommen, stellst du im Pinboard unter Einstellungen, Benachrichtigungen ein.\n";
        let message = Message::builder().from(from).to(to).subject(subject).header(ContentType::TEXT_PLAIN).body(text).map_err(|_| "Die Mail ließ sich nicht schreiben.".to_owned())?;
        let setup = || TlsParameters::new(mail.host.clone());
        let tls = match mail.security {
            Security::Starttls => Tls::Required(setup().map_err(|e| e.to_string())?),
            Security::Tls => Tls::Wrapper(setup().map_err(|e| e.to_string())?),
            Security::None => Tls::None,
        };
        let mut smtp = SmtpTransport::builder_dangerous(&mail.host).port(mail.port).tls(tls).timeout(Some(Duration::from_secs(15)));
        if !mail.user.is_empty() {
            smtp = smtp.credentials(Credentials::new(mail.user.clone(), mail.password.clone()));
        }
        smtp.build().send(&message).map(|_| ()).map_err(|e| {
            tracing::warn!(error = %e, "mail not sent");
            "Der Mailserver hat die Mail nicht angenommen.".to_owned()
        })
    }

    fn by_ntfy(&self, letter: &Letter, title: &str, text: &str, link: &str) -> Result<(), String> {
        let (server, topic) = letter.ntfy_url.rsplit_once('/').unwrap_or_default();
        let mut body = json!({"topic": topic, "title": title, "message": text, "tags": ["pushpin"]});
        if !link.is_empty() {
            body["click"] = json!(link);
        }
        let mut request = self.http.post(server).header("content-type", "application/json");
        if !letter.ntfy_token.is_empty() {
            request = request.header("authorization", format!("Bearer {}", letter.ntfy_token));
        }
        let response = request.send(body.to_string()).map_err(|e| {
            tracing::warn!(error = %e, "ntfy not reached");
            "Der ntfy-Server ist nicht erreichbar.".to_owned()
        })?;
        match response.status().as_u16() {
            200..300 => Ok(()),
            401 | 403 => Err("ntfy lehnt das ab. Braucht das Thema ein Token?".into()),
            code => Err(format!("ntfy meldet einen Fehler ({code}).")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_as_here() {
        assert_eq!(day("2027-01-08"), "8.1.2027");
    }
}
