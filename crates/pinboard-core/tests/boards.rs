//! Rules of boards and notes, through the same door as every surface.

#![allow(clippy::unwrap_used)]

use pinboard_core::auth::External;
use pinboard_core::error::CoreError;
use pinboard_core::{Channel, Core, Principal};
use serde_json::{Value, json};

struct World {
    core: Core,
    frank: Principal,
}

const PW: &str = "ein-langes-passwort";

fn world() -> World {
    let core = Core::in_memory().unwrap();
    let frank = core.setup("Frank", "frank@example.org", PW).unwrap();
    World { core, frank }
}

impl World {
    fn run(&self, op: &str, args: Value) -> Value {
        self.core.execute(&self.frank, op, args).unwrap_or_else(|e| panic!("{op}: {e}"))
    }
    fn board(&self, title: &str) -> Value {
        self.run("board_get", json!({"board": title}))
    }
    fn note(&self, board: &str, title: &str, column: Option<&str>) -> i64 {
        self.run("note_create", json!({"board": board, "title": title, "column": column}))["id"].as_i64().unwrap()
    }
    /// Title of the column of a note, "" for the surface.
    fn at(&self, board: &str, note: i64) -> String {
        let b = self.board(board);
        let n = b["notes"].as_array().unwrap().iter().find(|n| n["id"] == note).unwrap().clone();
        b["columns"].as_array().unwrap().iter().find(|c| c["id"] == n["column_id"]).map_or(String::new(), |c| c["title"].as_str().unwrap().into())
    }
    fn is_done(&self, note: i64) -> bool {
        self.run("note_get", json!({"note": note}))["done"].as_bool().unwrap()
    }
    fn person(&self, name: &str) -> Principal {
        let mail = format!("{}@example.org", name.to_lowercase());
        self.run("account_create", json!({"kind": "person", "name": name, "email": mail, "password": PW}));
        let s = self.core.login(&mail, PW).unwrap();
        self.core.session(&s).unwrap()
    }
}

#[test]
fn setup_works_once_and_creates_the_overview() {
    let w = world();
    assert_eq!(w.board("Übersicht")["columns"], json!([]));
    assert!(matches!(w.core.setup("X", "x@example.org", PW), Err(CoreError::Conflict(_))));
}

#[test]
fn done_moves_into_the_column_and_back_to_where_the_note_was() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let a = w.note("P", "a", Some("In Arbeit"));
    let free = w.note("P", "b", None);
    for n in [a, free] {
        w.run("note_done", json!({"note": n}));
        assert_eq!(w.at("P", n), "Erledigt");
        assert!(w.is_done(n));
    }
    assert_eq!(w.board("P")["done"], 2);
    w.run("note_done", json!({"note": a, "done": false}));
    w.run("note_done", json!({"note": free, "done": false}));
    assert_eq!((w.at("P", a).as_str(), w.at("P", free).as_str()), ("In Arbeit", ""));
    assert!(!w.is_done(a));
}

#[test]
fn the_column_decides_when_a_note_is_dragged() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let a = w.note("P", "a", Some("Offen"));
    w.run("note_move", json!({"note": a, "column": "erledigt"}));
    assert!(w.is_done(a));
    w.run("note_move", json!({"note": a, "x": 900, "y": 50}));
    assert!(!w.is_done(a));
}

#[test]
fn done_works_without_any_column() {
    let w = world();
    let a = w.note("Übersicht", "a", None);
    w.run("note_done", json!({"note": a}));
    assert!(w.is_done(a));
    assert_eq!(w.at("Übersicht", a), "");
    // Moving a finished note around on such a board does not reopen it.
    w.run("note_move", json!({"note": a, "x": 5, "y": 5}));
    assert!(w.is_done(a));
}

#[test]
fn changing_the_arrangement_and_back_loses_nothing() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let (a, b, c) = (w.note("P", "a", Some("Offen")), w.note("P", "b", None), w.note("P", "c", Some("In Arbeit")));
    for arrangement in ["columns", "free", "mixed"] {
        w.run("board_update", json!({"board": "P", "arrangement": arrangement}));
    }
    assert_eq!((w.at("P", a).as_str(), w.at("P", b).as_str(), w.at("P", c).as_str()), ("Offen", "", "In Arbeit"));
    // Finished while there were no columns: afterwards in the right one.
    w.run("board_update", json!({"board": "P", "arrangement": "free"}));
    w.run("note_done", json!({"note": c}));
    w.run("board_update", json!({"board": "P", "arrangement": "mixed"}));
    assert_eq!(w.at("P", c), "Erledigt");
    w.run("note_done", json!({"note": c, "done": false}));
    assert_eq!(w.at("P", c), "In Arbeit");
}

