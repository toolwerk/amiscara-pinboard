//! Who may only comment, who helps, and how full a column is.
#![allow(clippy::unwrap_used)]

use pinboard_core::{Core, Principal};
use serde_json::{Value, json};

const PW: &str = "ein-langes-passwort";

fn run(core: &Core, who: &Principal, op: &str, args: Value) -> Value {
    core.execute(who, op, args).unwrap_or_else(|e| panic!("{op}: {e}"))
}

fn world() -> (Core, Principal, Principal, i64) {
    let core = Core::in_memory().unwrap();
    let alex = core.setup("Alex", "alex@example.org", PW).unwrap();
    run(&core, &alex, "account_create", json!({"kind": "person", "name": "Berta", "email": "berta@example.org", "password": PW}));
    let berta = core.session(&core.login("berta@example.org", PW).unwrap()).unwrap();
    run(&core, &alex, "board_create", json!({"title": "P"}));
    let note = run(&core, &alex, "note_create", json!({"board": "P", "title": "z"}))["id"].as_i64().unwrap();
    (core, alex, berta, note)
}

#[test]
fn who_comments_changes_nothing_else() {
    let (core, alex, berta, note) = world();
    run(&core, &alex, "member_set", json!({"board": "P", "account": "Berta", "role": "read"}));
    assert!(core.execute(&berta, "comment_add", json!({"note": note, "body": "a"})).is_err());
    run(&core, &alex, "member_set", json!({"board": "P", "account": "Berta", "role": "comment"}));
    assert_eq!(run(&core, &berta, "board_get", json!({"board": "P"}))["role"], "comment");
    let c = run(&core, &berta, "comment_add", json!({"note": note, "body": "a"}))["id"].clone();
    run(&core, &berta, "comment_update", json!({"comment": c, "body": "b"}));
    run(&core, &berta, "comment_delete", json!({"comment": c}));
    run(&core, &berta, "undo", json!({"board": "P"}));
    assert_eq!(run(&core, &berta, "note_get", json!({"note": note}))["comment_list"][0]["body"], "b");
    for (op, args) in [
        ("note_update", json!({"note": note, "title": "x"})), ("note_create", json!({"board": "P", "title": "x"})), ("note_done", json!({"note": note})),
        ("note_move", json!({"note": note, "x": 1, "y": 1})), ("note_delete", json!({"note": note})), ("rule_create", json!({"board": "P", "rule": {"when": "created", "then": {"color": "blue"}}})),
        ("poll_start", json!({"board": "P"})), ("column_create", json!({"board": "P", "title": "x"})), ("board_update", json!({"board": "P", "title": "x"})),
        ("notes_change", json!({"notes": [note], "color": "blue"})), ("file_add", json!({"note": note, "name": "a", "content_base64": "YQ=="})),
    ] {
        assert!(core.execute(&berta, op, args).is_err(), "{op}");
    }
    let made = run(&core, &alex, "history", json!({"board": "P"}))["changes"].as_array().unwrap().iter().find(|c| c["op"] == "note_create").unwrap()["id"].clone();
    assert!(core.execute(&berta, "undo", json!({"board": "P", "change": made})).is_err());
    // The higher right counts, own or by a group.
    run(&core, &alex, "group_create", json!({"name": "G"}));
    run(&core, &alex, "group_member_add", json!({"group": "G", "account": "Berta"}));
    run(&core, &alex, "member_set", json!({"board": "P", "group": "G", "role": "edit"}));
    run(&core, &berta, "note_done", json!({"note": note}));
}

#[test]
fn who_helps_is_part_of_it() {
    let (core, alex, berta, note) = world();
    assert!(core.execute(&alex, "note_update", json!({"note": note, "helpers": ["Berta"]})).is_err(), "no access yet");
    run(&core, &alex, "member_set", json!({"board": "P", "account": "Berta", "role": "edit"}));
    run(&core, &alex, "note_update", json!({"note": note, "assignee": "ich", "helpers": ["Berta", "ich"], "due": "2027-01-05"}));
    let see = || run(&core, &alex, "note_get", json!({"note": note}));
    assert_eq!(see()["helpers"].as_array().unwrap().len(), 1, "who is in charge does not help himself");
    let mine = run(&core, &berta, "assigned_list", json!({}));
    assert_eq!((&mine["notes"][0]["helping"], mine["notes"].as_array().unwrap().len()), (&json!(true), 1));
    assert_eq!(run(&core, &berta, "calendar", json!({"from": "2027-01-01", "to": "2027-01-31", "mine": true}))["notes"].as_array().unwrap().len(), 1);
    run(&core, &alex, "comment_add", json!({"note": note, "body": "Morgen?"}));
    let kinds: Vec<String> = run(&core, &berta, "notification_list", json!({}))["notifications"].as_array().unwrap().iter().map(|n| n["kind"].as_str().unwrap().to_owned()).collect();
    assert_eq!(kinds, ["comment", "helper"]);
    // Taking it over ends the helping, and one step back brings both.
    run(&core, &berta, "note_update", json!({"note": note, "assignee": "ich"}));
    assert_eq!(see()["helpers"], json!([]));
    run(&core, &berta, "undo", json!({"board": "P"}));
    assert_eq!((&see()["helpers"][0]["name"], &see()["assignee"]["name"]), (&json!("Berta"), &json!("Alex")));
    run(&core, &alex, "notes_change", json!({"notes": [note], "remove_helpers": ["Berta"]}));
    assert_eq!(see()["helpers"], json!([]));
    assert_eq!(run(&core, &berta, "notification_list", json!({}))["notifications"].as_array().unwrap().len(), 1);
}

#[test]
fn a_column_knows_its_limit() {
    let (core, alex, _, note) = world();
    let column = |i: usize| run(&core, &alex, "board_get", json!({"board": "P"}))["columns"][i].clone();
    run(&core, &alex, "column_update", json!({"column": column(1)["id"], "max_notes": 1}));
    for n in [note, run(&core, &alex, "note_create", json!({"board": "P", "title": "y"}))["id"].as_i64().unwrap()] {
        run(&core, &alex, "note_move", json!({"note": n, "column": "In Arbeit"}));
    }
    assert_eq!(column(1)["max_notes"], 1);
    run(&core, &alex, "board_copy", json!({"board": "P", "title": "K"}));
    assert_eq!(run(&core, &alex, "board_get", json!({"board": "K"}))["columns"][1]["max_notes"], 1);
    assert!(core.execute(&alex, "column_update", json!({"column": column(1)["id"], "max_notes": -1})).is_err());
    run(&core, &alex, "column_update", json!({"column": column(1)["id"], "max_notes": 0}));
    assert_eq!(column(1)["max_notes"], Value::Null);
}
