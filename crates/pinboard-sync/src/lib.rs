//! The comparison with Nextcloud and GitHub in the background: soon after
//! a change here, and once a minute for changes over there. The rules are
//! in [`pinboard_core::sync`]; this crate only talks to the services.
//!
//! It asks and is not called: a Pinboard behind a firewall needs no
//! address that the others can reach.

mod github;
mod http;
mod ics;
mod nextcloud;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use github::GitHub;
use http::{Answer, Problem};
use nextcloud::Nextcloud;
use pinboard_core::Core;
use pinboard_core::error::CoreError;
use pinboard_core::sync::{Access, Fields, Job, Place, Remark, Talk, Want, Word};
use ureq::Agent;

/// Changes over there are seen after so long at the latest.
const EVERY: Duration = Duration::from_secs(60);
/// Several quick changes here go out together.
const REST: Duration = Duration::from_millis(1500);
/// Lists of calendars and repositories are read again after so long, in seconds.
const LISTS: i64 = 600;

enum Signal {
    /// Something has changed here
    Soon,
    /// Somebody waits for the list of calendars
    Look,
    /// Everything, now
    All,
    Stop,
}

pub struct Handle {
    tx: Sender<Signal>,
    thread: std::thread::JoinHandle<()>,
}

impl Handle {
    /// Waits a little for the request that is under way.
    pub fn stop(self) {
        let _ = self.tx.send(Signal::Stop);
        for _ in 0..50 {
            if self.thread.is_finished() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Starts the comparison in a thread of its own.
pub fn start(core: Arc<Core>) -> std::io::Result<Handle> {
    let (tx, rx) = channel();
    let tell = Mutex::new(tx.clone());
    core.watch(move |event| {
        // Notifications and backups are nothing for the others.
        if event.channel == "house" {
            return;
        }
        let signal = match (event.ask, event.channel) {
            (true, _) => Signal::All,
            (_, "look") => Signal::Look,
            _ => Signal::Soon,
        };
        let _ = tell.lock().unwrap_or_else(PoisonError::into_inner).send(signal);
    });
    let thread = std::thread::Builder::new().name("sync".into()).spawn(move || run(&core, &rx))?;
    Ok(Handle { tx, thread })
}

fn run(core: &Core, rx: &Receiver<Signal>) {
    let mut sync = Sync::new(core);
    let mut next = Instant::now();
    let look = |sync: &mut Sync| {
        if let Err(e) = sync.look() {
            tracing::error!(error = %e, "reading the lists stopped");
        }
    };
    loop {
        let mut all = false;
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Err(RecvTimeoutError::Timeout) | Ok(Signal::All) => all = true,
            Err(RecvTimeoutError::Disconnected) | Ok(Signal::Stop) => return,
            Ok(Signal::Look) => {
                look(&mut sync);
                continue;
            }
            Ok(Signal::Soon) => {
                let until = Instant::now() + REST;
                while let Ok(signal) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    match signal {
                        Signal::Stop => return,
                        Signal::All => { all = true; break; }
                        Signal::Look => look(&mut sync),
                        Signal::Soon => {}
                    }
                }
            }
        }
        if all {
            next = Instant::now() + EVERY;
        }
        if let Err(e) = sync.round(all) {
            tracing::error!(error = %e, "comparison stopped");
        }
    }
}

/// One comparison after the other, for tests and for the thread.
pub struct Sync<'a> {
    core: &'a Core,
    agent: Agent,
    /// Times of notes are meant in this zone
    zone: jiff::tz::TimeZone,
    /// Connections that asked for a pause
    pause: HashMap<String, Instant>,
    /// Comments that did not go out; tried again with the next full round
    stuck: HashSet<i64>,
}

type Done = Result<(), CoreError>;

impl<'a> Sync<'a> {
    pub fn new(core: &'a Core) -> Self {
        let zone = jiff::tz::TimeZone::get(&core.policy().timezone).unwrap_or(jiff::tz::TimeZone::UTC);
        Self { core, zone, agent: http::agent(), pause: HashMap::new(), stuck: HashSet::new() }
    }

