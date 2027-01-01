//! Rules of a board: „Kommt ein Zettel in ‚In Arbeit‘, wird zuständig, wer
//! ihn bewegt“. They run at the end of every operation, in its transaction,
//! so a change and what follows from it are one line in the history and one
//! step back.

use std::collections::HashMap;

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::Duration;

use super::{accounts, boards, many, notes, talk};
use crate::Channel;
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::util;

const MAX_RULES: i64 = 30;
/// These put notes where they have been or bring them in from elsewhere.
/// Nothing has happened to them that a rule would answer.
const SILENT: [&str; 5] = ["undo", "board_import", "board_copy", "board_restore", "board_delete"];
/// Whoever makes the change, and nobody.
const ACTOR: &str = "actor";
const NOBODY: &str = "none";

#[derive(Deserialize, Serialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum When {
    /// Ein Zettel ist neu auf dem Board, auch von einem anderen verschoben
    Created,
    /// Ein Zettel kommt in die Spalte column
    Column,
    /// Ein Zettel wird erledigt
    Done,
    /// Ein Zettel bekommt das Schlagwort tag
    Tag,
}

impl When {
    fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Column => "column",
            Self::Done => "done",
            Self::Tag => "tag",
        }
    }
}

#[derive(Deserialize, JsonSchema, Clone)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Wann sie gilt
    pub when: When,
    /// Bei column: Id oder Titel der Spalte
    pub column: Option<String>,
    /// Bei tag: das Schlagwort
    pub tag: Option<String>,
    #[serde(default)]
    pub then: Then,
}

/// Was dann geschieht, mindestens eines davon
#[derive(Deserialize, Serialize, JsonSchema, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Then {
    /// Wer zuständig wird: Id, Name oder E-Mail-Adresse, „actor“ für die Person, die die Änderung macht, „none“ für niemanden
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assign: Option<String>,
    /// yellow, pink, green, blue oder white
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub add_tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub remove_tags: Vec<String>,
    /// Fällig in so vielen Tagen, 0 ist heute
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_in: Option<i64>,
    /// Id oder Titel der Spalte, in die der Zettel wandert
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    /// Auch ersetzen, wenn schon jemand zuständig ist oder ein Datum dransteht
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub overwrite: bool,
}

impl Then {
    fn is_empty(&self) -> bool {
        Self { overwrite: false, ..self.clone() } == Self::default()
    }
}

fn column(ctx: &Ctx, board: &str, name: &str) -> Result<String> {
    Ok(notes::find_column(ctx, board, name.trim())?.0)
}

/// Checks a rule and puts ids for names, so that it survives new names.
fn clean(ctx: &Ctx, board: &str, r: Rule) -> Result<Rule> {
    let need = |v: Option<String>, text: &str| v.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()).ok_or_else(|| CoreError::Invalid(text.into()));
    let (at, tag) = match r.when {
        When::Column => (Some(column(ctx, board, &need(r.column, "Nenne die Spalte.")?)?), None),
        When::Tag => (None, many::clean(ctx, board, &[need(r.tag, "Nenne das Schlagwort.")?])?.pop()),
        _ => (None, None),
    };
    let mut then = r.then;
    if let Some(who) = then.assign.as_deref().map(str::trim).filter(|w| ![ACTOR, NOBODY].contains(w)) {
        if who.is_empty() {
            return Err(CoreError::Invalid("Nenne, wer zuständig wird.".into()));
        }
        then.assign = Some(talk::candidate(ctx, board, who)?);
    }
    if let Some(c) = &then.color {
        notes::check_color(c)?;
    }
    then.add_tags = many::clean(ctx, board, &then.add_tags)?;
    then.remove_tags = many::clean(ctx, board, &then.remove_tags)?;
    if then.due_in.is_some_and(|d| !(0..=3650).contains(&d)) {
        return Err(CoreError::Invalid("Fällig in 0 bis 3650 Tagen.".into()));
    }
    if let Some(c) = &then.column {
        let to = column(ctx, board, c)?;
        if at.as_ref() == Some(&to) {
            return Err(CoreError::Invalid("Dort liegt der Zettel dann schon.".into()));
        }
        if r.when == When::Done && boards::done_column(ctx.tx, board)?.is_some_and(|d| d != to) {
            return Err(CoreError::Invalid("Dieses Board hat eine Spalte für Erledigtes. In einer anderen wäre der Zettel wieder offen.".into()));
        }
        then.column = Some(to);
    }
    if then.is_empty() {
        return Err(CoreError::Invalid("Nenne, was dann geschehen soll.".into()));
    }
    Ok(Rule { when: r.when, column: at, tag, then })
}

