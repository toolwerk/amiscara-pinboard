//! Against a small IMAP server with folders that remember.

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use pinboard_core::Core;
use pinboard_inbox::{Mailbox, Security, round};
use serde_json::{Value, json};

#[derive(Default)]
struct Box_ {
    inbox: BTreeMap<u64, Vec<u8>>,
    away: Vec<(u64, String)>,
    folders: Vec<String>,
    /// As on Courier: folders only below the inbox, and no MOVE
    old: bool,
}

fn talk(stream: TcpStream, state: &Mutex<Box_>) {
    let mut out = stream.try_clone().unwrap();
    write!(out, "* OK ready\r\n").unwrap();
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        let mut s = state.lock().unwrap();
        let (tag, command) = line.split_once(' ').unwrap();
        let last = command.rsplit(' ').next().unwrap().trim_matches('"').to_owned();
        let uid = || command.split(' ').nth(2).unwrap().parse::<u64>().unwrap();
        let mut answer = "OK done".to_owned();
        if command.starts_with("LOGIN") {
            if command != "LOGIN \"pinboard\" \"ge\\\"heim\"" {
                answer = "NO wrong".into();
            }
        } else if command == "CAPABILITY" {
            write!(out, "* CAPABILITY IMAP4rev1{}\r\n", if s.old { "" } else { " MOVE" }).unwrap();
        } else if command.starts_with("LIST") {
            let sign = if s.old { '.' } else { '/' };
            write!(out, "* LIST (\\HasChildren) \"{sign}\" INBOX\r\n").unwrap();
            for f in &s.folders {
                write!(out, "* LIST () \"{sign}\" \"{f}\"\r\n").unwrap();
            }
        } else if command.starts_with("CREATE") {
            if s.old && !last.starts_with("INBOX.") { answer = "NO not here".into() } else { s.folders.push(last) }
        } else if command.starts_with("SELECT") {
            write!(out, "* {} EXISTS\r\n* OK [UIDVALIDITY 77] fine\r\n", s.inbox.len()).unwrap();
        } else if command.starts_with("UID SEARCH") {
            write!(out, "* SEARCH{}\r\n", s.inbox.keys().map(|k| format!(" {k}")).collect::<String>()).unwrap();
        } else if command.contains("RFC822.SIZE") {
            write!(out, "* 1 FETCH (UID {} RFC822.SIZE {})\r\n", uid(), s.inbox[&uid()].len()).unwrap();
        } else if command.contains("BODY.PEEK[]") {
            let raw = &s.inbox[&uid()];
            write!(out, "* 1 FETCH (UID {} BODY[] {{{}}}\r\n", uid(), raw.len()).unwrap();
            out.write_all(raw).unwrap();
            write!(out, ")\r\n").unwrap();
        } else if command.starts_with("UID MOVE") || command.starts_with("UID COPY") {
            s.inbox.remove(&uid());
            s.away.push((uid(), last));
        }
        write!(out, "{tag} {answer}\r\n").unwrap();
    }
}

fn server(old: bool) -> (Mailbox, Arc<Mutex<Box_>>) {
    let state = Arc::new(Mutex::new(Box_ { old, ..Box_::default() }));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let shared = state.clone();
    std::thread::spawn(move || listener.incoming().for_each(|s| talk(s.unwrap(), &shared)));
    (Mailbox { host: "127.0.0.1".into(), port, security: Security::None, user: "pinboard".into(), password: "ge\"heim".into(), folder: "INBOX".into(), address: Mailbox::pattern("pinboard@example.org").unwrap(), authserv: "mx.example.org".into() }, state)
}

fn letter(to: &str, from: &str, proof: &str, id: &str, more: &str, text: &str) -> Vec<u8> {
    format!("Authentication-Results: {proof}\r\nFrom: Jemand <{from}>\r\nTo: {to}\r\nMessage-ID: <{id}>\r\n{more}\r\n{text}\r\n").into_bytes()
}

