//! What the caretaker in the background needs (see `pinboard-house`): what
//! is to be sent to whom, notes that are due, and the state of the backups.

use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use crate::error::Result;
use crate::lang::Lang;
use crate::ops::house;
use crate::{Core, Event, util};

/// So long somebody has to see it in the browser before a mail goes out.
const MAIL_AFTER: i64 = 120;
/// Nothing older is sent, such as after a long failure.
const TOO_OLD: i64 = 24 * 3600;
/// Notifications are kept for 90 days.
const KEEP: i64 = 90 * 24 * 3600;

/// One thing to tell.
#[derive(Debug, Clone)]
pub struct Item {
    pub id: i64,
    pub kind: String,
    pub note: i64,
    pub title: String,
    pub due: Option<String>,
    pub board_id: String,
    pub board: String,
    pub actor: String,
    pub text: Option<String>,
}

/// Never printed: it may hold a token.
pub struct Letter {
    pub account: String,
    pub lang: Lang,
    pub name: String,
    /// Empty if it is not to go by mail
    pub email: String,
    /// Empty if it is not to go by ntfy
    pub ntfy_url: String,
    pub ntfy_token: String,
    pub by_mail: Vec<Item>,
    pub by_ntfy: Vec<Item>,
    /// Somebody wants to see whether it works
    pub test: bool,
}

/// A look back for one person.
pub struct Weekly {
    pub account: String,
    pub lang: Lang,
    pub name: String,
    pub email: String,
    /// What `review` gives
    pub review: Value,
}

