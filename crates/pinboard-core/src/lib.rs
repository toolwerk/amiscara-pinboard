//! Core of Amiscara Pinboard: data, rules and rights.
//!
//! Web, REST, command line and MCP are thin adapters. They all call
//! [`Core::execute`] with an entry of [`ops::OPS`]; there is no second way
//! to change a board. That is why everything the mouse can do is possible
//! on the command line and over MCP as well.

pub mod auth;
pub mod ctx;
pub mod error;
pub mod icons;
pub mod ops;
pub mod passkey;
pub mod post;
pub mod sync;
pub mod util;
mod vault;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::Connection;
use serde_json::Value;

pub use auth::{Channel, Principal};
use ctx::Ctx;
pub use ctx::{Event, Role};
use error::{CoreError, Result};
use ops::OpSpec;
use vault::Vault;

const SCHEMA_VERSION: i64 = 14;

pub struct Core {
    conn: Mutex<Connection>,
    failures: Mutex<HashMap<String, (u32, i64)>>,
    watchers: Mutex<Vec<Watcher>>,
    pub(crate) vault: Vault,
    pub(crate) challenges: passkey::Challenges,
}

type Watcher = Box<dyn Fn(&Event) + Send>;

impl Core {
    /// Opens the database file and brings the schema up to date.
    pub fn open(path: &Path) -> Result<Self> {
        Self::with(Connection::open(path)?, Vault::open(&path.with_extension("key"))?)
    }

    /// A database in memory, for tests.
    pub fn in_memory() -> Result<Self> {
        Self::with(Connection::open_in_memory()?, Vault::random()?)
    }

    fn with(mut conn: Connection, vault: Vault) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(CoreError::Internal(format!(
                "database has schema {version}, this version knows {SCHEMA_VERSION}"
            )));
        }
        // Each step runs once, in order. A released step never changes.
        for (step, sql) in [(1, include_str!("schema.sql")), (2, include_str!("schema-2.sql")), (3, include_str!("schema-3.sql")),
            (4, include_str!("schema-4.sql")), (5, include_str!("schema-5.sql")), (6, include_str!("schema-6.sql")), (7, include_str!("schema-7.sql")), (8, include_str!("schema-8.sql")), (9, include_str!("schema-9.sql")),
            (10, include_str!("schema-10.sql")), (11, include_str!("schema-11.sql")), (12, include_str!("schema-12.sql")), (13, include_str!("schema-13.sql")), (14, include_str!("schema-14.sql"))] {
            if version < step {
                let tx = conn.transaction()?;
                tx.execute_batch(sql)?;
                tx.pragma_update(None, "user_version", step)?;
                tx.commit()?;
            }
        }
        Ok(Self {
            conn: Mutex::new(conn),
            failures: Mutex::default(),
            watchers: Mutex::default(),
            vault,
            challenges: passkey::Challenges::new()?,
        })
    }

    pub(crate) fn db(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers when the database can be read.
    pub fn health(&self) -> Result<()> {
        self.db().query_row("SELECT 1", [], |_| Ok(()))?;
        Ok(())
    }

    /// Runs one operation in one transaction and writes the history.
    pub fn execute(&self, who: &Principal, name: &str, args: Value) -> Result<Value> {
        let spec: &OpSpec = ops::find(name)
            .filter(|s| who.channel != Channel::Mcp || !s.secret)
            .ok_or_else(|| CoreError::NotFound(format!("Den Vorgang „{name}“ gibt es nicht.")))?;
        self.run(who, spec.name, |ctx| (spec.run)(ctx, args))
    }

    /// The same for what does not fit into JSON.
    pub(crate) fn run(&self, who: &Principal, name: &'static str, run: impl FnOnce(&Ctx) -> Result<Value>) -> Result<Value> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let (out, event) = {
            let mut ctx = Ctx::new(&tx, who, name);
            ctx.vault = Some(&self.vault);
            let out = run(&ctx)?;
            ctx.write_change()?;
            (out, ctx.event.take())
        };
        tx.commit()?;
        drop(conn);
        self.tell(event);
        Ok(out)
    }

    /// Calls `watcher` after every change. It must not wait for anything.
    pub fn watch(&self, watcher: impl Fn(&Event) + Send + 'static) {
        self.watchers.lock().unwrap_or_else(PoisonError::into_inner).push(Box::new(watcher));
    }

    pub(crate) fn tell(&self, event: Option<Event>) {
        if let Some(event) = event {
            for w in self.watchers.lock().unwrap_or_else(PoisonError::into_inner).iter() {
                w(&event);
            }
        }
    }

    /// Whether the account may see the board.
    pub fn may_read(&self, who: &Principal, board: &str) -> bool {
        let mut conn = self.db();
        conn.transaction().is_ok_and(|tx| Ctx::new(&tx, who, "may_read").role(board).is_ok())
    }

    /// A board and the boards below it as files, and a name for the whole.
    pub fn export(&self, who: &Principal, board: &str) -> Result<ops::house::Export> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        ops::house::files(&Ctx::new(&tx, who, "export"), board)
    }

    /// An image, for accounts that may read its board.
    pub fn image(&self, who: &Principal, id: &str) -> Result<(String, Vec<u8>)> {
        let mut conn = self.db();
        let tx = conn.transaction()?;
        let ctx = Ctx::new(&tx, who, "image");
        ops::notes::image(&ctx, id)
    }
}
