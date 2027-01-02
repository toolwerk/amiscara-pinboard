//! Notes on several boards, own fields, order on the board, and rounds with
//! notes that lie face down.

#![allow(clippy::unwrap_used)]

use pinboard_core::Core;
use pinboard_core::auth::Principal;
use serde_json::{Value, json};

const PW: &str = "ein-langes-passwort";

fn start() -> (Core, Principal, Principal) {
    let core = Core::in_memory().unwrap();
    let anna = core.setup("Anna", "anna@example.org", PW).unwrap();
    core.execute(&anna, "account_create", json!({"kind": "person", "name": "Bert", "email": "bert@example.org", "password": PW})).unwrap();
    let bert = core.session(&core.login("bert@example.org", PW).unwrap()).unwrap();
    (core, anna, bert)
}

struct Who<'a>(&'a Core, &'a Principal);
impl Who<'_> {
    fn ok(&self, op: &str, args: Value) -> Value {
        self.0.execute(self.1, op, args).unwrap_or_else(|e| panic!("{op}: {}", e.text()))
    }
    fn no(&self, op: &str, args: Value) -> String {
        self.0.execute(self.1, op, args).unwrap_err().text()
    }
    fn board(&self, title: &str, arrangement: &str) -> Value {
        self.ok("board_create", json!({"title": title, "arrangement": arrangement}))["id"].clone()
    }
    fn note(&self, board: &Value, title: &str) -> i64 {
        self.ok("note_create", json!({"board": board, "title": title}))["id"].as_i64().unwrap()
    }
    fn see(&self, note: i64) -> Value {
        self.ok("note_get", json!({"note": note}))
    }
    fn on(&self, board: &Value) -> Vec<Value> {
        self.ok("board_get", json!({"board": board}))["notes"].as_array().unwrap().clone()
    }
}

#[test]
fn one_note_hangs_on_two_boards() {
    let (core, anna, bert) = start();
    let (a, b) = (Who(&core, &anna), Who(&core, &bert));
    let (project, week) = (a.board("Projekt", "columns"), a.board("Woche", "mixed"));
    a.ok("member_set", json!({"board": week, "account": "Bert", "role": "edit"}));
    let n = a.ok("note_create", json!({"board": project, "title": "Zelt", "column": "Offen"}))["id"].as_i64().unwrap();
    let w = a.ok("note_also", json!({"note": n, "board": week, "column": "Offen"}))["id"].as_i64().unwrap();
    assert!(a.no("note_also", json!({"note": n, "board": week})).contains("schon"));
    assert_eq!(a.see(n)["also"], json!([{"note": w, "board_id": week, "board": "Woche"}]));
    // Bert knows nothing of the other board, but changes the same note.
    assert_eq!(b.see(w)["also"], json!([]));
    assert!(b.no("note_get", json!({"note": n})).contains("gibt es nicht"));
    b.ok("note_update", json!({"note": w, "body": "Im Mai", "due": "2030-05-01", "tags": ["Fest"]}));
    b.ok("comment_add", json!({"note": w, "body": "Ich frage nach"}));
    b.ok("file_add", json!({"note": w, "name": "a.txt", "content_base64": "SGFsbG8="}));
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let image = b.ok("image_add", json!({"note": w, "name": "Bild", "content_base64": png}));
    let here = a.see(n);
    assert!(here["body"].as_str().unwrap().starts_with("Im Mai") && here["due"] == "2030-05-01" && here["tags"] == json!(["Fest"]), "{here}");
    assert_eq!((here["comment_list"][0]["account"].as_str(), here["file_list"][0]["name"].as_str(), here["comments"].as_i64(), here["files"].as_i64()), (Some("Bert"), Some("a.txt"), Some(1), Some(1)));
    let file = here["file_list"][0]["id"].clone();
    assert!(core.file(&bert, file.as_str().unwrap()).is_ok());
    assert!(core.image(&bert, image["id"].as_str().unwrap()).is_ok());
    // It tells in both histories, and only here it can be taken back.
    let h = a.ok("history", json!({"board": project}));
    assert!(h["changes"].as_array().unwrap().iter().any(|c| c["summary"].as_str().unwrap().contains("auf einem anderen Board") && c["undoable"] == false), "{h}");

    // Done here is done there, in the right column, and back.
    b.ok("note_done", json!({"note": w}));
    let p = a.ok("board_get", json!({"board": project}));
    assert!(p["notes"][0]["done"] == true && p["notes"][0]["column_id"] == p["columns"][2]["id"], "{p}");
    b.ok("undo", json!({"board": week}));
    let p = a.ok("board_get", json!({"board": project}));
    assert!(p["notes"][0]["done"] == false && p["notes"][0]["column_id"] == p["columns"][0]["id"], "{p}");

    // In lists it stands once, for everybody on a board they can see.
    assert_eq!(a.ok("due_list", json!({"until": "2031-01-01"}))["notes"].as_array().unwrap().len(), 1);
    assert_eq!(a.ok("search", json!({"query": "Zelt"}))["notes"].as_array().unwrap().len(), 1);
    assert_eq!(b.ok("search", json!({"query": "Zelt"}))["notes"][0]["id"], w);
    a.ok("note_update", json!({"note": n, "assignee": "Anna"}));
    assert_eq!(a.ok("assigned_list", json!({}))["notes"].as_array().unwrap().len(), 1);
    // A comment tells Bert about the place he knows.
    a.ok("comment_add", json!({"note": n, "body": "Danke"}));
    assert_eq!(b.ok("notification_list", json!({}))["notifications"][0]["note"], w);

    // Taken from one board it stays on the other, with everything.
    a.ok("note_delete", json!({"note": n}));
    b.ok("note_update", json!({"note": w, "title": "Großes Zelt"}));
    let left = b.see(w);
    assert_eq!((left["comment_list"].as_array().unwrap().len(), left["file_list"].as_array().unwrap().len()), (2, 1));
    assert!(core.file(&bert, file.as_str().unwrap()).is_ok() && core.image(&bert, image["id"].as_str().unwrap()).is_ok());
    // Back from the trash it has learned what has changed.
    a.ok("undo", json!({"board": project}));
    assert_eq!(a.see(n)["title"], "Großes Zelt");
    assert_eq!(b.see(w)["title"], "Großes Zelt");
    // It cannot be moved to where it already hangs.
    assert!(a.no("note_move", json!({"note": n, "board": week})).contains("schon"));
}