#[test]
fn order_inside_a_column() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let ids: Vec<i64> = ["a", "b", "c"].iter().map(|t| w.note("P", t, Some("Offen"))).collect();
    w.run("note_move", json!({"note": ids[2], "column": "Offen", "before": ids[0]}));
    w.run("note_move", json!({"note": ids[0], "column": "Offen"}));
    let order: Vec<i64> = w.board("P")["notes"].as_array().unwrap().iter().map(|n| n["id"].as_i64().unwrap()).collect();
    assert_eq!(order, [ids[2], ids[1], ids[0]]);
}

#[test]
fn a_note_becomes_a_board_and_shows_its_progress() {
    let w = world();
    let idea = w.note("Übersicht", "Etikettendrucker", None);
    let before = w.board("Übersicht")["version"].as_i64().unwrap();
    w.run("note_to_board", json!({"note": idea}));
    for t in ["x", "y"] {
        w.note("Etikettendrucker", t, Some("Offen"));
    }
    let x = w.board("Etikettendrucker")["notes"][0]["id"].clone();
    w.run("note_done", json!({"note": x}));
    let over = w.board("Übersicht");
    assert_eq!(over["notes"][0]["child"]["done"], 1);
    assert_eq!(over["notes"][0]["child"]["total"], 2);
    assert!(over["version"].as_i64().unwrap() > before + 1, "the parent notices progress below");
    let list = w.run("board_list", json!({}));
    let child = list["boards"].as_array().unwrap().iter().find(|b| b["title"] == "Etikettendrucker").unwrap().clone();
    assert_eq!(child["parent_id"], over["id"]);
}

#[test]
fn undo_restores_every_kind_of_change() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let undo = || w.run("undo", json!({"board": "P"}));
    let a = w.note("P", "a", Some("Offen"));
    w.run("note_done", json!({"note": a}));
    undo();
    assert_eq!((w.at("P", a).as_str(), w.is_done(a)), ("Offen", false));
    w.run("note_update", json!({"note": a, "title": "neu", "body": "Text", "due": "2027-01-08"}));
    undo();
    let n = w.run("note_get", json!({"note": a}));
    assert_eq!((&n["title"], &n["body"], &n["due"]), (&json!("a"), &json!(""), &Value::Null));
    w.run("note_delete", json!({"note": a}));
    undo();
    assert_eq!(w.board("P")["total"], 1);
    let offen = w.board("P")["columns"][0]["id"].clone();
    w.run("column_delete", json!({"column": offen}));
    assert_eq!(w.at("P", a), "");
    undo();
    assert_eq!(w.at("P", a), "Offen");
    w.run("note_to_board", json!({"note": a}));
    undo();
    assert!(w.run("note_get", json!({"note": a}))["child"].is_null());
    assert!(w.core.execute(&w.frank, "board_get", json!({"board": "a"})).is_err());
    undo(); // the creation of the note itself
    assert_eq!(w.board("P")["total"], 0);
}

#[test]
fn undo_never_overwrites_newer_work() {
    let w = world();
    let a = w.note("Übersicht", "a", None);
    w.run("note_update", json!({"note": a, "title": "b"}));
    let changes = w.run("history", json!({"board": "Übersicht"}));
    let first = changes["changes"][0]["id"].clone();
    w.run("note_update", json!({"note": a, "title": "c"}));
    let e = w.core.execute(&w.frank, "undo", json!({"board": "Übersicht", "change": first})).unwrap_err();
    assert_eq!(e.code(), "conflict");
    assert_eq!(w.run("note_get", json!({"note": a}))["title"], "c");
}

