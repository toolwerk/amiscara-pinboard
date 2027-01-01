//! Rules of a board.
#![allow(clippy::unwrap_used)]

use pinboard_core::{Core, Principal};
use serde_json::{Value, json};

const PW: &str = "ein-langes-passwort";

struct World {
    core: Core,
    alex: Principal,
    berta: Principal,
}

fn world() -> World {
    let core = Core::in_memory().unwrap();
    let alex = core.setup("Alex", "alex@example.org", PW).unwrap();
    let run = |op: &str, a: Value| core.execute(&alex, op, a).unwrap();
    run("account_create", json!({"kind": "person", "name": "Berta", "email": "berta@example.org", "password": PW}));
    run("board_create", json!({"title": "P"}));
    run("member_set", json!({"board": "P", "account": "Berta", "role": "edit"}));
    let berta = core.session(&core.login("berta@example.org", PW).unwrap()).unwrap();
    World { core, alex, berta }
}

impl World {
    fn by(&self, who: &Principal, op: &str, args: Value) -> Value {
        self.core.execute(who, op, args).unwrap_or_else(|e| panic!("{op}: {e}"))
    }
    fn run(&self, op: &str, args: Value) -> Value {
        self.by(&self.alex, op, args)
    }
    fn fails(&self, op: &str, args: Value) -> String {
        self.core.execute(&self.alex, op, args).unwrap_err().to_string()
    }
    fn rule(&self, rule: Value) -> String {
        self.run("rule_create", json!({"board": "P", "rule": rule}))["id"].as_str().unwrap().to_owned()
    }
    fn note(&self, more: Value) -> i64 {
        let mut args = json!({"board": "P", "title": "z"});
        args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.run("note_create", args)["id"].as_i64().unwrap()
    }
    fn see(&self, note: i64) -> Value {
        self.run("note_get", json!({"note": note}))
    }
    fn last(&self) -> String {
        self.run("history", json!({"board": "P"}))["changes"][0]["summary"].as_str().unwrap().to_owned()
    }
}

#[test]
fn who_takes_it_is_in_charge() {
    let w = world();
    w.rule(json!({"when": "column", "column": "In Arbeit", "then": {"assign": "actor", "color": "blue"}}));
    let (a, b) = (w.note(json!({})), w.note(json!({"assignee": "Alex"})));
    for n in [a, b] {
        w.by(&w.berta, "note_move", json!({"note": n, "column": "In Arbeit"}));
    }
    assert_eq!((&w.see(a)["assignee"]["name"], &w.see(a)["color"]), (&json!("Berta"), &json!("blue")));
    // Somebody was in charge already: that stays, without overwrite.
    assert_eq!(w.see(b)["assignee"]["name"], "Alex");
    w.by(&w.berta, "undo", json!({"board": "P"}));
    assert_eq!(w.last(), "Zurückgenommen: „z“ nach „In Arbeit“ verschoben. Regel: Farbe");
    assert_eq!((&w.see(b)["color"], &w.see(b)["column_id"]), (&json!("yellow"), &Value::Null), "one step back takes both");
    // Moving inside the column is not coming into it.
    w.run("note_update", json!({"note": a, "color": "pink"}));
    w.run("note_move", json!({"note": a, "column": "In Arbeit"}));
    assert_eq!(w.see(a)["color"], "pink");
}

