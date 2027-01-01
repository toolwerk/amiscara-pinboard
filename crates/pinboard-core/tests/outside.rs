//! Webhooks and the second factor.
#![allow(clippy::unwrap_used)]

use pinboard_core::auth::SignIn;
use pinboard_core::{Channel, Core, Policy, Principal};
use serde_json::{Value, json};

const PW: &str = "ein-langes-passwort";

fn world() -> (Core, Principal) {
    let core = Core::in_memory().unwrap();
    let alex = core.setup("Alex", "alex@example.org", PW).unwrap();
    core.execute(&alex, "board_create", json!({"title": "P"})).unwrap();
    (core, alex)
}

fn run(core: &Core, who: &Principal, op: &str, args: Value) -> Value {
    core.execute(who, op, args).unwrap_or_else(|e| panic!("{op}: {e}"))
}

/// Takes what is to be sent and says that it has arrived.
fn sent(core: &Core) -> Vec<Value> {
    core.hook_jobs().unwrap().into_iter().map(|j| { core.hook_result(j.id, None).unwrap(); j.payload }).collect()
}

#[test]
fn a_hook_hears_what_it_wants() {
    let (core, alex) = world();
    let note = run(&core, &alex, "note_create", json!({"board": "P", "title": "vorher"}))["id"].clone();
    let all = run(&core, &alex, "hook_create", json!({"board": "P", "name": "alles", "url": "https://example.org/x?key=1"}));
    assert!(all["secret"].as_str().unwrap().starts_with("whsec_"));
    run(&core, &alex, "hook_create", json!({"board": "P", "name": "fertig", "url": "https://example.org/y", "events": ["note.done", "comment.created"]}));
    sent(&core);
    run(&core, &alex, "note_done", json!({"note": note}));
    let got = sent(&core);
    assert_eq!(got.len(), 2);
    assert_eq!((&got[0]["type"], &got[0]["events"], &got[0]["notes"][0]["column"]), (&json!("note.done"), &json!(["note.done", "note.moved"]), &json!("Erledigt")));
    run(&core, &alex, "note_update", json!({"note": note, "title": "neu"}));
    assert_eq!(sent(&core).iter().map(|p| p["type"].clone()).collect::<Vec<_>>(), [json!("note.changed")]);
    run(&core, &alex, "comment_add", json!({"note": note, "body": "Hallo"}));
    let got = sent(&core);
    assert_eq!((got.len(), &got[1]["comment"]["body"]), (2, &json!("Hallo")));
    run(&core, &alex, "column_create", json!({"board": "P", "title": "X"}));
    assert_eq!(sent(&core)[0]["type"], "board.changed");
    // Seen from the board it leaves, and from the one it comes to.
    run(&core, &alex, "board_create", json!({"title": "Q"}));
    run(&core, &alex, "hook_create", json!({"board": "Q", "name": "q", "url": "https://example.org/q"}));
    sent(&core);
    run(&core, &alex, "note_move", json!({"note": note, "board": "Q"}));
    let mut got: Vec<(String, String)> = sent(&core).iter().map(|p| (p["board"]["title"].as_str().unwrap().into(), p["type"].as_str().unwrap().into())).collect();
    got.sort();
    assert_eq!(got, [("P".into(), "note.moved".into()), ("Q".into(), "note.created".into())]);
    // Votes are nobody's business, out there either.
    run(&core, &alex, "poll_start", json!({"board": "Q"}));
    sent(&core);
    run(&core, &alex, "poll_vote", json!({"note": note, "dots": 1}));
    assert!(sent(&core).is_empty());
}

