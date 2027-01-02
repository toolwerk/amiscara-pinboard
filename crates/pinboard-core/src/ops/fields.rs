//! Fields a board has made up: a price, hours, a place. Numbers are added up.

use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

use super::{boards, notes};
use crate::ctx::{Ctx, Role};
use crate::error::{CoreError, Result};
use crate::util;

const MAX_FIELDS: usize = 20;
const MAX_OPTIONS: usize = 50;

#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Wird je Spalte und fürs ganze Board zusammengezählt
    Number,
    Text,
    /// Eines aus options
    Choice,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Text => "text",
            Self::Choice => "choice",
        }
    }
}

struct Field {
    id: String,
    name: String,
    kind: String,
    unit: String,
    options: Vec<String>,
}

fn all(ctx: &Ctx, board: &str) -> Result<Vec<Field>> {
    let mut stmt = ctx.tx.prepare_cached("SELECT id, name, kind, unit, options FROM fields WHERE board_id = ?1 AND deleted_at IS NULL ORDER BY pos, id")?;
    Ok(stmt.query_map([board], |r| Ok(Field { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, unit: r.get(3)?, options: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default() }))?.collect::<rusqlite::Result<_>>()?)
}

/// The fields of a board with their sums. `notes` are what it shows.
pub(super) fn of_board(ctx: &Ctx, board: &str, notes: &[Value]) -> Result<Value> {
    let free = boards::arrangement(ctx.tx, board)? == "free";
    Ok(all(ctx, board)?.into_iter().map(|f| {
        let mut out = json!({"id": f.id, "name": f.name, "kind": f.kind, "unit": f.unit, "options": f.options});
        if f.kind == "number" {
            let (mut total, mut open, mut columns) = (0.0, 0.0, BTreeMap::<&str, f64>::new());
            for n in notes {
                let Some(v) = n["fields"][&f.id].as_f64() else { continue };
                total += v;
                if n["done"] != true {
                    open += v;
                }
                if let Some(c) = n["column_id"].as_str().filter(|_| !free) {
                    *columns.entry(c).or_default() += v;
                }
            }
            let tidy = |v: f64| (v * 1e4).round() / 1e4;
            out["sum"] = json!({"total": tidy(total), "open": tidy(open), "columns": columns.into_iter().map(|(c, v)| (c.to_owned(), json!(tidy(v)))).collect::<Map<_, _>>()});
        }
        out
    }).collect())
}

/// What a note says, without fields that are gone.
pub(super) fn of_note(ctx: &Ctx, board: &str, text: &str) -> Result<Value> {
    if text == "{}" {
        return Ok(json!({}));
    }
    let mut v: Map<String, Value> = serde_json::from_str(text).unwrap_or_default();
    let known = all(ctx, board)?;
    v.retain(|k, _| known.iter().any(|f| f.id == *k));
    Ok(Value::Object(v))
}

/// „1.234,50 €“ and „1234.5“ are the same number. A lone point with three
/// digits behind it divides thousands, as in „1.200“.
fn number(text: &str) -> Option<f64> {
    let t: String = text.chars().filter(|c| c.is_ascii_digit() || matches!(c, '-' | ',' | '.')).collect();
    let t = match (t.rfind(','), t.rfind('.')) {
        (Some(c), Some(p)) if c > p => t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t.replace(',', ""),
        (Some(_), None) if t.matches(',').count() == 1 => t.replace(',', "."),
        (None, Some(p)) if t.matches('.').count() > 1 || (t.len() - p == 4 && p > 0 && !t.starts_with('0') && !t.starts_with("-0")) => t.replace('.', ""),
        (Some(_), None) => t.replace(',', ""),
        _ => t,
    };
    t.parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() < 1e12)
}

