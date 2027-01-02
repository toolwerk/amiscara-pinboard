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

/// Boards that are there, and those in the trash.
fn boards_of(core: &Core, who: &Principal) -> (Vec<String>, Vec<String>) {
    let names = |op: &str| -> Vec<String> {
        let mut v: Vec<String> = core.execute(who, op, json!({})).unwrap()["boards"].as_array().unwrap().iter().map(|b| b["title"].as_str().unwrap().to_owned()).collect();
        v.sort();
        v
    };
    (names("board_list"), names("board_trash"))
}

#[test]
fn a_note_goes_with_its_board_if_one_wants() {
    let core = Core::in_memory().unwrap();
    let alex = core.setup("Alex", "alex@example.org", "ein-langes-passwort").unwrap();
    let run = |op: &str, args: serde_json::Value| core.execute(&alex, op, args).unwrap_or_else(|e| panic!("{op}: {e}"));
    let top = run("board_list", json!({}))["boards"][0]["title"].as_str().unwrap().to_owned();
    for (title, parent) in [("A", top.as_str()), ("B", "A"), ("C", "B"), ("D", "A"), ("E", &top)] {
        run("board_create", json!({"title": title, "parent": parent}));
    }
    let note = |on: &str, title: &str| run("board_get", json!({"board": on}))["notes"].as_array().unwrap().iter().find(|n| n["title"] == title).map(|n| n["id"].clone()).unwrap();
    let all = || boards_of(&core, &alex);
    let list = |v: &[&str]| -> Vec<String> { let mut v: Vec<String> = v.iter().map(|s| (*s).to_owned()).chain([top.clone()]).collect(); v.sort(); v };
    let (a, d) = (note(&top, "A"), note("A", "D"));
    // D also hangs somewhere else, so it has a place without A.
    run("note_create", json!({"board": "E", "title": "Verweis"}));
    run("note_link_board", json!({"note": note("E", "Verweis"), "board": "D"}));

    // Only the note: the board stays and is named.
    let out = run("note_delete", json!({"note": a}));
    assert!(out["left"]["title"] == "A" && out["boards"] == 0);
    assert_eq!(all().0, list(&["A", "B", "C", "D", "E"]));
    run("undo", json!({"board": top}));
    // With it: everything below that would have no place goes too.
    let out = run("note_delete", json!({"note": a, "with_board": true}));
    assert!(out["left"].is_null() && out["boards"] == 3, "{out}");
    assert_eq!(all(), (list(&["D", "E"]), vec!["A".into(), "B".into(), "C".into()]));
    run("undo", json!({"board": top}));
    assert_eq!(all(), (list(&["A", "B", "C", "D", "E"]), vec![]));
    assert_eq!(note(&top, "A"), a);
    // Back from the trash, with the note; undo afterwards does not get in the way.
    run("notes_delete", json!({"notes": [a, note(&top, "E")], "with_boards": true}));
    assert_eq!(all().0, list(&[]));
    let id = run("board_trash", json!({}))["boards"].as_array().unwrap().iter().find(|b| b["title"] == "A").unwrap()["id"].clone();
    run("board_restore", json!({"id": id}));
    assert_eq!((all().0, note(&top, "A")), (list(&["A", "B", "C", "D"]), a.clone()));
    run("undo", json!({"board": top}));
    assert_eq!(all().0, list(&["A", "B", "C", "D", "E"]));
    // The same when the board itself is deleted.
    run("board_delete", json!({"board": "A"}));
    assert_eq!(all().1, ["A", "B", "C"]);
    run("board_restore", json!({"id": id}));
    assert_eq!(all().0, list(&["A", "B", "C", "D", "E"]));
    assert_eq!(note("A", "D"), d);

    // What somebody else manages is not deleted along the way.
    run("account_create", json!({"kind": "person", "name": "Berta", "email": "berta@example.org", "password": "ein-langes-passwort"}));
    run("member_set", json!({"board": top, "account": "Berta", "role": "edit"}));
    run("member_set", json!({"board": "E", "account": "Berta", "role": "read"}));
    let berta = core.session(&core.login("berta@example.org", "ein-langes-passwort").unwrap()).unwrap();
    let e = note(&top, "E");
    assert!(core.execute(&berta, "note_delete", json!({"note": e, "with_board": true})).is_err());
    assert_eq!(core.execute(&berta, "note_delete", json!({"note": a})).unwrap()["left"], json!(null), "she cannot see A and learns nothing of it");
    core.execute(&berta, "note_delete", json!({"note": e})).unwrap();
    assert!(all().0.contains(&"E".to_owned()));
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
    // By title it is her own overview, the other one goes by its id.
    assert_eq!(w.core.execute(&anna, "board_get", json!({"board": "Übersicht"})).unwrap()["total"], 0);
    let seen = w.core.execute(&anna, "board_get", json!({"board": w.board("Übersicht")["id"]})).unwrap();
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
        issuer: "https://id.example.org".into(), subject: subject.into(), name: "Neu".into(), email: Some(email.into()), email_verified: verified, admin, groups: vec![],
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

#[test]
fn a_group_opens_a_board_as_long_as_somebody_belongs_to_it() {
    let w = world();
    let (ada, ben) = (w.person("Ada"), w.person("Ben"));
    let sees = |who: &Principal, op: &str, args: Value| w.core.execute(who, op, args);
    // Everybody starts with an own board, seen by nobody else.
    assert_eq!(sees(&ada, "board_list", json!({})).unwrap()["boards"].as_array().unwrap().len(), 1);
    w.run("board_create", json!({"title": "P"}));
    let n = w.note("P", "a", None);
    w.run("group_create", json!({"name": "Team"}));
    w.run("group_member_add", json!({"group": "team", "account": "Ada"}));
    w.run("member_set", json!({"board": "P", "group": "Team", "role": "read"}));
    assert_eq!(sees(&ada, "board_get", json!({"board": "P"})).unwrap()["role"], "read");
    assert!(sees(&ben, "board_get", json!({"board": "P"})).is_err());
    assert_eq!(sees(&ada, "note_done", json!({"note": n})), Err(CoreError::Forbidden));
    // The highest right counts, whichever way it comes.
    w.run("member_set", json!({"board": "P", "account": "Ada", "role": "edit"}));
    assert_eq!(sees(&ada, "board_get", json!({"board": "P"})).unwrap()["role"], "edit");
    w.run("member_set", json!({"board": "P", "account": "Ada", "role": "read"}));
    w.run("member_set", json!({"board": "P", "group": "Team", "role": "manage"}));
    let board = sees(&ada, "board_get", json!({"board": "P"})).unwrap();
    assert_eq!((&board["role"], board["members"].as_array().unwrap().len()), (&json!("manage"), 2));
    // A board below it opens for the same group.
    w.run("note_to_board", json!({"note": n}));
    assert_eq!(sees(&ada, "board_get", json!({"board": "a"})).unwrap()["role"], "manage");
    // The group does not replace the person who answers for the board.
    assert!(matches!(w.core.execute(&w.frank, "member_remove", json!({"board": "P", "account": "Frank"})), Err(CoreError::Conflict(_))));
    w.run("member_remove", json!({"board": "P", "account": "Ada"}));
    assert!(sees(&ada, "board_get", json!({"board": "P"})).is_ok());
    w.run("group_member_remove", json!({"group": "Team", "account": "Ada"}));
    assert!(sees(&ada, "board_get", json!({"board": "P"})).is_err());
    // What is left: the own board and the one below, which has rights of its own.
    assert_eq!(sees(&ada, "board_list", json!({})).unwrap()["boards"].as_array().unwrap().len(), 2);
    // Only administrators change groups; nobody may take a board by it.
    for (op, args) in [("group_create", json!({"name": "X"})), ("group_member_add", json!({"group": "Team", "account": "Ada"})), ("group_delete", json!({"group": "Team"})),
                       ("account_update", json!({"account": "Ada", "is_admin": true})), ("account_password", json!({"account": "Frank", "password": PW})), ("account_enable", json!({"account": "Ada"}))] {
        assert_eq!(sees(&ada, op, args), Err(CoreError::Forbidden), "{op}");
    }
    w.run("group_delete", json!({"group": "Team"}));
    assert_eq!(w.run("member_list", json!({"board": "P"}))["groups"], json!([]));
}

#[test]
fn groups_of_the_service_follow_every_sign_in() {
    let w = world();
    let come = |groups: &[&str]| {
        let e = External { issuer: "https://id.example.org".into(), subject: "1".into(), name: "Neu".into(), email: None, email_verified: false, admin: None,
            groups: groups.iter().map(|g| (*g).to_owned()).collect() };
        w.core.session(&w.core.login_external(&e).unwrap()).unwrap()
    };
    let who = come(&["/Team", "/Alle/Extern"]);
    let mine = |who: &Principal| w.core.execute(who, "whoami", json!({})).unwrap()["groups"].clone();
    assert_eq!(mine(&who), json!(["Alle/Extern", "Team"]));
    w.run("board_create", json!({"title": "P"}));
    w.run("member_set", json!({"board": "P", "group": "Team", "role": "edit"}));
    assert!(w.core.execute(&who, "board_get", json!({"board": "P"})).is_ok());
    // Not to be ended here, and a local group of that name is another one.
    assert!(w.core.execute(&w.frank, "group_member_remove", json!({"group": "Team", "account": "Neu"})).is_err());
    assert!(w.core.execute(&w.frank, "group_rename", json!({"group": "Team", "name": "X"})).is_err());
    w.run("group_create", json!({"name": "Hier"}));
    w.run("group_member_add", json!({"group": "Hier", "account": "Neu"}));
    let who = come(&[]);
    assert_eq!(mine(&who), json!(["Hier"]));
    assert!(w.core.execute(&who, "board_get", json!({"board": "P"})).is_err());
}

#[test]
fn administrators_look_after_accounts() {
    let w = world();
    let ada = w.person("Ada");
    w.run("account_update", json!({"account": "Ada", "name": "Ada L.", "email": "al@example.org"}));
    w.run("account_password", json!({"account": "Ada L.", "password": "ein-ganz-neues-passwort"}));
    assert!(w.core.login("al@example.org", PW).is_err());
    assert!(w.core.login("al@example.org", "ein-ganz-neues-passwort").is_ok());
    assert!(w.core.execute(&w.frank, "account_update", json!({"account": "Frank", "is_admin": false})).is_err());
    w.run("account_disable", json!({"account": "Ada L."}));
    assert!(w.core.login("al@example.org", "ein-ganz-neues-passwort").is_err());
    let listed = |who: &Principal| w.core.execute(who, "account_list", json!({})).unwrap()["accounts"].as_array().unwrap().len();
    assert_eq!((listed(&w.frank), listed(&ada)), (2, 1));
    w.run("account_enable", json!({"account": "Ada L."}));
    assert!(w.core.login("al@example.org", "ein-ganz-neues-passwort").is_ok());
}

/// Kinds of the unread notifications, the newest first.
fn inbox(w: &World, who: &Principal) -> Vec<String> {
    let all = w.core.execute(who, "notification_list", json!({"unread": true})).unwrap();
    all["notifications"].as_array().unwrap().iter().map(|n| n["kind"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_note_has_somebody_who_looks_after_it() {
    let w = world();
    let anna = w.person("Anna");
    w.run("board_create", json!({"title": "P"}));
    let n = w.note("P", "a", None);
    let give = |who: &str| w.core.execute(&w.frank, "note_update", json!({"note": n, "assignee": who}));
    assert!(give("Anna").is_err(), "she does not see the board");
    w.run("member_set", json!({"board": "P", "account": "Anna", "role": "read"}));
    give("Anna").unwrap();
    give("Anna").unwrap();
    assert_eq!(inbox(&w, &anna), ["assigned"], "told once");
    let hers = w.core.execute(&anna, "assigned_list", json!({})).unwrap();
    assert_eq!((&hers["notes"][0]["title"], &hers["notes"][0]["board"]), (&json!("a"), &json!("P")));
    w.run("undo", json!({"board": "P"}));
    assert!(w.run("note_get", json!({"note": n}))["assignee"].is_null());
    assert!(inbox(&w, &anna).is_empty(), "taken back: nothing to tell any more");
    // „ich“ works for everybody and tells nobody.
    give("ich").unwrap();
    assert!(inbox(&w, &w.frank).is_empty());
    give("Anna").unwrap();
    w.run("member_remove", json!({"board": "P", "account": "Anna"}));
    assert!(inbox(&w, &anna).is_empty() && w.core.execute(&anna, "assigned_list", json!({})).unwrap()["notes"].as_array().unwrap().is_empty());
}

#[test]
fn comments_reach_those_who_are_part_of_it() {
    let w = world();
    let (anna, ben) = (w.person("Anna"), w.person("Ben"));
    w.person("Aussen");
    w.run("board_create", json!({"title": "P"}));
    for who in ["Anna", "Ben"] {
        w.run("member_set", json!({"board": "P", "account": who, "role": "edit"}));
    }
    let n = w.note("P", "a", None);
    let say = |who: &Principal, text: &str| w.core.execute(who, "comment_add", json!({"note": n, "body": text}));
    let first = say(&w.frank, "@Anna, schau mal. @Aussen sieht das nicht.").unwrap()["id"].clone();
    assert_eq!((inbox(&w, &anna), inbox(&w, &ben)), (vec!["mention".to_owned()], vec![]));
    say(&anna, "Mach ich").unwrap();
    assert_eq!(inbox(&w, &w.frank), ["comment"], "who has written hears of the answer");
    let note = w.run("note_get", json!({"note": n}));
    assert_eq!((&note["comments"], &note["comment_list"][0]["mine"], &note["comment_list"][1]["mine"]), (&json!(2), &json!(true), &json!(false)));
    // Words belong to the one who has said them.
    let change = |who: &Principal, op: &str, args: Value| w.core.execute(who, op, args);
    assert!(change(&anna, "comment_update", json!({"comment": first, "body": "x"})).is_err());
    assert!(change(&anna, "comment_delete", json!({"comment": first})).is_err());
    change(&w.frank, "comment_update", json!({"comment": first, "body": "@Anna und @Ben"})).unwrap();
    assert_eq!((inbox(&w, &anna).len(), inbox(&w, &ben)), (1, vec!["mention".to_owned()]), "only the new name is told");
    change(&w.frank, "comment_delete", json!({"comment": first})).unwrap();
    assert!(inbox(&w, &ben).is_empty());
    let last = w.run("history", json!({"board": "P"}))["changes"][0].clone();
    assert!(change(&anna, "undo", json!({"board": "P", "change": last["id"]})).is_err(), "nobody brings back the words of another");
    w.run("undo", json!({"board": "P", "change": last["id"]}));
    assert_eq!(inbox(&w, &ben), ["mention"]);
    change(&ben, "notification_read", json!({"note": n})).unwrap();
    assert!(inbox(&w, &ben).is_empty());
    assert!(say(&w.frank, "  ").is_err());
}

#[test]
fn due_notes_are_told_once_and_letters_hold_only_what_is_wanted() {
    let w = world();
    let anna = w.person("Anna");
    w.run("board_create", json!({"title": "P"}));
    w.run("member_set", json!({"board": "P", "account": "Anna", "role": "edit"}));
    w.run("note_create", json!({"board": "P", "title": "hers", "due": "2027-01-02", "assignee": "Anna"}));
    w.run("note_create", json!({"board": "P", "title": "nobody's", "due": "2027-01-02"}));
    for _ in 0..2 {
        w.core.notify_due("2027-01-01", "2027-01-02").unwrap();
    }
    assert_eq!((inbox(&w, &anna), inbox(&w, &w.frank)), (vec!["due".to_owned(), "assigned".to_owned()], vec!["due".to_owned()]));
    assert!(w.core.notify_letters().unwrap().is_empty(), "nothing goes out unless somebody wants it");
    let set = |args: Value| w.core.execute(&anna, "notify_set", args);
    assert!(set(json!({"ntfy_url": "https://ntfy.example"})).is_err() && set(json!({"ntfy_url": "http://ntfy.example/a"})).is_err() && set(json!({"kinds": ["alles"]})).is_err());
    set(json!({"ntfy_url": "https://ntfy.example/thema", "ntfy_token": "tk_geheim", "kinds": ["mention"]})).unwrap();
    assert!(w.core.notify_letters().unwrap().is_empty(), "what was before is not sent afterwards");
    let n = w.run("search", json!({"query": "hers"}))["notes"][0]["id"].clone();
    w.run("comment_add", json!({"note": n, "body": "ohne Namen"}));
    w.run("comment_add", json!({"note": n, "body": "@Anna"}));
    let letters = w.core.notify_letters().unwrap();
    assert_eq!((letters.len(), letters[0].by_ntfy.len(), letters[0].by_mail.len(), letters[0].ntfy_token.as_str()), (1, 1, 0, "tk_geheim"));
    w.core.notify_sent(&letters[0].by_ntfy, false).unwrap();
    assert!(w.core.notify_letters().unwrap().is_empty());
    let shown = w.core.execute(&anna, "notify_get", json!({})).unwrap();
    assert!(shown["ntfy_has_token"] == true && !shown.to_string().contains("tk_geheim"));
    // Taking the date away and giving it again tells nothing new; another date does.
    w.run("note_update", json!({"note": n, "due": "2027-01-01"}));
    w.core.notify_due("2027-01-01", "2027-01-02").unwrap();
    let due = w.core.execute(&anna, "notification_list", json!({})).unwrap();
    assert_eq!(due["notifications"].as_array().unwrap().iter().filter(|x| x["kind"] == "due").count(), 1, "only the date that holds");
}

#[test]
fn a_board_can_be_taken_away() {
    let w = world();
    let anna = w.person("Anna");
    w.run("board_create", json!({"title": "P"}));
    let n = w.run("note_create", json!({"board": "P", "title": "Lampe", "body": "kaputt", "column": "Offen", "assignee": "ich"}))["id"].clone();
    w.run("comment_add", json!({"note": n, "body": "zwei\nZeilen"}));
    let sub = w.note("P", "Sub", None);
    w.run("note_to_board", json!({"note": sub}));
    let text = w.run("board_export", json!({"board": "P"}))["content"].as_str().unwrap().to_owned();
    assert!(text.starts_with("# P\n\n## Offen\n\n### Lampe\n\nZuständig: ") && text.contains("kaputt") && text.contains("zwei\n> Zeilen"), "{text}");
    let data: Value = serde_json::from_str(w.run("board_export", json!({"board": "P", "format": "json"}))["content"].as_str().unwrap()).unwrap();
    assert_eq!((&data["format"], &data["notes"].as_array().unwrap().len()), (&json!("amiscara-pinboard"), &2));
    let export = w.core.export(&w.frank, "P").unwrap();
    let names: Vec<&str> = export.files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!((export.name.as_str(), names), ("P", vec!["P.md", "P.json", "Sub.md", "Sub.json"]));
    assert!(w.core.export(&anna, "P").is_err() && w.core.execute(&anna, "backup_now", json!({})).is_err());
}

fn titles(w: &World, board: &str) -> Vec<String> {
    w.board(board)["notes"].as_array().unwrap().iter().map(|n| n["title"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn several_notes_change_in_one_step() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    w.run("board_create", json!({"title": "Q"}));
    let ids: Vec<i64> = ["a", "b", "c"].iter().map(|t| w.note("P", t, Some("Offen"))).collect();
    w.run("notes_change", json!({"notes": ids, "done": true, "color": "pink", "add_tags": ["#Garten", "garten", " Eilig "], "assignee": "ich"}));
    for id in &ids {
        let n = w.run("note_get", json!({"note": id}));
        assert_eq!((&n["done"], &n["color"], &n["tags"]), (&json!(true), &json!("pink"), &json!(["Garten", "Eilig"])));
        assert_eq!(w.at("P", *id), "Erledigt");
    }
    w.run("undo", json!({"board": "P"}));
    assert!(ids.iter().all(|id| w.at("P", *id) == "Offen" && !w.is_done(*id) && w.run("note_get", json!({"note": id}))["tags"] == json!([])), "one step back for all");
    w.run("notes_change", json!({"notes": ids[..2], "board": "Q"}));
    assert_eq!((titles(&w, "P").len(), titles(&w, "Q").len()), (1, 2));
    let err = |args: Value| w.core.execute(&w.frank, "notes_change", args).is_err();
    assert!(err(json!({"notes": ids, "done": true})), "two boards");
    assert!(err(json!({"notes": []})) && err(json!({"notes": [ids[2]]})));
    let anna = w.person("Anna");
    assert!(w.core.execute(&anna, "notes_change", json!({"notes": [ids[2]], "done": true})).is_err());
    w.run("notes_delete", json!({"notes": ids[..2]}));
    assert!(titles(&w, "Q").is_empty());
    w.run("undo", json!({"board": "Q"}));
    assert_eq!(titles(&w, "Q").len(), 2);
}

#[test]
fn tags_are_found_and_keep_their_spelling() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    w.run("note_create", json!({"board": "P", "title": "a", "tags": ["Garten"]}));
    w.run("note_create", json!({"board": "P", "title": "Garten fegen", "tags": ["GARTEN", "Haus"]}));
    assert_eq!(w.run("tag_list", json!({"board": "P"}))["tags"], json!([{"name": "Garten", "total": 2, "open": 2}, {"name": "Haus", "total": 1, "open": 1}]));
    let hits = |q: &str| w.run("search", json!({"query": q}))["notes"].as_array().unwrap().len();
    assert_eq!((hits("#haus"), hits("#fegen"), hits("fegen")), (1, 0, 1));
    assert!(w.core.execute(&w.frank, "note_create", json!({"board": "P", "title": "x", "tags": ["a,b"]})).is_err());
    let anna = w.person("Anna");
    assert_eq!(w.core.execute(&anna, "tag_list", json!({})).unwrap()["tags"], json!([]));
}

#[test]
fn a_note_comes_again() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    assert!(w.core.execute(&w.frank, "note_create", json!({"board": "P", "title": "x", "repeat": "week"})).is_err(), "not without a date");
    let n = w.run("note_create", json!({"board": "P", "title": "Müll", "column": "Offen", "body": "- [x] raus", "due": "2099-01-05", "repeat": "week", "assignee": "ich", "tags": ["Haus"]}))["id"].as_i64().unwrap();
    w.run("note_done", json!({"note": n}));
    let all = w.board("P")["notes"].as_array().unwrap().clone();
    let next = all.iter().find(|x| x["id"] != n).unwrap();
    assert_eq!((&next["due"], &next["repeat"], &next["body"], &next["tags"], &next["assignee"]["name"]), (&json!("2099-01-12"), &json!("week"), &json!("- [ ] raus"), &json!(["Haus"]), &json!("Frank")));
    assert_eq!(w.at("P", next["id"].as_i64().unwrap()), "Offen");
    assert!(w.run("note_get", json!({"note": n}))["repeat"].is_null(), "only one of them goes on");
    w.run("undo", json!({"board": "P"}));
    assert_eq!((titles(&w, "P").len(), &w.run("note_get", json!({"note": n}))["repeat"]), (1, &json!("week")));
    // Into the column for finished notes is the same.
    w.run("note_move", json!({"note": n, "column": "Erledigt"}));
    assert_eq!(titles(&w, "P").len(), 2);
    w.run("undo", json!({"board": "P"}));
    w.run("note_update", json!({"note": n, "due": ""}));
    assert!(w.run("note_get", json!({"note": n}))["repeat"].is_null());
}

#[test]
fn a_template_makes_new_boards() {
    let w = world();
    let anna = w.person("Anna");
    w.run("board_create", json!({"title": "Fest"}));
    w.run("member_set", json!({"board": "Fest", "account": "Anna", "role": "read"}));
    let n = w.run("note_create", json!({"board": "Fest", "title": "Musik", "column": "In Arbeit", "body": "- [x] Band", "due": "2099-01-01", "assignee": "ich", "tags": ["Saal"]}))["id"].clone();
    let img = w.run("image_add", json!({"note": n, "name": "Plan", "content_base64": "iVBORw0KGgo="}))["id"].as_str().unwrap().to_owned();
    w.run("note_done", json!({"note": n}));
    let sub = w.note("Fest", "Einkauf", None);
    w.run("note_to_board", json!({"note": sub}));
    w.note("Einkauf", "Brot", Some("Offen"));
    w.run("board_update", json!({"board": "Fest", "template": true}));
    w.run("board_copy", json!({"board": "Fest", "title": "Sommerfest", "parent": "Übersicht"}));
    let b = w.board("Sommerfest");
    let music = b["notes"].as_array().unwrap().iter().find(|x| x["title"] == "Musik").unwrap().clone();
    assert_eq!((&b["template"], b["columns"].as_array().unwrap().len()), (&json!(false), 3));
    assert!(music["done"] == false && music["due"].is_null() && music["assignee"].is_null() && music["tags"] == json!(["Saal"]));
    assert_eq!(w.at("Sommerfest", music["id"].as_i64().unwrap()), "In Arbeit");
    let body = music["body"].as_str().unwrap();
    assert!(body.starts_with("- [ ] Band") && body.contains("/bilder/") && !body.contains(&img), "{body}");
    let child = b["notes"].as_array().unwrap().iter().find(|x| x["title"] == "Einkauf").unwrap()["child"].clone();
    assert_eq!(w.run("board_get", json!({"board": child["id"]}))["notes"][0]["title"], "Brot");
    assert_eq!(w.run("board_list", json!({}))["boards"].as_array().unwrap().len(), 5);
    // Who may read a template makes an own board from what she sees.
    let hers = w.core.execute(&anna, "board_copy", json!({"board": "Fest", "title": "Annas Fest"})).unwrap();
    let hers = w.core.execute(&anna, "board_get", json!({"board": hers["id"]})).unwrap();
    assert_eq!(hers["role"], "manage");
    w.run("undo", json!({"board": "Übersicht"}));
    assert!(w.core.execute(&w.frank, "board_get", json!({"board": "Sommerfest"})).is_err());
}

#[test]
fn finished_notes_go_to_the_archive_and_still_count() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let (a, b) = (w.note("P", "alt", Some("Offen")), w.note("P", "offen", Some("Offen")));
    w.run("note_done", json!({"note": a}));
    assert!(w.core.execute(&w.frank, "notes_change", json!({"notes": [b], "archived": true})).is_err(), "only finished ones");
    assert_eq!(w.run("board_archive", json!({"board": "P", "days": 1}))["archived"], 0);
    assert_eq!(w.run("board_archive", json!({"board": "P"}))["archived"], 1);
    let p = w.board("P");
    assert_eq!((titles(&w, "P"), &p["done"], &p["total"], &p["archived"]), (vec!["offen".to_owned()], &json!(1), &json!(2), &json!(1)));
    assert_eq!(w.run("archive_list", json!({"board": "P", "query": "al"}))["notes"][0]["id"], a);
    assert_eq!(w.run("search", json!({"query": "alt"}))["notes"][0]["archived"], true);
    w.run("undo", json!({"board": "P"}));
    assert_eq!(titles(&w, "P").len(), 2);
    w.run("notes_change", json!({"notes": [a], "archived": true}));
    w.run("note_done", json!({"note": a, "done": false}));
    assert_eq!((titles(&w, "P").len(), w.at("P", a)), (2, "Offen".to_owned()), "opened again it is back");
    // By itself, in the name of somebody who manages the board.
    w.run("note_done", json!({"note": a}));
    w.run("board_update", json!({"board": "P", "archive_after": 1}));
    w.core.archive_old().unwrap();
    assert_eq!(titles(&w, "P").len(), 2, "not yet");
}

#[test]
fn arrows_join_notes_of_one_board() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    w.run("board_create", json!({"title": "Q"}));
    let (a, b, c) = (w.note("P", "a", None), w.note("P", "b", Some("Offen")), w.note("Q", "c", None));
    let id = w.run("arrow_create", json!({"from": a, "to": b, "label": "dann"}))["id"].clone();
    let err = |from: i64, to: i64| w.core.execute(&w.frank, "arrow_create", json!({"from": from, "to": to})).is_err();
    assert!(err(a, b) && err(a, a) && err(a, c));
    assert_eq!(w.board("P")["arrows"], json!([{"id": id, "from": a, "to": b, "label": "dann"}]));
    w.run("arrow_update", json!({"arrow": id, "flip": true, "label": ""}));
    assert_eq!(w.board("P")["arrows"], json!([{"id": id, "from": b, "to": a, "label": ""}]));
    // It goes and comes with its notes.
    w.run("note_move", json!({"note": b, "board": "Q"}));
    assert_eq!((&w.board("P")["arrows"], &w.board("Q")["arrows"]), (&json!([]), &json!([])));
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.board("P")["arrows"].as_array().unwrap().len(), 1);
    w.run("arrow_delete", json!({"arrow": id}));
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.board("P")["arrows"].as_array().unwrap().len(), 1);
    let anna = w.person("Anna");
    assert!(w.core.execute(&anna, "arrow_delete", json!({"arrow": id})).is_err());
}