#[test]
fn who_may_have_a_hook_and_where_it_may_go() {
    let (core, alex) = world();
    run(&core, &alex, "account_create", json!({"kind": "person", "name": "Berta", "email": "berta@example.org", "password": PW}));
    run(&core, &alex, "member_set", json!({"board": "P", "account": "Berta", "role": "edit"}));
    let berta = core.session(&core.login("berta@example.org", PW).unwrap()).unwrap();
    assert!(core.execute(&berta, "hook_list", json!({"board": "P"})).is_err());
    let add = |url: &str| core.execute(&alex, "hook_create", json!({"board": "P", "name": "x", "url": url}));
    for bad in ["http://n8n.lan/x", "ftp://example.org", "https://", "https://a@example.org/", "example.org", "https://example.org/a b"] {
        assert!(add(bad).is_err(), "{bad}");
    }
    core.set_policy(Policy { hook_hosts: vec!["n8n.lan".into()], ..Policy::default() });
    let id = add("http://n8n.lan:5678/webhook/geheim").unwrap()["id"].clone();
    // The address is a key, and a language model does not need it.
    let ai = Principal { channel: Channel::Mcp, ..alex.clone() };
    let seen = run(&core, &ai, "hook_list", json!({"board": "P"}));
    assert!(!seen.to_string().contains("geheim") && seen["hooks"][0]["host"] == "n8n.lan");
    assert!(core.execute(&ai, "hook_create", json!({"board": "P", "name": "x", "url": "https://example.org"})).is_err());
    // Tried again, given up at last, and then stopped.
    run(&core, &alex, "hook_test", json!({"hook": id}));
    let job = core.hook_jobs().unwrap().remove(0);
    for _ in 0..7 {
        core.hook_result(job.id, Some("nicht erreichbar")).unwrap();
    }
    let h = run(&core, &alex, "hook_list", json!({"board": "P"}))["hooks"][0].clone();
    assert_eq!((&h["deliveries"][0]["state"], &h["deliveries"][0]["tries"], &h["enabled"]), (&json!("failed"), &json!(7), &json!(true)));
    for _ in 0..2 {
        run(&core, &alex, "hook_test", json!({"hook": id}));
        let job = core.hook_jobs().unwrap().remove(0);
        for _ in 0..7 {
            core.hook_result(job.id, Some("nicht erreichbar")).unwrap();
        }
    }
    assert_eq!(run(&core, &alex, "hook_list", json!({"board": "P"}))["hooks"][0]["enabled"], false);
}

#[test]
fn a_hook_speaks_for_the_one_who_made_it() {
    let (core, alex) = world();
    run(&core, &alex, "account_create", json!({"kind": "person", "name": "Berta", "email": "berta@example.org", "password": PW}));
    run(&core, &alex, "member_set", json!({"board": "P", "account": "Berta", "role": "manage"}));
    let berta = core.session(&core.login("berta@example.org", PW).unwrap()).unwrap();
    let id = run(&core, &berta, "hook_create", json!({"board": "P", "name": "x", "url": "https://example.org/x"}))["id"].clone();
    run(&core, &alex, "note_create", json!({"board": "P", "title": "a"}));
    run(&core, &alex, "member_set", json!({"board": "P", "account": "Berta", "role": "read"}));
    run(&core, &alex, "note_create", json!({"board": "P", "title": "b"}));
    assert!(sent(&core).is_empty(), "nothing leaves, also not what was waiting");
    assert!(core.execute(&alex, "hook_test", json!({"hook": id})).is_err());
    assert!(run(&core, &alex, "hook_list", json!({"board": "P"}))["hooks"][0]["problem"].is_string());
    run(&core, &alex, "hook_update", json!({"hook": id, "enabled": true}));
    sent(&core);
    run(&core, &alex, "note_create", json!({"board": "P", "title": "c"}));
    assert_eq!(sent(&core).len(), 1);
}

fn code(offer: &Value, steps: i64) -> String {
    let mut bits = String::new();
    for c in offer["secret"].as_str().unwrap().bytes() {
        let v = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567".bytes().position(|a| a == c).unwrap();
        bits += &format!("{v:05b}");
    }
    let key: Vec<u8> = bits.as_bytes().as_chunks::<8>().0.iter().map(|b| u8::from_str_radix(std::str::from_utf8(b).unwrap(), 2).unwrap()).collect();
    let step = pinboard_core::util::unix_now() / 30 + steps;
    let tag = ring::hmac::sign(&ring::hmac::Key::new(ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, &key), &step.to_be_bytes());
    let t = tag.as_ref();
    let at = usize::from(t[19] & 15);
    format!("{:06}", (u32::from_be_bytes([t[at], t[at + 1], t[at + 2], t[at + 3]]) & 0x7fff_ffff) % 1_000_000)
}

