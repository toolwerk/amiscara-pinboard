//! Against a service that answers like the real ones.

#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::sync::Arc;
use std::time::Duration;

use pinboard_core::{Channel, Core};
use pinboard_core::auth::Principal;
use serde_json::{Value, json};

/// Answers one request after the other and tells what it was asked.
fn service(answers: Vec<(u16, Value)>) -> (String, Receiver<(String, Value)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for (status, answer) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut head, mut length) = (String::new(), 0);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
                head += &line;
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            tx.send((head, serde_json::from_slice(&body).unwrap())).unwrap();
            let text = answer.to_string();
            write!(stream, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}", text.len()).unwrap();
        }
    });
    (url, rx)
}

fn said(value: &Value) -> Value {
    json!({"choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": value.to_string()}}]})
}

fn wait(core: &Core, who: &Principal, job: &Value) -> Value {
    for _ in 0..100 {
        let now = core.execute(who, "ai_result", json!({"job": job["job"]})).unwrap();
        if now["status"] != "running" {
            return now;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("no answer")
}

#[test]
fn a_note_becomes_tasks_only_when_somebody_wants_it() {
    let core = Arc::new(Core::in_memory().unwrap());
    let anna = core.setup("Anna", "anna@example.org", "ein-langes-passwort").unwrap();
    let run = |op: &str, args: Value| core.execute(&anna, op, args);
    let board = run("board_create", json!({"title": "Fest"})).unwrap()["id"].clone();
    let note = run("note_create", json!({"board": board, "title": "Zelt", "body": "Aufbauen, Strom"})).unwrap()["id"].clone();
    let split = json!({"kind": "split", "note": note});
    // Not set up, and then not allowed on this board.
    assert!(run("ai_start", split.clone()).is_err());
    let (url, asked) = service(vec![
        (400, json!({"error": {"message": "response_format is unknown"}})),
        (200, said(&json!({"tasks": [{"title": "Zelt leihen", "body": ""}, {"title": " ", "body": "leer"}, {"title": "Strom legen", "body": "Mit Karl"}]}))),
        (200, said(&json!({"text": "Alles **gut**. <script>x</script>"}))),
        (401, json!({"error": {"message": "no"}})),
        (200, said(&json!({"etwas": "anderes"}))),
    ]);
    run("ai_set", json!({"kind": "openai", "url": url, "model": "klein", "key": "geheim-123"})).unwrap();
    assert!(run("ai_start", split.clone()).unwrap_err().text().contains("ausgeschaltet"));
    run("board_update", json!({"board": board, "ai": true})).unwrap();

    let handle = pinboard_ai::start(core.clone()).unwrap();
    let before = run("board_get", json!({"board": board})).unwrap();
    assert_eq!(before["ai"], json!({"on": true, "host": "127.0.0.1"}));
    let job = run("ai_start", split).unwrap();
    let out = wait(&core, &anna, &job);
    assert_eq!(out["result"]["tasks"].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Zelt leihen", "Strom legen"]);
    let (head, first) = asked.recv().unwrap();
    assert!(head.starts_with("POST /v1/chat/completions") && head.contains("Bearer geheim-123"), "{head}");
    assert!(first["response_format"].is_object() && first["messages"][1]["content"].as_str().unwrap().contains("Aufbauen, Strom"));
    assert!(asked.recv().unwrap().1["response_format"].is_null(), "asked again without what the service does not know");
    // Nothing has changed but the history, which says that it was asked.
    let after = run("board_get", json!({"board": board})).unwrap();
    assert_eq!(after["notes"], before["notes"]);
    let history = run("history", json!({"board": board})).unwrap();
    assert_eq!((history["changes"][0]["summary"].as_str(), history["changes"][0]["undoable"].as_bool()), (Some("KI gefragt: „Zelt“ in Aufgaben zerlegen"), Some(false)));
    // Nobody else reads the answer.
    run("account_create", json!({"kind": "person", "name": "Bert", "email": "bert@example.org", "password": "ein-langes-passwort"})).unwrap();
    let bert = core.login("bert@example.org", "ein-langes-passwort").unwrap();
    let bert = core.session(&bert).unwrap();
    assert!(core.execute(&bert, "ai_result", json!({"job": job["job"]})).is_err());
    assert!(core.execute(&bert, "ai_set", json!({"kind": "off"})).is_err());

    let out = wait(&core, &anna, &run("ai_start", json!({"kind": "summary", "board": board})).unwrap());
    let html = out["html"].as_str().unwrap();
    assert!(html.contains("<strong>gut</strong>") && !html.contains("<script"), "{html}");
    assert!(asked.recv().unwrap().1["messages"][1]["content"].as_str().unwrap().contains("- [ ] Zelt"));
    let out = wait(&core, &anna, &run("ai_start", json!({"kind": "check"})).unwrap());
    assert!(out["error"].as_str().unwrap().contains("API-Schlüssel"), "{out}");
    let out = wait(&core, &anna, &run("ai_start", json!({"kind": "notes", "board": board, "text": "Protokoll"})).unwrap());
    assert!(out["error"].as_str().unwrap().contains("nicht zu gebrauchen"), "{out}");
    handle.stop();

    // The key never comes out, and never goes to another address.
    let now = run("ai_get", json!({})).unwrap();
    assert!(now["has_key"] == true && !now.to_string().contains("geheim"));
    run("ai_set", json!({"kind": "openai", "url": "http://anderswo:1/v1", "model": "klein"})).unwrap();
    assert_eq!(run("ai_get", json!({})).unwrap()["has_key"], false);
    let _ = Channel::Api;
}