#[test]
fn an_area_takes_along_what_lies_inside() {
    let w = world();
    w.run("board_create", json!({"title": "P", "columns": []}));
    let at = |title: &str, x: f64, y: f64| w.run("note_create", json!({"board": "P", "title": title, "x": x, "y": y}))["id"].as_i64().unwrap();
    let (inside, outside) = (at("drin", 150.0, 150.0), at("draußen", 900.0, 150.0));
    let big = w.run("area_create", json!({"board": "P", "title": "Ideen", "x": 100, "y": 100, "w": 600, "h": 400}))["id"].clone();
    w.run("area_create", json!({"board": "P", "title": "klein", "x": 200, "y": 200, "w": 100, "h": 100}));
    w.run("area_update", json!({"area": big, "x": 300, "y": 50, "with_content": true}));
    let place = |id: i64| { let n = w.run("note_get", json!({"note": id})); (n["x"].as_f64().unwrap(), n["y"].as_f64().unwrap()) };
    assert_eq!((place(inside), place(outside)), ((350.0, 100.0), (900.0, 150.0)));
    assert_eq!(w.board("P")["areas"][1]["x"], 400.0);
    w.run("undo", json!({"board": "P"}));
    assert_eq!((place(inside), &w.board("P")["areas"][0]["x"]), ((150.0, 150.0), &json!(100.0)));
    assert!(w.core.execute(&w.frank, "area_update", json!({"area": big, "w": 10})).is_err());
    w.run("area_delete", json!({"area": big}));
    assert_eq!(w.board("P")["notes"].as_array().unwrap().len(), 2);
    w.run("board_create", json!({"title": "K", "arrangement": "columns"}));
    assert!(w.core.execute(&w.frank, "area_create", json!({"board": "K", "title": "x", "x": 0, "y": 0, "w": 100, "h": 100})).is_err());
}

