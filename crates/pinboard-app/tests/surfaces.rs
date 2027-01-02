//! The server from outside: pages, API, command line and MCP.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use pinboard_app::cli::{self, Client, Command};
use pinboard_core::{Channel, Core, ops};
use serde_json::{Value, json};
use tower::ServiceExt;

const PW: &str = "ein-langes-passwort";

struct Server {
    core: Arc<Core>,
    url: String,
    token: String,
}

/// A real server on a free port, set up, with a token of the first person.
async fn server() -> Server {
    let core = Arc::new(Core::in_memory().unwrap());
    let frank = core.setup("Frank", "frank@example.org", PW).unwrap();
    let made = core.execute(&frank, "token_create", json!({"name": "Test"})).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = pinboard_app::router(core.clone(), "", None, Default::default());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Server { core, url, token: made["token"].as_str().unwrap().into() }
}

async fn cli(s: &Server, command: Command) -> Result<String, String> {
    let client = Client::new(&s.url, &s.token);
    tokio::task::spawn_blocking(move || cli::run(&client, command)).await.unwrap()
}

async fn mcp(s: &Server, token: &str, method: &str, params: Value) -> (u16, Value) {
    let (url, token) = (format!("{}/mcp", s.url), token.to_owned());
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    tokio::task::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut r = agent.post(url).header("authorization", format!("Bearer {token}")).header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-06-18").send_json(body).unwrap();
        (r.status().as_u16(), r.body_mut().read_json().unwrap_or(Value::Null))
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_command_line_does_a_day_of_work() {
    let s = server().await;
    let ok = |r: Result<String, String>| r.unwrap();
    ok(cli(&s, Command::NewBoard { title: "Dorfkino".into(), parent: Some("Übersicht".into()), arrangement: None }).await);
    let add = Command::Add { time: None, remind: None, title: "Lampe tauschen".into(), board: "Dorfkino".into(), column: Some("Offen".into()), body: Some("- [x] a\n- [ ] b".into()), due: Some("2027-01-08".into()), color: None, assignee: None, tags: None, repeat: None };
    assert_eq!(ok(cli(&s, add).await), "Zettel 2 angelegt");
    ok(cli(&s, Command::Move { note: 2, column: Some("In Arbeit".into()), board: None, x: None, y: None }).await);
    ok(cli(&s, Command::Done { note: 2 }).await);
    let boards = ok(cli(&s, Command::Boards).await);
    assert!(boards.contains("  Dorfkino") && boards.contains("1 von 1 erledigt"), "{boards}");
    let show = ok(cli(&s, Command::Show { board: "Dorfkino".into() }).await);
    assert!(show.contains("Erledigt (1)\n  [x]    2  Lampe tauschen  fällig 2027-01-08  1 von 2"), "{show}");
    assert!(ok(cli(&s, Command::Undo { board: "Dorfkino".into(), change: None }).await).contains("erledigt"));
    assert!(ok(cli(&s, Command::Due { until: Some("2027-02-01".into()) }).await).contains("Lampe"));
    assert!(ok(cli(&s, Command::History { board: "Dorfkino".into() }).await).contains("(cli)"));
    let e = cli(&s, Command::Show { board: "Nirgendwo".into() }).await.unwrap_err();
    assert_eq!(e, "Das Board „Nirgendwo“ gibt es nicht.");
}

#[tokio::test(flavor = "multi_thread")]
async fn mcp_offers_every_operation_without_secrets() {
    let s = server().await;
    let init = json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}});
    let (status, answer) = mcp(&s, &s.token, "initialize", init).await;
    assert_eq!((status, answer["result"]["serverInfo"]["name"].as_str()), (200, Some("amiscara-pinboard")), "{answer}");
    let (_, answer) = mcp(&s, &s.token, "tools/list", json!({})).await;
    let names: Vec<&str> = answer["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    let expected: Vec<&str> = ops::OPS.iter().filter(|o| !o.secret).map(|o| o.name).collect();
    assert_eq!(names, expected);
    // Exactly these are left out, and nobody adds one by accident.
    let secret: Vec<&str> = ops::OPS.iter().filter(|o| o.secret).map(|o| o.name).collect();
    assert_eq!(secret, ["notify_set", "entry_link_create", "ai_set", "mail_address_set", "feed_create", "hook_create", "hook_update", "read_link_create", "connection_create", "account_create", "account_password", "password_change", "token_create"]);

    let (_, a) = mcp(&s, &s.token, "tools/call", json!({"name": "note_create", "arguments": {"board": "Übersicht", "title": "Idee"}})).await;
    assert_ne!(a["result"]["isError"], json!(true), "{a}");
    let (_, a) = mcp(&s, &s.token, "tools/call", json!({"name": "note_to_board", "arguments": {"note": 1}})).await;
    assert_ne!(a["result"]["isError"], json!(true), "{a}");
    let (_, a) = mcp(&s, &s.token, "tools/call", json!({"name": "token_create", "arguments": {"name": "x"}})).await;
    assert_eq!(a["result"]["isError"], true, "{a}");
    let frank = s.core.token(&s.token, Channel::Api).unwrap();
    let h = s.core.execute(&frank, "history", json!({"board": "Übersicht"})).unwrap();
    assert_eq!(h["changes"][0]["channel"], "mcp");

    assert_eq!(mcp(&s, "pin_falsch", "tools/list", json!({})).await.0, 401);
}

