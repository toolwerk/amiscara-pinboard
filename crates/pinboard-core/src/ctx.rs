//! One operation in progress: the caller, the transaction and the rows it
//! changes. Every handler calls [`Ctx::touch`] before it writes a row, so
//! history and undo work the same for all operations.

use std::cell::RefCell;
use std::collections::BTreeSet;

use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{Connection, OptionalExtension, Transaction, params, params_from_iter};
use serde_json::{Map, Value, json};

use crate::auth::Principal;
use crate::error::{CoreError, Result};
use crate::util;
use crate::vault::Vault;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Read,
    Comment,
    Edit,
    Manage,
}

impl Role {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "read" => Some(Self::Read),
            "comment" => Some(Self::Comment),
            "edit" => Some(Self::Edit),
            "manage" => Some(Self::Manage),
            _ => None,
        }
    }
}

struct Touch {
    table: &'static str,
    id: Sql,
    before: Option<Value>,
}

struct Change {
    board: String,
    note: Option<i64>,
    summary: String,
    undoable: bool,
}

pub struct Ctx<'a> {
    pub tx: &'a Transaction<'a>,
    pub who: &'a Principal,
    pub(crate) op: &'static str,
    touched: RefCell<Vec<Touch>>,
    change: RefCell<Option<Change>>,
    /// Boards that look different after this operation.
    pub(crate) moved: RefCell<Vec<String>>,
    pub(crate) event: RefCell<Option<Event>>,
    pub(crate) vault: Option<&'a Vault>,
    pub(crate) hook_hosts: Vec<String>,
    pub(crate) second_required: bool,
    pub(crate) ask: std::cell::Cell<bool>,
    pub(crate) notified: RefCell<BTreeSet<String>>,
    /// Who has really done it, when an account only passes it on
    pub(crate) guest: RefCell<Option<String>>,
}

/// A change that has happened, for everybody who watches.
#[derive(Debug, Clone, Default)]
pub struct Event {
    /// The board of the change and all others that show it.
    pub boards: Vec<String>,
    pub board: String,
    pub note: Option<i64>,
    pub account: String,
    pub name: String,
    pub kind: String,
    pub channel: &'static str,
    pub summary: String,
    /// Other services are to be asked now, not only told
    pub ask: bool,
    /// Accounts with a new notification
    pub notify: Vec<String>,
}

/// Counters that must not stop or be part of an undo.
/// And what the comparison with other services writes.
const NOT_COMPARED: [&str; 16] = ["ai", "twin", "done_at", "column_since", "sent", "comments_since", "comments_seen", "version", "updated_at", "remote_id", "url", "etag", "local", "remote", "state", "error"];

/// Boards that look different without a line in the history, such as after
/// something was created in another service.
pub(crate) fn nudge(conn: &Connection, boards: &[String]) -> Result<Event> {
    for b in boards {
        conn.execute("UPDATE boards SET version = version + 1 WHERE id = ?1", [b])?;
    }
    Ok(Event { boards: boards.to_vec(), board: boards.first().cloned().unwrap_or_default(), channel: "sync", ..Event::default() })
}

impl<'a> Ctx<'a> {
    pub fn new(tx: &'a Transaction<'a>, who: &'a Principal, op: &'static str) -> Self {
        Self { tx, who, op, touched: RefCell::default(), change: RefCell::default(), moved: RefCell::default(), event: RefCell::default(), vault: None, hook_hosts: Vec::new(), second_required: false, ask: std::cell::Cell::new(false), notified: RefCell::default(), guest: RefCell::default() }
    }

    /// The role on a board that exists; without one the board is unknown.
    pub fn role(&self, board: &str) -> Result<Role> {
        let role: Option<String> = self
            .tx
            .query_row(
                "SELECT m.role FROM access m JOIN boards b ON b.id = m.board_id
                 WHERE m.board_id = ?1 AND m.account_id = ?2 AND b.deleted_at IS NULL",
                params![board, self.who.id],
                |r| r.get(0),
            )
            .optional()?;
        role.as_deref()
            .and_then(Role::parse)
            .ok_or_else(|| CoreError::NotFound("Dieses Board gibt es nicht.".into()))
    }

    pub fn need(&self, board: &str, role: Role) -> Result<()> {
        if self.role(board)? >= role { Ok(()) } else { Err(CoreError::Forbidden) }
    }

    pub(crate) fn row(&self, table: &str, id: &Sql) -> Result<Option<Value>> {
        // The table names are constants of this crate.
        let mut stmt = self.tx.prepare(&format!("SELECT * FROM {table} WHERE id = ?1"))?;
        let names: Vec<String> = stmt.column_names().map(str::to_owned).collect();
        Ok(stmt
            .query_row([id], |r| {
                let mut map = Map::new();
                for (i, name) in names.iter().enumerate() {
                    let value = match r.get_ref(i)? {
                        ValueRef::Null => Value::Null,
                        ValueRef::Integer(n) => json!(n),
                        ValueRef::Real(f) => json!(f),
                        ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
                        ValueRef::Blob(_) => Value::Null,
                    };
                    map.insert(name.clone(), value);
                }
                Ok(Value::Object(map))
            })
            .optional()?)
    }