#[test]
fn what_comes_again_does_so_on_both_boards_and_rules_work_on_each() {
    let (core, anna, _) = start();
    let a = Who(&core, &anna);
    let (one, two) = (a.board("Eins", "mixed"), a.board("Zwei", "mixed"));
    a.ok("rule_create", json!({"board": two, "rule": {"when": "tag", "tag": "Eilig", "then": {"color": "pink"}}}));
    let n = a.ok("note_create", json!({"board": one, "title": "Müll", "due": "2026-12-01", "repeat": "week"}))["id"].as_i64().unwrap();
    a.ok("note_also", json!({"note": n, "board": two}));
    a.ok("note_update", json!({"note": n, "tags": ["Eilig"]}));
    assert_eq!(a.see(n)["color"], "pink", "the rule of the other board counts for the note");
    a.ok("note_done", json!({"note": n}));
    for b in [&one, &two] {
        let all = a.on(b);
        assert_eq!((all.len(), all.iter().filter(|n| n["done"] == false && n["repeat"] == "week").count()), (2, 1), "{all:?}");
        assert_eq!(all.iter().filter(|n| !n["also"].as_array().unwrap().is_empty()).count(), 2);
    }
    a.ok("undo", json!({"board": one}));
    assert_eq!((a.on(&one).len(), a.on(&two).len()), (1, 1));
    assert_eq!(a.on(&two)[0]["repeat"], "week");
}