#[test]
fn files_hang_on_a_note_and_come_along_with_a_copy() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let (n, m) = (w.note("P", "a", None), w.note("P", "b", None));
    w.run("arrow_create", json!({"from": n, "to": m}));
    w.run("area_create", json!({"board": "P", "title": "B", "x": 0, "y": 0, "w": 300, "h": 300}));
    let f = w.run("file_add", json!({"note": n, "name": "../ordner/Notiz.txt", "content_base64": "SGFsbG8="}))["id"].clone();
    assert_eq!(w.run("file_get", json!({"file": f})), json!({"note": n, "name": "Notiz.txt", "text": "Hallo"}));
    w.run("file_delete", json!({"file": f}));
    assert!(w.core.execute(&w.frank, "file_get", json!({"file": f})).is_err());
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.run("file_get", json!({"file": f}))["text"], "Hallo", "the content is still there");
    let copy = w.run("board_copy", json!({"board": "P", "title": "Q"}))["id"].clone();
    let q = w.run("board_get", json!({"board": copy}));
    assert_eq!((q["arrows"].as_array().unwrap().len(), q["areas"].as_array().unwrap().len(), &q["notes"][0]["files"]), (1, 1, &json!(1)));
    let export = w.core.export(&w.frank, "P").unwrap();
    assert!(export.files.iter().any(|(p, b)| p.starts_with("anhaenge/") && p.ends_with("-Notiz.txt") && b == b"Hallo"));
    let text = String::from_utf8(export.files.iter().find(|(p, _)| p == "P.md").unwrap().1.clone()).unwrap();
    assert!(text.contains("Pfeil zu „b“") && text.contains("[Notiz.txt](<anhaenge/"), "{text}");
    let anna = w.person("Anna");
    assert!(w.core.file(&anna, f.as_str().unwrap()).is_err());
}