#[test]
fn rights_hold_on_every_operation() {
    let w = world();
    let anna = w.person("Anna");
    w.run("board_create", json!({"title": "P"}));
    let a = w.note("P", "geheim", Some("Offen"));
    let column = w.board("P")["columns"][0]["id"].clone();
    let writes = [
        ("board_update", json!({"board": "P", "title": "Q"})),
        ("column_create", json!({"board": "P", "title": "S"})),
        ("column_update", json!({"column": column, "title": "S"})),
        ("column_delete", json!({"column": column})),
        ("note_create", json!({"board": "P", "title": "n"})),
        ("note_update", json!({"note": a, "title": "n"})),
        ("note_move", json!({"note": a, "x": 1, "y": 1})),
        ("note_done", json!({"note": a})),
        ("note_to_board", json!({"note": a})),
        ("note_link_board", json!({"note": a})),
        ("note_delete", json!({"note": a})),
        ("image_add", json!({"note": a, "name": "b", "content_base64": ""})),
        ("undo", json!({"board": "P"})),
        ("member_set", json!({"board": "P", "account": "Anna", "role": "manage"})),
        ("member_remove", json!({"board": "P", "account": "Frank"})),
        ("board_delete", json!({"board": "P"})),
    ];
    // Without access nothing exists, not even as "forbidden".
    for (op, args) in &writes {
        assert_eq!(w.core.execute(&anna, op, args.clone()).unwrap_err().code(), "not_found", "{op}");
    }
    assert_eq!(w.core.execute(&anna, "search", json!({"query": "geheim"})).unwrap()["notes"], json!([]));
    w.run("member_set", json!({"board": "P", "account": "Anna", "role": "read"}));
    for (op, args) in &writes {
        assert_eq!(w.core.execute(&anna, op, args.clone()).unwrap_err().code(), "forbidden", "{op}");
    }
    assert_eq!(w.core.execute(&anna, "note_get", json!({"note": a})).unwrap()["title"], "geheim");
    w.run("member_set", json!({"board": "P", "account": "Anna", "role": "edit"}));
    w.core.execute(&anna, "note_done", json!({"note": a})).unwrap();
    for op in ["member_set", "member_remove", "board_delete"] {
        let args = writes.iter().find(|(o, _)| *o == op).unwrap().1.clone();
        assert_eq!(w.core.execute(&anna, op, args).unwrap_err().code(), "forbidden", "{op}");
    }
    // Accounts belong to the administration.
    assert_eq!(w.core.execute(&anna, "account_create", json!({"kind": "service", "name": "x"})).unwrap_err().code(), "forbidden");
    assert_eq!(w.core.execute(&anna, "account_disable", json!({"account": "Frank"})).unwrap_err().code(), "forbidden");
}

#[test]
fn a_linked_board_without_access_shows_no_title() {
    let w = world();
    let anna = w.person("Anna");
    w.run("member_set", json!({"board": "Übersicht", "account": "Anna", "role": "read"}));
    w.run("board_create", json!({"title": "Vertraulich"}));
    let a = w.note("Übersicht", "Verweis", None);
    w.run("note_link_board", json!({"note": a, "board": "Vertraulich"}));
    let seen = w.core.execute(&anna, "board_get", json!({"board": "Übersicht"})).unwrap();
    assert_eq!(seen["notes"][0]["child"], json!({"accessible": false}));
}

#[test]
fn tokens_work_until_revoked_and_secrets_stay_out_of_mcp() {
    let w = world();
    w.run("account_create", json!({"kind": "service", "name": "KI"}));
    let made = w.run("token_create", json!({"name": "MCP", "account": "KI"}));
    let secret = made["token"].as_str().unwrap();
    let ki = w.core.token(secret, Channel::Mcp).unwrap();
    assert_eq!(w.core.execute(&ki, "token_create", json!({"name": "x"})).unwrap_err().code(), "not_found");
    assert!(!w.run("token_list", json!({})).to_string().contains(secret));
    w.run("token_revoke", json!({"token": made["id"]}));
    assert_eq!(w.core.token(secret, Channel::Mcp).unwrap_err(), CoreError::Unauthenticated);
}

#[test]
fn failed_logins_lock_for_a_while() {
    let w = world();
    for _ in 0..5 {
        assert_eq!(w.core.login("frank@example.org", "falsch").unwrap_err().code(), "invalid");
    }
    assert_eq!(w.core.login("frank@example.org", PW).unwrap_err(), CoreError::RateLimited);
}