    /// Remembers a row as it is now. Call before every write.
    pub fn touch(&self, table: &'static str, id: impl Into<Sql>) -> Result<()> {
        let id = id.into();
        let known = self.touched.borrow().iter().any(|t| t.table == table && t.id == id);
        if !known {
            let before = self.row(table, &id)?;
            self.touched.borrow_mut().push(Touch { table, id, before });
        }
        Ok(())
    }

    /// Forgets the rows of other tables, when one of them stands for all.
    pub(crate) fn remember_only(&self, table: &str) {
        self.touched.borrow_mut().retain(|t| t.table == table);
    }

    /// A row that this operation has just created.
    pub fn created(&self, table: &'static str, id: impl Into<Sql>) {
        self.touched.borrow_mut().push(Touch { table, id: id.into(), before: None });
    }

    pub(crate) fn nudge(&self, boards: &[String]) -> Result<()> {
        *self.event.borrow_mut() = Some(nudge(self.tx, boards)?);
        Ok(())
    }

    /// Starts the comparison with other services now.
    pub(crate) fn wake(&self) {
        *self.event.borrow_mut() = Some(Event { account: self.who.id.clone(), name: self.who.name.clone(), kind: self.who.kind.clone(), channel: "wake", ask: true, ..Event::default() });
    }

    /// Tells only the accounts in `notified`, without a change of a board.
    pub(crate) fn quietly(&self) {
        *self.event.borrow_mut() = Some(Event { channel: "house", notify: self.notified.take().into_iter().collect(), ..Event::default() });
    }

    pub(crate) fn actor(&self) -> String {
        self.guest.borrow().clone().unwrap_or_else(|| self.who.name.clone())
    }

    /// Reads the lists of connections again, without a whole comparison.
    pub(crate) fn look(&self) {
        *self.event.borrow_mut() = Some(Event { account: self.who.id.clone(), name: self.who.name.clone(), kind: self.who.kind.clone(), channel: "look", ask: false, ..Event::default() });
    }

    pub(crate) fn vault(&self) -> Result<&Vault> {
        self.vault.ok_or_else(|| CoreError::Internal("no key here".into()))
    }

    /// The line in the history.
    pub fn change(&self, board: &str, note: Option<i64>, summary: impl Into<String>) {
        self.set(board, note, summary.into(), true);
    }

    /// A change that cannot be taken back with undo (rights, undo itself).
    pub fn change_final(&self, board: &str, note: Option<i64>, summary: impl Into<String>) {
        self.set(board, note, summary.into(), false);
    }

    fn set(&self, board: &str, note: Option<i64>, summary: String, undoable: bool) {
        *self.change.borrow_mut() = Some(Change { board: board.to_owned(), note, summary, undoable });
    }

