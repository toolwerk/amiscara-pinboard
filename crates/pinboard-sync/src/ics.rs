//! Tasks and events as iCalendar text (RFC 5545). An entry that exists is
//! changed line by line, so times, reminders and everything else somebody
//! has set in Nextcloud stays.

use pinboard_core::sync::Fields;
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;
use time::{Date, Duration, OffsetDateTime};

const DAY: &[BorrowedFormatItem] = format_description!("[year][month][day]");
const ISO: &[BorrowedFormatItem] = format_description!("[year]-[month]-[day]");
const STAMP: &[BorrowedFormatItem] = format_description!("[year][month][day]T[hour][minute][second]Z");

/// Name of a line: the part before parameters and value.
fn name(line: &str) -> &str {
    line.split([';', ':']).next().unwrap_or_default()
}

/// The value begins after the first colon outside of quotes.
fn value(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ':' if !quoted => return &line[i + 1..],
            _ => {}
        }
    }
    ""
}

fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)) {
        match (line.strip_prefix([' ', '\t']), out.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ if line.is_empty() => {}
            _ => out.push(line.to_owned()),
        }
    }
    out
}

/// Lines of at most 75 bytes, never cut inside a character.
fn fold(lines: &[String]) -> String {
    let mut out = String::new();
    for line in lines {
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
    out
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\n").replace('\n', "\\n")
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (c, c == '\\') {
            (_, true) => match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            },
            (c, false) => out.push(c),
        }
    }
    out
}

/// The day of a date or a time. A time belongs to the day it names in its
/// own zone; that is the day people see in their calendar.
fn day(line: &str) -> Option<Date> {
    Date::parse(value(line).get(..8)?, DAY).ok()
}

/// Puts another day into a line and leaves the time in it as it is.
fn with_day(line: &str, day: Date) -> String {
    let v = value(line);
    let head = &line[..line.len() - v.len()];
    format!("{head}{}{}", day.format(DAY).unwrap_or_default(), v.get(8..).unwrap_or_default())
}

struct Entry {
    lines: Vec<String>,
    /// First line after BEGIN and the line of END
    from: usize,
    to: usize,
}

impl Entry {
    /// The first task or event that is not the exception of a series.
    fn read(text: &str, part: &str) -> Option<Self> {
        let lines = unfold(text);
        let (begin, end) = (format!("BEGIN:{part}"), format!("END:{part}"));
        let mut from = 0;
        let mut first = None;
        for (i, line) in lines.iter().enumerate() {
            if line.eq_ignore_ascii_case(&begin) {
                from = i + 1;
            } else if line.eq_ignore_ascii_case(&end) {
                let single = !lines[from..i].iter().any(|l| name(l).eq_ignore_ascii_case("RECURRENCE-ID"));
                if single || first.is_none() {
                    first = Some((from, i));
                }
                if single {
                    break;
                }
            }
        }
        first.map(|(from, to)| Self { lines, from, to })
    }

    /// Position of a property of the entry itself, not of a reminder in it.
    fn find(&self, prop: &str) -> Option<usize> {
        let mut depth = 0;
        (self.from..self.to).find(|i| {
            let n = name(&self.lines[*i]);
            if n.eq_ignore_ascii_case("BEGIN") { depth += 1; }
            if n.eq_ignore_ascii_case("END") { depth -= 1; }
            depth == 0 && n.eq_ignore_ascii_case(prop)
        })
    }

    fn get(&self, prop: &str) -> Option<&str> {
        self.find(prop).map(|i| self.lines[i].as_str())
    }

    fn put(&mut self, prop: &str, line: Option<String>) {
        match (self.find(prop), line) {
            (Some(i), Some(line)) => self.lines[i] = line,
            (Some(i), None) => {
                self.lines.remove(i);
                self.to -= 1;
            }
            (None, Some(line)) => {
                self.lines.insert(self.from, line);
                self.to += 1;
            }
            (None, None) => {}
        }
    }
}

fn part(kind: &str) -> &'static str {
    if kind == "event" { "VEVENT" } else { "VTODO" }
}

/// What Pinboard knows of an entry. None: it is no entry of this kind.
pub fn read(text: &str, kind: &str) -> Option<Fields> {
    let e = Entry::read(text, part(kind))?;
    let plain = |prop: &str| e.get(prop).map(|l| unescape(value(l))).unwrap_or_default();
    let date = if kind == "event" { e.get("DTSTART") } else { e.get("DUE") };
    let done = plain("STATUS").eq_ignore_ascii_case("COMPLETED") || (e.get("STATUS").is_none() && plain("PERCENT-COMPLETE") == "100");
    Some(Fields { title: plain("SUMMARY"), body: plain("DESCRIPTION"), done, due: date.and_then(day).and_then(|d| d.format(ISO).ok()) }.only(kind))
}

