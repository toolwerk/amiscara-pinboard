//! Which language a browser gets: what was chosen, else what it asks for.

use axum::extract::Request;
use axum::http::{HeaderMap, header};
use axum::middleware::Next;
use axum::response::Response;
use pinboard_core::lang::Lang;

/// Set by the page; `auto` takes it away again (see `assets/i18n.js`).
const COOKIE: &str = "pinboard_lang";

tokio::task_local! {
    static LANG: Lang;
}

/// The language of the request that is being answered.
pub(crate) fn now() -> Lang {
    LANG.try_with(|l| *l).unwrap_or_default()
}

/// The same on a thread of its own.
pub(crate) fn with<T>(lang: Lang, run: impl FnOnce() -> T) -> T {
    LANG.sync_scope(lang, run)
}

/// Whoever says nothing, such as a script, gets German; whoever asks for
/// neither of the two gets English.
fn wanted(headers: &HeaderMap) -> Lang {
    if let Some(l) = super::cookie(headers, COOKIE).and_then(|c| Lang::from_tag(&c)) {
        return l;
    }
    let Some(asked) = headers.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()) else { return Lang::De };
    let mut best: Option<(f32, Lang)> = None;
    let mut others = false;
    for part in asked.split(',') {
        let (tag, rest) = part.split_once(';').unwrap_or((part, ""));
        let weight: f32 = rest.trim().strip_prefix("q=").map_or(1.0, |q| q.parse().unwrap_or(0.0));
        match Lang::from_tag(tag) {
            Some(l) if weight > best.map_or(0.0, |(w, _)| w) => best = Some((weight, l)),
            None if !matches!(tag.trim(), "" | "*") => others = true,
            _ => {}
        }
    }
    best.map_or(if others { Lang::En } else { Lang::De }, |(_, l)| l)
}

pub(crate) async fn choose(request: Request, next: Next) -> Response {
    let lang = wanted(request.headers());
    LANG.scope(lang, next.run(request)).await
}

/// A page in the language: its texts stand in `[[…]]`.
pub(crate) fn page(html: &str, lang: Lang) -> String {
    let mut out = html.replace("<html lang=\"de\">", &format!("<html lang=\"{}\">", lang.as_str()));
    while let Some((before, (text, after))) = out.split_once("[[").and_then(|(b, r)| Some((b, r.split_once("]]")?))) {
        out = format!("{before}{}{after}", lang.say(text));
    }
    if lang == Lang::En { out.replace("{{app.webmanifest}}", "{{app.en.webmanifest}}") } else { out }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_browser_asks_and_the_cookie_wins() {
        let with = |all: &[(header::HeaderName, &str)]| wanted(&all.iter().map(|(k, v)| (k.clone(), v.parse().unwrap())).collect());
        let ask = |v: &str| with(&[(header::ACCEPT_LANGUAGE, v)]);
        assert_eq!(ask("de-DE,de;q=0.9,en;q=0.8"), Lang::De);
        assert_eq!(ask("en-GB,en;q=0.9,de;q=0.8"), Lang::En);
        assert_eq!(ask("fr;q=1.0, de;q=0.4, en;q=0.3"), Lang::De);
        assert_eq!(ask("fr-FR,fr"), Lang::En);
        assert_eq!(ask("*"), Lang::De);
        assert_eq!(with(&[]), Lang::De);
        assert_eq!(with(&[(header::ACCEPT_LANGUAGE, "de"), (header::COOKIE, "a=b; pinboard_lang=en")]), Lang::En);
        assert_eq!(with(&[(header::ACCEPT_LANGUAGE, "de"), (header::COOKIE, "pinboard_lang=xx")]), Lang::De);
    }

    #[test]
    fn every_page_has_both() {
        for html in [include_str!("../pages/anmelden.html"), include_str!("../pages/app.html"), include_str!("../pages/aushang.html"), include_str!("../pages/einrichten.html"),
            include_str!("../pages/lesen.html"), include_str!("../pages/lesen-ende.html"), include_str!("../pages/mitmachen.html")] {
            let (de, en) = (page(html, Lang::De), page(html, Lang::En));
            assert!(de.contains("lang=\"de\"") && en.contains("lang=\"en\"") && !en.contains("[["));
            for text in html.split("[[").skip(1).filter_map(|p| p.split_once("]]")).map(|(t, _)| t) {
                assert!(Lang::En.say(text) != text, "{text} has no English");
                assert!(de.contains(text));
            }
        }
    }

    /// Every T`…` of the scripts, with {0}, {1} … for what comes in between.
    fn marked(c: &[char], out: &mut Vec<String>) {
        let mut i = 0;
        while i + 1 < c.len() {
            if c[i] == 'T' && c[i + 1] == '`' && (i == 0 || !(c[i - 1].is_alphanumeric() || c[i - 1] == '_')) {
                let (mut text, mut n) = (String::new(), 0);
                i += 2;
                while c[i] != '`' {
                    if c[i] == '$' && c[i + 1] == '{' {
                        let (from, mut depth, mut quoted) = (i + 2, 1, false);
                        i += 2;
                        // A template inside may hold braces of its own; they come in pairs.
                        while depth > 0 {
                            match c[i] { '\'' => quoted = !quoted, '{' if !quoted => depth += 1, '}' if !quoted => depth -= 1, _ => {} }
                            i += 1;
                        }
                        marked(&c[from..i], out);
                        text += &format!("{{{n}}}");
                        n += 1;
                    } else {
                        text.push(c[i]);
                        i += 1;
                    }
                }
                out.push(text);
            }
            i += 1;
        }
    }

    #[test]
    fn every_text_of_the_scripts_has_an_english_one() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut used = Vec::new();
        for file in std::fs::read_dir(&folder).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|e| e == "js") && !path.ends_with("i18n.js") && !path.ends_with("en.js") {
                marked(&std::fs::read_to_string(&path).unwrap().chars().collect::<Vec<_>>(), &mut used);
            }
        }
        let words = std::fs::read_to_string(folder.join("en.js")).unwrap();
        let known: Vec<String> = words.lines().filter_map(|l| l.trim().strip_prefix('\'')?.split_once("': '").map(|(k, _)| k.replace("\\'", "'"))).collect();
        let missing: Vec<&String> = used.iter().filter(|t| !known.contains(t)).collect();
        assert!(missing.is_empty(), "no English in en.js: {missing:#?}");
        let over: Vec<&String> = known.iter().filter(|k| !used.contains(k)).collect();
        assert!(over.is_empty(), "no longer used in en.js: {over:#?}");
        let mut once = known.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), known.len(), "a text stands twice in en.js");
    }
}
