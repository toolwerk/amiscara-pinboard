//! Mail to a board. Another crate fetches it from a mailbox and checks who
//! has sent it; here it is decided what becomes of it.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::boards::{self, BoardArgs};
use super::{Nothing, accounts, draw, entries, house, many, notes, talk};
use crate::auth::{self, Channel};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::{Core, util};

/// Against a loop of mails, and against a flood.
const MAX_HOUR: i64 = 60;
const MAX_FILES: usize = 20;
const MAX_FILE: usize = 25 * 1024 * 1024;
const MAX_IMAGE: usize = 8 * 1024 * 1024;
const KEEP_REFUSED: i64 = 200;
/// Without letters and digits that look alike.
const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
pub const TOKEN_LENGTH: usize = 12;

fn token() -> Result<String> {
    let mut bytes = [0u8; TOKEN_LENGTH];
    getrandom::fill(&mut bytes).map_err(|e| CoreError::Internal(e.to_string()))?;
    Ok(bytes.iter().map(|b| char::from(LETTERS[usize::from(b % 32)])).collect())
}

/// The mailbox as the server has it: `pinboard+*@example.org`.
fn pattern(ctx: &Ctx) -> Result<Option<String>> {
    Ok(house::value(ctx.tx, "mail_pattern")?.filter(|p| !p.is_empty()))
}