#[test]
fn own_fields_are_added_up_and_go_along() {
    let (core, anna, _) = start();
    let a = Who(&core, &anna);
    let b = a.board("Kosten", "mixed");
    let price = a.ok("field_create", json!({"board": b, "name": "Betrag", "kind": "number", "unit": "€"}))["id"].as_str().unwrap().to_owned();
    a.ok("field_create", json!({"board": b, "name": "Ort", "kind": "choice", "options": ["Halle", "Platz"]}));
    assert!(a.no("field_create", json!({"board": b, "name": "betrag", "kind": "text"})).contains("schon"));
    let n = a.ok("note_create", json!({"board": b, "title": "Zelt", "column": "Offen"}))["id"].as_i64().unwrap();
    let m = a.ok("note_create", json!({"board": b, "title": "Strom", "column": "Offen"}))["id"].as_i64().unwrap();
    a.ok("note_fields", json!({"note": n, "fields": {"Betrag": "1.250,10 €", "ort": "halle"}}));
    a.ok("note_fields", json!({"note": m, "fields": {"Betrag": 0.2}}));
    assert!(a.no("note_fields", json!({"note": n, "fields": {"Ort": "Mond"}})).contains("Halle"));
    assert!(a.no("note_fields", json!({"note": n, "fields": {"Betrag": "viel"}})).contains("Zahl"));
    a.ok("note_done", json!({"note": m}));
    let f = a.ok("board_get", json!({"board": b}))["fields"].clone();
    assert_eq!((f[0]["sum"]["total"].as_f64(), f[0]["sum"]["open"].as_f64()), (Some(1250.3), Some(1250.1)));
    assert_eq!(a.see(n)["fields"][&f[1]["id"].as_str().unwrap().to_owned()], "Halle");

    // To a board with a field of that name, a copy, and a file and back.
    let other = a.board("Andere", "mixed");
    let there = a.ok("field_create", json!({"board": other, "name": "BETRAG", "kind": "text"}))["id"].as_str().unwrap().to_owned();
    a.ok("note_move", json!({"note": n, "board": other, "x": 1, "y": 1}));
    assert_eq!(a.see(n)["fields"], json!({there: "1250.1"}));
    a.ok("undo", json!({"board": b}));
    assert_eq!(a.see(n)["fields"][&price], 1250.1);
    let sum = |id: &Value| a.ok("board_get", json!({"board": id}))["fields"][0]["sum"]["total"].as_f64();
    let copy = a.ok("board_copy", json!({"board": b, "title": "Kopie"}))["id"].clone();
    assert_eq!(sum(&copy), Some(1250.3));
    let file = a.ok("board_export", json!({"board": b, "format": "json"}))["content"].as_str().unwrap().to_owned();
    let back = a.ok("board_import", json!({"content": file}))["boards"][0]["id"].clone();
    assert_eq!(sum(&back), Some(1250.3));
    assert!(a.ok("board_export", json!({"board": b, "format": "markdown"}))["content"].as_str().unwrap().contains("Betrag: 1250,1 €, Ort: Halle"));
    a.ok("field_delete", json!({"field": price}));
    assert!(a.see(n)["fields"][&price].is_null());
    a.ok("undo", json!({"board": b}));
    assert_eq!(a.see(n)["fields"][&price], 1250.1);
}

#[test]
fn loose_notes_are_brought_into_order() {
    let (core, anna, _) = start();
    let a = Who(&core, &anna);
    let b = a.board("Ideen", "free");
    let area = a.ok("area_create", json!({"board": b, "title": "Bereich", "x": 0, "y": 0, "w": 560, "h": 200}))["id"].clone();
    let at = |t: &str, x: i64, y: i64, c: &str| a.ok("note_create", json!({"board": b, "title": t, "x": x, "y": y, "color": c}))["id"].as_i64().unwrap();
    let inside: Vec<i64> = (0..4).map(|i| at(&format!("drin {i}"), 30 + i * 37, 60 + i * 11, "yellow")).collect();
    let outside: Vec<i64> = (0..6).map(|i| at(&format!("frei {i}"), 700 + i * 13, 50 + i * 120, if i % 2 == 0 { "pink" } else { "blue" })).collect();
    a.ok("board_tidy", json!({"board": b, "by": "color"}));
    let now = a.ok("board_get", json!({"board": b}));
    let place = |id: i64| now["notes"].as_array().unwrap().iter().find(|n| n["id"] == id).map(|n| (n["x"].as_f64().unwrap(), n["y"].as_f64().unwrap())).unwrap();
    let h = now["areas"][0]["h"].as_f64().unwrap();
    assert!(h > 200.0);
    assert!(inside.iter().all(|i| { let (x, y) = place(*i); x >= 0.0 && x + 236.0 <= 560.0 && y >= 0.0 && y < h }), "they stay in their area");
    // No two lie on each other.
    let all: Vec<(f64, f64)> = inside.iter().chain(&outside).map(|i| place(*i)).collect();
    for (i, p) in all.iter().enumerate() {
        assert!(all[..i].iter().all(|q| (p.0 - q.0).abs() >= 236.0 || (p.1 - q.1).abs() >= 60.0), "{all:?}");
    }
    // Blue and pink are two blocks.
    assert!(place(outside[1]).0 == place(outside[3]).0 && place(outside[0]).0 > place(outside[1]).0);
    assert_eq!(a.ok("board_tidy", json!({"board": b, "by": "color"}))["moved"], 0, "twice is once");
    a.ok("undo", json!({"board": b}));
    assert_eq!(a.see(outside[5])["y"], 650.0);
    assert!(a.ok("board_tidy", json!({"board": b, "area": area}))["moved"].as_i64().unwrap() > 0);
    assert_eq!(a.see(outside[5])["y"], 650.0);
}