#[test]
fn images_are_checked_and_private() {
    let w = world();
    let a = w.note("Übersicht", "a", None);
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let made = w.run("image_add", json!({"note": a, "name": "Punkt", "content_base64": png}));
    assert!(w.run("note_get", json!({"note": a}))["body_html"].as_str().unwrap().contains("<img src=\"/bilder/"));
    assert_eq!(w.core.image(&w.frank, made["id"].as_str().unwrap()).unwrap().0, "image/png");
    assert!(w.core.image(&w.person("Anna"), made["id"].as_str().unwrap()).is_err());
    let e = w.core.execute(&w.frank, "image_add", json!({"note": a, "name": "x", "content_base64": "PHN2Zz4="}));
    assert_eq!(e.unwrap_err().code(), "invalid");
}

#[test]
fn a_deleted_board_comes_back() {
    let w = world();
    let id = w.run("board_create", json!({"title": "P"}))["id"].clone();
    w.run("board_delete", json!({"board": "P"}));
    assert!(w.core.execute(&w.frank, "board_get", json!({"board": "P"})).is_err());
    w.run("board_restore", json!({"id": id}));
    w.board("P");
}

#[test]
fn a_note_moves_to_another_board_and_back() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let a = w.note("Übersicht", "a", None);
    w.run("note_done", json!({"note": a}));
    w.run("note_move", json!({"note": a, "board": "P"}));
    assert_eq!(w.at("P", a), "Erledigt");
    w.run("undo", json!({"board": "Übersicht"}));
    assert_eq!(w.board("Übersicht")["total"], 1);
    assert_eq!(w.board("P")["total"], 0);
}

#[test]
fn icon_and_cover_belong_to_the_note_and_can_be_taken_back() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let (a, b) = (w.note("P", "a", None), w.note("P", "b", None));
    let png = "iVBORw0KGgo=";
    let image = w.run("image_add", json!({"note": a, "name": "x", "content_base64": png, "cover": true}))["id"].clone();
    w.run("note_update", json!({"note": a, "icon": "film"}));
    let note = w.run("note_get", json!({"note": a}));
    assert_eq!((&note["icon"], &note["cover"], &note["body"]), (&json!("film"), &image, &json!("")));
    // Neither unknown icons nor pictures of other notes.
    for args in [json!({"note": a, "icon": "nope"}), json!({"note": b, "cover": image})] {
        assert!(matches!(w.core.execute(&w.frank, "note_update", args), Err(CoreError::Invalid(_))));
    }
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.run("note_get", json!({"note": a}))["icon"], Value::Null);
    w.run("note_update", json!({"note": a, "cover": ""}));
    assert_eq!(w.run("note_get", json!({"note": a}))["cover"], Value::Null);
}

#[test]
fn outside_sign_in_links_only_confirmed_addresses() {
    let w = world();
    let person = |subject: &str, email: &str, verified, admin| External {
        issuer: "https://id.example.org".into(), subject: subject.into(), name: "Neu".into(), email: Some(email.into()), email_verified: verified, admin,
    };
    let who = |e: &External| w.core.session(&w.core.login_external(e).unwrap()).unwrap();
    // A foreign address that nobody confirmed does not open an account.
    assert!(matches!(w.core.login_external(&person("1", "frank@example.org", false, None)), Err(CoreError::Conflict(_))));
    let linked = who(&person("1", "FRANK@example.org", true, Some(false)));
    assert_eq!((linked.id.as_str(), linked.is_admin), (w.frank.id.as_str(), true));
    // A new account follows the role, each time.
    let new = who(&person("2", "neu@example.org", false, Some(true)));
    assert!(new.is_admin && !w.core.has_password(&new.id).unwrap());
    let again = who(&person("2", "anders@example.org", false, Some(false)));
    assert_eq!((again.id.as_str(), again.is_admin), (new.id.as_str(), false));
    assert!(w.core.login("neu@example.org", PW).is_err());
    w.run("account_disable", json!({"account": new.id}));
    assert!(matches!(w.core.login_external(&person("2", "neu@example.org", true, None)), Err(CoreError::Forbidden)));
}

#[test]
fn notes_may_lie_left_of_and_above_the_corner() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let n = w.note("P", "a", None);
    let moved = w.run("note_move", json!({"note": n, "x": -300, "y": -1e9}));
    assert_eq!((&moved["x"], &moved["y"]), (&json!(-300.0), &json!(-20000.0)));
}