struct Row {
    id: String,
    rule: Rule,
    enabled: bool,
}

fn rows(ctx: &Ctx, board: &str) -> Result<Vec<Row>> {
    let mut stmt = ctx.tx.prepare("SELECT id, event, column_id, tag, actions, enabled FROM rules WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY created_at, id")?;
    let found = stmt.query_map([board], |r| {
        let (event, actions): (String, String) = (r.get(1)?, r.get(4)?);
        let (when, then) = (serde_json::from_value(json!(event)).ok(), serde_json::from_str(&actions).ok());
        let (id, column, tag, enabled) = (r.get(0)?, r.get(2)?, r.get(3)?, r.get(5)?);
        Ok(when.zip(then).map(|(when, then)| Row { id, rule: Rule { when, column, tag, then }, enabled }))
    })?;
    Ok(found.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().flatten().collect())
}

pub(super) fn count(ctx: &Ctx, board: &str) -> Result<i64> {
    Ok(ctx.tx.query_row("SELECT COUNT(*) FROM rules WHERE board_id = ?1 AND deleted_at IS NULL", [board], |r| r.get(0))?)
}

/// Title of a column that is there.
fn title(ctx: &Ctx, board: &str, id: &str) -> Result<Option<String>> {
    Ok(ctx.tx.query_row("SELECT title FROM columns WHERE id = ?1 AND board_id = ?2 AND deleted_at IS NULL", [id, board], |r| r.get(0)).optional()?)
}