/// Everything a guest gets, as one text, to look for what must not be there.
fn guest_sees(core: &Core, token: &str, notes: &[i64]) -> String {
    let mut all = core.guest_board(token, None).unwrap().to_string();
    for n in notes {
        all += &core.guest_note(token, *n).unwrap().to_string();
    }
    all
}

#[test]
fn a_read_link_shows_one_board_and_nothing_else() {
    let core = Core::in_memory().unwrap();
    let alex = core.setup("Alex Beispiel", "alex@example.org", "ein-langes-passwort").unwrap();
    let run = |op: &str, args: Value| core.execute(&alex, op, args).unwrap();
    run("account_create", json!({"kind": "person", "name": "Berta Geheim", "email": "berta@example.org", "password": "ein-langes-passwort"}));
    for title in ["Offen für alle", "Intern"] {
        run("board_create", json!({"title": title}));
    }
    run("member_set", json!({"board": "Offen für alle", "account": "Berta Geheim", "role": "manage"}));
    let note = |board: &str, title: &str, body: &str| run("note_create", json!({"board": board, "title": title, "body": body}))["id"].as_i64().unwrap();
    let (fest, intern) = (note("Offen für alle", "Fest", "Am **Samstag**"), note("Intern", "Streng vertraulich", ""));
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let picture = run("image_add", json!({"note": fest, "name": "a", "content_base64": png}))["id"].as_str().unwrap().to_owned();
    let foreign = run("image_add", json!({"note": intern, "name": "b", "content_base64": png}))["id"].as_str().unwrap().to_owned();
    let file = run("file_add", json!({"note": fest, "name": "Vertrag.txt", "content_base64": "aGFsbG8="}))["id"].as_str().unwrap().to_owned();
    let hidden = run("file_add", json!({"note": intern, "name": "Gehalt.txt", "content_base64": "aGFsbG8="}))["id"].as_str().unwrap().to_owned();
    run("note_update", json!({"note": fest, "assignee": "Berta Geheim"}));
    run("comment_add", json!({"note": fest, "body": "Nur unter uns"}));
    let below = note("Offen für alle", "Kasse", "");
    run("note_to_board", json!({"note": below}));
    let child = run("note_get", json!({"note": below}))["child"]["id"].as_str().unwrap().to_owned();

    let token = |args: Value| run("read_link_create", args)["path"].as_str().unwrap().strip_prefix("/lesen/").unwrap().to_owned();
    let bare = token(json!({"board": "Offen für alle", "name": "Nachbarn"}));
    let all = guest_sees(&core, &bare, &[fest, below]);
    assert!(all.contains("<strong>Samstag</strong>") && all.contains(&format!("/lesen/{bare}/bilder/{picture}")));
    for secret in ["Berta", "Alex", "example.org", "Nur unter uns", "Vertrag", "vertraulich", "Intern", alex.id.as_str(), child.as_str(), "angelegt"] {
        assert!(!all.contains(secret), "{secret} in {all}");
    }
    assert!(core.guest_image(&bare, &picture).is_ok());
    assert!(core.guest_image(&bare, &foreign).is_err() && core.guest_note(&bare, intern).is_err());
    assert!(core.guest_file(&bare, &file).is_err(), "files only if the link says so");

    let wide = token(json!({"board": "Offen für alle", "name": "Team", "days": 0, "files": true, "people": true}));
    let all = guest_sees(&core, &wide, &[fest]);
    assert!(all.contains("Berta Geheim") && all.contains("Nur unter uns") && all.contains("Vertrag.txt") && !all.contains("example.org"));
    assert_eq!(core.guest_file(&wide, &file).unwrap(), ("Vertrag.txt".into(), b"hallo".to_vec()));
    assert!(core.guest_file(&wide, &hidden).is_err());

    let version = core.guest_board(&bare, None).unwrap()["version"].as_i64();
    assert_eq!(core.guest_board(&bare, version).unwrap()["unchanged"], true);
    run("note_done", json!({"note": fest}));
    run("board_archive", json!({"board": "Offen für alle"}));
    assert!(core.guest_note(&bare, fest).is_err() && core.guest_image(&bare, &picture).is_err() && core.guest_file(&wide, &file).is_err(), "what is in the archive is out of sight");
}