/// The entry with these fields: the old text changed, or a new one.
pub fn write(old: Option<&str>, uid: &str, kind: &str, f: &Fields) -> String {
    let now = OffsetDateTime::now_utc().format(STAMP).unwrap_or_default();
    let mut e = old.and_then(|t| Entry::read(t, part(kind))).unwrap_or_else(|| {
        let p = part(kind);
        let mut lines: Vec<String> = ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Amiscara//Pinboard//DE"].map(String::from).to_vec();
        lines.extend([format!("BEGIN:{p}"), format!("UID:{uid}"), format!("DTSTAMP:{now}"), format!("CREATED:{now}"), format!("END:{p}"), "END:VCALENDAR".into()]);
        let to = lines.len() - 2;
        Entry { lines, from: 4, to }
    });
    let had = read(&e.lines.join("\r\n"), kind).unwrap_or_default();
    let due = f.due.as_deref().and_then(|d| Date::parse(d, ISO).ok());
    if f.title != had.title {
        e.put("SUMMARY", Some(format!("SUMMARY:{}", escape(&f.title))));
    }
    if f.body != had.body {
        e.put("DESCRIPTION", (!f.body.is_empty()).then(|| format!("DESCRIPTION:{}", escape(&f.body))));
        // The same text once more as HTML would now be the old one.
        e.put("X-ALT-DESC", None);
    }
    if kind == "event" {
        if let Some(new) = due.filter(|_| f.due != had.due) {
            let start = e.get("DTSTART").map(str::to_owned);
            match start.as_deref().and_then(|s| day(s).map(|d| (s, d))) {
                Some((line, old)) => {
                    let moved = with_day(line, new);
                    let end = e.get("DTEND").and_then(|l| day(l).map(|d| with_day(l, d + (new - old))));
                    e.put("DTSTART", Some(moved));
                    if end.is_some() {
                        e.put("DTEND", end);
                    }
                }
                None => {
                    let text = |d: Date| d.format(DAY).unwrap_or_default();
                    e.put("DTSTART", Some(format!("DTSTART;VALUE=DATE:{}", text(new))));
                    e.put("DTEND", Some(format!("DTEND;VALUE=DATE:{}", text(new + Duration::days(1)))));
                    // A note on a day blocks nobody's calendar.
                    e.put("TRANSP", Some("TRANSP:TRANSPARENT".into()));
                }
            }
        }
    } else {
        if f.due != had.due {
            let line = due.map(|d| match e.get("DUE") {
                Some(line) => with_day(line, d),
                None => format!("DUE;VALUE=DATE:{}", d.format(DAY).unwrap_or_default()),
            });
            e.put("DUE", line);
            // A start after the end is not allowed.
            let start = e.get("DTSTART").and_then(day);
            if start.zip(due).is_some_and(|(s, d)| s > d) {
                e.put("DTSTART", None);
            }
        }
        if f.done != had.done || old.is_none() {
            e.put("STATUS", Some(format!("STATUS:{}", if f.done { "COMPLETED" } else { "NEEDS-ACTION" })));
            e.put("PERCENT-COMPLETE", f.done.then(|| "PERCENT-COMPLETE:100".into()));
            e.put("COMPLETED", f.done.then(|| format!("COMPLETED:{now}")));
        }
    }
    e.put("LAST-MODIFIED", Some(format!("LAST-MODIFIED:{now}")));
    e.put("DTSTAMP", Some(format!("DTSTAMP:{now}")));
    if let Some(n) = e.get("SEQUENCE").and_then(|l| value(l).parse::<u64>().ok()) {
        e.put("SEQUENCE", Some(format!("SEQUENCE:{}", n + 1)));
    }
    fold(&e.lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(title: &str, body: &str, done: bool, due: Option<&str>) -> Fields {
        Fields { title: title.into(), body: body.into(), done, due: due.map(Into::into) }
    }

    #[test]
    fn what_is_written_is_read_again() {
        let f = fields("Käse, Brot; und \\ mehr", "Zeile 1\n\n- [ ] ein sehr langer Punkt mit Ümläuten, damit die Zeile gefaltet werden muss: äöüß", true, Some("2027-01-08"));
        let text = write(None, "u", "task", &f);
        assert!(text.split("\r\n").all(|l| l.len() <= 75), "{text}");
        assert_eq!(read(&text, "task").unwrap(), f);
        let event = write(None, "u", "event", &f);
        assert!(event.contains("DTSTART;VALUE=DATE:20270108\r\n") && event.contains("DTEND;VALUE=DATE:20270109\r\n"));
        assert_eq!(read(&event, "event").unwrap(), f.clone().only("event"));
        assert!(read(&event, "task").is_none());
    }

    #[test]
    fn times_reminders_and_unknown_things_stay() {
        let old = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nBEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:1\r\nSUMMARY:Alt\r\nLOCATION:Halle\r\nDTSTART;TZID=\"Europe/Berlin\":20270108T193000\r\nDTEND;TZID=Europe/Berlin:20270109T003000\r\nSEQUENCE:2\r\nBEGIN:VALARM\r\nDESCRIPTION:Wecker\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(read(old, "event").unwrap(), fields("Alt", "", false, Some("2027-01-08")));
        let new = write(Some(old), "x", "event", &fields("Neu", "Text", false, Some("2027-02-01")));
        for part in ["UID:1", "LOCATION:Halle", "DTSTART;TZID=\"Europe/Berlin\":20270201T193000", "DTEND;TZID=Europe/Berlin:20270202T003000", "SEQUENCE:3", "DESCRIPTION:Wecker", "DESCRIPTION:Text", "DTSTART:19701025T030000", "SUMMARY:Neu"] {
            assert!(new.contains(part), "{part} in {new}");
        }
        assert_eq!(read(&new, "event").unwrap(), fields("Neu", "Text", false, Some("2027-02-01")));
    }

    #[test]
    fn a_task_opens_again_and_loses_its_date() {
        let done = write(None, "u", "task", &fields("a", "", true, Some("2027-01-08")));
        let open = write(Some(&done), "u", "task", &fields("a", "", false, None));
        assert!(!open.contains("DUE") && !open.contains("\r\nCOMPLETED") && open.contains("STATUS:NEEDS-ACTION"), "{open}");
    }
}