    /// `all`: also ask for changes over there, not only send those from here.
    pub fn round(&mut self, all: bool) -> Done {
        self.pause.retain(|_, until| *until > Instant::now());
        let mut open: HashMap<String, Access> = HashMap::new();
        for c in self.core.sync_connections()? {
            // Checked by hand: the pause is over.
            if c.new {
                self.pause.remove(&c.id);
            }
            if self.pause.contains_key(&c.id) {
                continue;
            }
            // A new one is looked at once; a broken one again each minute.
            if all && (c.fresh || c.seen_at < pinboard_core::util::ago(LISTS)) && !self.read_lists(&c)? {
                continue;
            }
            open.insert(c.id.clone(), c);
        }
        let mut calendars: BTreeMap<(String, String), Vec<Job>> = BTreeMap::new();
        for job in self.core.sync_jobs()? {
            // What has failed is tried again with the next full round.
            if !open.contains_key(&job.connection) || (job.failed && !all) {
                continue;
            }
            if job.kind == "issue" {
                if (job.want == Want::Create || job.changed || job.failed) && !self.pause.contains_key(&job.connection) {
                    let result = self.issue(&open[&job.connection], &job);
                    self.note_result(&job, result)?;
                }
            } else {
                calendars.entry((job.connection.clone(), job.target.clone())).or_default().push(job);
            }
        }
        for ((connection, calendar), jobs) in calendars {
            self.calendar(&open[&connection], &calendar, jobs, all)?;
        }
        if all {
            self.repositories(&open)?;
            self.stuck.clear();
        }
        self.talks(&open, all)
    }

    /// Reads the lists somebody waits for, and nothing else.
    pub fn look(&mut self) -> Done {
        for c in self.core.sync_connections()?.into_iter().filter(|c| c.stale) {
            if self.pause.get(&c.id).is_some_and(|until| *until > Instant::now()) {
                self.core.sync_not_now(&c.id)?;
            } else {
                self.read_lists(&c)?;
            }
        }
        Ok(())
    }

