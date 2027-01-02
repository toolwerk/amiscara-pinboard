//! The rule for comparing a note with its other half in Nextcloud or at
//! GitHub. The programs that talk to these services are in `pinboard-sync`;
//! they only bring what they found and take away what is to be sent.
//!
//! Each field is compared for itself with the state after the last
//! comparison. If one side has changed it, that side counts. If both have,
//! the other service counts, because the version from here stays in the
//! history and comes back with undo. So nothing is ever lost.

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Core;
use crate::auth::{Channel, Principal, principal};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::ops::{notes, talk};
use crate::util;

/// Seconds a new note rests before it becomes an issue by itself.
const REST: i64 = 60;
const NEW_TITLES: [&str; 2] = ["Neuer Zettel", "New note"];

/// What both sides know of a note.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fields {
    pub title: String,
    pub body: String,
    pub done: bool,
    /// The day, and if there is one the time: „2027-01-08T15:30“
    pub due: Option<String>,
}

impl Fields {
    /// Only what this kind of thing has, with line ends of one sort.
    pub fn only(mut self, kind: &str) -> Self {
        self.title = self.title.trim().to_owned();
        self.body = self.body.replace("\r\n", "\n").trim().to_owned();
        if kind == "event" {
            self.done = false;
        }
        if kind == "issue" {
            self.due = None;
        }
        self
    }
}

/// Never printed: it holds a password.
#[derive(Clone)]
pub struct Access {
    pub id: String,
    pub kind: String,
    pub url: String,
    pub username: String,
    pub secret: String,
    /// Not known to work: new, or the last check has failed
    pub fresh: bool,
    /// Never checked, or a check was asked for
    pub new: bool,
    /// Somebody waits for a fresh list
    pub stale: bool,
    /// When the list was read
    pub seen_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// There shall be something over there and there is nothing yet.
    Create,
    /// There is something: look whether it has changed.
    Compare,
    /// It shall go away over there.
    Delete,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub link: String,
    pub connection: String,
    pub kind: String,
    pub target: String,
    pub remote_id: Option<String>,
    pub etag: Option<String>,
    pub want: Want,
    /// The note has changed since the last comparison
    pub changed: bool,
    /// An earlier attempt to create it has no known end
    pub uncertain: bool,
    /// The last attempt has failed
    pub failed: bool,
    pub created_at: String,
    pub local: Fields,
}

/// To be sent. `local` goes back with [`Core::sync_sent`].
#[derive(Debug, Clone)]
pub struct Push {
    pub local: Fields,
    pub remote: Fields,
}

