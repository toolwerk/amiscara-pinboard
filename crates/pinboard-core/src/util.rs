//! Small helpers: ids, time, secrets, Markdown.

use sha2::{Digest, Sha256};
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime, macros::format_description};

use crate::error::{CoreError, Result};

pub fn new_id() -> String {
    uuid::Uuid::now_v7().simple().to_string()
}

pub fn now() -> String {
    OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
        .format(&Rfc3339)
        .unwrap_or_default()
}

/// The time so many seconds ago, in the form of [`now`].
pub fn ago(seconds: i64) -> String {
    iso(unix_now() - seconds)
}

/// A moment in the form of [`now`].
pub fn iso(seconds: i64) -> String {
    OffsetDateTime::from_unix_timestamp(seconds).ok().and_then(|t| t.format(&Rfc3339).ok()).unwrap_or_default()
}

/// Today in UTC, or so many days later.
pub fn day(plus: i64) -> String {
    iso(unix_now() + plus * 24 * 3600).chars().take(10).collect()
}

pub fn unix_now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_hex(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// 32 random bytes from the operating system, as hex.
pub fn random_secret() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| CoreError::Internal(e.to_string()))?;
    Ok(hex(&bytes))
}

pub fn check_text(value: &str, what: &str, max: usize) -> Result<String> {
    let text = value.trim();
    if text.is_empty() {
        return Err(CoreError::Invalid(format!("{what} darf nicht leer sein.")));
    }
    if text.chars().count() > max {
        return Err(CoreError::Invalid(format!(
            "{what} darf höchstens {max} Zeichen haben."
        )));
    }
    Ok(text.to_owned())
}

pub fn check_date(value: &str) -> Result<String> {
    Date::parse(value.trim(), format_description!("[year]-[month]-[day]"))
        .map(|d| d.to_string())
        .map_err(|_| CoreError::Invalid("Das Datum braucht die Form JJJJ-MM-TT.".into()))
}

/// Coordinates stay on the surface, whatever a client sends.
pub fn check_coord(value: f64) -> Result<f64> {
    if !value.is_finite() {
        return Err(CoreError::Invalid("Die Position ist keine Zahl.".into()));
    }
    Ok(value.clamp(-20_000.0, 20_000.0).round())
}

/// Markdown as clean HTML: raw HTML in the text is not passed on, and
/// images come only from this installation.
pub fn markdown(text: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser, html};
    let options = Options::ENABLE_TASKLISTS | Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let events = Parser::new_ext(text, options).map(|e| match e {
        Event::Html(t) | Event::InlineHtml(t) => Event::Text(t),
        other => other,
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    ammonia::Builder::default()
        .add_tags(["input"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .attribute_filter(|tag, attr, value| match (tag, attr) {
            ("img", "src") if !value.starts_with("/bilder/") => None,
            _ => Some(value.into()),
        })
        .url_relative(ammonia::UrlRelative::PassThrough)
        .clean(&out)
        .to_string()
}

/// Items of a task list (`- [ ]`, `- [x]`): done and total.
/// For LIKE with ESCAPE '\\': the text anywhere, its signs taken literally.
pub fn like(text: &str) -> String {
    format!("%{}%", text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

/// Opens every item of a checklist again.
pub fn uncheck(text: &str) -> String {
    let line = |l: &str| -> String {
        let rest = l.trim_start();
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let mark = if digits == 0 { rest.strip_prefix(['-', '*', '+']) } else { rest[digits..].strip_prefix(['.', ')']) };
        match mark.map(str::trim_start).filter(|m| m.starts_with("[x]") || m.starts_with("[X]")) {
            Some(m) => format!("{}[ ]{}", &l[..l.len() - m.len()], &m[3..]),
            None => l.to_owned(),
        }
    };
    text.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

pub fn checklist(text: &str) -> Option<(i64, i64)> {
    let (mut done, mut total) = (0, 0);
    for event in pulldown_cmark::Parser::new_ext(text, pulldown_cmark::Options::ENABLE_TASKLISTS) {
        if let pulldown_cmark::Event::TaskListMarker(checked) = event {
            total += 1;
            done += i64::from(checked);
        }
    }
    (total > 0).then_some((done, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_does_not_pass_scripts_or_foreign_images() {
        let html = markdown("**ja** <script>alert(1)</script> [x](javascript:alert(1)) ![a](https://b.example/c.png) ![d](/bilder/1)");
        assert!(html.contains("<strong>ja</strong>"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("b.example"));
        assert!(html.contains("/bilder/1"));
    }

    #[test]
    fn a_checklist_is_counted() {
        assert_eq!(checklist("- [x] a\n- [ ] b\n- [X] c"), Some((2, 3)));
        assert_eq!(checklist("kein Haken"), None);
        assert_eq!(uncheck("- [x] a\n  * [X] b\n1. [x] c\n- [ ] d\nText [x]"), "- [ ] a\n  * [ ] b\n1. [ ] c\n- [ ] d\nText [x]");
    }
}
