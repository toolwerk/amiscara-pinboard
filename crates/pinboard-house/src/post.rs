//! Notifications outside of the browser: mail and ntfy.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use lettre::message::{Mailbox, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Message, SmtpTransport, Transport};
use pinboard_core::Core;
use pinboard_core::lang::Lang;
use pinboard_core::post::{Item, Letter, Weekly};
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
/// So many notes of a kind stand in the look back; the page shows all.
const MAX_LINES: usize = 25;

pub struct Post {
    mail: Option<Mail>,
    public_url: String,
    http: ureq::Agent,
    rest: HashMap<(String, bool), Instant>,
}

fn foot(lang: Lang) -> String {
    format!("--\n{}\n", lang.say("Welche Nachrichten kommen, stellst du im Pinboard unter Einstellungen, Benachrichtigungen ein."))
}

/// „8.1.2027“, with a time „8.1.2027 um 15:30 Uhr“, or „8 Jan 2027 at 15:30“.
fn moment(iso: &str, lang: Lang) -> String {
    match (iso.split_once('T'), lang) {
        (Some((d, t)), Lang::De) => format!("{} um {t} Uhr", day(d, lang)),
        (Some((d, t)), Lang::En) => format!("{} at {t}", day(d, lang)),
        (None, _) => day(iso, lang),
    }
}

fn day(iso: &str, lang: Lang) -> String {
    if lang == Lang::En && let Ok(d) = iso.parse::<jiff::civil::Date>() {
        return d.strftime("%-d %b %Y").to_string();
    }
    let p: Vec<&str> = iso.split('-').collect();
    if let [y, m, d] = p.as_slice() { format!("{}.{}.{y}", d.trim_start_matches('0'), m.trim_start_matches('0')) } else { iso.to_owned() }
}