#[test]
fn mails_become_notes_or_are_refused_with_a_reason() {
    for old in [false, true] {
        let (set, state) = server(old);
        let core = Core::in_memory().unwrap();
        let anna = core.setup("Anna", "anna@verein.de", "ein-langes-passwort").unwrap();
        let run = |op: &str, args: Value| core.execute(&anna, op, args).unwrap();
        let board = run("board_create", json!({"title": "Fest", "arrangement": "columns", "columns": ["Neu", "Fertig"]}))["id"].clone();
        assert!(core.execute(&anna, "mail_address_set", json!({"board": board})).is_err(), "no mailbox yet");
        core.mail_pattern(Some(&set.address)).unwrap();
        let address = run("mail_address_set", json!({"board": board}))["address"].as_str().unwrap().to_owned();
        assert!(address.starts_with("pinboard+") && address.ends_with("@example.org") && !address.contains('*'));
        let good = "mx.example.org; dmarc=pass header.from=verein.de";
        let put = |uid: u64, raw: Vec<u8>| { state.lock().unwrap().inbox.insert(uid, raw); };
        put(1, letter(&address, "anna@verein.de", good, "1@x", "Subject: WG: Zelt\r\n", "Ein Angebot"));
        put(2, letter(&address, "anna@verein.de", "mx.example.org; dmarc=fail header.from=verein.de", "2@x", "Subject: falsch\r\n", "x"));
        put(3, letter(&address, "bert@anderswo.de", "mx.example.org; dmarc=pass header.from=anderswo.de", "3@x", "Subject: fremd\r\n", "x"));
        put(4, letter("pinboard+raten@example.org", "anna@verein.de", good, "4@x", "Subject: geraten\r\n", "x"));
        put(5, letter(&address, "anna@verein.de", good, "5@x", "Subject: weg\r\nAuto-Submitted: auto-replied\r\n", "Bin im Urlaub"));
        put(6, letter(&address, "anna@verein.de", good, "6@x", "Subject: Re: Zelt\r\nIn-Reply-To: <1@x>\r\n", "Nehmen wir.\r\n\r\nAm 1. Januar schrieb Anna:\r\n> Ein Angebot"));
        put(7, letter(&address, "anna@verein.de", good, "1@x", "Subject: Zelt\r\n", "noch einmal dieselbe"));
        let mut done = HashSet::new();
        round(&core, &set, &mut done).unwrap();

        let b = run("board_get", json!({"board": board}));
        let notes = b["notes"].as_array().unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!((notes[0]["title"].as_str(), notes[0]["column_id"].as_str()), (Some("Zelt"), b["columns"][0]["id"].as_str()));
        let note = run("note_get", json!({"note": notes[0]["id"]}));
        assert_eq!((note["body"].as_str(), note["comment_list"][0]["body"].as_str()), (Some("Ein Angebot"), Some("Nehmen wir.")));
        let h = run("history", json!({"board": board}));
        assert_eq!((h["changes"][0]["channel"].as_str(), h["changes"][0]["account"].as_str(), h["changes"][0]["undoable"].as_bool()), (Some("mail"), Some("Anna"), Some(true)));
        let refused = run("mail_refused_list", json!({}));
        let reasons: Vec<&str> = refused["refused"].as_array().unwrap().iter().rev().map(|r| r["reason"].as_str().unwrap()).collect();
        assert_eq!(reasons.len(), 4, "{reasons:?}");
        assert!(reasons[0].contains("nicht als echt") && reasons[1].contains("kein Konto") && reasons[2].contains("kein Board") && reasons[3].contains("automatische"), "{reasons:?}");
        {
            let s = state.lock().unwrap();
            let (taken, no) = if old { ("INBOX.Abgelegt", "INBOX.Abgewiesen") } else { ("Abgelegt", "Abgewiesen") };
            assert!(s.inbox.is_empty());
            assert_eq!(s.away.iter().map(|(u, f)| (*u, f.as_str())).collect::<Vec<_>>(), [(1, taken), (2, no), (3, no), (4, no), (5, no), (6, taken), (7, taken)]);
        }

        // For everybody: the note says who it was, and nobody is called.
        run("mail_address_set", json!({"board": board, "open": true}));
        put(8, letter(&address, "bert@anderswo.de", "mx.example.org; dmarc=pass header.from=anderswo.de", "8@x", "Subject: Kuchen\r\n", "Hallo @Anna"));
        put(9, letter(&address, "anna@verein.de", "mx.fremd.org; dmarc=pass", "9@x", "Subject: gefälscht\r\n", "x"));
        round(&core, &set, &mut done).unwrap();
        let b = run("board_get", json!({"board": board}));
        let cake = b["notes"].as_array().unwrap().iter().find(|n| n["title"] == "Kuchen").unwrap().clone();
        let cake = run("note_get", json!({"note": cake["id"]}));
        assert_eq!(cake["tags"], json!(["Mail"]));
        assert!(cake["body"].as_str().unwrap().ends_with("Von Jemand (bert@anderswo.de)"), "{}", cake["body"]);
        let forged = b["notes"].as_array().unwrap().iter().find(|n| n["title"] == "gefälscht").unwrap().clone();
        assert!(run("note_get", json!({"note": forged["id"]}))["body"].as_str().unwrap().ends_with("Absender nicht bestätigt"));
        let h = run("history", json!({"board": board}));
        assert!(h["changes"][0]["summary"].as_str().unwrap().ends_with("per Mail von Jemand (anna@verein.de), Absender nicht bestätigt"), "{}", h["changes"][0]);
        put(11, letter(&address, "bert@anderswo.de", "mx.example.org; dmarc=pass header.from=anderswo.de", "11@x", "Subject: Re: Kuchen\r\nReferences: <8@x>\r\n", "Mit Sahne"));
        round(&core, &set, &mut done).unwrap();
        let said = run("note_get", json!({"note": cake["id"]}))["comment_list"][0].clone();
        assert_eq!((said["account"].as_str(), said["account_kind"].as_str(), said["mine"].as_bool()), (Some("Jemand (bert@anderswo.de)"), Some("mail"), Some(false)));

        // A new address ends the old one.
        let fresh = run("mail_address_set", json!({"board": board, "renew": true}));
        assert_ne!(fresh["address"], address.as_str());
        put(10, letter(&address, "anna@verein.de", good, "10@x", "Subject: alt\r\n", "x"));
        round(&core, &set, &mut done).unwrap();
        assert_eq!(state.lock().unwrap().away.last().unwrap().1.rsplit('.').next(), Some("Abgewiesen"));
    }
}

#[test]
fn a_wrong_password_is_told() {
    let (mut set, _) = server(false);
    set.password = "falsch".into();
    let core = Core::in_memory().unwrap();
    assert!(round(&core, &set, &mut HashSet::new()).unwrap_err().to_string().contains("Name und Passwort"));
}