#[test]
fn a_password_alone_is_not_enough() {
    let (core, alex) = world();
    assert!(core.second_start(&alex, "falsch").is_err());
    let offer = core.second_start(&alex, PW).unwrap();
    assert!(offer["uri"].as_str().unwrap().starts_with("otpauth://totp/Pinboard:alex@example.org?secret="));
    assert!(core.second_finish(&alex, "000000").is_err() && core.login("alex@example.org", PW).is_ok(), "not on before the first code");
    let codes = core.second_finish(&alex, &code(&offer, 0)).unwrap()["codes"].as_array().unwrap().clone();
    assert_eq!(codes.len(), 10);
    let enter = |c: Option<&str>| core.sign_in("alex@example.org", PW, c);
    assert!(core.login("alex@example.org", PW).is_err());
    assert!(matches!(enter(None).unwrap(), SignIn::Code));
    assert!(enter(Some(&code(&offer, 0))).is_err(), "used already");
    assert!(matches!(enter(Some(&code(&offer, 1))).unwrap(), SignIn::Open { .. }));
    assert!(enter(Some(&code(&offer, 1))).is_err());
    let emergency = codes[0].as_str().unwrap().to_lowercase();
    assert!(matches!(enter(Some(&emergency)).unwrap(), SignIn::Open { .. }));
    assert!(enter(Some(&emergency)).is_err(), "each only once");
    assert_eq!(run(&core, &alex, "second_factor_get", json!({})), json!({"on": true, "codes_left": 9, "required": false}));
    // After five wrong ones even a right one has to wait.
    for _ in 0..5 {
        assert!(enter(Some("111111")).is_err());
    }
    assert!(enter(codes[1].as_str()).err().unwrap().to_string().contains("Viertelstunde"));
    // The management helps, and so does a new password.
    run(&core, &alex, "second_factor_reset", json!({"account": "Alex"}));
    assert!(core.login("alex@example.org", PW).is_ok());
}

#[test]
fn off_again_and_by_the_way_of_the_server() {
    let (core, alex) = world();
    let offer = core.second_start(&alex, PW).unwrap();
    let codes = core.second_finish(&alex, &code(&offer, 0)).unwrap()["codes"].clone();
    let fresh = core.second_renew(&alex, PW).unwrap()["codes"].clone();
    assert!(core.second_off(&alex, PW, codes[0].as_str().unwrap()).is_err(), "the old ones are gone");
    core.second_off(&alex, PW, fresh[0].as_str().unwrap()).unwrap();
    assert!(core.login("alex@example.org", PW).is_ok());
    let offer = core.second_start(&alex, PW).unwrap();
    core.second_finish(&alex, &code(&offer, 0)).unwrap();
    core.reset_password("alex@example.org", "ein-anderes-passwort").unwrap();
    assert!(core.login("alex@example.org", "ein-anderes-passwort").is_ok());
    let token = Principal { channel: Channel::Cli, ..alex };
    assert!(core.second_start(&token, PW).is_err(), "only in the browser");
}

#[test]
fn the_server_may_ask_it_of_everybody() {
    let (core, alex) = world();
    let old = core.login("alex@example.org", PW).unwrap();
    core.set_policy(Policy { second_required: true, ..Policy::default() });
    core.second_enforce().unwrap();
    assert!(core.session(&old).is_err());
    let SignIn::SetUp(offer) = core.sign_in("alex@example.org", PW, None).unwrap() else { panic!("no offer") };
    let SignIn::SetUp(again) = core.sign_in("alex@example.org", PW, None).unwrap() else { panic!("no offer") };
    assert_eq!(offer["secret"], again["secret"], "the code on the phone stays right");
    assert!(core.sign_in("alex@example.org", PW, Some("000000")).is_err());
    let SignIn::Open { codes, session } = core.sign_in("alex@example.org", PW, Some(&code(&offer, 0))).unwrap() else { panic!("not in") };
    assert!(codes.len() == 10 && core.session(&session).is_ok());
    assert!(core.second_off(&alex, PW, &codes[0]).is_err());
}
