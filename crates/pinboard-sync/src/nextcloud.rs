//! Calendars and task lists of a Nextcloud over CalDAV (RFC 4791).

use base64::Engine as _;
use pinboard_core::sync::Access;
use roxmltree::{Document, Node};
use serde_json::{Value, json};
use ureq::Agent;
use ureq::http::Request;

use crate::http::{Answer, Problem, header, send, text};

const DAV: &str = "DAV:";
const CAL: &str = "urn:ietf:params:xml:ns:caldav";
const NAME: &str = "Nextcloud";

pub struct Nextcloud<'a> {
    agent: &'a Agent,
    /// Scheme and host: all addresses in answers belong to it
    origin: String,
    base: String,
    authorization: String,
}

/// An entry as it lies on the server.
pub struct Entry {
    pub href: String,
    pub etag: Option<String>,
    pub ics: String,
}

fn odd() -> Problem {
    Problem::Other("Nextcloud antwortet nicht wie ein Kalender. Stimmt die Adresse?".into())
}

fn child<'a>(node: Node<'a, 'a>, ns: &str, name: &str) -> Option<Node<'a, 'a>> {
    node.descendants().find(|n| n.has_tag_name((ns, name)))
}

impl<'a> Nextcloud<'a> {
    pub fn new(agent: &'a Agent, access: &Access) -> Self {
        let host = access.url.find("://").map_or(0, |i| i + 3);
        let end = access.url[host..].find('/').map_or(access.url.len(), |i| host + i);
        let login = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", access.username, access.secret));
        Self { agent, origin: access.url[..end].to_owned(), base: access.url.clone(), authorization: format!("Basic {login}") }
    }

    /// Only paths, or addresses on the same server.
    fn address(&self, href: &str) -> Answer<String> {
        match href.strip_prefix(&self.origin).unwrap_or(href) {
            path if path.starts_with('/') && !path.starts_with("//") => Ok(format!("{}{path}", self.origin)),
            _ => Err(odd()),
        }
    }

    fn request(&self, method: &str, url: &str, headers: &[(&str, &str)], body: String) -> Answer<(u16, ureq::http::Response<ureq::Body>)> {
        let mut r = Request::builder().method(method).uri(url).header("authorization", &self.authorization);
        for (k, v) in headers {
            r = r.header(*k, *v);
        }
        let (status, response) = send(self.agent, NAME, r.body(body).map_err(|_| odd())?)?;
        match status {
            401 => Err(Problem::Refused("Nextcloud lehnt Benutzername oder App-Passwort ab.".into())),
            403 => Err(Problem::Other("In diesem Kalender darfst du nichts ändern.".into())),
            404 | 410 => Err(Problem::Missing),
            412 => Err(Problem::Changed),
            429 | 503 => Err(Problem::Wait(header(&response, "retry-after").and_then(|t| t.parse().ok()).unwrap_or(120), "Nextcloud ist gerade nicht verfügbar.".into())),
            500.. => Err(Problem::Other(format!("Nextcloud meldet einen Fehler ({status})."))),
            _ => Ok((status, response)),
        }
    }

    /// PROPFIND or REPORT; the answer is always a multistatus.
    fn ask(&self, method: &str, url: &str, depth: &str, body: String) -> Answer<String> {
        let (status, response) = self.request(method, url, &[("depth", depth), ("content-type", "application/xml; charset=utf-8")], body)?;
        if status == 207 { text(NAME, response) } else { Err(odd()) }
    }

