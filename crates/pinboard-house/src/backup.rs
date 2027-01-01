//! Copies of the database, made while the server goes on working.

use std::path::{Path, PathBuf};

use jiff::Zoned;
use pinboard_core::{Core, post::copy_database};
use serde_json::{Value, json};

use crate::Settings;

const START: &str = "pinboard-";
const END: &str = ".sqlite";

/// Backups in the folder, the newest first. Only files with our name.
fn files(folder: &Path) -> Vec<(String, PathBuf, u64)> {
    let mut all: Vec<_> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let middle = name.strip_prefix(START)?.strip_suffix(END)?;
            let ours = middle.len() == 17 && middle.chars().all(|c| c.is_ascii_digit() || c == '-');
            ours.then(|| (name.clone(), f.path(), f.metadata().map(|m| m.len()).unwrap_or(0)))
        })
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0));
    all
}

/// Makes one backup and removes those that are too many.
pub fn run(database: &Path, folder: &Path, keep: usize, now: &Zoned) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("Der Ordner {} lässt sich nicht anlegen: {e}", folder.display()))?;
    let file = folder.join(format!("{START}{}{END}", now.strftime("%Y-%m-%d-%H%M%S")));
    copy_database(database, &file).map_err(|e| {
        tracing::error!(error = %e, "backup failed");
        "Die Sicherung ist nicht gelungen. Ist noch Platz, und darf der Server in den Ordner schreiben?".to_owned()
    })?;
    for (_, old, _) in files(folder).into_iter().skip(keep.max(1)) {
        if let Err(e) = std::fs::remove_file(&old) {
            tracing::warn!(file = %old.display(), error = %e, "an old backup could not be removed");
        }
    }
    Ok(file)
}

/// Writes down what the settings show.
pub fn state(core: &Core, set: &Settings, error: Option<&str>, done: bool) -> pinboard_core::error::Result<()> {
    let list: Vec<Value> = files(&set.backups).into_iter().map(|(name, _, size)| json!({"name": name, "size": size})).collect();
    core.backup_state(&json!({"on": set.keep > 0, "keep": set.keep, "folder": set.backups.display().to_string(), "files": list, "error": error}), done)
}

pub fn with_state(core: &Core, set: &Settings, now: &Zoned, wanted: bool) -> pinboard_core::error::Result<()> {
    let keep = if set.keep == 0 { usize::MAX } else { set.keep };
    let outcome = run(&set.database, &set.backups, keep, now);
    if let Ok(file) = &outcome {
        tracing::info!(file = %file.display(), "backup made");
    }
    state(core, set, outcome.err().as_deref(), wanted)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_backup_can_be_opened_and_old_ones_go() {
        let dir = std::env::temp_dir().join(format!("pinboard-{}", pinboard_core::util::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (db, folder) = (dir.join("pinboard.sqlite"), dir.join("s"));
        let core = Core::open(&db).unwrap();
        let me = core.setup("Frank", "f@example.org", "ein-langes-passwort").unwrap();
        core.execute(&me, "board_create", json!({"title": "P"})).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("pinboard-meins.sqlite"), "x").unwrap();
        for day in 1..=4 {
            let now: Zoned = format!("2027-01-0{day}T03:00:00+01:00[Europe/Berlin]").parse().unwrap();
            run(&db, &folder, 2, &now).unwrap();
        }
        let names: Vec<String> = files(&folder).into_iter().map(|f| f.0).collect();
        assert_eq!(names, ["pinboard-2027-01-04-030000.sqlite", "pinboard-2027-01-03-030000.sqlite"]);
        assert!(folder.join("pinboard-meins.sqlite").exists(), "foreign files stay");
        let copy = Core::open(&folder.join(&names[0])).unwrap();
        let me = copy.session(&copy.login("f@example.org", "ein-langes-passwort").unwrap()).unwrap();
        assert!(copy.execute(&me, "board_get", json!({"board": "P"})).is_ok());
        assert!(run(&dir.join("fehlt.sqlite"), &folder, 2, &Zoned::now()).is_err());
        assert_eq!(files(&folder).len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