fn person(ctx: &Ctx, board: &str, id: &str) -> Result<(String, bool)> {
    Ok(ctx
        .tx
        .query_row("SELECT name, disabled_at IS NULL AND EXISTS (SELECT 1 FROM access WHERE board_id = ?2 AND account_id = a.id) FROM accounts a WHERE id = ?1", [id, board], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .unwrap_or_else(|| ("?".into(), false)))
}

fn color_word(color: &str) -> &str {
    match color {
        "yellow" => "gelb",
        "pink" => "rosa",
        "green" => "grün",
        "blue" => "blau",
        _ => "weiß",
    }
}

/// A rule as a sentence, and what keeps it from working.
fn shown(ctx: &Ctx, board: &str, row: &Row) -> Result<Value> {
    let (r, mut wrong) = (&row.rule, Vec::new());
    let mut place = |id: &str| -> Result<(String, Value)> {
        let name = title(ctx, board, id)?;
        if name.is_none() {
            wrong.push("Eine Spalte fehlt.".to_owned());
        }
        Ok((name.as_ref().map_or("gelöschte Spalte".into(), |n| format!("„{n}“")), json!({"id": id, "title": name})))
    };
    let (mut at, mut to) = (Value::Null, Value::Null);
    let when = match r.when {
        When::Created => "Ein Zettel ist neu auf dem Board".into(),
        When::Done => "Ein Zettel wird erledigt".into(),
        When::Tag => format!("Ein Zettel bekommt #{}", r.tag.as_deref().unwrap_or_default()),
        When::Column => {
            let (text, v) = place(r.column.as_deref().unwrap_or_default())?;
            at = v;
            format!("Ein Zettel kommt in {text}")
        }
    };
    let mut then = Vec::new();
    if let Some(c) = &r.then.column {
        let (text, v) = place(c)?;
        to = v;
        then.push(format!("verschieben nach {text}"));
    }
    let mut who = Value::Null;
    match r.then.assign.as_deref() {
        Some(ACTOR) => then.push("zuständig wird, wer es tut".into()),
        Some(NOBODY) => then.push("niemand ist mehr zuständig".into()),
        Some(id) => {
            let (name, sees) = person(ctx, board, id)?;
            then.push(format!("zuständig wird {name}"));
            who = json!({"id": id, "name": name});
            if !sees {
                wrong.push(format!("{name} hat keinen Zugriff mehr."));
            }
        }
        None => {}
    }
    match r.then.due_in {
        Some(0) => then.push("fällig heute".into()),
        Some(1) => then.push("fällig morgen".into()),
        Some(n) => then.push(format!("fällig in {n} Tagen")),
        None => {}
    }
    if let Some(c) = &r.then.color {
        then.push(format!("Farbe {}", color_word(c)));
    }
    then.extend(r.then.add_tags.iter().map(|t| format!("#{t} dazu")));
    then.extend(r.then.remove_tags.iter().map(|t| format!("#{t} weg")));
    Ok(json!({"id": row.id, "enabled": row.enabled, "when": r.when, "column": at, "tag": r.tag, "then": r.then, "then_column": to, "account": who,
        "when_text": when, "then_text": then.join(", "), "problem": if wrong.is_empty() { Value::Null } else { json!(wrong.join(" ")) }}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoardArgs {
    /// Id oder genauer Titel
    pub board: String,
}

pub fn list(ctx: &Ctx, a: BoardArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    Ok(json!({"rules": rows(ctx, &board)?.iter().map(|r| shown(ctx, &board, r)).collect::<Result<Vec<_>>>()?}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    /// Id oder genauer Titel
    pub board: String,
    pub rule: Rule,
}

fn insert(ctx: &Ctx, board: &str, r: &Rule, enabled: bool) -> Result<String> {
    let id = util::new_id();
    ctx.tx.execute(
        "INSERT INTO rules (id, board_id, event, column_id, tag, actions, enabled, created_by, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![id, board, r.when.as_str(), r.column, r.tag, serde_json::to_string(&r.then)?, enabled, ctx.who.id, util::now()])?;
    ctx.created("rules", id.clone());
    Ok(id)
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    if count(ctx, &board)? >= MAX_RULES {
        return Err(CoreError::Invalid(format!("Ein Board hat höchstens {MAX_RULES} Regeln.")));
    }
    let rule = clean(ctx, &board, a.rule)?;
    let id = insert(ctx, &board, &rule, true)?;
    let out = shown(ctx, &board, &Row { id, rule, enabled: true })?;
    ctx.change(&board, None, format!("Regel angelegt: {}", sentence(&out)));
    Ok(out)
}

fn sentence(v: &Value) -> String {
    format!("{}: {}", v["when_text"].as_str().unwrap_or_default(), v["then_text"].as_str().unwrap_or_default())
}

fn find(ctx: &Ctx, id: &str) -> Result<(String, Row)> {
    let missing = || CoreError::NotFound("Diese Regel gibt es nicht.".into());
    let board: String = ctx.tx.query_row("SELECT board_id FROM rules WHERE id = ?1 AND deleted_at IS NULL", [id], |r| r.get(0)).optional()?.ok_or_else(missing)?;
    ctx.role(&board).map_err(|_| missing())?;
    ctx.need(&board, Role::Edit)?;
    let row = rows(ctx, &board)?.into_iter().find(|r| r.id == id).ok_or_else(missing)?;
    Ok((board, row))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateArgs {
    /// Id aus rule_list
    pub id: String,
    /// false hält sie an
    pub enabled: Option<bool>,
    /// Ersetzt die ganze Regel
    pub rule: Option<Rule>,
}

pub fn update(ctx: &Ctx, a: UpdateArgs) -> Result<Value> {
    let (board, mut row) = find(ctx, &a.id)?;
    ctx.touch("rules", a.id.clone())?;
    let mut word = "geändert";
    if let Some(on) = a.enabled.filter(|on| *on != row.enabled) {
        ctx.tx.execute("UPDATE rules SET enabled = ?2 WHERE id = ?1", params![a.id, on])?;
        row.enabled = on;
        word = if on { "eingeschaltet" } else { "angehalten" };
    } else if a.rule.is_none() {
        return shown(ctx, &board, &row);
    }
    if let Some(r) = a.rule {
        let r = clean(ctx, &board, r)?;
        ctx.tx.execute("UPDATE rules SET event = ?2, column_id = ?3, tag = ?4, actions = ?5 WHERE id = ?1", params![a.id, r.when.as_str(), r.column, r.tag, serde_json::to_string(&r.then)?])?;
        row.rule = r;
        word = "geändert";
    }
    let out = shown(ctx, &board, &row)?;
    ctx.change(&board, None, format!("Regel {word}: {}", sentence(&out)));
    Ok(out)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RuleArgs {
    /// Id aus rule_list
    pub id: String,
}

pub fn delete(ctx: &Ctx, a: RuleArgs) -> Result<Value> {
    let (board, row) = find(ctx, &a.id)?;
    ctx.touch("rules", a.id.clone())?;
    ctx.tx.execute("UPDATE rules SET deleted_at = ?2 WHERE id = ?1", params![a.id, util::now()])?;
    ctx.change(&board, None, format!("Regel gelöscht: {}", sentence(&shown(ctx, &board, &row)?)));
    Ok(json!({"ok": true}))
}

// ---- what follows from a change

/// Runs the rules for the notes an operation has touched, each with how it
/// was before (None: it is new). Gives words for the history. What a rule
/// does sets off no other rule, so there are no circles.
pub(crate) fn follow(ctx: &Ctx, op: &str, touched: &[(i64, Option<Value>)]) -> Result<Vec<&'static str>> {
    let mut said = Vec::new();
    if SILENT.contains(&op) {
        return Ok(said);
    }
    let mut known: HashMap<String, Vec<Row>> = HashMap::new();
    for (note, before) in touched {
        let now: Option<(String, Option<String>, bool)> = ctx
            .tx
            .query_row("SELECT board_id, column_id, done FROM notes WHERE id = ?1 AND deleted_at IS NULL AND archived_at IS NULL", [note], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?;
        let Some((board, at, done)) = now else { continue };
        if !known.contains_key(&board) {
            known.insert(board.clone(), rows(ctx, &board)?.into_iter().filter(|r| r.enabled).collect());
        }
        let Some(rules) = known.get(&board).filter(|r| !r.is_empty()) else { continue };
        let was = before.as_ref().filter(|b| b["board_id"] == board.as_str());
        let low = |tags: &[String]| tags.iter().map(|t| t.to_lowercase()).collect::<Vec<_>>();
        let tags = low(&many::tags_of(ctx, *note)?);
        let old_tags: Vec<String> = was.and_then(|b| serde_json::from_str(b["tags"].as_str()?).ok()).unwrap_or_default();
        let old_tags = low(&old_tags);
        // Decided before the first one changes anything.
        let due: Vec<&Row> = rules
            .iter()
            .filter(|r| match r.rule.when {
                When::Created => was.is_none(),
                When::Column => at.is_some() && at == r.rule.column && was.is_none_or(|b| b["column_id"].as_str() != at.as_deref()),
                When::Done => done && before.as_ref().is_some_and(|b| b["done"] == 0),
                When::Tag => r.rule.tag.as_ref().is_some_and(|t| tags.contains(&t.to_lowercase()) && !old_tags.contains(&t.to_lowercase())),
            })
            .collect();
        for r in due {
            for word in apply(ctx, &board, *note, &r.rule.then)? {
                if !said.contains(&word) {
                    said.push(word);
                }
            }
        }
    }
    Ok(said)
}

/// What is not possible any more, such as a column that is gone, is left
/// out: a rule must never be in the way of a change.
fn apply(ctx: &Ctx, board: &str, note: i64, then: &Then) -> Result<Vec<&'static str>> {
    let mut said = Vec::new();
    ctx.touch("notes", note)?;
    if let Some(to) = &then.column
        && title(ctx, board, to)?.is_some()
        && boards::arrangement(ctx.tx, board)? != "free" {
            let (at, was): (Option<String>, bool) = ctx.tx.query_row("SELECT column_id, done FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?)))?;
            // Never opens again what has just been finished.
            let opens = was && boards::done_column(ctx.tx, board)?.is_some_and(|d| d != *to);
            if at.as_ref() != Some(to) && !opens {
                notes::to_column(ctx, board, note, to, None)?;
                many::finished(ctx, note, was)?;
                said.push("Spalte");
            }
        }
    let (due, assignee): (Option<String>, Option<String>) = ctx.tx.query_row("SELECT due, assignee_id FROM notes WHERE id = ?1", [note], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let who = match then.assign.as_deref() {
        // The comparison with other services acts for somebody who has not
        // touched the note.
        Some(ACTOR) if matches!(ctx.who.channel, Channel::Nextcloud | Channel::Github | Channel::Auto) => None,
        Some(ACTOR) => Some(ctx.who.id.clone()),
        Some(NOBODY) => Some(String::new()),
        Some(id) => person(ctx, board, id)?.1.then(|| id.to_owned()),
        None => None,
    };
    if let Some(who) = who.filter(|w| w.is_empty() || then.overwrite || assignee.is_none())
        && talk::assign(ctx, board, note, &who)? {
            said.push("Zuständig");
        }
    if let Some(days) = then.due_in.filter(|_| then.overwrite || due.is_none()) {
        let day = many::iso(many::date(&util::now()[..10])? + Duration::days(days));
        if due.as_deref() != Some(day.as_str()) {
            ctx.tx.execute("UPDATE notes SET due = ?2 WHERE id = ?1", params![note, day])?;
            many::due_changed(ctx, note)?;
            said.push("Fälligkeit");
        }
    }
    if let Some(c) = &then.color
        && ctx.tx.execute("UPDATE notes SET color = ?2 WHERE id = ?1 AND color <> ?2", params![note, c])? > 0 {
            said.push("Farbe");
        }
    if !then.add_tags.is_empty() || !then.remove_tags.is_empty() {
        let old = many::tags_of(ctx, note)?;
        let has = |all: &[String], t: &str| all.iter().any(|o| o.to_lowercase() == t.to_lowercase());
        let mut new: Vec<String> = old.iter().filter(|t| !has(&then.remove_tags, t)).cloned().collect();
        for t in &then.add_tags {
            if !has(&new, t) && new.len() < 20 {
                new.push(t.clone());
            }
        }
        if new != old {
            many::set_tags(ctx, board, note, &new)?;
            said.push("Schlagworte");
        }
    }
    Ok(said)
}

// ---- taking them along

/// For a copy of a board: the same rules for its own columns.
pub(super) fn copy(ctx: &Ctx, from: &str, to: &str, columns: &HashMap<String, String>) -> Result<()> {
    for mut row in rows(ctx, from)? {
        row.rule.column = row.rule.column.and_then(|c| columns.get(&c).cloned());
        row.rule.then.column = row.rule.then.column.and_then(|c| columns.get(&c).cloned());
        // Who may not see the copy is not put in charge there.
        if let Some(id) = row.rule.then.assign.clone().filter(|a| ![ACTOR, NOBODY].contains(&a.as_str()))
            && !person(ctx, to, &id)?.1 {
                row.rule.then.assign = None;
            }
        if row.rule.then.is_empty() || (row.rule.when == When::Column && row.rule.column.is_none()) {
            continue;
        }
        insert(ctx, to, &row.rule, row.enabled)?;
    }
    Ok(())
}

/// For the export: people by their names, as with the notes.
pub(super) fn plain(ctx: &Ctx, board: &str) -> Result<Vec<Value>> {
    rows(ctx, board)?
        .into_iter()
        .map(|mut r| {
            if let Some(id) = r.rule.then.assign.clone().filter(|a| ![ACTOR, NOBODY].contains(&a.as_str())) {
                r.rule.then.assign = Some(person(ctx, board, &id)?.0);
            }
            Ok(json!({"enabled": r.enabled, "when": r.rule.when, "column": r.rule.column, "tag": r.rule.tag, "then": r.rule.then}))
        })
        .collect()
}

/// From an export. What does not fit here is left out.
pub(super) fn bring(ctx: &Ctx, board: &str, v: &Value, columns: &HashMap<&str, String>) -> Result<bool> {
    let here = |c: &Value| c.as_str().and_then(|c| columns.get(c)).cloned();
    let (Ok(when), Ok(mut then)) = (serde_json::from_value::<When>(v["when"].clone()), serde_json::from_value::<Then>(v["then"].clone())) else { return Ok(false) };
    then.column = here(&v["then"]["column"]);
    if let Some(name) = then.assign.clone().filter(|a| ![ACTOR, NOBODY].contains(&a.as_str())) {
        then.assign = accounts::find(ctx, &name).ok();
        if let Some(id) = &then.assign
            && !person(ctx, board, id)?.1 {
                then.assign = None;
            }
    }
    if count(ctx, board)? >= MAX_RULES {
        return Ok(false);
    }
    let rule = Rule { when, column: here(&v["column"]), tag: v["tag"].as_str().map(Into::into), then };
    match clean(ctx, board, rule) {
        Ok(rule) => insert(ctx, board, &rule, v["enabled"] != false).map(|_| true),
        Err(CoreError::Invalid(_) | CoreError::NotFound(_)) => Ok(false),
        Err(e) => Err(e),
    }
}