fn check(f: &Field, v: &Value) -> Result<Option<Value>> {
    let text = match v {
        Value::Null => return Ok(None),
        Value::Number(n) if f.kind == "number" => return n.as_f64().filter(|v| v.is_finite() && v.abs() < 1e12).map(|v| Some(json!(v))).ok_or_else(|| CoreError::Invalid(format!("„{}“ ist zu groß.", f.name))),
        Value::String(s) => s.trim().to_owned(),
        other => other.to_string(),
    };
    if text.is_empty() {
        return Ok(None);
    }
    Ok(Some(match f.kind.as_str() {
        "number" => json!(number(&text).ok_or_else(|| CoreError::Invalid(format!("„{}“ braucht eine Zahl, nicht „{text}“.", f.name)))?),
        "choice" => {
            let low = text.to_lowercase();
            json!(f.options.iter().find(|o| o.to_lowercase() == low).ok_or_else(|| CoreError::Invalid(format!("„{}“ kennt „{text}“ nicht. Möglich: {}.", f.name, f.options.join(", "))))?)
        }
        _ => json!(util::check_text(&text, &f.name, 200)?),
    }))
}

/// Sets what is given, by id or name; empty or null takes it away. For a
/// note that is already touched.
pub(super) fn set(ctx: &Ctx, board: &str, note: i64, given: &BTreeMap<String, Value>) -> Result<()> {
    let known = all(ctx, board)?;
    let text: String = ctx.tx.query_row("SELECT fields FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    let mut now: Map<String, Value> = serde_json::from_str(&text).unwrap_or_default();
    for (key, v) in given {
        let low = key.trim().to_lowercase();
        let f = known.iter().find(|f| f.id == *key || f.name.to_lowercase() == low).ok_or_else(|| CoreError::NotFound(format!("Das Feld „{key}“ gibt es auf diesem Board nicht.")))?;
        match check(f, v)? {
            Some(v) => { now.insert(f.id.clone(), v); }
            None => { now.remove(&f.id); }
        }
    }
    ctx.tx.execute("UPDATE notes SET fields = ?2 WHERE id = ?1", params![note, Value::Object(now).to_string()])?;
    Ok(())
}

/// On another board a note keeps what a field of the same name can take.
pub(super) fn carry(ctx: &Ctx, note: i64, from: &str, to: &str) -> Result<()> {
    let text: String = ctx.tx.query_row("SELECT fields FROM notes WHERE id = ?1", [note], |r| r.get(0))?;
    if text == "{}" {
        return Ok(());
    }
    let (old, new) = (all(ctx, from)?, all(ctx, to)?);
    let now: Map<String, Value> = serde_json::from_str(&text).unwrap_or_default();
    let mut kept = Map::new();
    for (id, v) in now {
        let Some(name) = old.iter().find(|f| f.id == id).map(|f| f.name.to_lowercase()) else { continue };
        if let Some(f) = new.iter().find(|f| f.name.to_lowercase() == name) && let Ok(Some(v)) = check(f, &v) {
            kept.insert(f.id.clone(), v);
        }
    }
    ctx.tx.execute("UPDATE notes SET fields = ?2 WHERE id = ?1", params![note, Value::Object(kept).to_string()])?;
    Ok(())
}

/// The same fields on a copy of the board: old id to new id.
pub(super) fn copy(ctx: &Ctx, from: &str, to: &str) -> Result<HashMap<String, String>> {
    let mut ids = HashMap::new();
    for f in all(ctx, from)? {
        let id = util::new_id();
        ctx.tx.execute("INSERT INTO fields (id, board_id, name, kind, unit, options, pos, created_at) SELECT ?1, ?2, name, kind, unit, options, pos, ?4 FROM fields WHERE id = ?3", params![id, to, f.id, util::now()])?;
        ctx.created("fields", id.clone());
        ids.insert(f.id, id);
    }
    Ok(ids)
}

/// For the export: without ids and sums, and the values by name.
pub(super) fn plain(ctx: &Ctx, board: &str) -> Result<Vec<Value>> {
    Ok(all(ctx, board)?.into_iter().map(|f| json!({"id": f.id, "name": f.name, "kind": f.kind, "unit": f.unit, "options": f.options})).collect())
}

/// From an export. What does not fit is left out.
pub(super) fn bring(ctx: &Ctx, board: &str, all: &[Value]) -> Result<HashMap<String, String>> {
    let mut ids = HashMap::new();
    for f in all.iter().take(MAX_FIELDS) {
        let kind = match f["kind"].as_str() { Some("number") => Kind::Number, Some("choice") => Kind::Choice, _ => Kind::Text };
        let options: Vec<String> = f["options"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        if let (Some(old), Ok(id)) = (f["id"].as_str(), make(ctx, board, f["name"].as_str().unwrap_or_default(), kind, f["unit"].as_str().unwrap_or_default(), &options)) {
            ids.insert(old.to_owned(), id);
        }
    }
    Ok(ids)
}

fn options(list: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for o in list.iter().map(|o| o.trim()).filter(|o| !o.is_empty()) {
        let o = util::check_text(o, "Die Auswahl", 60)?;
        if !out.iter().any(|x| x.to_lowercase() == o.to_lowercase()) {
            out.push(o);
        }
    }
    if out.is_empty() || out.len() > MAX_OPTIONS {
        return Err(CoreError::Invalid(format!("Eine Auswahl braucht 1 bis {MAX_OPTIONS} Möglichkeiten.")));
    }
    Ok(out)
}

fn free_name(ctx: &Ctx, board: &str, name: &str, own: Option<&str>) -> Result<String> {
    let name = util::check_text(name, "Der Name", 40)?;
    if all(ctx, board)?.iter().any(|f| f.name.to_lowercase() == name.to_lowercase() && Some(f.id.as_str()) != own) {
        return Err(CoreError::Conflict(format!("Ein Feld „{name}“ gibt es auf diesem Board schon.")));
    }
    Ok(name)
}

fn make(ctx: &Ctx, board: &str, name: &str, kind: Kind, unit: &str, list: &[String]) -> Result<String> {
    if all(ctx, board)?.len() >= MAX_FIELDS {
        return Err(CoreError::Invalid(format!("Ein Board hat höchstens {MAX_FIELDS} eigene Felder.")));
    }
    let name = free_name(ctx, board, name, None)?;
    let unit = unit.trim();
    if unit.chars().count() > 12 {
        return Err(CoreError::Invalid("Die Einheit ist zu lang.".into()));
    }
    let list = if kind == Kind::Choice { options(list)? } else { Vec::new() };
    let id = util::new_id();
    ctx.tx.execute("INSERT INTO fields (id, board_id, name, kind, unit, options, pos, created_at) VALUES (?1,?2,?3,?4,?5,?6,(SELECT COALESCE(MAX(pos), 0) + 1 FROM fields WHERE board_id = ?2),?7)",
        params![id, board, name, kind.as_str(), if kind == Kind::Number { unit } else { "" }, serde_json::to_string(&list)?, util::now()])?;
    ctx.created("fields", id.clone());
    Ok(id)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateArgs {
    /// Id oder genauer Titel
    pub board: String,
    /// Zum Beispiel „Betrag“ oder „Stunden“
    pub name: String,
    pub kind: Kind,
    /// Einheit einer Zahl, zum Beispiel „€“ oder „h“
    #[serde(default)]
    pub unit: String,
    /// Die Möglichkeiten, nur für choice
    #[serde(default)]
    pub options: Vec<String>,
}

pub fn create(ctx: &Ctx, a: CreateArgs) -> Result<Value> {
    let board = boards::find(ctx, &a.board)?;
    ctx.need(&board, Role::Edit)?;
    let id = make(ctx, &board, &a.name, a.kind, &a.unit, &a.options)?;
    ctx.change(&board, None, format!("Feld „{}“ angelegt", a.name.trim()));
    Ok(json!({"id": id}))
}

/// Board and field, if the caller may change it.
fn find(ctx: &Ctx, id: &str) -> Result<(String, Field)> {
    let missing = || CoreError::NotFound("Dieses Feld gibt es nicht.".into());
    let board: String = ctx.tx.query_row("SELECT board_id FROM fields WHERE id = ?1 AND deleted_at IS NULL", [id], |r| r.get(0)).optional()?.ok_or_else(missing)?;
    ctx.role(&board).map_err(|_| missing())?;
    ctx.need(&board, Role::Edit)?;
    let f = all(ctx, &board)?.into_iter().find(|f| f.id == id).ok_or_else(missing)?;
    Ok((board, f))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateArgs {
    /// Id aus fields eines Boards
    pub field: String,
    pub name: Option<String>,
    pub unit: Option<String>,
    /// Alle Möglichkeiten, ersetzt die bisherigen. Zettel behalten, was sie haben
    pub options: Option<Vec<String>>,
    /// Id des Feldes, vor dem es stehen soll; leer: ans Ende
    pub before: Option<String>,
}

pub fn update(ctx: &Ctx, a: UpdateArgs) -> Result<Value> {
    let (board, f) = find(ctx, &a.field)?;
    ctx.touch("fields", f.id.clone())?;
    if let Some(name) = &a.name {
        ctx.tx.execute("UPDATE fields SET name = ?2 WHERE id = ?1", params![f.id, free_name(ctx, &board, name, Some(&f.id))?])?;
    }
    if let Some(unit) = a.unit.as_deref().map(str::trim).filter(|_| f.kind == "number") {
        if unit.chars().count() > 12 {
            return Err(CoreError::Invalid("Die Einheit ist zu lang.".into()));
        }
        ctx.tx.execute("UPDATE fields SET unit = ?2 WHERE id = ?1", params![f.id, unit])?;
    }
    if let Some(list) = a.options.as_ref().filter(|_| f.kind == "choice") {
        ctx.tx.execute("UPDATE fields SET options = ?2 WHERE id = ?1", params![f.id, serde_json::to_string(&options(list)?)?])?;
    }
    if let Some(before) = &a.before {
        let mut ids: Vec<String> = all(ctx, &board)?.into_iter().map(|x| x.id).filter(|x| *x != f.id).collect();
        let at = if before.is_empty() { ids.len() } else { ids.iter().position(|x| x == before).ok_or_else(|| CoreError::NotFound("Dieses Feld gibt es nicht.".into()))? };
        ids.insert(at, f.id.clone());
        for (pos, id) in (1i64..).zip(ids) {
            ctx.touch("fields", id.clone())?;
            ctx.tx.execute("UPDATE fields SET pos = ?2 WHERE id = ?1", params![id, pos as f64])?;
        }
    }
    ctx.change(&board, None, format!("Feld „{}“ geändert", a.name.as_deref().unwrap_or(&f.name).trim()));
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldArgs {
    /// Id aus fields eines Boards
    pub field: String,
}

/// The notes keep what they say, so a step back brings it all back.
pub fn delete(ctx: &Ctx, a: FieldArgs) -> Result<Value> {
    let (board, f) = find(ctx, &a.field)?;
    ctx.touch("fields", f.id.clone())?;
    ctx.tx.execute("UPDATE fields SET deleted_at = ?2 WHERE id = ?1", params![f.id, util::now()])?;
    ctx.change(&board, None, format!("Feld „{}“ gelöscht", f.name));
    Ok(json!({"ok": true}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetArgs {
    /// Nummer des Zettels
    pub note: i64,
    /// Name oder Id des Feldes und der neue Wert, null oder leer nimmt ihn weg: {"Betrag": 380}
    pub fields: BTreeMap<String, Value>,
}

pub fn note_set(ctx: &Ctx, a: SetArgs) -> Result<Value> {
    let board = notes::board_of(ctx, a.note, Role::Edit)?;
    ctx.touch("notes", a.note)?;
    set(ctx, &board, a.note, &a.fields)?;
    ctx.tx.execute("UPDATE notes SET updated_at = ?2 WHERE id = ?1", params![a.note, util::now()])?;
    let known = all(ctx, &board)?;
    let names: Vec<&str> = a.fields.keys().map(|k| known.iter().find(|f| f.id == *k).map_or(k.as_str(), |f| f.name.as_str())).collect();
    ctx.change(&board, Some(a.note), format!("„{}“ geändert: {}", notes::title_of(ctx, a.note)?, names.join(", ")));
    Ok(json!({"ok": true}))
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn numbers_as_people_write_them() {
        for (text, v) in [("380", 380.0), ("1.234,50 €", 1234.5), ("1,234.50", 1234.5), ("12,5", 12.5), ("12.5", 12.5), ("1.200", 1200.0), ("0.125", 0.125), ("-3", -3.0), ("1.000.000", 1e6)] {
            assert_eq!(number(text), Some(v), "{text}");
        }
        assert_eq!(number("viel"), None);
        assert_eq!(number("--"), None);
    }
}
