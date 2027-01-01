//! The comparison against a small GitHub that lives in this test.

#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use pinboard_core::{Core, Principal};
use pinboard_sync::Sync;
use serde_json::{Value, json};

#[derive(Default)]
struct Hub {
    issues: Vec<Value>,
    clock: u32,
    /// Every request that changes something
    writes: Vec<Value>,
    /// Creates the issue, but the answer is lost
    lose_answer: bool,
    refuse: bool,
    more_repos: bool,
    remarks: Vec<Value>,
}
type Shared = Arc<Mutex<Hub>>;

impl Hub {
    fn tick(&mut self) -> String {
        self.clock += 1;
        format!("2099-01-01T00:{:02}:{:02}Z", self.clock / 60, self.clock % 60)
    }
    fn add(&mut self, title: &str, body: Value, extra: Value) -> Value {
        let (n, at) = (self.issues.len() + 1, self.tick());
        let mut v = json!({"number": n, "title": title, "body": body, "state": "open", "updated_at": at, "html_url": format!("https://github.example/o/r/issues/{n}")});
        v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        self.issues.push(v.clone());
        v
    }
    fn set(&mut self, n: usize, change: Value) -> Value {
        let at = self.tick();
        let v = self.issues[n - 1].as_object_mut().unwrap();
        v.extend(change.as_object().unwrap().clone());
        v.insert("updated_at".into(), json!(at));
        Value::Object(v.clone())
    }
}

impl Hub {
    fn say(&mut self, issue: usize, who: &str, body: &str) -> Value {
        let (id, at) = (self.clock + 1000, self.tick());
        let v = json!({"id": id, "user": {"login": who}, "body": body, "created_at": at, "updated_at": at, "issue_url": format!("https://api.example/repos/o/r/issues/{issue}")});
        self.remarks.push(v.clone());
        v
    }
}

async fn remarks(State(hub): State<Shared>, Query(q): Query<HashMap<String, String>>) -> Json<Value> {
    Json(hub.lock().unwrap().remarks.iter().filter(|r| r["updated_at"].as_str().unwrap() >= q["since"].as_str()).cloned().collect())
}

async fn remarks_of(State(hub): State<Shared>, Path((_, _, n)): Path<(String, String, usize)>) -> Json<Value> {
    Json(hub.lock().unwrap().remarks.iter().filter(|r| r["issue_url"].as_str().unwrap().ends_with(&format!("/{n}"))).cloned().collect())
}

async fn say(State(hub): State<Shared>, Path((_, _, n)): Path<(String, String, usize)>, Json(b): Json<Value>) -> Response {
    let mut hub = hub.lock().unwrap();
    hub.writes.push(b.clone());
    let v = hub.say(n, "o", b["body"].as_str().unwrap());
    if std::mem::take(&mut hub.lose_answer) { return StatusCode::BAD_GATEWAY.into_response(); }
    (StatusCode::CREATED, Json(v)).into_response()
}

async fn say_again(State(hub): State<Shared>, Path((_, _, id)): Path<(String, String, u32)>, Json(b): Json<Value>) -> Response {
    let mut hub = hub.lock().unwrap();
    hub.writes.push(b.clone());
    let at = hub.tick();
    let Some(r) = hub.remarks.iter_mut().find(|r| r["id"] == id) else { return StatusCode::NOT_FOUND.into_response() };
    r["body"] = b["body"].clone();
    r["updated_at"] = json!(at);
    Json(r.clone()).into_response()
}

async fn unsay(State(hub): State<Shared>, Path((_, _, id)): Path<(String, String, u32)>) -> StatusCode {
    hub.lock().unwrap().remarks.retain(|r| r["id"] != id);
    StatusCode::NO_CONTENT
}

fn check(hub: &Hub, headers: &HeaderMap) -> Option<Response> {
    (hub.refuse || headers["authorization"] != "Bearer gh-token").then(|| StatusCode::UNAUTHORIZED.into_response())
}

async fn repos(State(hub): State<Shared>) -> Json<Value> {
    let one = |n: &str| json!({"full_name": n, "private": false, "has_issues": true});
    Json(if hub.lock().unwrap().more_repos { json!([one("o/r"), one("o/neu")]) } else { json!([one("o/r")]) })
}

