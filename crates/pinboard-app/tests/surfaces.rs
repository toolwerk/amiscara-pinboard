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
    let app = pinboard_app::router(core.clone(), false, None);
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
    let add = Command::Add { title: "Lampe tauschen".into(), board: "Dorfkino".into(), column: Some("Offen".into()), body: Some("- [x] a\n- [ ] b".into()), due: Some("2027-01-08".into()), color: None };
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
    // Exactly these three are left out, and nobody adds one by accident.
    let secret: Vec<&str> = ops::OPS.iter().filter(|o| o.secret).map(|o| o.name).collect();
    assert_eq!(secret, ["account_create", "password_change", "token_create"]);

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
    pinboard_app::router(core.clone(), false, None).oneshot(request).await.unwrap()
}

fn post(path: &str, headers: &[(&str, &str)], body: Value) -> Request<Body> {
    let mut r = Request::post(path).header("content-type", "application/json").header("host", "pinboard.example");
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    r.body(Body::from(body.to_string())).unwrap()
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