    pub(crate) fn write_change(&self) -> Result<()> {
        let Some(mut change) = self.change.borrow_mut().take() else { return Ok(()) };
        let notes: Vec<(i64, Option<Value>)> = self
            .touched
            .borrow()
            .iter()
            .filter_map(|t| match t.id {
                Sql::Integer(id) if t.table == "notes" => Some((id, t.before.clone())),
                _ => None,
            })
            .collect();
        let more = crate::ops::rules::follow(self, self.op, &notes)?;
        if !more.is_empty() {
            change.summary += &format!(". Regel: {}", more.join(", "));
        }
        // The other places of these notes follow, and the rules over there.
        let known = self.touched.borrow().len();
        let mut places = crate::ops::twins::spread(self, &notes)?;
        for p in &places {
            if self.role(&p.board).is_ok_and(|r| r >= Role::Edit) {
                crate::ops::rules::follow(self, self.op, &[(p.note, Some(p.before.clone()))])?;
            }
        }
        if !places.is_empty() {
            let again: Vec<(i64, Option<Value>)> = places.iter().map(|p| (p.note, Some(p.before.clone()))).collect();
            crate::ops::twins::spread(self, &again)?;
        }
        // A step back here brings them back in the same way.
        self.touched.borrow_mut().truncate(known);
        let mut rows = Vec::new();
        for t in self.touched.borrow().iter() {
            let id = match &t.id {
                Sql::Integer(n) => json!(n),
                Sql::Text(s) => json!(s),
                _ => Value::Null,
            };
            rows.push(json!({"table": t.table, "id": id, "before": t.before, "after": self.row(t.table, &t.id)?}));
        }
        self.tx.execute(
            "INSERT INTO changes (board_id, note_id, account_id, channel, op, summary, rows, undoable, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![change.board, change.note, self.who.id, self.who.channel.as_str(), self.op, change.summary,
                    json!(rows).to_string(), change.undoable, util::now()],
        )?;
        let told = crate::ops::hooks::Told { id: self.tx.last_insert_rowid(), board: &change.board, op: self.op, summary: &change.summary };
        crate::ops::hooks::note_down(self, &told, &rows)?;
        // The board and the boards that show its progress on a note.
        let mut stmt = self.tx.prepare(
            "UPDATE boards SET version = version + 1 WHERE id = ?1
             OR id IN (SELECT board_id FROM notes WHERE child_board_id = ?1 AND deleted_at IS NULL) RETURNING id",
        )?;
        let mut boards: Vec<String> = stmt.query_map([&change.board], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        if ["comment_", "file_", "image_"].iter().any(|o| self.op.starts_with(o)) && let Some(note) = change.note {
            for (note, board) in crate::ops::twins::boards_of(self, note)? {
                places.push(crate::ops::twins::Spread { note, board, before: Value::Null });
            }
        }
        let text = format!("{}, auf einem anderen Board", change.summary);
        for p in places.iter().filter(|p| p.board != change.board) {
            self.tx.execute("INSERT INTO changes (board_id, note_id, account_id, channel, op, summary, rows, undoable, created_at) VALUES (?1,?2,?3,?4,?5,?6,'[]',0,?7)",
                params![p.board, p.note, self.who.id, self.who.channel.as_str(), self.op, text, util::now()])?;
            if !p.before.is_null() {
                let told = crate::ops::hooks::Told { id: self.tx.last_insert_rowid(), board: &p.board, op: self.op, summary: &text };
                crate::ops::hooks::note_down(self, &told, &[json!({"table": "notes", "id": p.note, "before": p.before, "after": self.row("notes", &Sql::Integer(p.note))?})])?;
            }
            self.tx.execute("UPDATE boards SET version = version + 1 WHERE id = ?1", [&p.board])?;
            boards.push(p.board.clone());
        }
        boards.append(&mut self.moved.borrow_mut());
        boards.sort();
        boards.dedup();
        *self.event.borrow_mut() = Some(Event {
            boards,
            board: change.board,
            note: change.note,
            account: self.who.id.clone(),
            name: self.who.name.clone(),
            kind: self.who.kind.clone(),
            channel: self.who.channel.as_str(),
            summary: change.summary,
            ask: self.ask.get(),
            notify: self.notified.take().into_iter().collect(),
        });
        Ok(())
    }

    /// Puts the rows of a change back. Refuses when one of them has changed
    /// since, so nobody loses newer work.
    pub fn restore(&self, rows: &Value) -> Result<()> {
        let empty = Vec::new();
        let rows = rows.as_array().unwrap_or(&empty);
        let same = |a: &Value, b: &Value| -> bool {
            let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else { return a == b };
            a.iter().filter(|(k, _)| !NOT_COMPARED.contains(&k.as_str())).all(|(k, v)| b.get(k) == Some(v))
        };
        let parsed: Vec<(&'static str, Sql, &Value)> = rows
            .iter()
            .filter_map(|r| {
                let table = ["boards", "columns", "notes", "links", "comments", "arrows", "areas", "files", "polls", "rules", "entries", "strokes", "fields"].into_iter().find(|t| r["table"] == *t)?;
                let id = match &r["id"] {
                    Value::Number(n) => Sql::Integer(n.as_i64()?),
                    Value::String(s) => Sql::Text(s.clone()),
                    _ => return None,
                };
                Some((table, id, r))
            })
            .collect();
        for (table, id, r) in &parsed {
            let now = self.row(table, id)?.unwrap_or(Value::Null);
            // What is already as it was before needs nothing more.
            if !same(&r["after"], &now) && !same(&r["before"], &now) {
                return Err(CoreError::Conflict(
                    "Das lässt sich nicht mehr zurücknehmen, weil es danach noch einmal geändert wurde.".into(),
                ));
            }
        }
        for (table, id, r) in parsed {
            self.touch(table, id.clone())?;
            let Some(before) = r["before"].as_object() else {
                self.tx.execute(&format!("UPDATE {table} SET deleted_at = ?2 WHERE id = ?1"), params![id, util::now()])?;
                continue;
            };
            let fields: Vec<(&String, &Value)> =
                before.iter().filter(|(k, _)| *k != "id" && !NOT_COMPARED.contains(&k.as_str())).collect();
            // Names come from the schema: they were read from the table itself.
            let sets: Vec<String> = fields.iter().enumerate().map(|(i, (k, _))| format!("{k} = ?{}", i + 2)).collect();
            let mut values = vec![id];
            for (_, v) in fields {
                values.push(match v {
                    Value::Number(n) => n.as_i64().map(Sql::Integer).or(n.as_f64().map(Sql::Real)).unwrap_or(Sql::Null),
                    Value::String(s) => Sql::Text(s.clone()),
                    _ => Sql::Null,
                });
            }
            self.tx.execute(&format!("UPDATE {table} SET {} WHERE id = ?1", sets.join(", ")), params_from_iter(values))?;
        }
        Ok(())
    }
}
