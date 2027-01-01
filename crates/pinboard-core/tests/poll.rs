//! Voting with dots.
#![allow(clippy::unwrap_used)]

use pinboard_core::{Core, Principal};
use serde_json::{Value, json};

const PW: &str = "ein-langes-passwort";

struct World {
    core: Core,
    alex: Principal,
    berta: Principal,
}

fn run(core: &Core, who: &Principal, op: &str, args: Value) -> Value {
    core.execute(who, op, args).unwrap_or_else(|e| panic!("{op}: {e}"))
}

fn world() -> World {
    let core = Core::in_memory().unwrap();
    let alex = core.setup("Alex", "alex@example.org", PW).unwrap();
    run(&core, &alex, "account_create", json!({"kind": "person", "name": "Berta", "email": "berta@example.org", "password": PW}));
    let berta = core.session(&core.login("berta@example.org", PW).unwrap()).unwrap();
    run(&core, &alex, "board_create", json!({"title": "P"}));
    // Who may only read may still vote.
    run(&core, &alex, "member_set", json!({"board": "P", "account": "Berta", "role": "read"}));
    World { core, alex, berta }
}

impl World {
    fn run(&self, op: &str, args: Value) -> Value {
        run(&self.core, &self.alex, op, args)
    }
    fn note(&self, title: &str, more: Value) -> i64 {
        let mut args = json!({"board": "P", "title": title});
        args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.run("note_create", args)["id"].as_i64().unwrap()
    }
    fn vote(&self, who: &Principal, note: i64, dots: i64) -> Result<Value, String> {
        self.core.execute(who, "poll_vote", json!({"note": note, "dots": dots})).map_err(|e| e.to_string())
    }
    fn seen(&self, who: &Principal, note: i64) -> Value {
        let b = run(&self.core, who, "board_get", json!({"board": "P"}));
        b["notes"].as_array().unwrap().iter().find(|n| n["id"] == note).unwrap()["votes"].clone()
    }
    fn poll(&self, who: &Principal) -> Value {
        run(&self.core, who, "board_get", json!({"board": "P"}))["poll"].clone()
    }
    fn order(&self, column: &str) -> Vec<String> {
        let b = self.run("board_get", json!({"board": "P"}));
        let c = b["columns"].as_array().unwrap().iter().find(|c| c["title"] == column).unwrap()["id"].clone();
        b["notes"].as_array().unwrap().iter().filter(|n| n["column_id"] == c).map(|n| n["title"].as_str().unwrap().to_owned()).collect()
    }
    fn spot(&self, note: i64) -> (f64, f64) {
        let n = self.run("note_get", json!({"note": note}));
        (n["x"].as_f64().unwrap(), n["y"].as_f64().unwrap())
    }
}

#[test]
fn everybody_has_the_same_number_of_dots() {
    let w = world();
    let (a, b) = (w.note("a", json!({})), w.note("b", json!({})));
    assert!(w.vote(&w.alex, a, 1).unwrap_err().contains("keine Abstimmung"));
    w.run("poll_start", json!({"board": "P", "title": "Was zuerst?", "dots": 3}));
    assert!(w.core.execute(&w.alex, "poll_start", json!({"board": "P"})).is_err());
    assert!(w.core.execute(&w.berta, "poll_end", json!({"board": "P"})).is_err());
    assert_eq!(w.vote(&w.alex, a, 2).unwrap()["left"], 1);
    assert_eq!(w.vote(&w.berta, a, 1).unwrap()["left"], 2);
    assert!(w.vote(&w.alex, b, 2).unwrap_err().contains("höchstens einen"));
    assert!(w.vote(&w.alex, b, -1).is_err());
    assert_eq!(w.seen(&w.alex, a), json!({"mine": 2, "total": 3}));
    assert_eq!(w.seen(&w.berta, a), json!({"mine": 1, "total": 3}));
    assert_eq!((&w.poll(&w.berta)["voters"], &w.poll(&w.berta)["left"]), (&json!(2), &json!(2)));
    // Votes are not in the history, and a deleted note gives its dots back.
    assert!(!w.run("history", json!({"board": "P"})).to_string().contains("poll_vote"));
    w.run("note_delete", json!({"note": a}));
    assert_eq!(w.poll(&w.alex)["left"], 3);
    assert_eq!(w.vote(&w.alex, b, 3).unwrap()["left"], 0);
}

#[test]
fn hidden_until_the_end_and_back() {
    let w = world();
    let a = w.note("a", json!({}));
    w.run("poll_start", json!({"board": "P", "hidden": true}));
    w.vote(&w.berta, a, 3).unwrap();
    assert_eq!(w.seen(&w.alex, a), json!({"mine": 0, "total": null}));
    let out = w.run("poll_end", json!({"board": "P"}));
    assert_eq!(out["result"], json!([{"note": a, "title": "a", "votes": 3}]));
    assert_eq!(w.seen(&w.alex, a), json!({"mine": 0, "total": 3}));
    assert!(w.vote(&w.alex, a, 1).is_err());
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.poll(&w.alex)["running"], true);
    w.run("poll_end", json!({"board": "P"}));
    w.run("poll_clear", json!({"board": "P"}));
    assert_eq!(w.poll(&w.alex), Value::Null);
    assert_eq!(w.seen(&w.alex, a), Value::Null);
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.seen(&w.alex, a)["total"], 3);
    // A new one takes the place of the old result, and gives it back.
    w.run("poll_start", json!({"board": "P", "title": "Neu"}));
    assert_eq!(w.seen(&w.alex, a)["total"], 0);
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.seen(&w.alex, a)["total"], 3);
}

#[test]
fn the_most_wanted_comes_first() {
    let w = world();
    let c: Vec<i64> = ["a", "b", "c"].map(|t| w.note(t, json!({"column": "Offen"}))).into();
    w.run("area_create", json!({"board": "P", "title": "Ideen", "x": 1000, "y": 0, "w": 600, "h": 400}));
    let free: Vec<i64> = [("d", 1020, 50), ("e", 1300, 60), ("f", 2000, 50)].map(|(t, x, y)| w.note(t, json!({"x": x, "y": y}))).into();
    w.run("poll_start", json!({"board": "P", "dots": 10}));
    for (n, dots) in [(c[2], 2), (c[1], 1), (free[1], 3), (free[2], 4)] {
        w.vote(&w.alex, n, dots).unwrap();
    }
    assert!(w.core.execute(&w.alex, "poll_sort", json!({"board": "P"})).is_err());
    w.run("poll_end", json!({"board": "P"}));
    assert_eq!(w.run("poll_sort", json!({"board": "P"}))["moved"], 4);
    assert_eq!(w.order("Offen"), ["c", "b", "a"]);
    // Inside the area they have swapped; what lies outside stays there.
    assert_eq!((w.spot(free[1]), w.spot(free[0]), w.spot(free[2])), ((1020.0, 50.0), (1300.0, 60.0), (2000.0, 50.0)));
    assert_eq!(w.run("poll_sort", json!({"board": "P"}))["moved"], 0);
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.order("Offen"), ["a", "b", "c"]);
    assert_eq!(w.spot(free[0]), (1020.0, 50.0));
}
