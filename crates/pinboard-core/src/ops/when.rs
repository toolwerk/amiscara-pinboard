//! When a note is due: the day, a time on it, and a reminder before.

use rusqlite::params;

use super::many;
use crate::ctx::Ctx;
use crate::error::{CoreError, Result};
use crate::util;

/// Two weeks ahead is early enough.
const MAX_REMIND: i64 = 14 * 24 * 60;

fn check_time(value: &str) -> Result<String> {
    let odd = || CoreError::Invalid("Die Uhrzeit braucht die Form HH:MM, zum Beispiel 15:30.".into());
    let (h, m) = value.trim().split_once(':').ok_or_else(odd)?;
    match (h.parse::<u8>(), m.parse::<u8>()) {
        (Ok(h @ 0..24), Ok(m @ 0..60)) if value.trim().bytes().all(|b| b.is_ascii_digit() || b == b':') => Ok(format!("{h:02}:{m:02}")),
        _ => Err(odd()),
    }
}

/// „2027-01-08“, also with a time: „2027-01-08T15:30“ or with a space.
pub(super) fn split(due: &str) -> Result<(String, Option<String>)> {
    let due = due.trim();
    match due.split_once(['T', ' ']) {
        Some((day, time)) => Ok((util::check_date(day)?, Some(check_time(time)?))),
        None => Ok((util::check_date(due)?, None)),
    }
}

/// Both in one word, as the other services get it.
pub(crate) fn joined(day: Option<String>, time: Option<String>) -> Option<String> {
    match (day, time) {
        (Some(d), Some(t)) => Some(format!("{d}T{t}")),
        (d, _) => d,
    }
}

/// What somebody wants to change. Empty texts take something away.
#[derive(Default)]
pub(super) struct Wish<'a> {
    pub due: Option<&'a str>,
    pub time: Option<&'a str>,
    /// Minutes before; less than 0: no reminder
    pub remind: Option<i64>,
}

/// Sets it on a note that is already touched. Returns the words for the
/// history.
pub(super) fn set(ctx: &Ctx, note: i64, w: &Wish) -> Result<Vec<&'static str>> {
    type Now = (Option<String>, Option<String>, Option<i64>);
    let (mut due, mut time, mut remind): Now = ctx.tx.query_row("SELECT due, due_time, remind FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let had_time = time.is_some();
    let mut said = Vec::new();
    if let Some(d) = w.due {
        if d.trim().is_empty() {
            (due, time) = (None, None);
        } else {
            // Another day alone leaves the time as it is.
            let (day, t) = split(d)?;
            due = Some(day);
            time = t.or(time);
        }
        said.push("Fälligkeit");
    }
    if let Some(t) = w.time {
        time = if t.trim().is_empty() { None } else { Some(check_time(t)?) };
        if time.is_some() && due.is_none() {
            return Err(CoreError::Invalid("Eine Uhrzeit braucht auch einen Tag.".into()));
        }
        if said.is_empty() {
            said.push("Uhrzeit");
        }
    }
    match w.remind {
        Some(..0) => remind = None,
        Some(m @ 0..=MAX_REMIND) if time.is_some() => remind = Some(m),
        Some(0..=MAX_REMIND) => return Err(CoreError::Invalid("Eine Erinnerung braucht eine Uhrzeit.".into())),
        Some(_) => return Err(CoreError::Invalid("Erinnert wird höchstens 14 Tage vorher.".into())),
        // Who names a time wants to hear of it.
        None if time.is_some() && !had_time => remind = Some(0),
        None => {}
    }
    if time.is_none() {
        remind = None;
    }
    if w.remind.is_some() && said.is_empty() {
        said.push("Erinnerung");
    }
    ctx.tx.execute(
        "UPDATE notes SET due = ?2, due_time = ?3, remind_by = CASE WHEN ?4 IS NULL THEN NULL WHEN remind IS ?4 AND remind_by IS NOT NULL THEN remind_by ELSE ?5 END, remind = ?4 WHERE id = ?1",
        params![note, due, time, remind, ctx.who.id])?;
    if w.due.is_some() {
        many::due_changed(ctx, note)?;
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn days_and_times() {
        assert_eq!(split("2027-01-08T9:05").unwrap(), ("2027-01-08".into(), Some("09:05".into())));
        assert_eq!(split(" 2027-01-08 ").unwrap(), ("2027-01-08".into(), None));
        for bad in ["2027-01-08T24:00", "2027-01-08 15", "15:00", "2027-01-08T+1:00", "2027-01-08T15:00:00Z"] {
            assert!(split(bad).is_err(), "{bad}");
        }
    }
}