#[test]
fn new_finished_and_tagged() {
    let w = world();
    w.rule(json!({"when": "created", "then": {"add_tags": ["Neu"], "due_in": 7}}));
    w.rule(json!({"when": "tag", "tag": "eilig", "then": {"assign": "Berta", "column": "In Arbeit", "overwrite": true, "remove_tags": ["neu"]}}));
    w.rule(json!({"when": "done", "then": {"assign": "none", "color": "white"}}));
    let n = w.note(json!({"due": "2027-05-01"}));
    assert_eq!((&w.see(n)["tags"], &w.see(n)["due"]), (&json!(["Neu"]), &json!("2027-05-01")));
    assert!(w.see(w.note(json!({})))["due"].is_string());
    w.run("notes_change", json!({"notes": [n], "add_tags": ["Eilig"]}));
    let seen = w.see(n);
    assert_eq!((&seen["assignee"]["name"], &seen["tags"]), (&json!("Berta"), &json!(["Eilig"])));
    assert!(w.last().contains("Regel: Spalte, Zuständig, Schlagworte"), "{}", w.last());
    assert_eq!(w.by(&w.berta, "notification_list", json!({}))["notifications"].as_array().map(Vec::len), Some(1));
    w.run("note_done", json!({"note": n}));
    assert_eq!((&w.see(n)["assignee"], &w.see(n)["color"], &w.see(n)["done"]), (&Value::Null, &json!("white"), &json!(true)));
    // Taking back is no event: the note comes back and is not „new“ again.
    w.run("note_delete", json!({"note": n}));
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.see(n)["tags"], json!(["Eilig"]));
    // From another board it is new here.
    w.run("board_create", json!({"title": "Q"}));
    let q = w.run("note_create", json!({"board": "Q", "title": "q"}))["id"].as_i64().unwrap();
    assert_eq!(w.see(q)["tags"], json!([]));
    w.run("note_move", json!({"note": q, "board": "P"}));
    assert_eq!(w.see(q)["tags"], json!(["Neu"]));
}

#[test]
fn rules_set_off_no_rules() {
    let w = world();
    w.rule(json!({"when": "column", "column": "Offen", "then": {"column": "In Arbeit"}}));
    w.rule(json!({"when": "column", "column": "In Arbeit", "then": {"column": "Offen"}}));
    let n = w.note(json!({"column": "Offen"}));
    let column = |t: &str| w.run("board_get", json!({"board": "P"}))["columns"].as_array().unwrap().iter().find(|c| c["title"] == t).unwrap()["id"].clone();
    assert_eq!(w.see(n)["column_id"], column("In Arbeit"));
}

#[test]
fn what_is_gone_is_left_out_and_said() {
    let w = world();
    let id = w.rule(json!({"when": "created", "then": {"assign": "Berta", "column": "In Arbeit", "color": "green"}}));
    w.run("member_remove", json!({"board": "P", "account": "Berta"}));
    let column = w.run("board_get", json!({"board": "P"}))["columns"][1]["id"].clone();
    w.run("column_delete", json!({"column": column}));
    let n = w.see(w.note(json!({})));
    assert_eq!((&n["color"], &n["assignee"], &n["column_id"]), (&json!("green"), &Value::Null, &Value::Null));
    let r = w.run("rule_list", json!({"board": "P"}))["rules"][0].clone();
    assert_eq!(r["problem"], "Eine Spalte fehlt. Berta hat keinen Zugriff mehr.");
    // Stopped, started and deleted, each with a way back.
    w.run("rule_update", json!({"id": id, "enabled": false}));
    assert_eq!(w.see(w.note(json!({})))["color"], "yellow");
    w.run("rule_update", json!({"id": id, "enabled": true}));
    w.run("rule_delete", json!({"id": id}));
    assert_eq!(w.see(w.note(json!({})))["color"], "yellow");
    let gone = w.run("history", json!({"board": "P"}))["changes"].as_array().unwrap().iter().find(|c| c["summary"].as_str().unwrap().starts_with("Regel gelöscht")).unwrap()["id"].clone();
    w.run("undo", json!({"board": "P", "change": gone}));
    assert_eq!(w.see(w.note(json!({})))["color"], "green");
}

#[test]
fn what_it_refuses() {
    let w = world();
    for rule in [
        json!({"when": "created"}),
        json!({"when": "created", "then": {"overwrite": true}}),
        json!({"when": "column", "then": {"color": "blue"}}),
        json!({"when": "column", "column": "Nirgends", "then": {"color": "blue"}}),
        json!({"when": "column", "column": "Offen", "then": {"column": "Offen"}}),
        json!({"when": "tag", "then": {"color": "blue"}}),
        json!({"when": "done", "then": {"column": "Offen"}}),
        json!({"when": "created", "then": {"assign": "Niemand Da"}}),
        json!({"when": "created", "then": {"color": "lila"}}),
        json!({"when": "created", "then": {"due_in": -1}}),
    ] {
        w.fails("rule_create", json!({"board": "P", "rule": rule}));
    }
    w.run("member_set", json!({"board": "P", "account": "Berta", "role": "read"}));
    assert!(w.core.execute(&w.berta, "rule_create", json!({"board": "P", "rule": {"when": "created", "then": {"color": "blue"}}})).is_err());
}