    /// The calendars into which this account may write.
    pub fn calendars(&self) -> Answer<Value> {
        let find = |url: &str, prop: &str| -> Answer<String> {
            let xml = self.ask("PROPFIND", url, "0", format!(r#"<d:propfind xmlns:d="DAV:" xmlns:c="{CAL}"><d:prop>{prop}</d:prop></d:propfind>"#)).map_err(|e| if e == Problem::Missing { odd() } else { e })?;
            let doc = Document::parse(&xml).map_err(|_| odd())?;
            let ns = if prop.starts_with("<c:") { CAL } else { DAV };
            let name = prop.trim_matches(|c: char| !c.is_ascii_alphabetic()).split_once(':').map_or("", |(_, n)| n).to_owned();
            child(doc.root(), ns, &name).and_then(|n| child(n, DAV, "href")).and_then(|n| n.text()).map(|t| t.trim().to_owned()).ok_or_else(odd)
        };
        let me = find(&format!("{}/remote.php/dav/", self.base), "<d:current-user-principal/>")?;
        let home = find(&self.address(&me)?, "<c:calendar-home-set/>")?;
        let xml = self.ask("PROPFIND", &self.address(&home)?, "1", format!(
            r#"<d:propfind xmlns:d="DAV:" xmlns:c="{CAL}"><d:prop><d:resourcetype/><d:displayname/><d:current-user-privilege-set/><c:supported-calendar-component-set/></d:prop></d:propfind>"#))?;
        let doc = Document::parse(&xml).map_err(|_| odd())?;
        let mut found = Vec::new();
        for r in doc.descendants().filter(|n| n.has_tag_name((DAV, "response"))) {
            let is_calendar = child(r, DAV, "resourcetype").is_some_and(|t| child(t, CAL, "calendar").is_some());
            let may = child(r, DAV, "current-user-privilege-set").is_none_or(|p| ["write", "all", "bind", "write-content"].iter().any(|w| child(p, DAV, w).is_some()));
            let Some(href) = child(r, DAV, "href").and_then(|h| h.text()).map(str::trim) else { continue };
            if !is_calendar || !may {
                continue;
            }
            let kinds: Vec<&str> = child(r, CAL, "supported-calendar-component-set").map(|s| s.descendants().filter_map(|c| c.attribute("name")).collect()).unwrap_or_default();
            let has = |k: &str| kinds.is_empty() || kinds.contains(&k);
            let name = child(r, DAV, "displayname").and_then(|n| n.text()).map(str::trim).filter(|n| !n.is_empty()).unwrap_or(href);
            found.push(json!({"id": href, "name": name, "tasks": has("VTODO"), "events": has("VEVENT")}));
        }
        Ok(Value::Array(found))
    }

    /// Fails if the calendar itself is not there, so that nobody takes its
    /// entries for deleted.
    pub fn calendar_is_there(&self, calendar: &str) -> Answer<()> {
        self.ask("PROPFIND", &self.address(calendar)?, "0", r#"<d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/></d:prop></d:propfind>"#.into()).map(|_| ()).map_err(|e| match e {
            Problem::Missing => Problem::Other("Den Kalender gibt es in Nextcloud nicht mehr.".into()),
            other => other,
        })
    }

    /// The state of many entries of one calendar: href and etag.
    pub fn etags(&self, calendar: &str, hrefs: &[String]) -> Answer<Vec<(String, Option<String>)>> {
        let list: String = hrefs.iter().map(|h| format!("<d:href>{}</d:href>", h.replace('&', "&amp;").replace('<', "&lt;"))).collect();
        let xml = self.ask("REPORT", &self.address(calendar)?, "1", format!(r#"<c:calendar-multiget xmlns:d="DAV:" xmlns:c="{CAL}"><d:prop><d:getetag/></d:prop>{list}</c:calendar-multiget>"#))
            .map_err(|e| if e == Problem::Missing { Problem::Other("Den Kalender gibt es in Nextcloud nicht mehr.".into()) } else { e })?;
        let doc = Document::parse(&xml).map_err(|_| odd())?;
        Ok(doc.descendants().filter(|n| n.has_tag_name((DAV, "response"))).filter_map(|r| {
            let href = child(r, DAV, "href")?.text()?.trim().to_owned();
            Some((href, child(r, DAV, "getetag").and_then(|e| e.text()).map(|t| t.trim().to_owned())))
        }).collect())
    }

    pub fn get(&self, href: &str) -> Answer<Entry> {
        let (_, response) = self.request("GET", &self.address(href)?, &[], String::new())?;
        let etag = header(&response, "etag");
        Ok(Entry { href: href.to_owned(), etag, ics: text(NAME, response)? })
    }

    /// Writes an entry. `etag`: the state it replaces, None: a new one.
    /// Returns the new state if the server tells it.
    pub fn put(&self, href: &str, etag: Option<&str>, ics: String) -> Answer<Option<String>> {
        let guard = etag.map_or(("if-none-match", "*"), |e| ("if-match", e));
        let (status, response) = self.request("PUT", &self.address(href)?, &[("content-type", "text/calendar; charset=utf-8"), guard], ics)?;
        if (200..300).contains(&status) { Ok(header(&response, "etag")) } else { Err(Problem::Other(format!("Nextcloud nimmt den Eintrag nicht an ({status})."))) }
    }

    pub fn delete(&self, href: &str) -> Answer<()> {
        match self.request("DELETE", &self.address(href)?, &[], String::new()) {
            Ok(_) | Err(Problem::Missing) => Ok(()),
            Err(e) => Err(e),
        }
    }
}
