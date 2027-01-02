//! The caretaker in the background: sends notifications by mail and ntfy,
//! looks each morning what is due, and makes a backup each night.

mod backup;
mod hooks;
mod post;

use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jiff::tz::TimeZone;
use jiff::{ToSpan, Zoned};
use pinboard_core::Core;

pub use backup::run as backup;
pub use post::{Mail, Security};

/// Something new goes out this soon, and everything else is looked at.
const EVERY: Duration = Duration::from_secs(30);
/// From this hour on people hear what is due today.
const MORNING: i8 = 7;
/// From this hour on the backup of the day is made.
const NIGHT: i8 = 3;

pub struct Settings {
    pub database: PathBuf,
    /// Folder for backups, and how many of them stay. 0: none are made
    pub backups: PathBuf,
    pub keep: usize,
    pub timezone: String,
    pub mail: Option<Mail>,
    /// For links in messages; empty: without links
    pub public_url: String,
}

enum Signal {
    Look,
    Stop,
}

pub struct Handle {
    threads: Vec<(Sender<Signal>, std::thread::JoinHandle<()>)>,
}

impl Handle {
    /// Waits a little for a mail that is under way. A backup that is cut
    /// off leaves only its unfinished file.
    pub fn stop(self) {
        for (tx, _) in &self.threads {
            let _ = tx.send(Signal::Stop);
        }
        for _ in 0..50 {
            if self.threads.iter().all(|(_, t)| t.is_finished()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Starts the caretaker in a thread of its own.
pub fn start(core: Arc<Core>, set: Settings) -> Result<Handle, String> {
    let zone = TimeZone::get(&set.timezone).map_err(|_| format!("Die Zeitzone „{}“ gibt es nicht. Gemeint ist etwas wie Europe/Berlin.", set.timezone))?;
    core.notify_mail_possible(set.mail.is_some()).map_err(|e| e.to_string())?;
    let (tx, rx) = channel();
    let tell = Mutex::new(tx.clone());
    core.watch(move |event| {
        if event.channel == "house" || !event.notify.is_empty() {
            let _ = tell.lock().unwrap_or_else(PoisonError::into_inner).send(Signal::Look);
        }
    });
    // Another service may be slow: nothing else waits for it.
    let (hook_tx, hook_rx) = channel();
    let hook_tell = Mutex::new(hook_tx.clone());
    core.watch(move |_| {
        let _ = hook_tell.lock().unwrap_or_else(PoisonError::into_inner).send(Signal::Look);
    });
    let (hook_core, hook_url) = (core.clone(), set.public_url.clone());
    let hooks = std::thread::Builder::new().name("hooks".into()).spawn(move || hooks::run(&hook_core, &hook_url, &hook_rx)).map_err(|e| e.to_string())?;
    // A round that ends by itself ends to the second.
    let (clock_tx, clock_rx) = channel();
    let clock_tell = Mutex::new(clock_tx.clone());
    core.watch(move |_| {
        let _ = clock_tell.lock().unwrap_or_else(PoisonError::into_inner).send(Signal::Look);
    });
    let clock_core = core.clone();
    let clock = std::thread::Builder::new().name("clock".into()).spawn(move || {
        loop {
            let next = clock_core.workshops_due().unwrap_or_else(|e| {
                tracing::error!(error = %e, "the clock of a round could not be read");
                None
            });
            let wait = next.and_then(|s| u64::try_from(s).ok()).map_or(EVERY, |s| Duration::from_secs(s.max(1)).min(EVERY));
            if matches!(clock_rx.recv_timeout(wait), Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected)) {
                return;
            }
        }
    }).map_err(|e| e.to_string())?;
    let run = move || {
        let mut post = post::Post::new(set.mail.clone(), set.public_url.clone());
        loop {
            let now = Zoned::now().with_time_zone(zone.clone());
            if let Err(e) = round(&core, &set, &mut post, &now) {
                tracing::error!(error = %e, "the caretaker could not finish");
            }
            match rx.recv_timeout(EVERY) {
                Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Signal::Look) => {
                    // Several things at once go out together.
                    std::thread::sleep(Duration::from_millis(300));
                    while let Ok(signal) = rx.try_recv() {
                        if matches!(signal, Signal::Stop) {
                            return;
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    };
    let thread = std::thread::Builder::new().name("house".into()).spawn(run).map_err(|e| e.to_string())?;
    Ok(Handle { threads: vec![(tx, thread), (hook_tx, hooks), (clock_tx, clock)] })
}

fn round(core: &Core, set: &Settings, post: &mut post::Post, now: &Zoned) -> pinboard_core::error::Result<()> {
    let today = now.date();
    if now.hour() >= MORNING && core.house_value("due_told")?.as_deref() != Some(&today.to_string()) {
        // A few days back, in case the server was off. Told is told only once.
        let from = today.checked_sub(3.days()).unwrap_or(today);
        core.notify_due(&from.to_string(), &today.to_string())?;
        core.set_house_value("due_told", &today.to_string())?;
    }
    let clock = |t: &Zoned| t.strftime("%Y-%m-%dT%H:%M").to_string();
    core.notify_reminders(&clock(&now.checked_sub(12.hours()).unwrap_or_else(|_| now.clone())), &clock(now))?;
    if now.hour() >= NIGHT && core.house_value("archived_on")?.as_deref() != Some(&today.to_string()) {
        core.archive_old()?;
        core.entries_tidy()?;
        core.set_house_value("archived_on", &today.to_string())?;
    }
    // Cheap while nothing is due, and a new rule shows its work soon.
    core.rules_timed(&today.to_string())?;
    post.deliver(core)?;
    // On Tuesday for a server that was off on Monday; later it is old news.
    if matches!(now.weekday(), jiff::civil::Weekday::Monday | jiff::civil::Weekday::Tuesday) && now.hour() >= MORNING {
        post.weekly(core, now)?;
    }
    let wanted = core.backup_wanted()?;
    let tonight = set.keep > 0 && now.hour() >= NIGHT && core.house_value("backup_tried")?.as_deref() != Some(&today.to_string());
    if wanted || tonight {
        core.set_house_value("backup_tried", &today.to_string())?;
        backup::with_state(core, set, now, wanted)?;
    } else if core.house_value("backup")?.is_none() {
        backup::state(core, set, None, false)?;
    }
    Ok(())
}