#[test]
fn a_read_link_ends() {
    let core = Core::in_memory().unwrap();
    let alex = core.setup("Alex Beispiel", "alex@example.org", "ein-langes-passwort").unwrap();
    let run = |op: &str, args: Value| core.execute(&alex, op, args).unwrap();
    let berta = run("account_create", json!({"kind": "person", "name": "Berta", "email": "berta@example.org", "password": "ein-langes-passwort"}))["id"].as_str().unwrap().to_owned();
    let berta = pinboard_core::Principal { id: berta, name: "Berta".into(), kind: "person".into(), is_admin: false, channel: Channel::Web, lang: pinboard_core::lang::Lang::De };
    run("board_create", json!({"title": "P"}));
    let share = |role: &str| run("member_set", json!({"board": "P", "account": "Berta", "role": role}));
    let create = |who: &pinboard_core::Principal| core.execute(who, "read_link_create", json!({"board": "P", "name": "N"})).map(|v| v["path"].as_str().unwrap()[7..].to_owned());
    let open = |token: &str| core.guest_enter(token).is_ok();

    share("edit");
    assert!(create(&berta).is_err(), "only who manages");
    assert!(core.execute(&berta, "read_link_list", json!({"board": "P"})).is_err());
    share("manage");
    let hers = create(&berta).unwrap();
    assert!(open(&hers) && !open("") && !open("abc") && !open(&hers[1..]));
    let state = || run("read_link_list", json!({"board": "P"}))["read_links"][0]["state"].as_str().unwrap().to_owned();
    share("edit");
    assert!(!open(&hers), "it lives from the right of its maker");
    assert_eq!(state(), "no_right");
    share("manage");
    assert!(open(&hers));
    run("account_disable", json!({"account": "Berta"}));
    assert!(!open(&hers));

    let own = create(&alex).unwrap();
    run("board_delete", json!({"board": "P"}));
    assert!(!open(&own));
    let id = run("board_trash", json!({}))["boards"][0]["id"].clone();
    run("board_restore", json!({"id": id}));
    assert!(open(&own));
    let links = run("read_link_list", json!({"board": "P"}));
    assert_eq!(links["read_links"][0]["path"], format!("/lesen/{own}"));
    let ai = pinboard_core::Principal { channel: Channel::Mcp, ..alex.clone() };
    assert!(core.execute(&ai, "read_link_list", json!({"board": "P"})).unwrap()["read_links"][0]["path"].is_null(), "no address for a language model");
    assert!(core.execute(&ai, "read_link_create", json!({"board": "P", "name": "N"})).is_err());
    run("read_link_delete", json!({"read_link": links["read_links"][0]["id"]}));
    assert!(!open(&own));
    assert!(core.execute(&alex, "read_link_create", json!({"board": "P", "name": "N", "days": -1})).is_err());
}

