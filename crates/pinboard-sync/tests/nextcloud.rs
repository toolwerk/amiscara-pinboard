//! The comparison against a small Nextcloud that lives in this test: one
//! task list, just enough CalDAV.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use pinboard_core::{Core, Principal};
use pinboard_sync::Sync;
use serde_json::{Value, json};

const LIST: &str = "/remote.php/dav/calendars/alex/aufgaben/";

/// Path of an entry → how often it was written, and its text.
#[derive(Default)]
struct Cloud(BTreeMap<String, (u32, String)>);
type Shared = Arc<Mutex<Cloud>>;

impl Cloud {
    /// As somebody does it in the tasks app.
    fn tick_off(&mut self) {
        let (version, text) = self.0.values_mut().next().unwrap();
        *version += 1;
        *text = text.replace("END:VTODO", "STATUS:COMPLETED\r\nPERCENT-COMPLETE:100\r\nCOMPLETED:20270105T080000Z\r\nEND:VTODO").replace("STATUS:NEEDS-ACTION\r\n", "");
    }
}

fn multistatus(inner: &str) -> Response {
    let xml = format!(r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">{inner}</d:multistatus>"#);
    (StatusCode::MULTI_STATUS, xml).into_response()
}

async fn answer(State(cloud): State<Shared>, request: Request) -> Response {
    let (method, path) = (request.method().to_string(), request.uri().path().to_owned());
    let body = String::from_utf8(to_bytes(request.into_body(), 1_000_000).await.unwrap().to_vec()).unwrap();
    let mut cloud = cloud.lock().unwrap();
    let one = |href: &str, prop: &str| format!("<d:response><d:href>{href}</d:href><d:propstat><d:prop>{prop}</d:prop></d:propstat></d:response>");
    match method.as_str() {
        "PROPFIND" if body.contains("current-user-principal") => multistatus(&one(&path, "<d:current-user-principal><d:href>/remote.php/dav/principals/users/alex/</d:href></d:current-user-principal>")),
        "PROPFIND" if body.contains("calendar-home-set") => multistatus(&one(&path, "<c:calendar-home-set><d:href>/remote.php/dav/calendars/alex/</d:href></c:calendar-home-set>")),
        "PROPFIND" => multistatus(&one(LIST, r#"<d:resourcetype><d:collection/><c:calendar/></d:resourcetype><d:displayname>Aufgaben</d:displayname><d:current-user-privilege-set><d:privilege><d:write/></d:privilege></d:current-user-privilege-set><c:supported-calendar-component-set><c:comp name="VTODO"/></c:supported-calendar-component-set>"#)),
        "REPORT" => multistatus(&cloud.0.iter().filter(|(href, _)| body.contains(href.as_str())).map(|(href, (version, _))| one(href, &format!("<d:getetag>\"{version}\"</d:getetag>"))).collect::<String>()),
        "PUT" => {
            let entry = cloud.0.entry(path).or_default();
            *entry = (entry.0 + 1, body);
            (StatusCode::CREATED, [("etag", format!("\"{}\"", entry.0))]).into_response()
        }
        "GET" => cloud.0.get(&path).map_or(StatusCode::NOT_FOUND.into_response(), |(version, text)| ([("etag", format!("\"{version}\""))], text.clone()).into_response()),
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_ticked_off_over_there_sets_off_a_rule() {
    let cloud = Shared::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().fallback(answer).with_state(cloud.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    tokio::task::spawn_blocking(move || {
        let core = Arc::new(Core::in_memory().unwrap());
        let me: Principal = core.setup("Alex", "alex@example.org", "ein-langes-passwort").unwrap();
        let run = |op: &str, args: Value| core.execute(&me, op, args).unwrap_or_else(|e| panic!("{op}: {e:?}"));
        let round = || {
            let mut sync = Sync::new(&core);
            sync.round(true).unwrap();
            sync.round(false).unwrap();
        };
        run("connection_create", json!({"kind": "nextcloud", "url": url, "username": "alex", "secret": "app-passwort"}));
        run("board_create", json!({"title": "P"}));
        run("rule_create", json!({"board": "P", "rule": {"when": "done", "then": {"color": "green", "add_tags": ["Fertig"], "assign": "actor"}}}));
        round();
        let n = run("note_create", json!({"board": "P", "title": "Lampe", "column": "Offen"}))["id"].clone();
        run("link_create", json!({"note": n, "kind": "task"}));
        round();
        let see = || run("note_get", json!({"note": n}));
        assert_eq!((&see()["links"][0]["state"], &see()["color"]), (&json!("ok"), &json!("yellow")), "{}", see()["links"][0]);
        assert!(cloud.lock().unwrap().0.values().next().unwrap().1.contains("SUMMARY:Lampe"));

        cloud.lock().unwrap().tick_off();
        round();
        let note = see();
        assert_eq!((&note["done"], &note["color"], &note["tags"]), (&json!(true), &json!("green"), &json!(["Fertig"])));
        assert!(note["assignee"].is_null(), "nobody here has done it");
        let change = run("history", json!({"board": "P"}))["changes"][0].clone();
        assert!(change["channel"] == "nextcloud" && change["summary"].as_str().unwrap().contains("Regel"), "{change}");
        // One change, one step back: the rule goes with it.
        run("undo", json!({"board": "P", "change": change["id"]}));
        assert_eq!((&see()["done"], &see()["color"], &see()["tags"]), (&json!(false), &json!("yellow"), &json!([])));
    })
    .await
    .unwrap();
}