pub fn address_get(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    let pattern = pattern(ctx)?;
    type Row = (String, bool, String, Option<String>, String, bool);
    let row: Option<Row> = ctx.tx.query_row(
        "SELECT m.sealed, m.open, m.created_at, m.last_mail_at, a.name, a.disabled_at IS NULL AND EXISTS (SELECT 1 FROM access x WHERE x.board_id = m.board_id AND x.account_id = a.id AND x.role = 'manage')
         FROM mail_addresses m JOIN accounts a ON a.id = m.account_id WHERE m.board_id = ?1", [&board],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).optional()?;
    let Some((sealed, open, created, last, account, backed)) = row else { return Ok(json!({"possible": pattern.is_some(), "on": false})) };
    // The address is a key and not for a language model.
    let address = if ctx.who.channel == Channel::Mcp { None } else { pattern.as_ref().zip(ctx.vault()?.read(&sealed)).map(|(p, t)| p.replace('*', &t)) };
    Ok(json!({"possible": pattern.is_some(), "on": true, "address": address, "open": open, "created_at": created, "last_mail_at": last, "account": account, "state": if backed { "ok" } else { "no_right" }}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// true: Jeder, der die Adresse kennt, darf etwas schicken. false (Vorgabe): nur Leute mit Konto, die das Board bearbeiten dürfen
    pub open: Option<bool>,
    /// Neue Adresse, die alte gilt dann nicht mehr
    #[serde(default)]
    pub renew: bool,
}

pub fn address_set(ctx: &Ctx, a: SetArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    if pattern(ctx)?.is_none() {
        return Err(CoreError::Invalid("Auf diesem Server ist kein Postfach eingerichtet.".into()));
    }
    let old: Option<(String, String, bool)> = ctx.tx.query_row("SELECT token_hash, sealed, open FROM mail_addresses WHERE board_id = ?1", [&board], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let open = a.open.or(old.as_ref().map(|o| o.2)).unwrap_or(false);
    let said = match &old {
        None => "Adresse für Mails angelegt",
        Some(_) if a.renew => "Neue Adresse für Mails",
        Some(_) => "Adresse für Mails geändert",
    };
    let (hash, sealed) = match old {
        Some((hash, sealed, _)) if !a.renew => (hash, sealed),
        _ => { let t = token()?; (util::sha256_hex(&t), ctx.vault()?.close(&t)?) }
    };
    ctx.tx.execute(
        "INSERT INTO mail_addresses (board_id, account_id, token_hash, sealed, open, created_at) VALUES (?1,?2,?3,?4,?5,?6)
         ON CONFLICT (board_id) DO UPDATE SET account_id = ?2, token_hash = ?3, sealed = ?4, open = ?5",
        params![board, ctx.who.id, hash, sealed, open, util::now()])?;
    ctx.change_final(&board, None, format!("{said}, für {}", if open { "alle, die sie kennen" } else { "Leute mit Konto" }));
    address_get(ctx, BoardArgs { board })
}

pub fn address_remove(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Manage)?;
    if ctx.tx.execute("DELETE FROM mail_addresses WHERE board_id = ?1", [&board])? > 0 {
        ctx.change_final(&board, None, "Adresse für Mails gelöscht");
    }
    Ok(json!({"ok": true}))
}

pub fn refused_list(ctx: &Ctx, _: Nothing) -> Result<Value> {
    accounts::admin(ctx)?;
    let state: Value = house::value(ctx.tx, "mailbox")?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({"error": null, "checked_at": null}));
    let mut stmt = ctx.tx.prepare("SELECT sender, subject, reason, created_at FROM mail_refused ORDER BY id DESC LIMIT 50")?;
    let rows = stmt.query_map([], |r| Ok(json!({"sender": r.get::<_, String>(0)?, "subject": r.get::<_, String>(1)?, "reason": r.get::<_, String>(2)?, "at": r.get::<_, String>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"on": pattern(ctx)?.is_some(), "address": pattern(ctx)?, "error": state["error"], "running": house::value(ctx.tx, "mail_wanted")?.as_deref() == Some("1"), "checked_at": state["checked_at"], "refused": rows}))
}

/// Not at once: the mailbox is asked in the background.
pub fn fetch(ctx: &Ctx, _: Nothing) -> Result<Value> {
    accounts::admin(ctx)?;
    if pattern(ctx)?.is_none() {
        return Err(CoreError::Invalid("Auf diesem Server ist kein Postfach eingerichtet.".into()));
    }
    house::set_value(ctx.tx, "mail_wanted", "1")?;
    Ok(json!({"ok": true}))
}

// ---- what comes in

pub struct Arrived {
    /// Its own id, to know it again
    pub message_id: String,
    /// What it answers
    pub answers: Vec<String>,
    /// All addresses it may have been sent to
    pub to: Vec<String>,
    pub from: String,
    pub from_name: String,
    /// Whether the own mail server has found it genuine, or why not
    pub verified: std::result::Result<(), String>,
    /// An answer a machine has written, such as „out of office“
    pub automatic: bool,
    pub subject: String,
    pub text: String,
    pub files: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Taken {
    Note(i64),
    Comment(i64),
    /// It has been here before
    Again,
    Refused(String),
}

/// „WG: AW: Angebot“ is „Angebot“.
fn bare(subject: &str) -> String {
    let mut s = subject.trim();
    while let Some((head, rest)) = s.split_once(':') {
        if !["re", "aw", "wg", "fw", "fwd", "antwort", "antw"].contains(&head.trim().to_lowercase().as_str()) {
            break;
        }
        s = rest.trim_start();
    }
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let s = s.trim();
    if s.chars().count() > 200 { s.chars().take(197).collect::<String>() + " …" } else { s.to_owned() }
}

/// Only what is new in an answer, without the mail it answers.
fn own_words(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        let head = t.ends_with(':') && (t.starts_with("Am ") && t.contains("schrieb") || t.starts_with("On ") && t.contains("wrote"));
        if head || t.starts_with("-----") && (t.contains("Original") || t.contains("Ursprüngliche")) || t == "-- " || line == "-- " {
            break;
        }
        if !t.starts_with('>') {
            out.push(line);
        }
    }
    out.join("\n").trim().to_owned()
}

impl Core {
    /// Which addresses the server has, None: no mailbox.
    pub fn mail_pattern(&self, pattern: Option<&str>) -> Result<()> {
        house::set_value(&self.db(), "mail_pattern", pattern.unwrap_or_default())
    }

    /// Whether somebody does not want to wait for the next round.
    pub fn mail_wanted(&self) -> Result<bool> {
        Ok(house::value(&self.db(), "mail_wanted")?.as_deref() == Some("1"))
    }

    pub fn mail_state(&self, error: Option<&str>) -> Result<()> {
        let conn = self.db();
        house::set_value(&conn, "mail_wanted", "0")?;
        house::set_value(&conn, "mailbox", &json!({"error": error, "checked_at": util::now()}).to_string())
    }

    pub fn mail_take(&self, m: Arrived) -> Result<Taken> {
        let taken = self.mail_in(&m)?;
        if let Taken::Refused(reason) = &taken {
            self.mail_refuse(&m.from, &m.subject, reason)?;
        }
        Ok(taken)
    }

    pub fn mail_refuse(&self, from: &str, subject: &str, reason: &str) -> Result<()> {
        let conn = self.db();
        let short = |t: &str| t.chars().filter(|c| !c.is_control()).take(200).collect::<String>();
        conn.execute("INSERT INTO mail_refused (sender, subject, reason, created_at) VALUES (?1,?2,?3,?4)", params![short(from), short(subject), reason, util::now()])?;
        conn.execute("DELETE FROM mail_refused WHERE id <= (SELECT MAX(id) FROM mail_refused) - ?1", [KEEP_REFUSED])?;
        Ok(())
    }

    fn mail_in(&self, m: &Arrived) -> Result<Taken> {
        let no = |why: &str| Ok(Taken::Refused(why.to_owned()));
        let found = {
            let conn = self.db();
            let pattern = house::value(&conn, "mail_pattern")?.unwrap_or_default().to_lowercase();
            let Some((head, tail)) = pattern.split_once('*') else { return no("Es ist kein Postfach eingerichtet.") };
            let mut found: Option<(String, String, bool)> = None;
            for to in &m.to {
                let to = to.trim().to_lowercase();
                let Some(t) = to.strip_prefix(head).and_then(|t| t.strip_suffix(tail)) else { continue };
                found = conn.query_row("SELECT m.board_id, m.account_id, m.open FROM mail_addresses m JOIN boards b ON b.id = m.board_id WHERE m.token_hash = ?1 AND b.deleted_at IS NULL", [util::sha256_hex(t)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
                if found.is_some() {
                    break;
                }
            }
            found
        };
        let Some((board, host, open)) = found else { return no("Zu dieser Adresse gibt es kein Board.") };
        if m.automatic {
            return no("Das ist eine automatische Antwort.");
        }
        // Who is it? A name alone proves nothing.
        let sender = {
            let conn = self.db();
            let id: Option<String> = conn.query_row("SELECT a.id FROM accounts a JOIN access x ON x.account_id = a.id AND x.board_id = ?2 AND x.role IN ('edit', 'manage') WHERE a.email = ?1 AND a.disabled_at IS NULL", [&m.from.trim().to_lowercase(), &board], |r| r.get(0)).optional()?;
            match id {
                Some(id) if m.verified.is_ok() => Some(auth::principal(&conn, &id, Channel::Mail)?),
                Some(_) if !open => return no(&format!("Der Absender ist nicht als echt bestätigt. {}", m.verified.as_ref().err().map_or("", |e| e))),
                None if !open => return no("Zu diesem Absender gibt es kein Konto, das dieses Board bearbeiten darf."),
                _ => None,
            }
        };
        let known = sender.is_some();
        let who = match sender {
            Some(w) => w,
            None => {
                let conn = self.db();
                // As with a link: somebody has to stand behind it.
                let backed: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM access x JOIN accounts a ON a.id = x.account_id WHERE x.board_id = ?1 AND x.account_id = ?2 AND x.role = 'manage' AND a.disabled_at IS NULL)", [&board, &host], |r| r.get(0))?;
                if !backed {
                    return no("Wer die Adresse angelegt hat, verwaltet das Board nicht mehr.");
                }
                auth::principal(&conn, &host, Channel::Mail)?
            }
        };
        let hash = util::sha256_hex(m.message_id.trim());
        {
            let conn = self.db();
            if conn.query_row("SELECT EXISTS (SELECT 1 FROM mails WHERE board_id = ?1 AND message_hash = ?2)", [&board, &hash], |r| r.get(0))? {
                return Ok(Taken::Again);
            }
            let lately: i64 = conn.query_row("SELECT COUNT(*) FROM mails WHERE board_id = ?1 AND created_at > ?2", params![board, util::ago(3600)], |r| r.get(0))?;
            if lately >= MAX_HOUR {
                return no("Für dieses Board sind in der letzten Stunde zu viele Mails gekommen.");
            }
        }
        let by = if m.from_name.trim().is_empty() { m.from.trim().to_owned() } else { format!("{} ({})", m.from_name.trim(), m.from.trim()) };
        let by: String = by.chars().filter(|c| !c.is_control() && !"[]<>*_`".contains(*c)).take(200).collect();
        let by = if m.verified.is_ok() { by } else { format!("{by}, Absender nicht bestätigt") };
        let mut taken = Taken::Again;
        self.run(&who, "mail_in", |ctx| {
            if !known {
                *ctx.guest.borrow_mut() = Some(by.clone());
            }
            let mut before = None;
            for id in &m.answers {
                before = ctx.tx.query_row("SELECT m.note_id FROM mails m JOIN notes n ON n.id = m.note_id WHERE m.board_id = ?1 AND m.message_hash = ?2 AND n.deleted_at IS NULL AND n.board_id = ?1", [&board, &util::sha256_hex(id.trim())], |r| r.get::<_, i64>(0)).optional()?;
                if before.is_some() {
                    break;
                }
            }
            let text = m.text.replace("\r\n", "\n").replace('\0', "");
            let subject = bare(&m.subject);
            let note = if let Some(note) = before {
                let words = own_words(&text);
                let words = if words.is_empty() { subject.clone() } else { words };
                let words: String = if words.trim().is_empty() { "(ohne Text)".into() } else { words.chars().take(9000).collect() };
                if known {
                    talk::comment_add(ctx, talk::CommentAddArgs { note, body: words })?;
                } else {
                    talk::comment_from(ctx, &board, note, &by, &talk::quiet(ctx, &board, &words)?)?;
                }
                taken = Taken::Comment(note);
                note
            } else {
                let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
                let title = if subject.is_empty() { first.chars().take(80).collect() } else { subject };
                let title = if title.is_empty() { ctx.who.lang.say("Mail ohne Betreff") } else { title };
                let mut body = text.trim().to_owned();
                if !known {
                    body = format!("{}\n\nVon {by}", talk::quiet(ctx, &board, &body)?).trim().to_owned();
                }
                let note = notes::insert(ctx, &board, &title, &notes::cut_body(&body), "yellow")?;
                if known {
                    talk::tell_mentioned(ctx, &board, note, "", &body)?;
                } else {
                    // Everybody, an AI included, sees that it is from outside.
                    many::set_tags(ctx, &board, note, &["Mail".to_owned()])?;
                }
                // Loose between columns it would only cover them.
                let first: Option<String> = ctx.tx.query_row("SELECT id FROM columns WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY x, id LIMIT 1", [&board], |r| r.get(0)).optional()?;
                entries::land(ctx, &board, note, first.as_deref(), None)?;
                ctx.change(&board, Some(note), if known { format!("Zettel „{title}“ per Mail angelegt") } else { format!("Zettel „{title}“ per Mail von {by}") });
                taken = Taken::Note(note);
                note
            };
            let mut left = 0;
            for (i, (name, bytes)) in m.files.iter().enumerate() {
                let name = if name.trim().is_empty() { format!("Anhang {}", i + 1) } else { name.clone() };
                if i >= MAX_FILES || bytes.len() > MAX_FILE || bytes.is_empty() {
                    left += 1;
                } else if before.is_none() && bytes.len() <= MAX_IMAGE && notes::image_type(bytes).is_some() {
                    notes::hang_image(ctx, note, &name, bytes)?;
                } else {
                    draw::hang(ctx, note, &name, bytes)?;
                }
            }
            if left > 0 && before.is_none() {
                ctx.tx.execute("UPDATE notes SET body = TRIM(body || char(10,10) || ?2, char(10)) WHERE id = ?1", params![note, format!("({left} Anhänge waren zu groß oder zu viele und fehlen hier.)")])?;
            }
            ctx.tx.execute("INSERT INTO mails (board_id, message_hash, note_id, created_at) VALUES (?1,?2,?3,?4)", params![board, hash, note, util::now()])?;
            ctx.tx.execute("UPDATE mail_addresses SET last_mail_at = ?2 WHERE board_id = ?1", params![board, util::now()])?;
            Ok(Value::Null)
        })?;
        Ok(taken)
    }
}

#[cfg(test)]
mod tests {
    use super::{bare, own_words};

    #[test]
    fn subjects_and_answers_lose_what_is_not_theirs() {
        assert_eq!(bare("WG: AW:  Re: Angebot: Zelt"), "Angebot: Zelt");
        assert_eq!(bare("Zelt\r\n gross"), "Zelt   gross");
        assert_eq!(own_words("Passt so.\n\nAm 2. Januar 2027 schrieb Anna:\n> Passt das?\n> Anna"), "Passt so.");
        assert_eq!(own_words("Ja\n> Nein?\nDoch\n-- \nGruß"), "Ja\nDoch");
    }
}