#[test]
fn the_calendar_and_the_look_back_go_over_all_boards() {
    let w = world();
    let anna = w.person("Anna");
    for b in ["P", "Q"] {
        w.run("board_create", json!({"title": b}));
    }
    w.run("member_set", json!({"board": "P", "account": "Anna", "role": "read"}));
    let day = pinboard_core::util::day;
    let note = |board: &str, title: &str, due: i64| w.run("note_create", json!({"board": board, "title": title, "due": day(due)}))["id"].as_i64().unwrap();
    let (late, soon, other) = (note("P", "spät", -3), note("P", "bald", 2), note("Q", "fremd", 2));
    note("P", "fern", 40);
    let done = w.note("P", "fertig", None);
    w.run("note_done", json!({"note": done}));
    w.run("note_update", json!({"note": soon, "assignee": "Anna"}));
    let ids = |v: &Value| v["notes"].as_array().unwrap().iter().map(|n| n["id"].as_i64().unwrap()).collect::<Vec<_>>();

    let month = |who: &Principal, more: Value| {
        let mut args = json!({"from": day(-5), "to": day(30)});
        args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        ids(&w.core.execute(who, "calendar", args).unwrap())
    };
    assert_eq!(month(&w.frank, json!({})), [late, soon, other]);
    assert_eq!(month(&w.frank, json!({"board": "Q"})), [other]);
    assert_eq!(month(&anna, json!({})), [late, soon], "only boards one may see");
    assert_eq!(month(&anna, json!({"mine": true})), [soon]);
    for bad in [json!({"from": day(1), "to": day(0)}), json!({"from": day(0), "to": day(900)}), json!({"from": "morgen", "to": day(0)})] {
        assert!(w.core.execute(&w.frank, "calendar", bad).is_err());
    }

    let r = w.run("review", json!({}));
    assert_eq!((ids(&r["done"]), ids(&r["overdue"]), ids(&r["next"])), (vec![done], vec![late], vec![soon, other]));
    assert_eq!((r["created"]["total"].as_i64(), r["quiet"]["total"].as_i64()), (Some(5), Some(0)));
    let hers = w.core.execute(&anna, "review", json!({})).unwrap();
    assert!(!hers.to_string().contains("fremd"));
    let before = w.run("review", json!({"from": day(-14), "to": day(-8)}));
    assert_eq!((before["done"]["total"].as_i64(), before["created"]["total"].as_i64()), (Some(0), Some(0)));
    w.run("board_delete", json!({"board": "Q"}));
    assert_eq!(month(&w.frank, json!({})), [late, soon]);
}

#[test]
fn the_weekly_mail_goes_out_once_a_week() {
    let w = world();
    let monday = pinboard_core::util::day(7);
    let due = || w.core.weekly_letters(&pinboard_core::util::day(-3), &pinboard_core::util::day(3), &monday, 60).unwrap();
    assert!(due().is_empty(), "only for those who want it");
    assert!(w.core.execute(&w.frank, "notify_set", json!({"weekly": "immer"})).is_err());
    w.run("notify_set", json!({"weekly": "all"}));
    assert_eq!(w.run("notify_get", json!({}))["weekly"], "all");
    assert!(w.core.weekly_letters("2020-01-06", "2020-01-12", "2020-01-13", 0).unwrap().is_empty(), "not for a week before it was wanted");
    w.note("Übersicht", "neu", None);
    let letters = due();
    assert_eq!((letters.len(), letters[0].email.as_str(), letters[0].review["created"]["total"].as_i64()), (1, "frank@example.org", Some(1)));
    w.core.weekly_sent(&letters[0].account, &monday).unwrap();
    assert!(due().is_empty());
}