async fn issues(State(hub): State<Shared>, Path((_, r)): Path<(String, String)>, Query(q): Query<HashMap<String, String>>, headers: HeaderMap) -> Response {
    let hub = hub.lock().unwrap();
    if let Some(no) = check(&hub, &headers) { return no; }
    if r != "r" { return StatusCode::NOT_FOUND.into_response(); }
    let page: usize = q["page"].parse().unwrap();
    let mut all: Vec<Value> = hub.issues.iter().filter(|i| q["state"] == "all" || i["state"] == "open")
        .filter(|i| q.get("since").is_none_or(|s| i["updated_at"].as_str().unwrap() >= s.as_str())).cloned().collect();
    if q["sort"] == "updated" { all.sort_by_key(|i| i["updated_at"].as_str().unwrap().to_owned()); }
    Json(all.into_iter().skip((page - 1) * 100).take(100).collect::<Vec<_>>()).into_response()
}

async fn create(State(hub): State<Shared>, headers: HeaderMap, Json(b): Json<Value>) -> Response {
    let mut hub = hub.lock().unwrap();
    if let Some(no) = check(&hub, &headers) { return no; }
    hub.writes.push(b.clone());
    let v = hub.add(b["title"].as_str().unwrap(), b["body"].clone(), json!({}));
    if std::mem::take(&mut hub.lose_answer) { return StatusCode::BAD_GATEWAY.into_response(); }
    (StatusCode::CREATED, Json(v)).into_response()
}

async fn one(State(hub): State<Shared>, Path((_, _, n)): Path<(String, String, usize)>, headers: HeaderMap) -> Response {
    let hub = hub.lock().unwrap();
    if let Some(no) = check(&hub, &headers) { return no; }
    hub.issues.get(n - 1).map_or(StatusCode::NOT_FOUND.into_response(), |v| Json(v.clone()).into_response())
}

async fn patch(State(hub): State<Shared>, Path((_, _, n)): Path<(String, String, usize)>, headers: HeaderMap, Json(b): Json<Value>) -> Response {
    let mut hub = hub.lock().unwrap();
    if let Some(no) = check(&hub, &headers) { return no; }
    hub.writes.push(b.clone());
    Json(hub.set(n, b)).into_response()
}

struct World {
    core: Arc<Core>,
    me: Principal,
    hub: Shared,
}

