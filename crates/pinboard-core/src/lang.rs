//! The languages of the server. German stands in the code; English comes
//! from `en.txt`. What the server has written down stays German in the
//! database and is translated when somebody reads it, so that two people see
//! the same history each in their language.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

/// So deep a sentence may hold others, such as the rule in a history entry.
const DEPTH: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    De,
    En,
}

enum Piece<'a> {
    Text(&'a str),
    Hole { at: usize, deep: bool },
}

struct Pattern {
    /// The German text between the places
    parts: Vec<&'static str>,
    /// It begins with a number, and not with anything
    counts: bool,
    out: Vec<Piece<'static>>,
}

struct Words {
    whole: HashMap<&'static str, &'static str>,
    /// Those with the most text first: they say the most.
    patterns: Vec<Pattern>,
}

/// German and English, with the line breaks written as `\n`.
fn lines() -> impl Iterator<Item = (&'static str, &'static str)> {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| include_str!("en.txt").replace("\\n", "\u{1}")).lines().filter(|l| !l.starts_with("# ")).filter_map(|l| l.split_once('\t'))
}

fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((before, (hole, after))) = rest.split_once('{').and_then(|(b, r)| Some((b, r.split_once('}')?))) {
        let deep = hole.ends_with('*');
        out.push(Piece::Text(before));
        out.push(Piece::Hole { at: hole.trim_end_matches('*').parse().unwrap_or_default(), deep });
        rest = after;
    }
    out.push(Piece::Text(rest));
    out
}

fn words() -> &'static Words {
    static WORDS: OnceLock<Words> = OnceLock::new();
    WORDS.get_or_init(|| {
        let (mut whole, mut patterns) = (HashMap::new(), Vec::new());
        for (de, en) in lines() {
            if de.contains("{}") || de.contains("{#}") {
                let rest = de.strip_prefix("{#}");
                let parts = rest.map_or_else(|| de.split("{}").collect(), |r| std::iter::once("").chain(r.split("{}")).collect());
                patterns.push(Pattern { parts, counts: rest.is_some(), out: pieces(en) });
            } else {
                whole.insert(de, en);
            }
        }
        let letters = |p: &Pattern| p.parts.iter().flat_map(|t| t.chars()).filter(|c| c.is_alphabetic()).count();
        patterns.sort_by_key(|p| std::cmp::Reverse(letters(p)));
        Words { whole, patterns }
    })
}

impl Pattern {
    /// What stands in the places, if the text is made like this.
    fn places<'t>(&self, text: &'t str) -> Option<Vec<&'t str>> {
        let (first, last) = (self.parts.first()?, self.parts.last()?);
        let mut rest = text.strip_prefix(first)?;
        let mut out = Vec::with_capacity(self.parts.len() - 1);
        for part in &self.parts[1..self.parts.len() - 1] {
            let (hole, after) = rest.split_once(part)?;
            out.push(hole);
            rest = after;
        }
        out.push(rest.strip_suffix(last)?);
        if self.counts && !out[0].bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out.iter().all(|h| !h.is_empty() || self.parts.len() > 2).then_some(out)
    }

    fn fill(&self, places: &[&str], mut deep: impl FnMut(&str) -> String) -> String {
        let mut out = String::new();
        for (i, piece) in self.out.iter().enumerate() {
            match piece {
                // „1 notes“ does not exist.
                Piece::Text(t) => match t.strip_prefix(' ') {
                    Some(word) if i > 0 && matches!(self.out[i - 1], Piece::Hole { at, .. } if places.get(at) == Some(&"1")) => out += &format!(" {}", one(word)),
                    _ => out += t,
                },
                Piece::Hole { at, deep: d } => {
                    let text = places.get(*at).copied().unwrap_or_default();
                    if *d { out += &deep(text) } else { out += text }
                }
            }
        }
        out
    }
}

/// Takes the plural from the first word.
fn one(text: &str) -> String {
    let end = text.find(|c: char| !c.is_alphabetic() && c != '-').unwrap_or(text.len());
    let (word, rest) = text.split_at(end);
    format!("{}{rest}", word.strip_suffix('s').unwrap_or(word))
}