async fn send(core: &Arc<Core>, request: Request<Body>) -> axum::response::Response {
    pinboard_app::router(core.clone(), "", None, Default::default()).oneshot(request).await.unwrap()
}

fn post(path: &str, headers: &[(&str, &str)], body: Value) -> Request<Body> {
    let mut r = Request::post(path).header("content-type", "application/json").header("host", "pinboard.example");
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    r.body(Body::from(body.to_string())).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_export_comes_back_whole() {
    let s = server().await;
    let frank = s.core.token(&s.token, Channel::Api).unwrap();
    let run = |op: &str, args: Value| s.core.execute(&frank, op, args).unwrap_or_else(|e| panic!("{op}: {e}"));
    let dir = std::env::temp_dir().join(format!("pinboard-{}", pinboard_core::util::new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    run("board_create", json!({"title": "Kino"}));
    let board = || s.core.execute(&frank, "board_get", json!({"board": "Kino"})).unwrap();
    let kino = board();
    let a = run("note_create", json!({"board": "Kino", "title": "Lampe", "x": -40.5, "y": 300, "due": "2027-02-01", "color": "pink", "assignee": "ich"}))["id"].clone();
    let b = run("note_create", json!({"board": "Kino", "title": "Fertig", "column": "Erledigt"}))["id"].clone();
    let image = run("image_add", json!({"note": a, "name": "Bild", "content_base64": "iVBORw0KGgoHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcH"}))["id"].as_str().unwrap().to_owned();
    run("note_update", json!({"note": a, "body": format!("- [x] eins\n\n![Bild](/bilder/{image})"), "cover": image, "tags": ["Technik"], "repeat": "week", "icon": "star"}));
    run("comment_add", json!({"note": a, "body": "Passt."}));
    run("arrow_create", json!({"from": a, "to": b, "label": "zuerst"}));
    run("area_create", json!({"board": "Kino", "title": "Saal", "x": -80, "y": 200, "w": 400, "h": 300}));
    run("board_create", json!({"title": "Technik", "parent": "Kino"}));
    let rule = Command::Rule(cli::Rule::Add { board: "Kino".into(), when: cli::When::Column, column: Some("In Arbeit".into()), tag: None, days: None, helpers: vec![], assign: Some("Frank".into()), color: Some("blue".into()), add_tags: vec!["Läuft".into()], remove_tags: vec![], due_in: Some(1), to: None, overwrite: false });
    assert!(cli(&s, rule).await.unwrap().ends_with("Ein Zettel kommt in „In Arbeit“: zuständig wird Frank, fällig morgen, Farbe blau, #Läuft dazu"));
    let file = dir.join("Plan (März).txt");
    std::fs::write(&file, "Inhalt").unwrap();
    cli(&s, Command::File(cli::File::Add { note: a.as_i64().unwrap(), file })).await.unwrap();

    let answer = send(&s.core, Request::get(format!("/export/{}", kino["id"].as_str().unwrap())).header("authorization", format!("Bearer {}", s.token)).body(Body::empty()).unwrap()).await;
    assert_eq!(answer.status(), StatusCode::OK);
    let zip = dir.join("kino.zip");
    std::fs::write(&zip, axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap()).unwrap();
    let before = board();
    // Technik lies on a note of it and goes along.
    assert_eq!(run("board_delete", json!({"board": "Kino"}))["boards"], 2);
    let said = cli(&s, Command::Import { file: zip, parent: None }).await.unwrap();
    assert!(said.contains("„Kino“, 3 Zettel") && said.contains("„Technik“, 0 Zettel") && !said.contains("fehlen") && !said.contains("vermerkt"), "{said}");

    let after = board();
    assert_ne!(before["id"], after["id"]);
    let plain = |b: &Value, key: &str, fields: &[&str]| -> Vec<Value> { b[key].as_array().unwrap().iter().map(|n| fields.iter().map(|f| n[*f].clone()).collect()).collect() };
    for (key, fields) in [
        ("columns", ["title", "x", "y", "marks_done"].as_slice()),
        ("notes", &["title", "color", "icon", "x", "y", "done", "due", "repeat", "tags", "checklist", "comments", "files", "assignee"]),
        ("areas", &["title", "color", "x", "y", "w", "h"]),
        ("arrows", &["label"]),
    ] {
        let sorted = |b| { let mut v: Vec<String> = plain(b, key, fields).iter().map(Value::to_string).collect(); v.sort(); v };
        assert_eq!(sorted(&before), sorted(&after), "{key}");
    }
    // The rule now means the new column.
    let rules = run("rule_list", json!({"board": "Kino"}))["rules"].clone();
    assert_eq!((rules.as_array().unwrap().len(), &rules[0]["problem"], &rules[0]["then_text"]), (1, &Value::Null, &json!("zuständig wird Frank, fällig morgen, Farbe blau, #Läuft dazu")));
    assert!(after["columns"].as_array().unwrap().iter().any(|c| c["id"] == rules[0]["column"]["id"]));
    let find = |b: &Value, title: &str| b["notes"].as_array().unwrap().iter().find(|n| n["title"] == title).unwrap().clone();
    let (lamp, below) = (find(&after, "Lampe"), find(&after, "Technik"));
    assert_eq!(below["child"]["title"], "Technik");
    assert_eq!(after["arrows"][0]["from"], lamp["id"]);
    // The picture is a new one with the same content, in the text and on top.
    let cover = lamp["cover"].as_str().unwrap();
    assert!(cover != image && lamp["body"].as_str().unwrap().contains(cover));
    let note = run("note_get", json!({"note": lamp["id"]}));
    let to = dir.join("zurück");
    cli(&s, Command::File(cli::File::Get { id: note["file_list"][0]["id"].as_str().unwrap().into(), to: to.clone() })).await.unwrap();
    assert_eq!((std::fs::read_to_string(to).unwrap().as_str(), &note["file_list"][0]["name"]), ("Inhalt", &json!("Plan (März).txt")));
    std::fs::remove_dir_all(dir).unwrap();

    let up = |origin: &str, kind: &str| Request::post("/import").header("host", "pinboard.example").header("origin", origin).header("content-type", kind).body(Body::from("{}")).unwrap();
    assert_eq!(send(&s.core, up("https://evil.example", "application/octet-stream")).await.status(), StatusCode::FORBIDDEN);
    assert_eq!(send(&s.core, up("https://pinboard.example", "text/plain")).await.status(), StatusCode::FORBIDDEN);
    assert_eq!(send(&s.core, up("https://pinboard.example", "application/octet-stream")).await.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_goes_up_and_comes_back() {
    let s = server().await;
    let dir = std::env::temp_dir().join(format!("pinboard-{}", pinboard_core::util::new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (from, to) = (dir.join("Plan für März.html"), dir.join("zurück"));
    std::fs::write(&from, "<script>1</script>").unwrap();
    cli(&s, Command::NewBoard { title: "P".into(), parent: None, arrangement: None }).await.unwrap();
    let frank = s.core.token(&s.token, Channel::Api).unwrap();
    let note = s.core.execute(&frank, "note_create", json!({"board": "P", "title": "a"})).unwrap()["id"].as_i64().unwrap();
    cli(&s, Command::File(cli::File::Add { note, file: from.clone() })).await.unwrap();
    let file = s.core.execute(&frank, "note_get", json!({"note": note})).unwrap()["file_list"][0].clone();
    assert_eq!((&file["name"], &file["size"]), (&json!("Plan für März.html"), &json!(18)));
    let id = file["id"].as_str().unwrap().to_owned();
    cli(&s, Command::File(cli::File::Get { id: id.clone(), to: to.clone() })).await.unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), std::fs::read(&from).unwrap());
    // Never shown as a page of this server, and not for strangers.
    let get = |auth: Option<&str>| { let mut r = Request::get(format!("/anhaenge/{id}")); if let Some(a) = auth { r = r.header("authorization", format!("Bearer {a}")); } r.body(Body::empty()).unwrap() };
    let answer = send(&s.core, get(Some(&s.token))).await;
    assert!(answer.headers()["content-disposition"].to_str().unwrap().starts_with("attachment") && answer.headers()["content-type"] == "application/octet-stream");
    assert_eq!(send(&s.core, get(None)).await.status(), StatusCode::UNAUTHORIZED);
    let up = |origin: &str, kind: &str| Request::post(format!("/anhaenge/{note}?name=x")).header("host", "pinboard.example").header("origin", origin).header("content-type", kind).body(Body::from("x")).unwrap();
    assert_eq!(send(&s.core, up("https://evil.example", "application/octet-stream")).await.status(), StatusCode::FORBIDDEN);
    assert_eq!(send(&s.core, up("https://pinboard.example", "text/plain")).await.status(), StatusCode::FORBIDDEN);
    assert_eq!(send(&s.core, up("https://pinboard.example", "application/octet-stream")).await.status(), StatusCode::UNAUTHORIZED);
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn setup_login_and_the_cookie() {
    let core = Arc::new(Core::in_memory().unwrap());
    let to = |r: &axum::response::Response| r.headers()["location"].to_str().unwrap().to_owned();
    assert_eq!(to(&send(&core, Request::get("/").body(Body::empty()).unwrap()).await), "/einrichten");
    let person = json!({"name": "Frank", "email": "frank@example.org", "password": PW});
    assert_eq!(send(&core, post("/api/setup", &[], person.clone())).await.status(), StatusCode::OK);
    assert_eq!(send(&core, post("/api/setup", &[], person)).await.status(), StatusCode::CONFLICT);
    assert_eq!(to(&send(&core, Request::get("/").body(Body::empty()).unwrap()).await), "/anmelden");

    let r = send(&core, post("/api/login", &[], json!({"email": "Frank@example.org", "password": PW}))).await;
    let set = r.headers()["set-cookie"].to_str().unwrap().to_owned();
    assert!(set.contains("HttpOnly") && set.contains("SameSite=Lax"));
    let cookie = set.split(';').next().unwrap();
    let list = |origin: &'static str| post("/api/v1/board_list", &[("cookie", cookie), ("origin", origin)], json!({}));
    assert_eq!(send(&core, list("https://pinboard.example")).await.status(), StatusCode::OK);
    assert_eq!(send(&core, list("https://evil.example")).await.status(), StatusCode::FORBIDDEN);
    let plain = Request::post("/api/v1/board_list").header("cookie", cookie).header("content-type", "text/plain").body(Body::from("{}")).unwrap();
    assert_eq!(send(&core, plain).await.status(), StatusCode::FORBIDDEN);

    let page = send(&core, Request::get("/").header("cookie", cookie).body(Body::empty()).unwrap()).await;
    assert_eq!(page.status(), StatusCode::OK);
    assert!(!page.headers()["content-security-policy"].to_str().unwrap().contains("unsafe"));
    send(&core, post("/api/logout", &[("cookie", cookie)], json!({}))).await;
    assert_eq!(send(&core, list("https://pinboard.example")).await.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_second_factor_in_the_browser() {
    let core = Arc::new(Core::in_memory().unwrap());
    core.set_policy(pinboard_core::Policy { second_required: true, ..Default::default() });
    let r = send(&core, post("/api/setup", &[], json!({"name": "Alex", "email": "alex@example.org", "password": PW}))).await;
    assert!(r.status() == StatusCode::OK && r.headers().get("set-cookie").is_none());
    let login = |code: Option<&str>| post("/api/login", &[], json!({"email": "alex@example.org", "password": PW, "code": code}));
    let r = send(&core, login(None)).await;
    assert!(r.headers().get("set-cookie").is_none(), "the password alone opens nothing");
    let r = send(&core, login(Some("000000"))).await;
    assert!(r.status() == StatusCode::UNPROCESSABLE_ENTITY && r.headers().get("set-cookie").is_none());
    for path in ["start", "finish", "codes", "off"] {
        let r = send(&core, post(&format!("/api/second/{path}"), &[], json!({"password": PW, "code": "000000"}))).await;
        assert_ne!(r.status(), StatusCode::OK, "{path}");
    }
}

#[tokio::test]
async fn boards_go_over_the_line_packed() {
    let core = Arc::new(Core::in_memory().unwrap());
    let alex = core.setup("Alex", "alex@example.org", PW).unwrap();
    core.execute(&alex, "board_create", json!({"title": "P"})).unwrap();
    for i in 0..30 {
        core.execute(&alex, "note_create", json!({"board": "P", "title": format!("Zettel {i}")})).unwrap();
    }
    let token = core.execute(&alex, "token_create", json!({"name": "x"})).unwrap()["token"].as_str().unwrap().to_owned();
    let auth = format!("Bearer {token}");
    let ask = |op: &str, takes: &str| post(&format!("/api/v1/{op}"), &[("authorization", auth.as_str()), ("accept-encoding", takes)], if op == "board_get" { json!({"board": "P"}) } else { json!({}) });
    let plain = send(&core, ask("board_get", "identity")).await;
    assert!(plain.headers().get("content-encoding").is_none());
    let packed = send(&core, ask("board_get", "gzip, br")).await;
    assert_eq!(packed.headers()["content-encoding"], "gzip");
    let size = |r: axum::response::Response| async { axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap().len() };
    assert!(size(packed).await * 4 < size(plain).await);
    assert!(send(&core, ask("token_list", "gzip")).await.headers().get("content-encoding").is_none(), "only boards");
}

#[tokio::test]
async fn nothing_works_without_signing_in() {
    let core = Arc::new(Core::in_memory().unwrap());
    core.setup("Frank", "frank@example.org", PW).unwrap();
    for op in ops::OPS {
        assert_eq!(send(&core, post(&format!("/api/v1/{}", op.name), &[], json!({}))).await.status(), StatusCode::UNAUTHORIZED, "{}", op.name);
    }
    assert_eq!(send(&core, Request::get("/bilder/x").body(Body::empty()).unwrap()).await.status(), StatusCode::UNAUTHORIZED);
    let r = send(&core, Request::get("/api/openapi.json").body(Body::empty()).unwrap()).await;
    let bytes = axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap();
    let doc: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["paths"].as_object().unwrap().len(), ops::OPS.len());
}

/// What the mouse can do has a command of its own, not only `call`.
#[test]
fn every_operation_has_a_command() {
    let source = include_str!("../src/cli.rs");
    let missing: Vec<&str> = ops::OPS.iter().map(|o| o.name).filter(|n| !source.contains(&format!("\"{n}\""))).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_command_line_manages_columns_rights_and_accounts() {
    let s = server().await;
    let ok = |r: Result<String, String>| r.unwrap();
    ok(cli(&s, Command::NewBoard { title: "P".into(), parent: None, arrangement: None }).await);
    ok(cli(&s, Command::Column(cli::Column::Add { board: "P".into(), title: "Später".into(), done: false })).await);
    ok(cli(&s, Command::Column(cli::Column::Rename { board: "P".into(), column: "später".into(), title: "Irgendwann".into() })).await);
    assert!(ok(cli(&s, Command::Show { board: "P".into() }).await).contains("Irgendwann (0)"));
    ok(cli(&s, Command::Account(cli::Account::Service { name: "KI".into() })).await);
    ok(cli(&s, Command::Member(cli::Member::Set { board: "P".into(), who: "KI".into(), role: cli::Right::Edit, group: false })).await);
    assert!(ok(cli(&s, Command::Member(cli::Member::List { board: "P".into() })).await).contains("edit     KI"));
    assert!(ok(cli(&s, Command::Token(cli::Token::Create { name: "t".into(), account: Some("KI".into()) })).await).starts_with("pin_"));
    ok(cli(&s, Command::DeleteBoard { board: "P".into() }).await);
    let trash = ok(cli(&s, Command::Trash(cli::Trash::List)).await);
    ok(cli(&s, Command::Trash(cli::Trash::Restore { id: trash.split(' ').next().unwrap().into() })).await);
    assert!(ok(cli(&s, Command::Boards).await).contains('P'));
}

/// The stream says who is here and what has changed, and only to people
/// who may see the board.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_arrives_at_once_and_only_with_access() {
    use std::io::{BufRead, BufReader};
    let s = server().await;
    cli(&s, Command::NewBoard { title: "P".into(), parent: None, arrangement: None }).await.unwrap();
    let board = s.core.execute(&s.core.token(&s.token, Channel::Api).unwrap(), "board_list", json!({})).unwrap()["boards"].as_array().unwrap().iter().find(|b| b["title"] == "P").unwrap()["id"].as_str().unwrap().to_owned();
    cli(&s, Command::Account(cli::Account::Service { name: "KI".into() })).await.unwrap();
    let token = cli(&s, Command::Token(cli::Token::Create { name: "t".into(), account: Some("KI".into()) })).await.unwrap();
    let open = move |url: String, board: String, token: String| {
        ureq::get(format!("{url}/api/live?board={board}")).header("authorization", format!("Bearer {token}")).call()
    };
    let (url, t, b) = (s.url.clone(), token.clone(), board.clone());
    assert!(tokio::task::spawn_blocking(move || open(url, b, t)).await.unwrap().is_err(), "no access, no stream");
    cli(&s, Command::Member(cli::Member::Set { board: "P".into(), who: "KI".into(), role: cli::Right::Read, group: false })).await.unwrap();
    let (url, b) = (s.url.clone(), board.clone());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let response = open(url, b, token).unwrap();
        for line in BufReader::new(response.into_body().into_reader()).lines().map_while(Result::ok) {
            if !line.is_empty() && tx.send(line).is_err() {
                return;
            }
        }
        let _ = tx.send("END".into());
    });
    let wait = |text: &str| loop {
        let line = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or_else(|_| panic!("{text} did not arrive"));
        if line.contains(text) {
            return;
        }
    };
    wait("event: people");
    cli(&s, Command::NewBoard { title: "Q".into(), parent: Some("P".into()), arrangement: None }).await.unwrap();
    wait("Q");
    // Without the right the stream ends with the next change, unread.
    cli(&s, Command::Member(cli::Member::Remove { board: "P".into(), who: "KI".into(), group: false })).await.unwrap();
    let rest = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    assert_eq!(rest, "END");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_reads_over_the_link() {
    let s = server().await;
    cli(&s, Command::NewBoard { title: "P".into(), parent: None, arrangement: None }).await.unwrap();
    let url = cli(&s, Command::ReadLink(cli::ReadLink::Add { board: "P".into(), name: "Nachbarn".into(), days: 7, files: false, people: false })).await.unwrap();
    let path = url.strip_prefix(&s.url).unwrap().to_owned();
    let get = |p: String| send(&s.core, Request::get(p).body(Body::empty()).unwrap());
    let page = get(path.clone()).await;
    assert_eq!(page.status(), StatusCode::OK);
    assert_eq!(page.headers()["referrer-policy"], "no-referrer");
    assert!(page.headers()["x-robots-tag"].to_str().unwrap().contains("noindex"));
    assert_eq!(get(format!("{path}/board")).await.status(), StatusCode::OK);
    assert_eq!(get(format!("{path}/zettel/99")).await.status(), StatusCode::NOT_FOUND);
    let list = cli(&s, Command::ReadLink(cli::ReadLink::List { board: "P".into() })).await.unwrap();
    assert!(list.contains(&url) && list.contains("bis "));
    cli(&s, Command::ReadLink(cli::ReadLink::Delete { id: list.split(' ').next().unwrap().into() })).await.unwrap();
    for p in [path.clone(), format!("{path}/board")] {
        assert_eq!(get(p).await.status(), StatusCode::NOT_FOUND);
    }
    assert_eq!(cli(&s, Command::Passkey(cli::Passkey::List)).await.unwrap(), "Keine Passkeys");
}

#[tokio::test]
async fn passkeys_only_from_an_own_page_at_the_right_address() {
    let core = Arc::new(Core::in_memory().unwrap());
    let ask = |host: &'static str, origin: &'static str| {
        let app = pinboard_app::router(core.clone(), "https://pinboard.example.org", None, Default::default());
        let body = Request::post("/api/passkey/login/start").header("host", host).header("origin", origin).header("content-type", "application/json").body(Body::from("{}")).unwrap();
        app.oneshot(body)
    };
    assert_eq!(ask("pinboard.example.org", "https://pinboard.example.org").await.unwrap().status(), StatusCode::OK);
    assert_eq!(ask("pinboard.example.org", "https://evil.example").await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(ask("192.168.1.5:8080", "http://192.168.1.5:8080").await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(ask("localhost:8080", "http://localhost:8080").await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn everybody_reads_their_own_language() {
    let core = Arc::new(Core::in_memory().unwrap());
    let read = async |r: axum::response::Response| String::from_utf8(axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap();
    let page = |lang: &str| Request::get("/einrichten").header("accept-language", lang).body(Body::empty()).unwrap();
    assert!(read(send(&core, page("en-GB,en;q=0.9")).await).await.contains("<html lang=\"en\">"));
    assert!(read(send(&core, page("de")).await).await.contains("Konto anlegen"));

    let english = ("accept-language", "en");
    let r = send(&core, post("/api/setup", &[english], json!({"name": "Alex", "email": "alex@example.org", "password": PW}))).await;
    let cookie = r.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned();
    let call = async |op: &str, lang: &str, args: Value| {
        let r = send(&core, post(&format!("/api/v1/{op}"), &[("cookie", &cookie), ("accept-language", lang)], args)).await;
        serde_json::from_str::<Value>(&read(r).await).unwrap()
    };
    let board = call("board_create", "en", json!({"title": "Spalte"})).await["id"].clone();
    assert_eq!(call("board_get", "de", json!({"board": board})).await["columns"][0]["title"], "To do", "a name stays what it is");
    call("note_create", "en", json!({"board": board, "title": "Titel", "column": "To do"})).await;
    let first = |v: Value| v["changes"][0]["summary"].clone();
    assert_eq!(first(call("history", "en", json!({"board": board})).await), "Note “Titel” created");
    assert_eq!(first(call("history", "de", json!({"board": board})).await), "Zettel „Titel“ angelegt");
    assert_eq!(call("note_get", "en", json!({"note": 99})).await["error"]["message"], "This note does not exist.");
    assert_eq!(call("note_get", "de", json!({"note": 99})).await["error"]["message"], "Diesen Zettel gibt es nicht.");

    // An account made by somebody else gets its board in the language of its owner.
    call("account_create", "de", json!({"kind": "person", "name": "Emma", "email": "emma@example.org", "password": PW})).await;
    let emma = core.login("emma@example.org", PW).unwrap();
    for (lang, title) in [("en", "Overview"), ("de", "Overview")] {
        send(&core, Request::get("/").header("cookie", format!("pinboard_session={emma}")).header("accept-language", lang).body(Body::empty()).unwrap()).await;
        let who = core.session(&emma).unwrap();
        assert_eq!(core.execute(&who, "board_list", json!({})).unwrap()["boards"][0]["title"], title);
    }
}
