//! Boards from the own export, from Trello and from Nextcloud Deck.
#![allow(clippy::unwrap_used)]

use pinboard_core::{Core, Principal};
use serde_json::{Value, json};

const TRELLO: &str = include_str!("import/trello.json");
const DECK: &str = include_str!("import/deck.json");

fn run(core: &Core, who: &Principal, op: &str, args: Value) -> Value {
    core.execute(who, op, args).unwrap_or_else(|e| panic!("{op}: {e}"))
}

fn note<'a>(board: &'a Value, title: &str) -> &'a Value {
    board["notes"].as_array().unwrap().iter().find(|n| n["title"] == title).unwrap_or_else(|| panic!("{title} fehlt"))
}

fn titles(board: &Value, key: &str) -> Vec<String> {
    board[key].as_array().unwrap().iter().map(|c| c["title"].as_str().unwrap().to_owned()).collect()
}

fn server() -> (Core, Principal) {
    let core = Core::in_memory().unwrap();
    let alex = core.setup("Alex Beispiel", "alex@example.org", "ein-langes-passwort").unwrap();
    (core, alex)
}

#[test]
fn trello() {
    let (core, alex) = server();
    let out = run(&core, &alex, "board_import", json!({"content": TRELLO, "utc_offset": 60}));
    assert_eq!((&out["notes"], &out["unknown_people"]), (&json!(5), &json!(["Dora Fremd"])));
    let board = run(&core, &alex, "board_get", json!({"board": "Umzug"}));
    assert_eq!(titles(&board, "columns"), ["To Do", "Erledigt"]);
    assert_eq!(board["columns"][1]["marks_done"], true);
    // The archived ones are not on the board.
    assert_eq!(board["notes"].as_array().unwrap().len(), 3);
    let boxes = note(&board, "Kartons besorgen");
    // 23:30 in UTC is the next day here.
    assert_eq!((&boxes["due"], &boxes["tags"], &boxes["color"]), (&json!("2027-01-09"), &json!(["Dringend"]), &json!("pink")));
    let full = run(&core, &alex, "note_get", json!({"note": boxes["id"]}));
    let body = full["body"].as_str().unwrap();
    assert!(body.starts_with("Beim **Baumarkt**") && body.contains("- [x] Groß\n- [ ] Klein") && body.contains("[Plan](https://example.org/plan.pdf)") && body.ends_with("Zuständig beim Import: Dora Fremd"), "{body}");
    assert!(full["comment_list"].as_array().or(full["comments"].as_array()).unwrap()[0]["body"].as_str().unwrap().starts_with("**Dora Fremd, 2026-12-03:** Ich habe"));
    assert_eq!(note(&board, "Transporter mieten")["color"], "green");
    assert_eq!(note(&board, "Vertrag kündigen")["done"], true);
    // What was finished back then does not count as work of this week.
    let review = run(&core, &alex, "review", json!({}));
    assert!(!review.to_string().contains("Vertrag kündigen"), "{review}");
}

#[test]
fn deck() {
    let (core, alex) = server();
    run(&core, &alex, "board_import", json!({"content": DECK}));
    let board = run(&core, &alex, "board_get", json!({"board": "Vereinsfest"}));
    assert!(!board["columns"].as_array().unwrap().is_empty() && !board["notes"].as_array().unwrap().is_empty());
    // One board alone and the older form without a version are the same.
    let all: Value = serde_json::from_str(DECK).unwrap();
    for v in [all["boards"].clone(), all["boards"].as_object().unwrap().values().next().unwrap().clone()] {
        assert_eq!(run(&core, &alex, "board_import", json!({"content": v.to_string()}))["boards"][0]["title"], "Vereinsfest");
    }
}

#[test]
fn on_a_board_and_back() {
    let (core, alex) = server();
    let parent = run(&core, &alex, "board_create", json!({"title": "Oben"}))["id"].clone();
    let out = run(&core, &alex, "board_import", json!({"content": TRELLO, "parent": parent}));
    let made = out["boards"][0]["id"].clone();
    let top = run(&core, &alex, "board_get", json!({"board": parent}));
    assert_eq!(note(&top, "Umzug")["child"]["id"], made);
    run(&core, &alex, "undo", json!({"board": parent}));
    assert!(run(&core, &alex, "board_get", json!({"board": parent}))["notes"].as_array().unwrap().is_empty());
    assert!(core.execute(&alex, "board_get", json!({"board": made})).is_err());
}

#[test]
fn what_it_refuses() {
    let (core, alex) = server();
    for bad in ["", "{", "[]", "{}", "7", r#"{"format":"amiscara-pinboard","version":2}"#] {
        assert!(core.execute(&alex, "board_import", json!({"content": bad})).is_err(), "{bad}");
    }
    assert!(core.execute(&alex, "board_import", json!({"content": TRELLO, "parent": "gibt es nicht"})).is_err());
}