fn english(text: &str, depth: u8) -> String {
    let words = words();
    if let Some(t) = words.whole.get(text) {
        return (*t).to_owned();
    }
    if depth == 0 || text.is_empty() {
        return text.to_owned();
    }
    for p in &words.patterns {
        if let Some(places) = p.places(text) {
            return p.fill(&places, |t| english(t, depth - 1));
        }
    }
    // A list of small ones, or several sentences.
    for between in [": ", "; ", ", ", ". "] {
        let Some((first, rest)) = text.split_once(between) else { continue };
        // The full stop belongs to the sentence.
        let (first, between) = if between == ". " { (format!("{first}."), " ") } else { (first.to_owned(), between) };
        let (a, b) = (english(&first, depth - 1), english(rest, depth));
        if a != first || b != rest {
            return format!("{a}{between}{b}");
        }
    }
    text.to_owned()
}

impl Lang {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::De => "de",
            Self::En => "en",
        }
    }

    /// „de“ and „en“, also „en-GB“; None for any other.
    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag.trim().split('-').next().unwrap_or_default().to_ascii_lowercase().as_str() {
            "de" => Some(Self::De),
            "en" => Some(Self::En),
            _ => None,
        }
    }

    /// A text of the server as this language has it. What it does not know,
    /// such as the title of a note, stays as it is.
    pub fn say(self, german: &str) -> String {
        match self {
            Self::De => german.to_owned(),
            Self::En => english(&german.replace('\n', "\u{1}"), DEPTH).replace('\u{1}', "\n"),
        }
    }

    /// The texts of the server in an answer. Only fields in which nothing but
    /// the server writes.
    pub fn answer(self, op: &str, out: &mut Value) {
        if self == Self::De {
            return;
        }
        let fields: &[&str] = if op == "icon_list" { &["label"] } else { &["summary", "undone", "problem", "error", "reason", "result", "when_text", "then_text"] };
        self.walk(fields, out);
    }

    fn walk(self, fields: &[&str], v: &mut Value) {
        match v {
            Value::Array(all) => all.iter_mut().for_each(|x| self.walk(fields, x)),
            Value::Object(o) => {
                for (key, x) in o.iter_mut() {
                    match x {
                        Value::String(text) if fields.contains(&key.as_str()) || (key == "title" && text == crate::ops::workshop::STANDIN) => *text = self.say(text),
                        Value::Array(_) | Value::Object(_) => self.walk(fields, x),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_server_speaks_english() {
        for (de, en) in [
            ("Spalte „In Arbeit“ gelöscht", "Column “In Arbeit” deleted"),
            ("„Lampe“ geändert: Titel, Fälligkeit, Schlagworte", "“Lampe” changed: title, due date, tags"),
            ("„Lampe“ nach „Erledigt“ verschoben. Regel: Farbe grün", "“Lampe” moved to “Erledigt”. Rule: colour green"),
            ("3 Zettel: ins Archiv, Helfer", "3 notes: to the archive, helpers"),
            ("1 Zettel angelegt", "1 note created"),
            ("Ein Zettel gelöscht, mit 2 Boards", "One note deleted, with 2 boards"),
            ("Zurückgenommen: Strich gezeichnet", "Undone: Stroke drawn"),
            ("Ein Zettel ist seit einem Tag überfällig", "A note has been overdue for one day"),
            ("Eine Spalte fehlt. Berta hat keinen Zugriff mehr.", "A column is missing. Berta no longer has access."),
            ("zuständig wird Berta, fällig in 3 Tagen", "assign Berta, due in 3 days"),
            ("Der Titel darf nicht leer sein.", "The title must not be empty."),
            ("Etwas ganz anderes", "Etwas ganz anderes"),
        ] {
            assert_eq!(Lang::En.say(de), en);
            assert_eq!(Lang::De.say(de), de);
        }
    }

    #[test]
    fn places_fit() {
        for (de, en) in lines() {
            let holes: Vec<usize> = pieces(en).iter().filter_map(|p| if let Piece::Hole { at, .. } = p { Some(*at) } else { None }).collect();
            let wanted = de.replace("{#}", "{}").matches("{}").count();
            assert!((0..wanted).all(|i| holes.contains(&i)) && holes.iter().all(|h| *h < wanted), "{de}");
        }
    }

    /// The text literals of a source file, without comments and tests.
    fn literals(source: &str) -> Vec<String> {
        let source = source.split("#[cfg(test)]").next().unwrap();
        let c: Vec<char> = source.chars().collect();
        let (mut out, mut i) = (Vec::new(), 0);
        while i < c.len() {
            match c[i] {
                '/' if c.get(i + 1) == Some(&'/') => while i < c.len() && c[i] != '\n' { i += 1 },
                // A character, and not a lifetime
                '\'' if c.get(i + 1) == Some(&'\\') => { i += 3; while c[i] != '\'' { i += 1 } i += 1 }
                '\'' if c.get(i + 2) == Some(&'\'') => i += 3,
                'r' if matches!(c.get(i + 1), Some('"' | '#')) && !c[i - 1].is_alphanumeric() && c[i - 1] != '_' => {
                    let signs = c[i + 1..].iter().take_while(|x| **x == '#').count();
                    i += signs + 2;
                    while !(c[i] == '"' && c[i + 1..].iter().take_while(|x| **x == '#').count() >= signs) { i += 1 }
                    i += signs + 1;
                }
                '"' => {
                    let mut text = String::new();
                    i += 1;
                    while c[i] != '"' {
                        if c[i] == '\\' {
                            i += 1;
                            match c[i] { 'n' => text += "\\n", '\n' => { while c[i + 1].is_whitespace() { i += 1 } } x => text.push(x) }
                        } else { text.push(c[i]) }
                        i += 1;
                    }
                    i += 1;
                    out.push(text);
                }
                _ => i += 1,
            }
        }
        out
    }

    /// `{name}` and `{n:02}` as `{}`, `{{` as `{`.
    fn plain(text: &str) -> String {
        let (mut out, mut inside) = (String::new(), false);
        let mut c = text.chars().peekable();
        while let Some(x) = c.next() {
            match x {
                '{' | '}' if c.peek() == Some(&x) => { c.next(); out.push(x) }
                '{' => { inside = true; out.push(x) }
                '}' => { inside = false; out.push(x) }
                _ if !inside => out.push(x),
                _ => {}
            }
        }
        out
    }

    /// Whatever the server may say has to be in `en.txt`.
    #[test]
    fn every_german_text_has_an_english_one() {
        // Said to the log or the terminal, or no text for people.
        const OTHERS: &[&str] = &["auf", "von", "am", "Am ", "Ursprüngliche", "Abgelegt", "Abgewiesen"];
        let german = |t: &str| t.contains(' ') && t.split(|x: char| !x.is_alphabetic()).any(|w| {
            ["der", "die", "das", "dem", "den", "des", "ein", "eine", "einen", "einem", "kein", "keine", "keinen", "nicht", "ist", "wird", "und", "oder", "mit", "von", "zu", "nach", "auf", "aus", "im", "es", "gibt", "fehlt", "noch",
                "dieser", "dieses", "diese", "diesen", "zettel", "spalte", "bitte", "nenne"].contains(&w.to_lowercase().as_str())
        }) || t.chars().any(|x| "äöüÄÖÜß„“".contains(x));
        let all: Vec<String> = lines().map(|(de, _)| de.replace("{#}", "{}")).collect();
        let known: std::collections::HashSet<&str> = all.iter().map(String::as_str).collect();
        let mut missing = Vec::new();
        for of in ["pinboard-core/src", "pinboard-core/src/ops", "pinboard-web/src", "pinboard-house/src", "pinboard-sync/src", "pinboard-ai/src", "pinboard-inbox/src"] {
            for file in std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(of)).unwrap() {
                let path = file.unwrap().path();
                // What `lang.rs` holds are names of fields, `mod.rs` describes the operations.
                if path.extension().is_none_or(|e| e != "rs") || path.ends_with("lang.rs") { continue }
                for text in literals(&std::fs::read_to_string(&path).unwrap()) {
                    let text = plain(&text);
                    // What a statement writes down stands in it between quotes.
                    let said: Vec<&str> = if ["SELECT ", "UPDATE ", "INSERT ", "DELETE "].iter().any(|w| text.contains(w)) { text.split('\'').skip(1).step_by(2).collect() } else { vec![&text] };
                    if said.iter().all(|t| known.contains(t) || !german(t)) { continue }
                    if path.ends_with("ops/mod.rs") && text != "Angaben passen nicht: {}" { continue }
                    if german(&text) && !known.contains(text.replace("\\n", "\u{1}").as_str()) && !known.contains(text.trim()) && !OTHERS.contains(&text.as_str())  {
                        missing.push(format!("{}: {text}", path.file_name().unwrap().to_string_lossy()));
                    }
                }
            }
        }
        for (_, label) in crate::icons::ICONS { if !known.contains(label) { missing.push((*label).into()) } }
        assert!(missing.is_empty(), "no English in en.txt:\n{}", missing.join("\n"));
    }
}