impl World {
    fn run(&self, op: &str, args: Value) -> Value {
        self.core.execute(&self.me, op, args).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn round(&self) {
        // As in the thread, but in one go: from there and from here.
        let mut sync = Sync::new(&self.core);
        sync.round(true).unwrap();
        sync.round(false).unwrap();
    }
    fn notes(&self) -> Vec<Value> {
        self.run("board_get", json!({"board": "P"}))["notes"].as_array().unwrap().clone()
    }
    fn note(&self, title: &str) -> Value {
        self.notes().into_iter().find(|n| n["title"] == title).unwrap_or_else(|| panic!("no note {title}"))
    }
    fn writes(&self) -> Vec<Value> {
        std::mem::take(&mut self.hub.lock().unwrap().writes)
    }
    fn issue(&self, n: usize) -> Value {
        self.hub.lock().unwrap().issues[n - 1].clone()
    }
    fn there(&self, n: usize, change: Value) {
        self.hub.lock().unwrap().set(n, change);
    }
}

/// Runs the test outside of the async threads, next to the server.
async fn world(test: impl FnOnce(World) + Send + 'static) {
    let hub = Shared::default();
    let app = Router::new()
        .route("/user", get(|| async { Json(json!({"login": "o"})) }))
        .route("/user/repos", get(repos))
        .route("/repos/{o}/{r}/issues", get(issues).post(create))
        .route("/repos/{o}/{r}/issues/{n}", get(one).patch(patch))
        .route("/repos/{o}/{r}/issues/comments", get(remarks))
        .route("/repos/{o}/{r}/issues/comments/{id}", axum::routing::patch(say_again).delete(unsay))
        .route("/repos/{o}/{r}/issues/{n}/comments", get(remarks_of).post(say))
        .with_state(hub.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    tokio::task::spawn_blocking(move || {
        let core = Arc::new(Core::in_memory().unwrap());
        let me = core.setup("Frank", "frank@example.org", "ein-langes-passwort").unwrap();
        let w = World { core, me, hub };
        w.run("connection_create", json!({"kind": "github", "url": url, "secret": "gh-token"}));
        w.run("board_create", json!({"title": "P"}));
        test(w);
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_note_and_an_issue_follow_each_other() {
    world(|w| {
        let n = w.run("note_create", json!({"board": "P", "title": "Lampe", "body": "kaputt\n\n![b](/bilder/1)", "column": "Offen"}))["id"].clone();
        w.run("link_create", json!({"note": n, "kind": "issue", "target": "o/r"}));
        w.round();
        assert_eq!((&w.issue(1)["title"], &w.issue(1)["body"]), (&json!("Lampe"), &json!("kaputt")), "pictures stay here");
        assert_eq!((&w.note("Lampe")["links"][0]["number"], &w.note("Lampe")["links"][0]["state"]), (&json!(1), &json!("ok")));
        assert_eq!(w.writes().len(), 1);
        w.round();
        assert!(w.writes().is_empty(), "nothing has changed, nothing is sent");
        // From here: only what has changed goes out.
        w.run("note_done", json!({"note": n}));
        w.round();
        assert_eq!(w.writes(), vec![json!({"state": "closed"})]);
        // From there: open again, with a new text in the way GitHub writes it.
        w.there(1, json!({"state": "open", "body": "noch\r\nkaputt"}));
        w.round();
        let note = w.note("Lampe");
        assert_eq!((&note["done"], &note["body"]), (&json!(false), &json!("noch\nkaputt\n\n![b](/bilder/1)")));
        assert!(w.writes().is_empty(), "what came from there does not go back");
        let line = w.run("history", json!({"board": "P"}))["changes"][0].clone();
        assert_eq!(line["channel"], "github");
        assert!(line["summary"].as_str().unwrap().contains("o/r#1"), "{line}");
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn when_both_sides_change_nothing_is_lost() {
    world(|w| {
        let n = w.run("note_create", json!({"board": "P", "title": "a", "body": "alt"}))["id"].clone();
        w.run("link_create", json!({"note": n, "kind": "issue", "target": "o/r"}));
        w.round();
        w.writes();
        // Different fields: both count.
        w.run("note_update", json!({"note": n, "title": "von hier"}));
        w.there(1, json!({"body": "von dort"}));
        w.round();
        assert_eq!(w.note("von hier")["body"], "von dort");
        assert_eq!((&w.issue(1)["title"], &w.issue(1)["body"]), (&json!("von hier"), &json!("von dort")));
        // The same field: GitHub counts, the text from here comes back with undo.
        w.run("note_update", json!({"note": n, "body": "meins"}));
        w.there(1, json!({"body": "deins"}));
        w.round();
        assert_eq!(w.note("von hier")["body"], "deins");
        let change = w.run("history", json!({"board": "P"}))["changes"][0].clone();
        assert!(change["summary"].as_str().unwrap().contains("auf beiden Seiten"), "{change}");
        w.run("undo", json!({"board": "P", "change": change["id"]}));
        w.round();
        assert_eq!((&w.note("von hier")["body"], &w.issue(1)["body"]), (&json!("meins"), &json!("meins")));
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_whole_repository_comes_once_and_stays_in_step() {
    world(|w| {
        {
            let mut hub = w.hub.lock().unwrap();
            for i in 1..=130 { hub.add(&format!("Issue {i}"), Value::Null, json!({})); }
            hub.add("Pull", Value::Null, json!({"pull_request": {}}));
            hub.add("Fertig", Value::Null, json!({"state": "closed"}));
        }
        w.run("board_repo_set", json!({"board": "P", "repo": "o/r"}));
        w.round();
        assert_eq!(w.notes().len(), 130, "all pages, no pull requests, nothing closed");
        w.round();
        assert_eq!((w.notes().len(), w.writes().len()), (130, 0));
        // Deleted here stays deleted, and the issue stays open.
        let gone = w.note("Issue 5")["id"].clone();
        w.run("note_delete", json!({"note": gone}));
        w.there(5, json!({"title": "Issue 5 neu"}));
        w.hub.lock().unwrap().add("Neu dort", json!("Text"), json!({}));
        w.there(7, json!({"state": "closed"}));
        w.round();
        assert_eq!(w.notes().len(), 130);
        assert!(w.note("Neu dort")["links"][0]["number"] == 133 && w.note("Issue 7")["done"] == true);
        // Notes only become issues if that was asked for.
        w.run("note_create", json!({"board": "P", "title": "Nur hier"}));
        w.round();
        assert!(w.writes().is_empty());
        assert_eq!(w.run("board_get", json!({"board": "P"}))["repo"]["repo"], "o/r");
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_answer_does_not_make_a_second_issue() {
    world(|w| {
        let n = w.run("note_create", json!({"board": "P", "title": "a", "body": "b"}))["id"].clone();
        w.run("link_create", json!({"note": n, "kind": "issue", "target": "o/r"}));
        w.hub.lock().unwrap().lose_answer = true;
        w.round();
        w.round();
        assert_eq!(w.hub.lock().unwrap().issues.len(), 1);
        assert_eq!(w.note("a")["links"][0]["number"], 1);
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn rights_and_tokens_hold_for_the_comparison_too() {
    world(|w| {
        // The token is not readable in the database or over any operation.
        assert!(!w.run("connection_list", json!({})).to_string().contains("gh-token"));
        let anna = {
            w.run("account_create", json!({"kind": "person", "name": "Anna", "email": "a@example.org", "password": "ein-langes-passwort"}));
            w.core.session(&w.core.login("a@example.org", "ein-langes-passwort").unwrap()).unwrap()
        };
        let mine = w.run("connection_list", json!({}))["connections"][0]["id"].clone();
        w.run("member_set", json!({"board": "P", "account": "Anna", "role": "manage"}));
        let n = w.run("note_create", json!({"board": "P", "title": "a"}))["id"].clone();
        let foreign = json!({"note": n, "kind": "issue", "target": "o/r", "connection": mine});
        assert!(w.core.execute(&anna, "link_create", foreign.clone()).is_err(), "nobody uses the connection of another person");
        w.run("link_create", foreign);
        w.round();
        w.writes();
        // Whoever loses the board neither sends from it nor writes into it.
        w.core.execute(&anna, "member_set", json!({"board": "P", "account": "Frank", "role": "read"})).unwrap();
        w.core.execute(&anna, "note_update", json!({"note": n, "body": "geheim"})).unwrap();
        w.there(1, json!({"title": "von dort"}));
        w.round();
        assert!(w.writes().is_empty());
        assert_eq!(w.note("a")["links"][0]["state"], "error");
        w.core.execute(&anna, "member_set", json!({"board": "P", "account": "Frank", "role": "edit"})).unwrap();
        w.hub.lock().unwrap().refuse = true;
        w.round();
        assert!(w.run("connection_list", json!({})).to_string().contains("lehnt das Token ab"));
        w.hub.lock().unwrap().refuse = false;
        w.run("connection_check", json!({"connection": w.run("connection_list", json!({}))["connections"][0]["id"]}));
        w.round();
        w.round();
        assert_eq!((&w.issue(1)["body"], &w.note("von dort")["body"]), (&json!("geheim"), &json!("geheim")));
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_repository_is_seen_without_checking_the_connection() {
    world(|w| {
        w.round();
        let list = |w: &World| w.run("connection_list", json!({}))["connections"][0].clone();
        assert_eq!(list(&w)["targets"].as_array().unwrap().len(), 1);
        // Just read: nobody asks again.
        assert_eq!(w.run("connection_refresh", json!({}))["refreshing"], false);
        w.hub.lock().unwrap().more_repos = true;
        std::thread::sleep(std::time::Duration::from_secs(6));
        assert_eq!(w.run("connection_refresh", json!({}))["refreshing"], true);
        assert_eq!((&list(&w)["state"], &list(&w)["refreshing"]), (&json!("ok"), &json!(true)), "it stays usable meanwhile");
        Sync::new(&w.core).look().unwrap();
        assert_eq!((list(&w)["targets"].as_array().unwrap().len(), &list(&w)["refreshing"]), (2, &json!(false)));
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn comments_go_both_ways_if_that_is_wanted() {
    world(|w| {
        w.run("account_create", json!({"kind": "person", "name": "Anna", "email": "a@example.org", "password": "ein-langes-passwort"}));
        let anna = w.core.session(&w.core.login("a@example.org", "ein-langes-passwort").unwrap()).unwrap();
        w.run("member_set", json!({"board": "P", "account": "Anna", "role": "edit"}));
        let n = w.run("note_create", json!({"board": "P", "title": "Lampe"}))["id"].clone();
        w.run("link_create", json!({"note": n, "kind": "issue", "target": "o/r"}));
        w.run("comment_add", json!({"note": n, "body": "nur unter uns"}));
        w.round();
        w.hub.lock().unwrap().say(1, "octo", "vorher");
        w.round();
        w.writes();
        let list = |w: &World| -> Vec<(String, String)> {
            w.run("note_get", json!({"note": n}))["comment_list"].as_array().unwrap().iter().map(|c| (c["account"].as_str().unwrap().into(), c["body"].as_str().unwrap().into())).collect()
        };
        assert_eq!(list(&w).len(), 1, "without the switch everything stays where it is");
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let link = w.note("Lampe")["links"][0]["id"].clone();
        w.run("link_comments", json!({"link": link, "comments": true}));
        w.round();
        assert!(w.writes().is_empty(), "what was written before does not go out");
        assert_eq!(list(&w).len(), 2);
        // From here, with the name of the one who has written it.
        w.run("comment_add", json!({"note": n, "body": "an @Anna"}));
        let hers = w.core.execute(&anna, "comment_add", json!({"note": n, "body": "gut"})).unwrap()["id"].clone();
        w.round();
        assert_eq!(w.writes(), vec![json!({"body": "an @\u{200b}Anna"}), json!({"body": "**Anna:**\n\ngut"})], "nobody of that name over there is called");
        w.round();
        assert_eq!((list(&w).len(), w.writes().len()), (4, 0), "our own do not come back");
        // From there, and somebody hears of it.
        w.hub.lock().unwrap().say(1, "octo", "@Anna neu\r\nhier");
        w.round();
        assert_eq!(list(&w).last().unwrap(), &("octo".to_owned(), "@Anna neu\nhier".to_owned()));
        let told = w.core.execute(&anna, "notification_list", json!({"unread": true})).unwrap()["notifications"][0].clone();
        assert_eq!((&told["actor"], &told["kind"]), (&json!("octo"), &json!("mention")));
        // Changed and deleted here.
        w.core.execute(&anna, "comment_update", json!({"comment": hers, "body": "besser"})).unwrap();
        w.round();
        assert_eq!(w.writes(), vec![json!({"body": "**Anna:**\n\nbesser"})]);
        w.core.execute(&anna, "comment_delete", json!({"comment": hers})).unwrap();
        w.round();
        assert_eq!(w.hub.lock().unwrap().remarks.len(), 3);
        w.core.execute(&anna, "undo", json!({"board": "P"})).unwrap();
        w.round();
        assert_eq!((w.writes().len(), w.hub.lock().unwrap().remarks.len()), (1, 4));
        // A lost answer does not say it twice.
        w.run("comment_add", json!({"note": n, "body": "einmal"}));
        w.hub.lock().unwrap().lose_answer = true;
        w.round();
        w.round();
        assert_eq!(w.hub.lock().unwrap().remarks.iter().filter(|r| r["body"] == "einmal").count(), 1);
        assert_eq!(list(&w).iter().filter(|c| c.1 == "einmal").count(), 1);
        w.round();
        assert!(w.note("Lampe")["links"][0]["error"].is_null(), "{}", w.note("Lampe")["links"][0]);
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_comes_from_a_repository_sets_off_rules() {
    world(|w| {
        w.hub.lock().unwrap().add("Schon da", Value::Null, json!({}));
        w.run("rule_create", json!({"board": "P", "rule": {"when": "created", "then": {"add_tags": ["Neu"], "color": "pink", "due_in": 3, "assign": "actor"}}}));
        w.run("rule_create", json!({"board": "P", "rule": {"when": "done", "then": {"remove_tags": ["Neu"], "color": "green"}}}));
        w.run("board_repo_set", json!({"board": "P", "repo": "o/r"}));
        w.round();
        w.hub.lock().unwrap().add("Neu dort", json!("Text"), json!({}));
        w.round();
        for title in ["Schon da", "Neu dort"] {
            let n = w.note(title);
            assert!(n["tags"] == json!(["Neu"]) && n["color"] == "pink" && n["due"].is_string(), "{n}");
            assert!(n["assignee"].is_null(), "nobody here has made it");
        }
        // The date is for this side only, GitHub knows none.
        assert!(w.writes().is_empty());
        w.there(2, json!({"state": "closed"}));
        w.round();
        let n = w.note("Neu dort");
        assert!(n["done"] == true && n["tags"] == json!([]) && n["color"] == "green", "{n}");
        assert!(w.writes().is_empty());
    })
    .await;
}
