//! Fetches mails from a mailbox and hands them to the boards. What becomes
//! of them is decided in [`pinboard_core::ops::mail`]. It asks by itself:
//! nobody has to reach this server, and it needs no mail server of its own.

mod imap;
mod read;

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use pinboard_core::Core;
use pinboard_core::ops::mail::Taken;

const EVERY: Duration = Duration::from_secs(60);
/// So many in one round; the next one goes on.
const MAX_ROUND: usize = 50;
/// Larger ones are not even fetched.
pub(crate) const MAX_MAIL: u64 = 60 * 1024 * 1024;
const TAKEN: &str = "Abgelegt";
const REFUSED: &str = "Abgewiesen";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Security {
    Tls,
    Starttls,
    None,
}

/// Never printed: it holds the password.
#[derive(Clone)]
pub struct Mailbox {
    pub host: String,
    pub port: u16,
    pub security: Security,
    pub user: String,
    pub password: String,
    pub folder: String,
    /// With a star where the secret of a board goes
    pub address: String,
    /// The name with which the own mail server signs its checks
    pub authserv: String,
}

impl Mailbox {
    /// `pinboard@example.org` means `pinboard+*@example.org`.
    pub fn pattern(address: &str) -> Result<String, String> {
        let address = address.trim().to_lowercase();
        let full = if address.contains('*') { address } else { address.replacen('@', "+*@", 1) };
        let fine = full.matches('*').count() == 1 && full.matches('@').count() == 1 && full.find('*') < full.find('@') && !full.ends_with('@') && !full.contains([' ', '<', '>', ',']);
        fine.then_some(full).ok_or_else(|| "PINBOARD_MAIL_ADDRESS braucht die Form pinboard@example.org oder *@board.example.org.".into())
    }
}

pub struct Handle {
    stop: Sender<()>,
    thread: std::thread::JoinHandle<()>,
}

impl Handle {
    pub fn stop(self) {
        let _ = self.stop.send(());
        for _ in 0..50 {
            if self.thread.is_finished() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

pub fn start(core: Arc<Core>, set: Mailbox) -> Result<Handle, String> {
    core.mail_pattern(Some(&set.address)).map_err(|e| e.to_string())?;
    let (stop, stopped) = channel();
    let run = move || {
        let mut done = HashSet::new();
        loop {
            let result = round(&core, &set, &mut done);
            if let Err(e) = &result {
                tracing::warn!(error = %e, "the mailbox could not be emptied");
            }
            if let Err(e) = core.mail_state(result.err().map(|e| e.to_string()).as_deref()) {
                tracing::error!(error = %e, "the state of the mailbox could not be written down");
            }
            let since = Instant::now();
            while since.elapsed() < EVERY && !core.mail_wanted().unwrap_or(false) {
                match stopped.recv_timeout(Duration::from_secs(1)) {
                    Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
        }
    };
    let thread = std::thread::Builder::new().name("inbox".into()).spawn(run).map_err(|e| e.to_string())?;
    Ok(Handle { stop, thread })
}

/// Empties the mailbox once. `done` remembers what is finished but could
/// not be put away.
pub fn round(core: &Core, set: &Mailbox, done: &mut HashSet<(u64, u64)>) -> std::io::Result<()> {
    let mut session = imap::Session::open(set)?;
    session.folders(&[TAKEN, REFUSED])?;
    let validity = session.select(&set.folder)?;
    let mut failed = None;
    for uid in session.uids()?.into_iter().filter(|u| !done.contains(&(validity, *u))).take(MAX_ROUND).collect::<Vec<_>>() {
        let big = session.size(uid)? > MAX_MAIL;
        let Some(raw) = session.fetch(uid, big)? else { continue };
        let mail = read::mail(&raw, &set.authserv);
        let result = match mail {
            None => core.mail_refuse("", "", "Die Mail ist nicht lesbar.").map(|()| false),
            Some(m) if big => core.mail_refuse(&m.from, &m.subject, "Die Mail ist größer als 60 MB.").map(|()| false),
            Some(m) => core.mail_take(m).map(|t| !matches!(t, Taken::Refused(_))),
        };
        match result {
            Ok(taken) => {
                done.insert((validity, uid));
                session.put_away(uid, if taken { TAKEN } else { REFUSED })?;
            }
            // It stays where it is, and the next round tries again.
            Err(e) => {
                tracing::error!(error = %e, "a mail could not be taken");
                failed = Some(std::io::Error::other("Eine Mail ließ sich nicht übernehmen. Sie bleibt im Postfach, der nächste Abruf versucht es wieder."));
            }
        }
    }
    session.close();
    failed.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::Mailbox;

    #[test]
    fn the_secret_has_its_place_in_the_address() {
        assert_eq!(Mailbox::pattern("Pinboard@Example.org").as_deref(), Ok("pinboard+*@example.org"));
        assert_eq!(Mailbox::pattern("*@board.example.org").as_deref(), Ok("*@board.example.org"));
        for odd in ["", "pinboard", "a@*.org", "*a*@b.org", "a b@c.org"] {
            assert!(Mailbox::pattern(odd).is_err(), "{odd}");
        }
    }
}