fn line(i: &Item, lang: Lang) -> String {
    lang.say(&match i.kind.as_str() {
        "assigned" => format!("{} hat dir „{}“ gegeben", i.actor, i.title),
        "helper" => format!("{} hat dich als Helfer bei „{}“ eingetragen", i.actor, i.title),
        "mention" => format!("{} hat dich bei „{}“ erwähnt", i.actor, i.title),
        "comment" => format!("{} hat „{}“ kommentiert", i.actor, i.title),
        "remind" => format!("Erinnerung: „{}“, {}", i.title, i.due.as_deref().map(|d| moment(d, lang)).unwrap_or_default()),
        "entry" => format!("Neue Beiträge auf „{}“", i.board),
        _ => format!("„{}“ ist am {} fällig", i.title, i.due.as_deref().map(|d| moment(d, lang)).unwrap_or_default()),
    })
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
        if self.public_url.is_empty() { String::new() } else if i.note == 0 { format!("{}/board/{}", self.public_url, i.board_id) } else { format!("{}/board/{}?zettel={}", self.public_url, i.board_id, i.note) }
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
                if letter.test && let Err(e) = self.by_ntfy(&letter, "Pinboard", &letter.lang.say("Die Probe ist angekommen."), "") {
                    trouble = Some(e);
                }
                for i in &letter.by_ntfy {
                    match self.by_ntfy(&letter, &line(i, letter.lang), &i.text.as_deref().map_or_else(|| format!("Board: {}", i.board), excerpt), &self.link(i)) {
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
        let lang = letter.lang;
        let subject = match letter.by_mail.as_slice() {
            [] => lang.say("Probe vom Pinboard"),
            [one] => line(one, lang),
            many => lang.say(&format!("{} Neuigkeiten im Pinboard", many.len())),
        };
        let mut text = if letter.by_mail.is_empty() { lang.say("Die Probe ist angekommen.") + "\n" } else { String::new() };
        for i in &letter.by_mail {
            text += &format!("{}\nBoard: {}\n", line(i, lang), i.board);
            if let Some(t) = &i.text {
                text += &format!("\n  {}\n", excerpt(t));
            }
            let link = self.link(i);
            text += &if link.is_empty() { "\n".to_owned() } else { format!("\n{link}\n\n") };
        }
        text += &foot(lang);
        self.send(&letter.name, &letter.email, subject, text)
    }

    /// The look back at last week. Rests like the other mails after a failure.
    pub fn weekly(&mut self, core: &Core, now: &jiff::Zoned) -> pinboard_core::error::Result<()> {
        if self.mail.is_none() {
            return Ok(());
        }
        let day = |n: i64| now.date().saturating_sub(jiff::Span::new().days(n));
        let since = i64::from(now.weekday().to_monday_zero_offset());
        let (from, to, monday) = (day(since + 7).to_string(), day(since + 1).to_string(), day(since).to_string());
        for w in core.weekly_letters(&from, &to, &monday, i64::from(now.offset().seconds() / 60))? {
            if self.rest.contains_key(&(w.account.clone(), true)) {
                continue;
            }
            // Nothing to tell: no mail, and no second look this week.
            let Some(text) = self.look_back(&w) else {
                core.weekly_sent(&w.account, &monday)?;
                continue;
            };
            match self.send(&w.name, &w.email, w.lang.say(&format!("Deine Woche im Pinboard, {} bis {}", self::day(&from, w.lang), self::day(&to, w.lang))), text) {
                Ok(()) => core.weekly_sent(&w.account, &monday)?,
                Err(e) => {
                    self.rest.insert((w.account.clone(), true), Instant::now() + REST);
                    core.notify_result(&w.account, false, Some(&e))?;
                }
            }
        }
        Ok(())
    }

    fn look_back(&self, w: &Weekly) -> Option<String> {
        let parts = [("done", "Erledigt"), ("overdue", "Überfällig"), ("next", "In den nächsten sieben Tagen"), ("quiet", "Liegt seit über 30 Tagen")];
        if parts.iter().all(|(key, _)| w.review[key]["total"] == 0) {
            return None;
        }
        let mut text = w.lang.say(&format!("{} neue Zettel sind dazugekommen.", w.review["created"]["total"])) + "\n";
        if w.review["created"]["total"] == 1 {
            text = w.lang.say("Ein neuer Zettel ist dazugekommen.") + "\n";
        }
        for (key, title) in parts {
            let (all, total) = (w.review[key]["notes"].as_array()?, w.review[key]["total"].as_u64()?);
            if total == 0 {
                continue;
            }
            text += &format!("\n{} ({total})\n", w.lang.say(title));
            for n in all.iter().take(MAX_LINES) {
                let word = |k: &str| n[k].as_str().unwrap_or_default();
                let due = if key == "done" || word("due").is_empty() { String::new() } else { format!(", {}", day(word("due"), w.lang)) };
                text += &format!("- {} ({}{due})\n", word("title"), word("board"));
            }
            if total > MAX_LINES as u64 {
                text += &(w.lang.say(&format!("- und {} weitere", total - MAX_LINES as u64)) + "\n");
            }
        }
        if !self.public_url.is_empty() {
            text += &format!("\n{}/rueckblick\n", self.public_url);
        }
        Some(text + "\n" + &foot(w.lang))
    }

    fn send(&self, name: &str, email: &str, subject: String, text: String) -> Result<(), String> {
        let Some(mail) = &self.mail else { return Err("Der Server hat keinen Mailversand eingerichtet.".into()) };
        let to: Mailbox = Mailbox::new(Some(name.to_owned()), email.parse().map_err(|_| "Deine E-Mail-Adresse ist nicht gültig.".to_owned())?);
        let from: Mailbox = mail.from.parse().map_err(|_| "Die Absenderadresse des Servers ist nicht gültig.".to_owned())?;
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
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// A mail server that takes one mail and keeps it.
    fn mailbox() -> (u16, std::sync::mpsc::Receiver<String>) {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (port, (tx, rx)) = (listener.local_addr().unwrap().port(), std::sync::mpsc::channel());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut out = stream.unwrap();
                let mut lines = BufReader::new(out.try_clone().unwrap()).lines();
                let (mut mail, mut inside) = (String::new(), false);
                out.write_all(b"220 test\r\n").unwrap();
                while let Some(Ok(line)) = lines.next() {
                    let answer: &[u8] = match (inside, line.as_str()) {
                        (true, ".") => { inside = false; tx.send(std::mem::take(&mut mail)).unwrap(); b"250 ok\r\n" }
                        (true, _) => { mail += &(line + "\n"); continue }
                        (_, "DATA") => { inside = true; b"354 go\r\n" }
                        (_, l) if l.starts_with("EHLO") => b"250-test\r\n250 8BITMIME\r\n",
                        _ => b"250 ok\r\n",
                    };
                    out.write_all(answer).unwrap();
                }
            }
        });
        (port, rx)
    }

    #[test]
    fn the_look_back_comes_once_on_monday() {
        let core = Core::in_memory().unwrap();
        let who = core.setup("Alex Beispiel", "alex@example.org", "ein-langes-passwort").unwrap();
        let note = core.execute(&who, "note_create", json!({"board": "Übersicht", "title": "Lampe"})).unwrap()["id"].clone();
        core.execute(&who, "note_done", json!({"note": note})).unwrap();
        core.execute(&who, "notify_set", json!({"weekly": "all"})).unwrap();
        let (port, inbox) = mailbox();
        let mail = Mail { host: "127.0.0.1".into(), port, user: String::new(), password: String::new(), from: "pinboard@example.org".into(), security: Security::None };
        let mut post = Post::new(Some(mail), "https://pinboard.example.org/".into());
        // The next Monday in the morning: what was done today is last week.
        let now = jiff::Zoned::now();
        let monday = now.saturating_add(jiff::Span::new().days(7 - i64::from(now.weekday().to_monday_zero_offset())));
        post.weekly(&core, &now).unwrap();
        post.weekly(&core, &monday).unwrap();
        post.weekly(&core, &monday).unwrap();
        let text = inbox.try_recv().unwrap();
        assert!(text.contains("To: \"Alex Beispiel\" <alex@example.org>") && text.contains("Erledigt (1)") && text.contains("- Lampe (") && text.contains("https://pinboard.example.org/rueckblick"), "{text}");
        assert!(inbox.try_recv().is_err(), "once, and not this week");
        // Whoever uses the page in English gets the next one in English.
        core.speaks(&pinboard_core::Principal { lang: Lang::En, ..who }).unwrap();
        post.weekly(&core, &monday.saturating_add(jiff::Span::new().days(7))).unwrap();
        assert!(inbox.try_recv().is_err(), "nothing happened");
        let test = core.login("alex@example.org", "ein-langes-passwort").and_then(|s| core.session(&s)).unwrap();
        core.execute(&test, "notify_set", json!({"mail": true, "test": true})).unwrap();
        post.deliver(&core).unwrap();
        let text = inbox.try_recv().unwrap();
        assert!(text.contains("Test from Pinboard") && text.contains("The test has arrived."), "{text}");
    }

    #[test]
    fn dates_read_as_here() {
        assert_eq!(day("2027-01-08", Lang::De), "8.1.2027");
        assert_eq!(moment("2027-01-08T15:30", Lang::De), "8.1.2027 um 15:30 Uhr");
        assert_eq!(moment("2027-01-08T15:30", Lang::En), "8 Jan 2027 at 15:30");
    }
}