    /// Calendars or repositories of a connection. False: it does not work.
    fn read_lists(&mut self, c: &Access) -> Result<bool, CoreError> {
        let found = if c.kind == "github" { GitHub::new(&self.agent, c).repos() } else { Nextcloud::new(&self.agent, c).calendars() };
        match found {
            Ok(targets) => self.core.sync_connection_result(&c.id, Ok(&targets))?,
            Err(e) => {
                let text = if e == Problem::Missing { "Unter dieser Adresse antwortet nicht der richtige Dienst.".into() } else { e.text() };
                self.core.sync_connection_result(&c.id, Err(&text))?;
                self.rest(&c.id, &e);
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn rest(&mut self, connection: &str, e: &Problem) {
        let seconds = match e {
            Problem::Wait(seconds, _) => (*seconds).clamp(30, 3600),
            Problem::Refused(_) => 3600,
            _ => return,
        };
        self.pause.insert(connection.to_owned(), Instant::now() + Duration::from_secs(seconds));
    }

    fn note_result(&mut self, job: &Job, result: Result<Answer<()>, CoreError>) -> Done {
        let text = match result {
            Ok(Ok(())) => return Ok(()),
            Ok(Err(e)) => {
                self.rest(&job.connection, &e);
                if let Problem::Refused(text) = &e {
                    self.core.sync_connection_result(&job.connection, Err(text))?;
                }
                e.text()
            }
            Err(CoreError::Forbidden) => "Das Konto dieser Verbindung darf das Board nicht mehr bearbeiten.".into(),
            Err(CoreError::Internal(e)) => return Err(CoreError::Internal(e)),
            Err(e) => e.text(),
        };
        self.core.sync_failed(&job.link, &text)
    }

    // ---- Nextcloud

    fn calendar(&mut self, access: &Access, calendar: &str, jobs: Vec<Job>, all: bool) -> Done {
        // In a full round one question for all; then only what differs.
        let mut seen: Option<HashMap<String, Option<String>>> = None;
        let known: Vec<String> = jobs.iter().filter(|j| j.want == Want::Compare).filter_map(|j| j.remote_id.clone()).collect();
        if all && !known.is_empty() {
            let mut map = HashMap::new();
            for part in known.chunks(200) {
                match Nextcloud::new(&self.agent, access).etags(calendar, part) {
                    Ok(found) => map.extend(found),
                    Err(e) => {
                        self.rest(&access.id, &e);
                        for j in &jobs {
                            self.core.sync_failed(&j.link, &e.text())?;
                        }
                        return Ok(());
                    }
                }
            }
            seen = Some(map);
        }
        for job in jobs {
            let same = seen.as_ref().is_some_and(|m| job.remote_id.as_ref().and_then(|h| m.get(h)).is_some_and(|e| e.is_some() && *e == job.etag));
            let ask = match job.want {
                Want::Compare => job.changed || job.failed || (all && !same),
                _ => true,
            };
            if ask && !self.pause.contains_key(&job.connection) {
                let result = self.entry(access, calendar, &job);
                self.note_result(&job, result)?;
            }
        }
        Ok(())
    }

    fn entry(&self, access: &Access, calendar: &str, job: &Job) -> Result<Answer<()>, CoreError> {
        let cloud = Nextcloud::new(&self.agent, access);
        // Named after the link: a second attempt finds the first.
        let href = job.remote_id.clone().unwrap_or_else(|| format!("{}/pinboard-{}.ics", calendar.trim_end_matches('/'), job.link));
        let place = |etag: Option<String>| Place { remote_id: href.clone(), url: None, etag };
        macro_rules! ask {
            ($e:expr) => {
                match $e {
                    Ok(v) => v,
                    Err(e) => return Ok(Err(e)),
                }
            };
        }
        if job.want == Want::Delete {
            ask!(cloud.delete(&href));
            self.core.sync_deleted(&job.link)?;
            return Ok(Ok(()));
        }
        if job.want == Want::Create {
            let ics = ics::write(None, &format!("pinboard-{}", job.link), &job.kind, &job.local, &self.zone);
            match cloud.put(&href, None, ics) {
                Ok(etag) => {
                    let push = pinboard_core::sync::Push { local: job.local.clone(), remote: job.local.clone() };
                    self.core.sync_sent(&job.link, &push, &place(etag))?;
                    return Ok(Ok(()));
                }
                // It is there already, from an attempt without an answer.
                Err(Problem::Changed) => {}
                Err(Problem::Missing) => return Ok(Err(Problem::Other("Den Kalender gibt es in Nextcloud nicht mehr.".into()))),
                Err(e) => return Ok(Err(e)),
            }
        }
        let entry = match cloud.get(&href) {
            Ok(e) => e,
            Err(Problem::Missing) => {
                ask!(cloud.calendar_is_there(calendar));
                self.core.sync_gone(&job.link)?;
                return Ok(Ok(()));
            }
            Err(e) => return Ok(Err(e)),
        };
        let Some(found) = ics::read(&entry.ics, &job.kind, &self.zone) else {
            return Ok(Err(Problem::Other("Der Eintrag in Nextcloud ist nicht lesbar.".into())));
        };
        if let Some(push) = self.core.sync_found(&job.link, &found, &place(entry.etag.clone()))? {
            let ics = ics::write(Some(&entry.ics), "", &job.kind, &push.remote, &self.zone);
            let etag = ask!(cloud.put(&entry.href, Some(entry.etag.as_deref().unwrap_or("*")), ics));
            self.core.sync_sent(&job.link, &push, &place(etag))?;
        }
        Ok(Ok(()))
    }

    // ---- GitHub

    fn issue(&self, access: &Access, job: &Job) -> Result<Answer<()>, CoreError> {
        let hub = GitHub::new(&self.agent, access);
        let place = |s: &github::Seen| Place { remote_id: s.issue.number.to_string(), url: Some(s.issue.url.clone()), etag: None };
        macro_rules! ask {
            ($e:expr) => {
                match $e {
                    Ok(v) => v,
                    Err(Problem::Missing) => return Ok(Err(Problem::Other(format!("Das Issue oder das Repo {} gibt es nicht, oder das Token darf es nicht sehen.", job.target)))),
                    Err(e) => return Ok(Err(e)),
                }
            };
        }
        let seen = match &job.remote_id {
            Some(number) => ask!(hub.get(&job.target, number)),
            None => {
                let made = if job.uncertain { ask!(hub.find_made(&job.target, &job.local, &job.created_at)) } else { None };
                match made {
                    Some(s) => s,
                    None => {
                        self.core.sync_creating(&job.link)?;
                        ask!(hub.create(&job.target, &job.local))
                    }
                }
            }
        };
        if job.remote_id.is_none() {
            // Just made from the note: it is this side that counts.
            let push = pinboard_core::sync::Push { local: Fields { done: false, ..job.local.clone() }, remote: seen.issue.fields.clone() };
            self.core.sync_sent(&job.link, &push, &place(&seen))?;
        }
        if let Some(push) = self.core.sync_found(&job.link, &seen.issue.fields, &place(&seen))? {
            let after = ask!(hub.change(&job.target, &seen.issue.number.to_string(), &seen.issue.fields, &push.remote));
            self.core.sync_sent(&job.link, &push, &place(&after))?;
        }
        Ok(Ok(()))
    }

    /// Comments of issues: first what is new over there, then what was
    /// written here.
    fn talks(&mut self, open: &HashMap<String, Access>, all: bool) -> Done {
        let talks: Vec<Talk> = self.core.sync_talks()?.into_iter().filter(|t| open.contains_key(&t.connection)).collect();
        if all {
            let mut repos: BTreeMap<(String, String), Vec<&Talk>> = BTreeMap::new();
            for t in &talks {
                repos.entry((t.connection.clone(), t.repo.to_lowercase())).or_default().push(t);
            }
            for ((connection, repo), here) in repos {
                if self.pause.contains_key(&connection) {
                    continue;
                }
                if let Err(e) = self.hear(&open[&connection], &repo, &here)? {
                    self.rest(&connection, &e);
                    for t in here {
                        self.core.sync_failed(&t.link, &e.text())?;
                    }
                }
            }
        }
        for w in self.core.sync_words(&talks)? {
            if self.stuck.contains(&w.comment) || self.pause.contains_key(&w.talk.connection) {
                continue;
            }
            if let Err(e) = self.word(&open[&w.talk.connection], &w)? {
                self.stuck.insert(w.comment);
                self.rest(&w.talk.connection, &e);
                self.core.sync_failed(&w.talk.link, &format!("Ein Kommentar ging nicht hinaus. {}", e.text()))?;
            }
        }
        Ok(())
    }

    fn heard(&self, t: &Talk, remarks: &[Remark]) -> Done {
        match self.core.sync_heard(t, remarks) {
            Err(CoreError::Forbidden | CoreError::NotFound(_)) => self.core.sync_failed(&t.link, "Das Konto dieser Verbindung darf das Board nicht mehr bearbeiten."),
            other => other,
        }
    }

    /// One question for a whole repository, and one for each issue whose
    /// comments are new here.
    fn hear(&self, access: &Access, repo: &str, talks: &[&Talk]) -> Result<Answer<()>, CoreError> {
        let hub = GitHub::new(&self.agent, access);
        let mark = self.core.sync_heard_since(&access.id, repo)?.unwrap_or_else(|| pinboard_core::util::ago(300));
        for t in talks.iter().filter(|t| !t.seen) {
            match hub.remarks(repo, Some(&t.number), None) {
                Ok(all) => self.heard(t, &all.into_iter().map(|(_, r)| r).collect::<Vec<_>>())?,
                Err(e) => return Ok(Err(e)),
            }
        }
        let all = match hub.remarks(repo, None, Some(&mark)) { Ok(v) => v, Err(e) => return Ok(Err(e)) };
        let last = all.iter().map(|(_, r)| r.updated_at.clone()).max();
        let mut by_issue: HashMap<String, Vec<Remark>> = HashMap::new();
        for (issue, r) in all {
            by_issue.entry(issue).or_default().push(r);
        }
        for t in talks.iter().filter(|t| t.seen) {
            if let Some(remarks) = by_issue.get(&t.number) {
                self.heard(t, remarks)?;
            }
        }
        self.core.sync_heard_until(&access.id, repo, last.as_deref().unwrap_or(&mark))?;
        Ok(Ok(()))
    }

    fn word(&self, access: &Access, w: &Word) -> Result<Answer<()>, CoreError> {
        let (hub, repo) = (GitHub::new(&self.agent, access), &w.talk.repo);
        let id = w.remote_id.as_deref().unwrap_or_default();
        let (answer, after) = match w.want {
            Want::Create => {
                if w.uncertain {
                    // Perhaps it is there already and only the answer was lost.
                    match hub.remarks(repo, Some(&w.talk.number), None) {
                        Ok(all) => self.heard(&w.talk, &all.into_iter().map(|(_, r)| r).collect::<Vec<_>>())?,
                        Err(e) => return Ok(Err(e)),
                    }
                    if !self.core.sync_word_open(w)? {
                        return Ok(Ok(()));
                    }
                }
                self.core.sync_word_sending(w)?;
                match hub.say(repo, &w.talk.number, &w.text) {
                    Ok(id) => (Ok(()), Some(id)),
                    Err(e) => return Ok(Err(e)),
                }
            }
            Want::Compare => (hub.say_again(repo, id, &w.text), Some(id.to_owned())),
            Want::Delete => (hub.unsay(repo, id), None),
        };
        // Somebody has deleted it over there: here it stays as it is.
        match answer {
            Ok(()) | Err(Problem::Missing) => self.core.sync_word_sent(w, after.as_deref())?,
            Err(e) => return Ok(Err(e)),
        }
        Ok(Ok(()))
    }

    /// Changes in whole repositories: one question each, however many
    /// notes are linked.
    fn repositories(&mut self, open: &HashMap<String, Access>) -> Done {
        let boards = self.core.sync_repos()?;
        let mut repos: Vec<(String, String)> = boards.iter().map(|b| (b.connection.clone(), b.repo.to_lowercase())).collect();
        let jobs = self.core.sync_jobs()?;
        repos.extend(jobs.iter().filter(|j| j.kind == "issue" && j.want == Want::Compare).map(|j| (j.connection.clone(), j.target.to_lowercase())));
        repos.sort();
        repos.dedup();
        for (connection, repo) in repos {
            let Some(access) = open.get(&connection).filter(|a| !self.pause.contains_key(&a.id)) else { continue };
            let here: Vec<_> = boards.iter().filter(|b| b.connection == connection && b.repo.eq_ignore_ascii_case(&repo)).collect();
            if let Err(e) = self.repository(access, &repo, &here)? {
                self.rest(&connection, &e);
                let text = if e == Problem::Missing { format!("Das Repo {repo} gibt es nicht, oder das Token darf es nicht sehen.") } else { e.text() };
                for b in here {
                    self.core.sync_repo_result(&b.board, false, Some(&text))?;
                }
            }
        }
        Ok(())
    }

    fn repository(&self, access: &Access, repo: &str, boards: &[&pinboard_core::sync::BoardRepo]) -> Result<Answer<()>, CoreError> {
        let hub = GitHub::new(&self.agent, access);
        let known = self.core.sync_since(&access.id, repo)?;
        // First all open ones for a board that is new here. The mark for
        // later changes is taken before, so nothing falls in between.
        let mark = known.clone().unwrap_or_else(|| pinboard_core::util::ago(300));
        for b in boards.iter().filter(|b| !b.imported) {
            let (all, _, _) = match hub.list(repo, None) { Ok(v) => v, Err(e) => return Ok(Err(e)) };
            let issues: Vec<_> = all.into_iter().map(|s| s.issue).collect();
            match self.core.sync_import(b, &issues) {
                Ok(_) => self.core.sync_repo_result(&b.board, true, None)?,
                Err(CoreError::Forbidden) => self.core.sync_repo_result(&b.board, false, Some("Das Konto dieser Verbindung darf das Board nicht mehr bearbeiten."))?,
                Err(e) => return Err(e),
            }
        }
        let (changed, last, _) = match hub.list(repo, Some(&mark)) { Ok(v) => v, Err(e) => return Ok(Err(e)) };
        let mut new = Vec::new();
        for s in changed {
            let Some(link) = self.core.sync_link_of(&access.id, repo, s.issue.number)? else {
                new.push(s.issue);
                continue;
            };
            let place = Place { remote_id: s.issue.number.to_string(), url: Some(s.issue.url.clone()), etag: None };
            match self.core.sync_found(&link, &s.issue.fields, &place) {
                // To be sent: the next short round does that with a fresh look.
                Ok(_) => {}
                Err(CoreError::Forbidden | CoreError::NotFound(_)) => self.core.sync_failed(&link, "Das Konto dieser Verbindung darf das Board nicht mehr bearbeiten.")?,
                Err(e) => return Err(e),
            }
        }
        for b in boards.iter().filter(|b| b.imported) {
            match self.core.sync_import(b, &new) {
                Ok(_) => self.core.sync_repo_result(&b.board, true, None)?,
                Err(CoreError::Forbidden) => self.core.sync_repo_result(&b.board, true, Some("Das Konto dieser Verbindung darf das Board nicht mehr bearbeiten."))?,
                Err(e) => return Err(e),
            }
        }
        self.core.sync_read_until(&access.id, repo, last.as_deref().unwrap_or(&mark))?;
        Ok(Ok(()))
    }
}