#[test]
fn a_time_reminds_whoever_looks_after_the_note() {
    let w = world();
    let anna = w.person("Anna");
    w.run("board_create", json!({"title": "P"}));
    w.run("member_set", json!({"board": "P", "account": "Anna", "role": "edit"}));
    let made = w.run("note_create", json!({"board": "P", "title": "Abholen", "due": "2027-01-08 15:30", "assignee": "Anna"}));
    let n = made["id"].clone();
    let now = || { let x = w.run("note_get", json!({"note": n})); (x["due"].clone(), x["due_time"].clone(), x["remind"].clone()) };
    assert_eq!(now(), (json!("2027-01-08"), json!("15:30"), json!(0)), "a time comes with a reminder");
    // A day alone leaves the time, no day takes all of it.
    w.run("note_update", json!({"note": n, "due": "2027-01-09", "remind": 60}));
    assert_eq!(now(), (json!("2027-01-09"), json!("15:30"), json!(60)));
    let odd = |args: Value| w.core.execute(&w.frank, "note_update", args).is_err();
    let plain = w.note("P", "ohne", None);
    assert!(odd(json!({"note": plain, "remind": 5})) && odd(json!({"note": plain, "time": "10:00"})) && odd(json!({"note": n, "remind": 999_999})) && odd(json!({"note": n, "time": "25:00"})));

    let tick = |now: &str| w.core.notify_reminders("2027-01-09T00:00", now).unwrap();
    let heard = |who: &Principal| inbox(&w, who).iter().filter(|k| *k == "remind").count();
    tick("2027-01-09T14:29");
    assert_eq!(heard(&anna), 0);
    tick("2027-01-09T14:30");
    tick("2027-01-09T14:30");
    tick("2027-01-09T14:31");
    assert_eq!((heard(&anna), heard(&w.frank)), (1, 0), "once, and only to her");
    // Put off: the old one is no longer true, the new one comes in time.
    w.run("note_update", json!({"note": n, "time": "18:00", "remind": 0}));
    assert_eq!(heard(&anna), 0);
    tick("2027-01-09T18:02");
    assert_eq!(heard(&anna), 1);
    // Nobody looks after it: whoever wanted the reminder hears it.
    w.run("note_update", json!({"note": n, "assignee": "", "time": "19:00"}));
    tick("2027-01-09T19:00");
    assert_eq!((heard(&anna), heard(&w.frank)), (0, 1));
    w.run("note_update", json!({"note": n, "time": ""}));
    assert_eq!(now(), (json!("2027-01-09"), Value::Null, Value::Null));
    w.run("undo", json!({"board": "P"}));
    assert_eq!(now().1, json!("19:00"));

    // Coming again keeps the time.
    let r = w.run("note_create", json!({"board": "P", "title": "Probe", "due": "2027-01-04 20:00", "repeat": "week", "remind": 15}))["id"].clone();
    w.run("note_done", json!({"note": r, "done": true}));
    let again = w.run("search", json!({"query": "Probe"}))["notes"].as_array().unwrap().iter().find(|x| x["done"] == false).unwrap()["id"].clone();
    let again = w.run("note_get", json!({"note": again}));
    assert_eq!((&again["due_time"], &again["remind"]), (&json!("20:00"), &json!(15)));
}

#[test]
fn a_calendar_address_shows_what_its_owner_may_see() {
    let w = world();
    let anna = w.person("Anna");
    for (board, notes) in [("P", vec![("hers", "2027-01-08 15:30", "Anna"), ("his", "2027-01-09", "ich")]), ("Q", vec![("secret", "2027-01-10", "")])] {
        w.run("board_create", json!({"title": board}));
        if board == "P" {
            w.run("member_set", json!({"board": "P", "account": "Anna", "role": "read"}));
        }
        for (title, due, who) in notes {
            w.run("note_create", json!({"board": board, "title": title, "due": due, "assignee": who}));
        }
    }
    let make = |args: Value| {
        let made = w.core.execute(&anna, "feed_create", args).unwrap();
        (made["id"].clone(), made["path"].as_str().unwrap().trim_start_matches("/kalender/").trim_end_matches(".ics").to_owned())
    };
    let titles = |token: &str| w.core.feed(token).map(|f| { let mut t: Vec<_> = f.entries.into_iter().map(|e| e.title).collect(); t.sort(); t });
    let (mine, all, board) = (make(json!({})), make(json!({"scope": "all"})), make(json!({"board": "P"})));
    assert_eq!(titles(&mine.1).unwrap(), ["hers"]);
    assert_eq!(titles(&all.1).unwrap(), ["hers", "his"]);
    assert_eq!(titles(&board.1).unwrap(), ["hers", "his"]);
    assert!(w.core.execute(&anna, "feed_create", json!({"board": "Q"})).is_err());
    assert!(w.core.feed("falsch").is_err());
    let list = w.core.execute(&anna, "feed_list", json!({})).unwrap();
    assert!(list["feeds"].as_array().unwrap().len() == 3 && list.to_string().contains(&mine.1));
    assert!(w.run("feed_list", json!({}))["feeds"].as_array().unwrap().is_empty(), "only the own ones");
    assert!(w.core.execute(&w.frank, "feed_delete", json!({"feed": mine.0})).is_err());
    // Done notes go, and with the right the whole board.
    let his = w.run("search", json!({"query": "his"}))["notes"][0]["id"].clone();
    w.run("note_done", json!({"note": his, "done": true}));
    assert_eq!(titles(&all.1).unwrap(), ["hers"]);
    w.run("member_remove", json!({"board": "P", "account": "Anna"}));
    assert!(titles(&board.1).is_err() && titles(&all.1).unwrap().is_empty());
    w.core.execute(&anna, "feed_delete", json!({"feed": all.0})).unwrap();
    assert!(titles(&all.1).is_err());
}

#[test]
fn a_board_says_when_its_notes_fade() {
    let w = world();
    w.run("board_create", json!({"title": "P"}));
    let n = w.note("P", "liegt", None);
    assert_eq!(w.board("P")["fade_after"], 0);
    w.run("board_update", json!({"board": "P", "fade_after": 14}));
    let b = w.board("P");
    assert!(b["fade_after"] == 14 && b["notes"][0]["touched_at"].is_string());
    let before = b["notes"][0]["touched_at"].as_str().unwrap().to_owned();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    w.run("comment_add", json!({"note": n, "body": "noch da"}));
    assert!(w.board("P")["notes"][0]["touched_at"].as_str().unwrap() > before.as_str(), "a comment counts");
    w.run("undo", json!({"board": "P"}));
    assert!(w.core.execute(&w.frank, "board_update", json!({"board": "P", "fade_after": -1})).is_err());
}