/// Where something lies over there.
#[derive(Debug, Clone, Default)]
pub struct Place {
    pub remote_id: String,
    pub url: Option<String>,
    pub etag: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Issue {
    pub number: i64,
    pub url: String,
    pub fields: Fields,
}

#[derive(Debug, Clone)]
pub struct BoardRepo {
    pub board: String,
    pub connection: String,
    pub repo: String,
    pub imported: bool,
}

/// An issue whose comments go along.
#[derive(Debug, Clone)]
pub struct Talk {
    pub link: String,
    pub connection: String,
    pub repo: String,
    pub number: String,
    /// The comments that were there before have been read
    pub seen: bool,
}

/// A comment from here that is to be sent, changed or removed.
#[derive(Debug, Clone)]
pub struct Word {
    pub comment: i64,
    pub talk: Talk,
    pub remote_id: Option<String>,
    pub text: String,
    pub want: Want,
    /// An earlier attempt has no known end
    pub uncertain: bool,
}

/// A comment from over there.
#[derive(Debug, Clone)]
pub struct Remark {
    pub id: String,
    pub author: String,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
}

fn is_picture(line: &str) -> bool {
    line.trim().starts_with("![") && line.trim().ends_with(')') && line.contains("](/bilder/")
}

/// Pictures lie on this server, behind a sign-in: nobody else can show them.
fn without_pictures(body: &str) -> String {
    let lines: Vec<&str> = body.lines().filter(|l| !is_picture(l)).collect();
    lines.join("\n").trim().to_owned()
}

/// A text from outside, with the pictures of the note below it.
fn with_pictures(text: &str, old: &str) -> String {
    let pictures: Vec<&str> = old.lines().filter(|l| is_picture(l)).map(str::trim).collect();
    [text.trim(), &pictures.join("\n\n")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// As much of a text as a note takes.
fn short(text: &str) -> &str {
    let mut end = text.len().min(90_000);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

struct Note {
    board: String,
    body: String,
    fields: Fields,
}

fn note(conn: &Connection, id: i64, kind: &str) -> Result<Note> {
    Ok(conn.query_row("SELECT board_id, title, body, done, CASE WHEN due_time IS NULL THEN due ELSE due || 'T' || due_time END FROM notes WHERE id = ?1", [id], |r| {
        let body: String = r.get(2)?;
        let fields = Fields { title: r.get(1)?, body: without_pictures(&body), done: r.get(3)?, due: r.get(4)? }.only(kind);
        Ok(Note { board: r.get(0)?, body, fields })
    })?)
}

struct Link {
    note: i64,
    kind: String,
    target: String,
    remote_id: Option<String>,
    local: Option<Fields>,
    remote: Option<Fields>,
    account: String,
    /// Link, note and board are there
    alive: bool,
}

fn link(conn: &Connection, id: &str) -> Result<Link> {
    let read = |text: Option<String>| text.and_then(|t| serde_json::from_str(&t).ok());
    conn.query_row(
        "SELECT l.note_id, l.kind, l.target, l.remote_id, l.local, l.remote, c.account_id,
           l.deleted_at IS NULL AND n.deleted_at IS NULL AND b.deleted_at IS NULL AND c.deleted_at IS NULL
         FROM links l JOIN notes n ON n.id = l.note_id JOIN boards b ON b.id = n.board_id JOIN connections c ON c.id = l.connection_id WHERE l.id = ?1",
        [id],
        |r| Ok(Link { note: r.get(0)?, kind: r.get(1)?, target: r.get(2)?, remote_id: r.get(3)?, local: read(r.get(4)?), remote: read(r.get(5)?), account: r.get(6)?, alive: r.get(7)? }),
    )
    .optional()?
    .ok_or_else(|| CoreError::NotFound("Diese Verknüpfung gibt es nicht.".into()))
}

fn channel(kind: &str) -> Channel {
    if kind == "issue" { Channel::Github } else { Channel::Nextcloud }
}

fn origin(l: &Link) -> String {
    match (l.kind.as_str(), &l.remote_id) {
        ("issue", Some(n)) => format!("GitHub {}#{n}", l.target),
        ("issue", None) => format!("GitHub {}", l.target),
        _ => "Nextcloud".into(),
    }
}

impl Core {
    /// One transaction in the name of the person whose connection it is.
    pub(crate) fn as_owner<T>(&self, account: &str, channel: Channel, op: &'static str, f: impl FnOnce(&Ctx) -> Result<T>) -> Result<T> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let who: Principal = principal(&tx, account, channel)?;
        let (out, event) = {
            let ctx = Ctx::new(&tx, &who, op);
            let out = f(&ctx)?;
            ctx.write_change()?;
            (out, ctx.event.take())
        };
        tx.commit()?;
        drop(conn);
        self.tell(event);
        Ok(out)
    }

    fn quietly(&self, link_id: &str, f: impl FnOnce(&Transaction, &Link) -> Result<bool>) -> Result<()> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let l = link(&tx, link_id)?;
        let event = if f(&tx, &l)? {
            let board: String = tx.query_row("SELECT board_id FROM notes WHERE id = ?1", [l.note], |r| r.get(0))?;
            Some(crate::ctx::nudge(&tx, &[board])?)
        } else {
            None
        };
        tx.commit()?;
        drop(conn);
        self.tell(event);
        Ok(())
    }

    /// All connections of accounts that are not locked.
    pub fn sync_connections(&self) -> Result<Vec<Access>> {
        let conn = self.db();
        let mut stmt = conn.prepare(
            "SELECT c.id, c.kind, c.url, c.username, c.secret, c.state, c.stale, c.seen_at FROM connections c JOIN accounts a ON a.id = c.account_id
             WHERE c.deleted_at IS NULL AND a.disabled_at IS NULL",
        )?;
        let rows: Vec<(Access, String)> = stmt
            .query_map([], |r| {
                Ok((Access { id: r.get(0)?, kind: r.get(1)?, url: r.get(2)?, username: r.get(3)?, secret: r.get(4)?, fresh: false, new: false, stale: r.get(6)?, seen_at: r.get(7)? }, r.get(5)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::new();
        for (mut access, state) in rows {
            match self.vault.read(&access.secret) {
                Some(secret) => {
                    access.secret = secret;
                    access.fresh = state != "ok";
                    access.new = state == "new";
                    out.push(access);
                }
                None => {
                    conn.execute(
                        "UPDATE connections SET state = 'error', error = ?2 WHERE id = ?1",
                        params![access.id, "Das Passwort ist nicht lesbar, weil die Datei pinboard.key fehlt oder eine andere ist. Bitte neu verbinden."],
                    )?;
                }
            }
        }
        Ok(out)
    }

    pub fn sync_connection_result(&self, id: &str, result: std::result::Result<&Value, &str>) -> Result<()> {
        let conn = self.db();
        match result {
            Ok(targets) => conn.execute("UPDATE connections SET state = 'ok', error = NULL, targets = ?2, seen_at = ?3, stale = 0 WHERE id = ?1 AND deleted_at IS NULL", params![id, targets.to_string(), util::now()])?,
            Err(text) => conn.execute("UPDATE connections SET state = 'error', error = ?2, stale = 0 WHERE id = ?1 AND deleted_at IS NULL", params![id, text])?,
        };
        Ok(())
    }

    /// The service wants a pause: the list stays as it is.
    pub fn sync_not_now(&self, id: &str) -> Result<()> {
        self.db().execute("UPDATE connections SET stale = 0 WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Everything that is linked, with what is to be done.
    pub fn sync_jobs(&self) -> Result<Vec<Job>> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        // New notes on a board that turns them into issues.
        let rested = util::ago(REST);
        let ready: Vec<(i64, String, String)> = {
            let mut stmt = tx.prepare(
                "SELECT n.id, r.connection_id, r.repo FROM board_repos r JOIN notes n ON n.board_id = r.board_id JOIN boards b ON b.id = r.board_id AND b.deleted_at IS NULL
                 WHERE r.create_issues AND r.imported AND n.deleted_at IS NULL AND NOT n.done AND n.child_board_id IS NULL AND n.title NOT IN (?1, ?3)
                   AND n.created_at >= r.created_at AND n.updated_at <= ?2 AND NOT EXISTS (SELECT 1 FROM links l WHERE l.note_id = n.id AND l.kind = 'issue')",
            )?;
            stmt.query_map(params![NEW_TITLES[0], rested, NEW_TITLES[1]], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
        };
        for (note, connection, repo) in ready {
            tx.execute(
                "INSERT INTO links (id, note_id, kind, connection_id, target, created_at, comments, comments_since)
                 SELECT ?1,?2,'issue',?3,?4,?5, r.comments, ?5 FROM board_repos r JOIN notes n ON n.board_id = r.board_id WHERE n.id = ?2",
                params![util::new_id(), note, connection, repo, util::now()],
            )?;
        }
        let mut jobs = Vec::new();
        let ids: Vec<(String, bool, bool)> = {
            let mut stmt = tx.prepare(
                "SELECT l.id, l.deleted_at IS NULL AND n.deleted_at IS NULL, COALESCE(m.role IN ('edit','manage'), 0)
                 FROM links l JOIN notes n ON n.id = l.note_id JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL
                 JOIN connections c ON c.id = l.connection_id AND c.deleted_at IS NULL JOIN accounts a ON a.id = c.account_id AND a.disabled_at IS NULL
                 LEFT JOIN access m ON m.board_id = n.board_id AND m.account_id = c.account_id
                 WHERE (l.deleted_at IS NULL AND n.deleted_at IS NULL) OR (l.kind <> 'issue' AND l.remote IS NOT NULL)",
            )?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
        };
        for (id, there, allowed) in ids {
            let l = link(&tx, &id)?;
            let (connection, etag, state, created_at): (String, Option<String>, String, String) =
                tx.query_row("SELECT connection_id, etag, state, created_at FROM links WHERE id = ?1", [&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
            if there && !allowed {
                tx.execute(
                    "UPDATE links SET state = 'error', error = 'Das Konto dieser Verbindung darf das Board nicht mehr bearbeiten.' WHERE id = ?1", [&id])?;
                continue;
            }
            let local = note(&tx, l.note, &l.kind)?.fields;
            // An event needs a day; without one it waits for it.
            let wanted = there && (l.kind != "event" || local.due.is_some());
            let want = match (wanted, l.remote.is_some()) {
                (true, false) => Want::Create,
                (true, true) => Want::Compare,
                (false, true) => Want::Delete,
                (false, false) => continue,
            };
            jobs.push(Job {
                changed: l.local.as_ref() != Some(&local), uncertain: state == "creating", failed: state == "error", link: id, connection, kind: l.kind, target: l.target, remote_id: l.remote_id, etag, want, created_at, local,
            });
        }
        tx.commit()?;
        Ok(jobs)
    }

    /// Before something is created that must not come twice.
    pub fn sync_creating(&self, link_id: &str) -> Result<()> {
        self.quietly(link_id, |tx, _| {
            tx.execute("UPDATE links SET state = 'creating', error = NULL WHERE id = ?1", [link_id])?;
            Ok(false)
        })
    }

    /// Compares with what was found over there, changes the note and says
    /// what is to be sent.
    pub fn sync_found(&self, link_id: &str, remote: &Fields, place: &Place) -> Result<Option<Push>> {
        let first = link(&self.db(), link_id)?;
        let remote = remote.clone().only(&first.kind);
        self.as_owner(&first.account.clone(), channel(&first.kind), "sync", |ctx| {
            let l = link(ctx.tx, link_id)?;
            if !l.alive {
                return Ok(None);
            }
            let now = note(ctx.tx, l.note, &l.kind)?;
            ctx.need(&now.board, Role::Edit).map_err(|_| CoreError::Forbidden)?;
            let mine = &now.fields;
            // Linked by hand with something that is already there: that
            // side counts, but an empty text does not erase a full one.
            let fresh = l.remote.is_none();
            let (was_mine, was_there) = (l.local.clone().unwrap_or_else(|| mine.clone()), l.remote.clone().unwrap_or_else(|| mine.clone()));
            let mut clash = Vec::new();
            let mut take = mine.clone();
            let mut keep = mine.clone();
            let mut send = remote.clone();
            let mut to_send = false;
            macro_rules! field {
                ($f:ident, $word:literal) => {
                    let (here, there) = (mine.$f != was_mine.$f, remote.$f != was_there.$f);
                    if there {
                        if here && mine.$f != remote.$f {
                            clash.push($word);
                        }
                        take.$f = remote.$f.clone();
                    } else if here && mine.$f != remote.$f {
                        send.$f = mine.$f.clone();
                        // Stays open until it has arrived.
                        keep.$f = was_mine.$f.clone();
                        to_send = true;
                    }
                };
            }
            field!(title, "Titel");
            if fresh && remote.body.is_empty() && !mine.body.is_empty() {
                send.body = mine.body.clone();
                keep.body = String::new();
                to_send = true;
            } else {
                field!(body, "Text");
            }
            field!(done, "erledigt");
            field!(due, "Fälligkeit");
            let mut parts = Vec::new();
            if take.title != mine.title || take.body != mine.body || take.due != mine.due {
                let cut = |t: &str, n: usize| t.chars().take(n).collect::<String>();
                let title = if take.title.is_empty() { "Ohne Titel".to_owned() } else { cut(&take.title, 200) };
                if take.title != mine.title { parts.push("Titel"); }
                if take.body != mine.body { parts.push("Text"); }
                if take.due != mine.due { parts.push("Fälligkeit"); }
                notes::update(ctx, notes::UpdateArgs {
                    note: l.note,
                    title: (take.title != mine.title).then_some(title),
                    body: (take.body != mine.body).then(|| with_pictures(short(&take.body), &now.body)),
                    due: (take.due != mine.due).then(|| take.due.clone().unwrap_or_default()),
                    time: (take.due != mine.due && take.due.as_deref().is_some_and(|d| !d.contains('T'))).then(String::new),
                    // The other calendar reminds by itself.
                    remind: (take.due != mine.due && !mine.due.as_deref().unwrap_or_default().contains('T')).then_some(-1),
                    ..Default::default()
                })?;
            }
            if take.done != mine.done {
                notes::done(ctx, notes::DoneArgs { note: l.note, done: take.done })?;
                parts.push(if take.done { "erledigt" } else { "wieder geöffnet" });
            }
            let after = note(ctx.tx, l.note, &l.kind)?.fields;
            // Taken over: both sides agree now, also where this side had to
            // shorten something.
            if take.title != mine.title { keep.title = after.title.clone(); }
            if take.body != mine.body { keep.body = after.body.clone(); }
            if take.done != mine.done { keep.done = after.done; }
            if take.due != mine.due { keep.due = after.due.clone(); }
            ctx.tx.execute(
                "UPDATE links SET local = ?2, remote = ?3, remote_id = ?4, url = ?5, etag = ?6, state = 'ok', error = NULL WHERE id = ?1",
                params![link_id, serde_json::to_string(&keep)?, serde_json::to_string(&remote)?, place.remote_id, place.url, place.etag],
            )?;
            if !parts.is_empty() {
                let extra = if clash.is_empty() { String::new() } else { format!(" (auf beiden Seiten geändert: {}; mit „Zurück“ kommt die Fassung von hier wieder)", clash.join(", ")) };
                let from = origin(&Link { remote_id: Some(place.remote_id.clone()), ..l });
                ctx.change(&now.board, Some(ctx.tx.query_row("SELECT note_id FROM links WHERE id = ?1", [link_id], |r| r.get(0))?),
                    format!("„{}“ aus {from} übernommen: {}{extra}", after.title, parts.join(", ")));
            } else if fresh {
                ctx.nudge(&[now.board])?;
            }
            Ok(to_send.then_some(Push { local: after, remote: send }))
        })
    }

    /// What was sent has arrived.
    pub fn sync_sent(&self, link_id: &str, push: &Push, place: &Place) -> Result<()> {
        self.quietly(link_id, |tx, l| {
            let remote = push.remote.clone().only(&l.kind);
            let first = l.remote.is_none();
            let had: Option<String> = tx.query_row("SELECT error FROM links WHERE id = ?1", [link_id], |r| r.get(0))?;
            tx.execute(
                "UPDATE links SET local = ?2, remote = ?3, remote_id = ?4, url = ?5, etag = ?6, state = 'ok', error = NULL WHERE id = ?1",
                params![link_id, serde_json::to_string(&push.local)?, serde_json::to_string(&remote)?, place.remote_id, place.url, place.etag],
            )?;
            Ok(first || had.is_some())
        })
    }

    /// Removed over there because it was not wanted any more. If the note
    /// comes back, it is created again.
    pub fn sync_deleted(&self, link_id: &str) -> Result<()> {
        self.quietly(link_id, |tx, _| {
            tx.execute("UPDATE links SET local = NULL, remote = NULL, etag = NULL, state = 'new', error = NULL WHERE id = ?1", [link_id])?;
            Ok(false)
        })
    }

    /// Somebody has deleted it over there: the note stays, the link ends.
    pub fn sync_gone(&self, link_id: &str) -> Result<()> {
        let first = link(&self.db(), link_id)?;
        self.as_owner(&first.account.clone(), channel(&first.kind), "sync", |ctx| {
            let l = link(ctx.tx, link_id)?;
            if !l.alive {
                ctx.tx.execute("UPDATE links SET remote = NULL WHERE id = ?1", [link_id])?;
                return Ok(());
            }
            let n = note(ctx.tx, l.note, &l.kind)?;
            ctx.touch("links", link_id.to_owned())?;
            ctx.tx.execute("UPDATE links SET deleted_at = ?2, local = NULL, remote = NULL, etag = NULL, state = 'new' WHERE id = ?1", params![link_id, util::now()])?;
            ctx.change(&n.board, Some(l.note), format!("„{}“ wurde in {} gelöscht, der Zettel bleibt", n.fields.title, origin(&l)));
            Ok(())
        })
    }

    pub fn sync_failed(&self, link_id: &str, text: &str) -> Result<()> {
        self.quietly(link_id, |tx, _| {
            // „creating“ stays: whether it exists over there is still open.
            Ok(tx.execute(
                "UPDATE links SET state = CASE WHEN state = 'creating' THEN state ELSE 'error' END, error = ?2 WHERE id = ?1 AND error IS NOT ?2", params![link_id, text])? > 0)
        })
    }

    // ---- comments of issues

    /// Issues whose comments go along.
    pub fn sync_talks(&self) -> Result<Vec<Talk>> {
        let conn = self.db();
        let mut stmt = conn.prepare(
            "SELECT l.id, l.connection_id, l.target, l.remote_id, l.comments_seen FROM links l JOIN notes n ON n.id = l.note_id AND n.deleted_at IS NULL
             JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL JOIN connections c ON c.id = l.connection_id AND c.deleted_at IS NULL
             JOIN accounts a ON a.id = c.account_id AND a.disabled_at IS NULL
             JOIN access m ON m.board_id = n.board_id AND m.account_id = c.account_id AND m.role IN ('edit','manage')
             WHERE l.kind = 'issue' AND l.comments AND l.deleted_at IS NULL AND l.remote IS NOT NULL AND l.remote_id IS NOT NULL",
        )?;
        Ok(stmt
            .query_map([], |r| Ok(Talk { link: r.get(0)?, connection: r.get(1)?, repo: r.get(2)?, number: r.get(3)?, seen: r.get(4)? }))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// What was written, changed or deleted here and is not over there yet.
    pub fn sync_words(&self, talks: &[Talk]) -> Result<Vec<Word>> {
        let mut out = Vec::new();
        for t in talks {
            let l = link(&self.db(), &t.link)?;
            let mut conn = self.db();
            let tx = conn.transaction()?;
            let who: Principal = principal(&tx, &l.account, Channel::Github)?;
            let ctx = Ctx::new(&tx, &who, "sync");
            let board: String = tx.query_row("SELECT board_id FROM notes WHERE id = ?1", [l.note], |r| r.get(0))?;
            let root = crate::ops::twins::root(&ctx, l.note)?;
            let mut stmt = tx.prepare(
                "SELECT c.id, c.body, c.remote_id, c.sent, c.deleted_at IS NOT NULL, c.state = 'sending', a.name, a.id FROM comments c JOIN accounts a ON a.id = c.account_id
                 WHERE c.note_id = ?1 AND c.remote_author IS NULL AND (c.remote_id IS NOT NULL OR (c.deleted_at IS NULL AND c.created_at >= (SELECT comments_since FROM links WHERE id = ?2))) ORDER BY c.id",
            )?;
            type Row = (i64, String, Option<String>, Option<String>, bool, bool, String, String);
            let rows: Vec<Row> = stmt
                .query_map(params![root, t.link], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (id, body, remote_id, sent, deleted, uncertain, name, author) in rows {
                let mut text = talk::quiet(&ctx, &board, &without_pictures(&body))?;
                // It goes out with one token; say who has written it.
                if author != l.account {
                    text = format!("**{}:**\n\n{text}", name.replace(['*', '@', '[', ']', '<', '>'], ""));
                }
                let want = match (&remote_id, deleted) {
                    (None, _) => Want::Create,
                    (Some(_), true) => Want::Delete,
                    (Some(_), false) if sent.as_ref() != Some(&text) => Want::Compare,
                    _ => continue,
                };
                out.push(Word { comment: id, talk: t.clone(), remote_id, text, want, uncertain });
            }
        }
        Ok(out)
    }

    /// Before a comment is sent: its answer may get lost.
    pub fn sync_word_sending(&self, w: &Word) -> Result<()> {
        self.db().execute("UPDATE comments SET state = 'sending', sent = ?2 WHERE id = ?1", params![w.comment, w.text])?;
        Ok(())
    }

    /// Whether a comment still waits for its first way out.
    pub fn sync_word_open(&self, w: &Word) -> Result<bool> {
        Ok(self.db().query_row("SELECT remote_id IS NULL AND deleted_at IS NULL FROM comments WHERE id = ?1", [w.comment], |r| r.get(0))?)
    }

    /// It is over there now; without an id it is gone over there.
    pub fn sync_word_sent(&self, w: &Word, remote_id: Option<&str>) -> Result<()> {
        self.db().execute("UPDATE comments SET state = '', sent = ?2, remote_id = ?3 WHERE id = ?1", params![w.comment, remote_id.map(|_| &w.text), remote_id])?;
        Ok(())
    }

    /// Comments from over there. Those of the first time are old: nobody
    /// is told about them.
    pub fn sync_heard(&self, t: &Talk, all: &[Remark]) -> Result<()> {
        let first = link(&self.db(), &t.link)?;
        self.as_owner(&first.account.clone(), Channel::Github, "sync", |ctx| {
            let l = link(ctx.tx, &t.link)?;
            if !l.alive {
                return Ok(());
            }
            let n = note(ctx.tx, l.note, "issue")?;
            ctx.need(&n.board, Role::Edit).map_err(|_| CoreError::Forbidden)?;
            let root = crate::ops::twins::root(ctx, l.note)?;
            let (mut new, mut changed) = (Vec::new(), 0);
            for r in all {
                let text = short(r.body.replace("\r\n", "\n").trim()).to_owned();
                let known: Option<(i64, bool, String, bool)> = ctx.tx.query_row(
                    "SELECT id, remote_author IS NOT NULL, body, deleted_at IS NOT NULL FROM comments WHERE note_id = ?1 AND remote_id = ?2",
                    params![root, r.id], |q| Ok((q.get(0)?, q.get(1)?, q.get(2)?, q.get(3)?))).optional()?;
                if let Some((id, theirs, old, deleted)) = known {
                    if theirs && !deleted && old != text {
                        ctx.touch("comments", id)?;
                        ctx.tx.execute("UPDATE comments SET body = ?2, edited_at = ?3 WHERE id = ?1", params![id, text, r.updated_at])?;
                        changed += 1;
                    }
                    continue;
                }
                // Our own, whose answer never came.
                let ours = ctx.tx.execute(
                    "UPDATE comments SET remote_id = ?2, state = '' WHERE id = (SELECT id FROM comments WHERE note_id = ?1 AND state = 'sending' AND remote_id IS NULL AND TRIM(sent) = ?3 LIMIT 1)",
                    params![root, r.id, r.body.replace("\r\n", "\n").trim()])?;
                if ours > 0 || text.is_empty() {
                    continue;
                }
                ctx.tx.execute(
                    "INSERT INTO comments (note_id, account_id, body, created_at, remote_id, remote_author) VALUES (?1,?2,?3,?4,?5,?6)",
                    params![root, l.account, text, r.created_at, r.id, r.author])?;
                let id = ctx.tx.last_insert_rowid();
                ctx.created("comments", id);
                if t.seen {
                    *ctx.guest.borrow_mut() = Some(r.author.clone());
                    talk::tell_comment(ctx, &n.board, l.note, id, &text)?;
                }
                new.push(r.author.clone());
            }
            ctx.tx.execute("UPDATE links SET comments_seen = 1 WHERE id = ?1", [&t.link])?;
            let title = &n.fields.title;
            match new.as_slice() {
                [] if changed == 0 => {}
                [] => ctx.change(&n.board, Some(l.note), format!("Kommentar zu „{title}“ bei GitHub geändert")),
                [one] => ctx.change(&n.board, Some(l.note), format!("{one} hat „{title}“ bei GitHub kommentiert")),
                many => ctx.change(&n.board, Some(l.note), format!("{} Kommentare zu „{title}“ von GitHub übernommen", many.len())),
            }
            Ok(())
        })
    }

    pub fn sync_heard_until(&self, connection: &str, repo: &str, until: &str) -> Result<()> {
        self.db().execute("UPDATE repo_cursors SET comments_since = ?3 WHERE connection_id = ?1 AND repo = ?2", [connection, repo, until])?;
        Ok(())
    }

    pub fn sync_heard_since(&self, connection: &str, repo: &str) -> Result<Option<String>> {
        Ok(self.db().query_row("SELECT comments_since FROM repo_cursors WHERE connection_id = ?1 AND repo = ?2", [connection, repo], |r| r.get(0)).optional()?.flatten())
    }

    // ---- whole repositories

    pub fn sync_repos(&self) -> Result<Vec<BoardRepo>> {
        let conn = self.db();
        let mut stmt = conn.prepare(
            "SELECT r.board_id, r.connection_id, r.repo, r.imported FROM board_repos r JOIN boards b ON b.id = r.board_id AND b.deleted_at IS NULL
             JOIN connections c ON c.id = r.connection_id AND c.deleted_at IS NULL",
        )?;
        Ok(stmt
            .query_map([], |r| Ok(BoardRepo { board: r.get(0)?, connection: r.get(1)?, repo: r.get(2)?, imported: r.get(3)? }))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn sync_since(&self, connection: &str, repo: &str) -> Result<Option<String>> {
        Ok(self.db().query_row("SELECT since FROM repo_cursors WHERE connection_id = ?1 AND repo = ?2", [connection, repo], |r| r.get(0)).optional()?)
    }

    pub fn sync_read_until(&self, connection: &str, repo: &str, since: &str) -> Result<()> {
        self.db().execute(
            "INSERT INTO repo_cursors (connection_id, repo, since) VALUES (?1,?2,?3) ON CONFLICT (connection_id, repo) DO UPDATE SET since = ?3", [connection, repo, since])?;
        Ok(())
    }

    /// The link of an issue, if there is one that lives.
    pub fn sync_link_of(&self, connection: &str, repo: &str, number: i64) -> Result<Option<String>> {
        Ok(self.db().query_row(
            "SELECT l.id FROM links l JOIN notes n ON n.id = l.note_id WHERE l.connection_id = ?1 AND l.target = ?2 COLLATE NOCASE AND l.remote_id = ?3 AND l.deleted_at IS NULL AND n.deleted_at IS NULL LIMIT 1",
            params![connection, repo, number.to_string()], |r| r.get(0)).optional()?)
    }

    /// Open issues become notes, each once: also a note that was deleted
    /// here does not come back. Returns how many are new.
    pub fn sync_import(&self, r: &BoardRepo, issues: &[Issue]) -> Result<usize> {
        let account: String = self.db().query_row("SELECT account_id FROM connections WHERE id = ?1", [&r.connection], |q| q.get(0))?;
        let count = self.as_owner(&account, Channel::Github, "sync", |ctx| {
            ctx.need(&r.board, Role::Edit).map_err(|_| CoreError::Forbidden)?;
            let column: Option<String> = ctx.tx.query_row(
                "SELECT c.id FROM columns c JOIN boards b ON b.id = c.board_id WHERE c.board_id = ?1 AND b.arrangement <> 'free' AND c.deleted_at IS NULL AND NOT c.marks_done ORDER BY c.x, c.id LIMIT 1",
                [&r.board], |q| q.get(0)).optional()?;
            let mut made: Vec<(i64, i64)> = Vec::new();
            for issue in issues.iter().filter(|i| !i.fields.done) {
                let known: bool = ctx.tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM links WHERE connection_id = ?1 AND target = ?2 COLLATE NOCASE AND remote_id = ?3)",
                    params![r.connection, r.repo, issue.number.to_string()], |q| q.get(0))?;
                if known {
                    continue;
                }
                let there = issue.fields.clone().only("issue");
                let title: String = if there.title.is_empty() { format!("Issue {}", issue.number) } else { there.title.chars().take(200).collect() };
                let id = notes::insert(ctx, &r.board, &title, short(&there.body), "white")?;
                match &column {
                    Some(c) => { notes::to_column(ctx, &r.board, id, c, None)?; }
                    None => {
                        let n = made.len() as f64;
                        ctx.tx.execute("UPDATE notes SET x = ?2, y = ?3 WHERE id = ?1", params![id, 24.0 + (n % 5.0) * 256.0, 24.0 + (n / 5.0).floor() * 170.0])?;
                    }
                }
                let here = note(ctx.tx, id, "issue")?.fields;
                ctx.tx.execute(
                    "INSERT INTO links (id, note_id, kind, connection_id, target, remote_id, url, local, remote, state, created_at, comments, comments_since) VALUES (?1,?2,'issue',?3,?4,?5,?6,?7,?8,'ok',?9,(SELECT comments FROM board_repos WHERE board_id = ?10),?9)",
                    params![util::new_id(), id, r.connection, r.repo, issue.number.to_string(), issue.url, serde_json::to_string(&here)?, serde_json::to_string(&there)?, util::now(), r.board],
                )?;
                made.push((id, issue.number));
            }
            match made.as_slice() {
                [] => {}
                [(id, number)] => ctx.change(&r.board, Some(*id), format!("Issue {number} aus {} übernommen", r.repo)),
                many => ctx.change(&r.board, None, format!("{} Issues aus {} übernommen", many.len(), r.repo)),
            }
            Ok(made.len())
        })?;
        Ok(count)
    }

    pub fn sync_repo_result(&self, board: &str, imported: bool, error: Option<&str>) -> Result<()> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let n = tx.execute(
            "UPDATE board_repos SET imported = imported OR ?2, error = ?3 WHERE board_id = ?1 AND (error IS NOT ?3 OR (?2 AND NOT imported))", params![board, imported, error])?;
        let event = if n > 0 { Some(crate::ctx::nudge(&tx, &[board.to_owned()])?) } else { None };
        tx.commit()?;
        drop(conn);
        self.tell(event);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_stay_here_and_with_the_note() {
        let body = "Text\n\n![a](/bilder/1)\n\nmehr\n\n![b](/bilder/2)";
        let out = without_pictures(body);
        assert!(!out.contains("/bilder/"));
        assert_eq!(with_pictures("Neu", body), "Neu\n\n![a](/bilder/1)\n\n![b](/bilder/2)");
        assert_eq!(with_pictures("", "x"), "");
    }
}