#[test]
fn a_copy_has_its_own_rules() {
    let w = world();
    w.rule(json!({"when": "column", "column": "In Arbeit", "then": {"color": "blue"}}));
    w.note(json!({"column": "In Arbeit"}));
    w.run("board_copy", json!({"board": "P", "title": "K"}));
    let n = w.run("note_create", json!({"board": "K", "title": "k", "column": "In Arbeit"}))["id"].as_i64().unwrap();
    assert_eq!(w.see(n)["color"], "blue");
    assert_eq!(w.run("board_get", json!({"board": "K"}))["rules"], 1);
}

#[test]
fn rules_that_wait() {
    let w = world();
    let day = |n: i64| {
        let t = pinboard_core::util::iso(pinboard_core::util::unix_now() + n * 24 * 3600);
        t[..10].to_owned()
    };
    w.rule(json!({"when": "overdue", "days": 3, "then": {"color": "pink", "add_helpers": ["Berta"]}}));
    w.rule(json!({"when": "soon", "days": 1, "then": {"add_tags": ["Bald"]}}));
    let rest = w.rule(json!({"when": "resting", "column": "In Arbeit", "days": 1, "then": {"color": "white"}}));
    for bad in [json!({"when": "overdue", "then": {"color": "pink"}}), json!({"when": "overdue", "days": 0, "then": {"color": "pink"}}), json!({"when": "soon", "days": 1, "then": {"assign": "actor"}}), json!({"when": "resting", "days": 1, "then": {"color": "pink"}})] {
        w.fails("rule_create", json!({"board": "P", "rule": bad}));
    }
    let (old, fresh, soon, work) = (w.note(json!({"due": day(-3)})), w.note(json!({"due": day(-2)})), w.note(json!({"due": day(1)})), w.note(json!({"column": "In Arbeit"})));
    let done = w.note(json!({"due": day(-9)}));
    w.run("note_done", json!({"note": done}));
    w.core.rules_timed(&day(0)).unwrap();
    assert_eq!((&w.see(old)["color"], &w.see(old)["helpers"][0]["name"]), (&json!("pink"), &json!("Berta")));
    assert_eq!((&w.see(fresh)["color"], &w.see(done)["color"], &w.see(work)["color"]), (&json!("yellow"), &json!("yellow"), &json!("yellow")));
    assert_eq!(w.see(soon)["tags"], json!(["Bald"]));
    assert_eq!(w.last(), "2 Zettel: Helfer, Farbe, Schlagworte. Regel: Ein Zettel ist seit 3 Tagen überfällig; Ein Zettel ist in einem Tag fällig");
    let heard = w.by(&w.berta, "notification_list", json!({}))["notifications"].clone();
    assert_eq!((&heard[0]["kind"], &heard[0]["actor"]), (&json!("helper"), &json!("Eine Regel")));
    // Once for each date: what somebody changes back stays so.
    w.run("note_update", json!({"note": old, "color": "green"}));
    w.core.rules_timed(&day(0)).unwrap();
    assert_eq!(w.see(old)["color"], "green");
    w.run("note_update", json!({"note": old, "due": day(-4)}));
    w.core.rules_timed(&day(0)).unwrap();
    assert_eq!(w.see(old)["color"], "pink");
    // A day later for the second; stopped rules rest.
    w.run("rule_update", json!({"id": rest, "enabled": false}));
    w.core.rules_timed(&day(1)).unwrap();
    assert_eq!(w.see(fresh)["color"], "pink");
    assert!(w.run("rule_list", json!({"board": "P"}))["rules"][2]["when_text"] == "Ein Zettel liegt seit einem Tag in „In Arbeit“");
}