#[test]
fn contributions_wait_until_somebody_takes_them() {
    let w = world();
    let (anna, ben) = (w.person("Anna"), w.person("Ben"));
    w.run("board_create", json!({"title": "Fest", "columns": ["Wünsche", "Erledigt"]}));
    for (who, role) in [("Anna", "edit"), ("Ben", "read")] {
        w.run("member_set", json!({"board": "Fest", "account": who, "role": role}));
    }
    let make = |who: &Principal, args: Value| w.core.execute(who, "entry_link_create", args);
    assert_eq!(make(&anna, json!({"board": "Fest", "title": "x"})).unwrap_err(), CoreError::Forbidden, "only who may share it");
    let token = |made: &Value| made["path"].as_str().unwrap().trim_start_matches("/mitmachen/").to_owned();
    let made = make(&w.frank, json!({"board": "Fest", "title": "Was fehlt euch?", "column": "Wünsche", "color": "pink"})).unwrap();
    let t = token(&made);
    assert!(w.core.entry_call(&t).unwrap().title == "Was fehlt euch?" && w.core.entry_call("falsch").is_err());
    assert!(w.core.guest_board(&t, None).is_err(), "the board stays closed");

    let give = |text: &str, name: &str| w.core.entry_add(&t, text, name);
    give("Mehr Bänke\nam Weiher", "Maxi").unwrap();
    give("Mehr Bänke\nam Weiher", "Maxi").unwrap();
    give("@Anna bitte", "").unwrap();
    give("Blödsinn", "").unwrap();
    assert!(give("  ", "x").is_err() && give(&"a".repeat(1001), "").is_err());
    let b = w.board("Fest");
    assert!(b["entries"] == 3 && b["notes"].as_array().unwrap().is_empty(), "twice the same is one, and nothing hangs there yet");
    assert_eq!(inbox(&w, &w.frank), ["entry"], "one message, however many come");
    assert_eq!(w.core.execute(&ben, "board_get", json!({"board": "Fest"})).unwrap()["entries"], 0);
    assert!(w.core.execute(&ben, "entry_list", json!({"board": "Fest"})).is_err());

    let all = w.core.execute(&anna, "entry_list", json!({"board": "Fest"})).unwrap()["entries"].clone();
    let id = |i: usize| all[i]["id"].as_i64().unwrap();
    assert!(w.core.execute(&ben, "entry_accept", json!({"entries": [id(0)]})).is_err());
    w.core.execute(&anna, "entry_accept", json!({"entries": [id(0), id(1)]})).unwrap();
    let b = w.board("Fest");
    let n = &b["notes"][0];
    assert!(n["title"] == "Mehr Bänke" && n["body"] == "am Weiher\n\nVon Maxi" && n["color"] == "pink", "{n}");
    assert!(w.at("Fest", n["id"].as_i64().unwrap()) == "Wünsche" && b["entries"] == 1);
    assert!(!inbox(&w, &anna).contains(&"mention".to_owned()), "a stranger calls nobody");
    assert!(w.core.execute(&anna, "entry_accept", json!({"entries": [id(0)]})).is_err(), "only once");
    // One step back: the notes go, the contributions wait again.
    w.core.execute(&anna, "undo", json!({"board": "Fest"})).unwrap();
    let b = w.board("Fest");
    assert!(b["entries"] == 3 && b["notes"].as_array().unwrap().is_empty());
    w.run("entry_refuse", json!({"entries": [id(2)]}));
    assert!(inbox(&w, &w.frank).is_empty() || w.board("Fest")["entries"] == 2);
    w.run("undo", json!({"board": "Fest"}));
    assert_eq!(w.board("Fest")["entries"], 3);

    // The flood stays outside.
    let mut came = 0;
    while give(&format!("Nummer {came}"), "").is_ok() {
        came += 1;
        assert!(came < 100, "no limit");
    }
    assert_eq!(give("noch einer", "").unwrap_err(), CoreError::RateLimited);

    // An open one shows the board, but no names; who loses the right closes it.
    let open = token(&make(&w.frank, json!({"board": "Fest", "title": "Offen", "show_board": true})).unwrap());
    let seen = w.core.guest_board(&open, None).unwrap();
    assert!(seen["title"] == "Fest" && seen["entries"].is_null() && seen["members"] == json!([]));
    w.run("member_set", json!({"board": "Fest", "account": "Anna", "role": "manage"}));
    let hers = token(&make(&anna, json!({"board": "Fest", "title": "Von Anna", "ask_name": false})).unwrap());
    w.core.entry_add(&hers, "geht", "Name bleibt weg").unwrap();
    w.run("member_set", json!({"board": "Fest", "account": "Anna", "role": "edit"}));
    assert!(w.core.entry_add(&hers, "geht nicht", "").is_err());
    w.run("entry_link_delete", json!({"entry_link": made["id"]}));
    assert!(give("zu spät", "").is_err() && w.board("Fest")["entries"].as_i64().unwrap() > 3, "what came stays");
}

#[test]
fn contributions_find_a_free_place_in_their_area() {
    let w = world();
    w.run("board_create", json!({"title": "P", "arrangement": "free"}));
    w.run("area_create", json!({"board": "P", "title": "Ideen", "x": 100, "y": 100, "w": 540, "h": 400}));
    let made = w.run("entry_link_create", json!({"board": "P", "title": "x", "area": "ideen"}));
    let t = made["path"].as_str().unwrap().rsplit('/').next().unwrap().to_owned();
    for i in 0..6 {
        w.core.entry_add(&t, &format!("Idee {i}"), "").unwrap();
    }
    let ids: Vec<i64> = w.run("entry_list", json!({"board": "P"}))["entries"].as_array().unwrap().iter().map(|e| e["id"].as_i64().unwrap()).collect();
    w.run("entry_accept", json!({"entries": ids}));
    let at: std::collections::BTreeSet<(i64, i64)> = w.board("P")["notes"].as_array().unwrap().iter().map(|n| (n["x"].as_f64().unwrap() as i64, n["y"].as_f64().unwrap() as i64)).collect();
    assert_eq!(at.len(), 6, "none on top of another: {at:?}");
    assert!(at.iter().all(|(x, y)| (100..640).contains(x) && (100..500).contains(y)));
}

#[test]
fn strokes_come_move_and_go() {
    let w = world();
    w.run("board_create", json!({"title": "P", "arrangement": "free"}));
    let draw = |args: Value| w.core.execute(&w.frank, "stroke_create", args);
    let id = draw(json!({"board": "P", "points": [120, 130, 180.04, 150, 160, 210], "color": "red", "width": 5})).unwrap()["id"].clone();
    draw(json!({"board": "P", "points": [900, 900], "marker": true})).unwrap();
    for bad in [json!([1]), json!([1, 2, 3]), json!([])] {
        assert!(draw(json!({"board": "P", "points": bad})).is_err());
    }
    assert!(draw(json!({"board": "P", "points": [1, 2], "color": "lila"})).is_err() && draw(json!({"board": "P", "points": [1, 2], "width": 99})).is_err());
    let one = |id: &Value| w.board("P")["strokes"].as_array().unwrap().iter().find(|s| s["id"] == *id).cloned();
    let s = one(&id).unwrap();
    assert_eq!((&s["x"], &s["y"], &s["w"], &s["h"], &s["points"]), (&json!(120.0), &json!(130.0), &json!(61.0), &json!(80.0), &json!([0.0, 0.0, 60.0, 20.0, 40.0, 80.0])));
    // It goes along with the area around it, the other one stays.
    let area = w.run("area_create", json!({"board": "P", "title": "A", "x": 100, "y": 100, "w": 300, "h": 300}))["id"].clone();
    w.run("area_update", json!({"area": area, "x": 150, "y": 90, "with_content": true}));
    let s = one(&id).unwrap();
    assert_eq!((&s["x"], &s["y"]), (&json!(170.0), &json!(120.0)));
    w.run("undo", json!({"board": "P"}));
    assert_eq!(one(&id).unwrap()["x"], json!(120.0));
    // A copy and an export have it, and a guest sees it.
    let copy = w.run("board_copy", json!({"board": "P", "title": "Q"}))["id"].clone();
    assert_eq!(w.run("board_get", json!({"board": copy}))["strokes"].as_array().unwrap().len(), 2);
    let out = w.run("board_export", json!({"board": "P", "format": "json"}))["content"].as_str().unwrap().to_owned();
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["strokes"][1]["color"], "red");
    let t = w.run("read_link_create", json!({"board": "P", "name": "x"}))["path"].as_str().unwrap().rsplit('/').next().unwrap().to_owned();
    assert_eq!(w.core.guest_board(&t, None).unwrap()["strokes"].as_array().unwrap().len(), 2);
    w.run("stroke_delete", json!({"board": "P", "strokes": [id]}));
    w.run("stroke_delete", json!({"board": "P", "strokes": [id]}));
    assert_eq!(w.board("P")["strokes"].as_array().unwrap().len(), 1);
    w.run("stroke_delete", json!({"board": "P"}));
    assert!(w.board("P")["strokes"].as_array().unwrap().is_empty());
    w.run("undo", json!({"board": "P"}));
    w.run("undo", json!({"board": "P"}));
    assert_eq!(w.board("P")["strokes"].as_array().unwrap().len(), 2);
    w.run("board_update", json!({"board": "P", "arrangement": "columns"}));
    assert!(draw(json!({"board": "P", "points": [1, 2]})).is_err());
}