#[test]
fn what_lies_face_down_nobody_else_can_read() {
    let (core, anna, bert) = start();
    let (a, b) = (Who(&core, &anna), Who(&core, &bert));
    let board = a.board("Runde", "free");
    a.ok("member_set", json!({"board": board, "account": "Bert", "role": "edit"}));
    let link = a.ok("read_link_create", json!({"board": board, "name": "Gast", "days": 1, "people": true, "files": true}));
    a.ok("workshop_start", json!({"board": board, "title": "Ideen", "minutes": 5, "covert": true}));
    assert!(a.no("workshop_start", json!({"board": board, "minutes": 1})).contains("schon"));
    let n = a.ok("note_create", json!({"board": board, "title": "GEHEIM eins", "body": "GEHEIM Text"}))["id"].as_i64().unwrap();
    a.ok("note_update", json!({"note": n, "title": "GEHEIM zwei"}));
    assert_eq!((a.see(n)["title"].as_str(), a.see(n)["veiled"].as_str()), (Some("GEHEIM zwei"), Some("mine")));

    // Everything Bert, a guest or the own export can ask for.
    for (op, args) in [("board_get", json!({"board": board})), ("note_get", json!({"note": n})), ("history", json!({"board": board})), ("search", json!({"query": "GEHEIM"})),
        ("board_export", json!({"board": board, "format": "json"})), ("board_export", json!({"board": board, "format": "markdown"})), ("review", json!({})), ("notification_list", json!({}))] {
        let out = b.ok(op, args).to_string();
        assert!(!out.contains("GEHEIM zwei") && !out.contains("GEHEIM eins") && !out.contains("GEHEIM Text"), "{op}: {out}");
    }
    let token = link["path"].as_str().unwrap().rsplit('/').next().unwrap();
    assert!(!core.guest_board(token, None).unwrap().to_string().contains("GEHEIM"));
    assert!(!core.guest_note(token, n).unwrap().to_string().contains("GEHEIM"));
    assert!(!a.ok("board_export", json!({"board": board, "format": "json"})).to_string().contains("GEHEIM"));
    let copy = b.ok("board_copy", json!({"board": board}))["id"].clone();
    assert!(!b.ok("board_get", json!({"board": copy})).to_string().contains("GEHEIM"));
    // Nor change, throw away or comment it.
    for (op, args) in [("note_update", json!({"note": n, "title": "x"})), ("note_delete", json!({"note": n})), ("notes_delete", json!({"notes": [n]})), ("note_move", json!({"note": n, "x": 1, "y": 1})), ("comment_add", json!({"note": n, "body": "x"})),
        ("note_done", json!({"note": n})), ("notes_change", json!({"notes": [n], "color": "pink"})), ("note_copy", json!({"note": n})), ("note_also", json!({"note": n, "board": copy}))] {
        assert!(b.no(op, args).contains("verdeckt"), "{op}");
    }
    a.ok("note_move", json!({"note": n, "x": 500, "y": 500}));
    let gone = b.note(&board, "doch nicht");
    b.ok("note_delete", json!({"note": gone}));

    assert_eq!(a.ok("workshop_end", json!({"board": board}))["revealed"], 2);
    let open = b.see(n);
    assert_eq!((open["title"].as_str(), open["body"].as_str(), open["veiled"].is_null()), (Some("GEHEIM zwei"), Some("GEHEIM Text"), true));
    assert!(b.no("workshop_add", json!({"board": board, "minutes": 1})).contains("keine Runde"));

    // By itself, when the time is over.
    b.ok("workshop_start", json!({"board": board, "minutes": 0.1, "covert": true, "reveal": true}));
    let m = b.note(&board, "Zweite Runde");
    let wait = core.workshops_due().unwrap().unwrap();
    assert!((1..=6).contains(&wait), "{wait}");
    assert_eq!(a.see(m)["title"], "Verdeckter Zettel");
    std::thread::sleep(std::time::Duration::from_secs(u64::try_from(wait).unwrap() + 1));
    assert_eq!(core.workshops_due().unwrap(), None);
    assert_eq!(a.see(m)["title"], "Zweite Runde");
    assert_eq!(a.ok("board_get", json!({"board": board}))["workshop"]["left"], 0, "the round itself goes on until somebody ends it");
}
