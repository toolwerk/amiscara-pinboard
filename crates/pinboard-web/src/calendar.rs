//! Notes with a date as a calendar to subscribe to (RFC 5545), for whoever
//! has the secret address.

use axum::extract::{Path, State};
use axum::http::header;
use axum::response::IntoResponse;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, ToSpan};
use pinboard_core::error::CoreError;
use pinboard_core::ops::feeds::{Entry, Feed};

use crate::{ApiResult, Web, blocking};

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace(['\r', '\n'], " ")
}

/// Lines of at most 75 bytes, never cut inside a character.
fn fold(out: &mut String, line: &str) {
    let mut room = 75;
    for c in line.chars() {
        if c.len_utf8() > room {
            out.push_str("\r\n ");
            room = 74;
        }
        room -= c.len_utf8();
        out.push(c);
    }
    out.push_str("\r\n");
}

/// Begin and end. A note with a time takes half an hour, one without the
/// whole day.
fn span(e: &Entry, zone: &TimeZone) -> Option<[String; 2]> {
    if let Some(time) = &e.time {
        let at = DateTime::strptime("%Y-%m-%d %H:%M", format!("{} {time}", e.day)).ok()?;
        let utc = |more: Span| Some(at.to_zoned(zone.clone()).ok()?.checked_add(more).ok()?.timestamp().strftime("%Y%m%dT%H%M%SZ").to_string());
        return Some([format!("DTSTART:{}", utc(0.minutes())?), format!("DTEND:{}", utc(30.minutes())?)]);
    }
    let day = jiff::civil::Date::strptime("%Y-%m-%d", &e.day).ok()?;
    Some([format!("DTSTART;VALUE=DATE:{}", day.strftime("%Y%m%d")), format!("DTEND;VALUE=DATE:{}", day.tomorrow().ok()?.strftime("%Y%m%d"))])
}

fn text(feed: &Feed, zone: &TimeZone, public_url: &str) -> String {
    let mut out = String::new();
    let name = escape(&feed.name);
    for line in ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Amiscara//Pinboard//DE", "METHOD:PUBLISH", "CALSCALE:GREGORIAN",
        &format!("NAME:{name}"), &format!("X-WR-CALNAME:{name}"), "REFRESH-INTERVAL;VALUE=DURATION:PT1H", "X-PUBLISHED-TTL:PT1H"] {
        fold(&mut out, line);
    }
    for e in &feed.entries {
        let Some([start, end]) = span(e, zone) else { continue };
        let stamp = e.updated_at.parse::<Timestamp>().unwrap_or_default().strftime("%Y%m%dT%H%M%SZ").to_string();
        let mut about = vec![format!("Board: {}", e.board)];
        about.extend(e.assignee.as_ref().map(|a| feed.lang.say(&format!("Zuständig: {a}"))));
        let mut lines = vec!["BEGIN:VEVENT".to_owned(), format!("UID:zettel-{}-{}@pinboard", e.id, e.board_id), format!("DTSTAMP:{stamp}"), format!("LAST-MODIFIED:{stamp}"), start, end,
            format!("SUMMARY:{}", escape(&e.title)), format!("DESCRIPTION:{}", about.iter().map(|l| escape(l)).collect::<Vec<_>>().join("\\n")), "TRANSP:TRANSPARENT".into()];
        if !e.tags.is_empty() {
            lines.push(format!("CATEGORIES:{}", e.tags.iter().map(|t| escape(t)).collect::<Vec<_>>().join(",")));
        }
        if !public_url.is_empty() {
            lines.push(format!("URL:{}/board/{}?zettel={}", public_url.trim_end_matches('/'), e.board_id, e.id));
        }
        lines.push("END:VEVENT".into());
        for line in &lines {
            fold(&mut out, line);
        }
    }
    fold(&mut out, "END:VCALENDAR");
    out
}

/// `GET /kalender/{token}.ics`, without a cookie.
pub(super) async fn feed(State(web): State<Web>, Path(file): Path<String>) -> ApiResult {
    let out = blocking(move || {
        let token = file.strip_suffix(".ics").ok_or_else(|| CoreError::NotFound("Dieses Abo gilt nicht mehr.".into()))?;
        let policy = web.core.policy();
        Ok(text(&web.core.feed(token)?, &TimeZone::get(&policy.timezone).unwrap_or(TimeZone::UTC), &policy.public_url))
    })
    .await?;
    Ok(([(header::CONTENT_TYPE, "text/calendar; charset=utf-8"), (header::CACHE_CONTROL, "private, max-age=300"), (header::CONTENT_DISPOSITION, "inline; filename=\"pinboard.ics\"")], out).into_response())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn days_and_times() {
        let one = |id, title: &str, day: &str, time: Option<&str>| Entry { id, title: title.into(), day: day.into(), time: time.map(Into::into), board_id: "b".into(), board: "Kino, Saal 1".into(), assignee: Some("Berta".into()), tags: vec!["Technik".into()], updated_at: "2027-01-01T10:00:00Z".into() };
        let feed = Feed { name: "Meine Zettel".into(), lang: pinboard_core::lang::Lang::De, entries: vec![one(1, "Ganzer Tag; überall", "2026-12-31", None), one(2, "Abend", "2027-07-08", Some("23:45"))] };
        let t = text(&feed, &TimeZone::get("Europe/Berlin").unwrap(), "https://pin.example/");
        for part in ["DTSTART;VALUE=DATE:20261231\r\nDTEND;VALUE=DATE:20270101", "DTSTART:20270708T214500Z\r\nDTEND:20270708T221500Z", "SUMMARY:Ganzer Tag\\; überall", "DESCRIPTION:Board: Kino\\, Saal 1\\nZuständig: Berta", "URL:https://pin.example/board/b?zettel=2", "DTSTAMP:20270101T100000Z"] {
            assert!(t.contains(part), "{part} in {t}");
        }
        assert!(t.split("\r\n").all(|l| l.len() <= 75) && t.ends_with("END:VCALENDAR\r\n"));
    }
}