impl Core {
    /// Who gets the look back at the week before this Monday and has not
    /// had it yet.
    pub fn weekly_letters(&self, from: &str, to: &str, monday: &str, utc_offset: i64) -> Result<Vec<Weekly>> {
        let rows: Vec<(String, String, String, bool)> = {
            let conn = self.db();
            let mut stmt = conn.prepare(
                "SELECT a.id, a.name, a.email, s.weekly = 'mine' FROM notify_settings s JOIN accounts a ON a.id = s.account_id AND a.disabled_at IS NULL
                 WHERE s.weekly <> '' AND s.weekly_sent < ?1 AND a.email IS NOT NULL")?;
            stmt.query_map([monday], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?
        };
        let mut out = Vec::new();
        for (account, name, email, mine) in rows {
            let who = crate::auth::principal(&self.db(), &account, crate::Channel::Auto)?;
            let review = self.execute(&who, "review", serde_json::json!({"from": from, "to": to, "today": monday, "utc_offset": utc_offset, "mine": mine}))?;
            out.push(Weekly { account, lang: who.lang, name, email, review });
        }
        Ok(out)
    }

    pub fn weekly_sent(&self, account: &str, monday: &str) -> Result<()> {
        self.db().execute("UPDATE notify_settings SET weekly_sent = ?2 WHERE account_id = ?1", [account, monday])?;
        Ok(())
    }

    pub fn notify_mail_possible(&self, possible: bool) -> Result<()> {
        house::set_value(&self.db(), "mail", if possible { "1" } else { "0" })
    }

    /// Notes with a date in these days; each date of a note is told once.
    pub fn notify_due(&self, from: &str, to: &str) -> Result<()> {
        let accounts = house::note_due(&self.db(), from, to)?;
        if !accounts.is_empty() {
            self.tell(Some(Event { notify: accounts, channel: "house", ..Event::default() }));
        }
        self.db().execute("DELETE FROM notifications WHERE created_at < ?1", [util::ago(KEEP)])?;
        Ok(())
    }

    /// Tells everybody whose reminder has come since the last call. `now` and
    /// `earliest` are on the clock of the server: „2027-01-08T15:30“.
    pub fn notify_reminders(&self, earliest: &str, now: &str) -> Result<()> {
        let last = self.house_value("reminded_to")?;
        if last.as_deref() == Some(now) {
            return Ok(());
        }
        // After a long pause the old ones are no help any more.
        let from = last.filter(|l| l.as_str() > earliest).unwrap_or_else(|| earliest.to_owned());
        let accounts = house::note_reminders(&self.db(), &from, now)?;
        self.set_house_value("reminded_to", now)?;
        if !accounts.is_empty() {
            self.tell(Some(Event { notify: accounts, channel: "house", ..Event::default() }));
        }
        Ok(())
    }

    pub fn notify_letters(&self) -> Result<Vec<Letter>> {
        let conn = self.db();
        let mut stmt = conn.prepare(
            "SELECT s.account_id, a.name, CASE WHEN s.mail THEN COALESCE(a.email, '') ELSE '' END, s.ntfy_url, s.ntfy_token, s.kinds, s.since, s.test, a.lang
             FROM notify_settings s JOIN accounts a ON a.id = s.account_id AND a.disabled_at IS NULL WHERE s.mail OR s.ntfy_url <> '' OR s.test",
        )?;
        let rows: Vec<(Letter, String, String)> = stmt
            .query_map([], |r| {
                Ok((Letter { account: r.get(0)?, name: r.get(1)?, email: r.get(2)?, ntfy_url: r.get(3)?, ntfy_token: r.get(4)?, by_mail: Vec::new(), by_ntfy: Vec::new(), test: r.get(7)?, lang: Lang::from_tag(&r.get::<_, String>(8)?).unwrap_or_default() }, r.get(5)?, r.get(6)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let old = util::ago(TOO_OLD);
        let mut out = Vec::new();
        for (mut letter, kinds, since) in rows {
            if !letter.ntfy_token.is_empty() {
                letter.ntfy_token = self.vault.read(&letter.ntfy_token).unwrap_or_default();
            }
            let from = if since > old { since } else { old.clone() };
            let items = |field: &str, until: String| -> Result<Vec<Item>> {
                let mut stmt = conn.prepare(&format!(
                    "SELECT id, kind, note_id, title, due, board_id, board, actor, text FROM inbox
                     WHERE account_id = ?1 AND read_at IS NULL AND {field} = 0 AND created_at >= ?2 AND created_at <= ?3 ORDER BY id LIMIT 50"))?;
                let all: Vec<Item> = stmt
                    .query_map(params![letter.account, from, until], |r| {
                        Ok(Item { id: r.get(0)?, kind: r.get(1)?, note: r.get(2)?, title: r.get(3)?, due: r.get(4)?, board_id: r.get(5)?, board: r.get(6)?, actor: r.get(7)?, text: r.get(8)? })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                Ok(all.into_iter().filter(|i| kinds.split_whitespace().any(|k| k == i.kind)).collect())
            };
            let by_mail = if letter.email.is_empty() { Vec::new() } else { items("mailed", util::ago(MAIL_AFTER))? };
            let by_ntfy = if letter.ntfy_url.is_empty() { Vec::new() } else { items("pushed", util::now())? };
            (letter.by_mail, letter.by_ntfy) = (by_mail, by_ntfy);
            if letter.test || !letter.by_mail.is_empty() || !letter.by_ntfy.is_empty() {
                out.push(letter);
            }
        }
        Ok(out)
    }

    pub fn notify_sent(&self, items: &[Item], by_mail: bool) -> Result<()> {
        let conn = self.db();
        for i in items {
            conn.execute(if by_mail { "UPDATE notifications SET mailed = 1 WHERE id = ?1" } else { "UPDATE notifications SET pushed = 1 WHERE id = ?1" }, [i.id])?;
        }
        Ok(())
    }

    /// What the person sees in the settings: None if all is well.
    pub fn notify_result(&self, account: &str, tested: bool, trouble: Option<&str>) -> Result<()> {
        let text = trouble.or(tested.then_some("ok"));
        self.db().execute(
            "UPDATE notify_settings SET test = test AND NOT ?2, result = CASE WHEN ?3 IS NULL AND result = 'ok' THEN result ELSE ?3 END WHERE account_id = ?1",
            params![account, tested, text])?;
        Ok(())
    }

    // ---- backups

    /// Whether somebody has asked for one.
    pub fn backup_wanted(&self) -> Result<bool> {
        Ok(house::value(&self.db(), "backup_wanted")?.is_some())
    }

    pub fn backup_state(&self, state: &Value, done: bool) -> Result<()> {
        let conn = self.db();
        house::set_value(&conn, "backup", &state.to_string())?;
        if done {
            conn.execute("DELETE FROM house WHERE key = 'backup_wanted'", [])?;
        }
        Ok(())
    }

    pub fn house_value(&self, key: &str) -> Result<Option<String>> {
        Ok(self.db().query_row("SELECT value FROM house WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_house_value(&self, key: &str, value: &str) -> Result<()> {
        house::set_value(&self.db(), key, value)
    }
}

/// A copy of a database that is in use, with everything that is finished at
/// this moment. Checked before it gets its name.
pub fn copy_database(from: &std::path::Path, to: &std::path::Path) -> Result<()> {
    let part = to.with_extension("teil");
    let _ = std::fs::remove_file(&part);
    let outcome = (|| -> Result<()> {
        let conn = rusqlite::Connection::open_with_flags(from, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.busy_timeout(std::time::Duration::from_secs(30))?;
        conn.execute("VACUUM INTO ?1", [part.to_string_lossy()])?;
        let copy = rusqlite::Connection::open_with_flags(&part, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let state: String = copy.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if state == "ok" { Ok(()) } else { Err(crate::error::CoreError::Internal(format!("the copy is damaged: {state}"))) }
    })();
    let io = |e: std::io::Error| crate::error::CoreError::Internal(format!("{}: {e}", to.display()));
    if outcome.is_err() {
        let _ = std::fs::remove_file(&part);
        return outcome;
    }
    #[cfg(unix)]
    std::fs::set_permissions(&part, std::os::unix::fs::PermissionsExt::from_mode(0o600)).map_err(io)?;
    std::fs::rename(&part, to).map_err(io)
}
