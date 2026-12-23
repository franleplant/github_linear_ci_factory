//! Emails to whoever sent a ticket through a public form (PLAN-15), up to the mailbox.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::{Actor, Engine};
use serde_json::{Value, json};
use server::front::Front;
use server::mail::{self, Post};
use server::now;
use sim::world;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Sends what waits, and returns the new letters as address, subject and text.
fn letters(engine: &Engine, folder: &std::path::Path, seen: &mut BTreeSet<String>) -> Vec<(String, String, String)> {
    let post = Post::new(None, None, folder.to_str()).unwrap();
    while mail::work(engine, "r", &post).unwrap() {}
    let mut new = Vec::new();
    for f in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap()) {
        if seen.insert(f.file_name().into_string().unwrap()) {
            let v: Value = serde_json::from_slice(&std::fs::read(f.path()).unwrap()).unwrap();
            let part = |k: &str| v[k].as_str().unwrap().to_owned();
            new.push((part("to"), part("subject"), part("body")));
        }
    }
    new
}

#[test]
fn whoever_sent_a_ticket_gets_email_when_it_moves_or_is_answered() {
    let folder = std::env::temp_dir().join(format!("ticket-mail-{}", std::process::id()));
    let front = Front::new("http://localhost:8080", &[[7; 32]]).unwrap();
    let engine = app::engine(Arc::new(MemStore::default()), Files::memory()).with(front);
    let me = Actor::member(&world::found(&engine, "r").owner, "web");
    let nobody = Actor::nobody("web");
    let ask = |who: &Actor, op: &str, input: Value| {
        world::ask(&engine, "r", who, op, input, None, now()).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
    };
    let mut seen = BTreeSet::new();
    let mut new = || letters(&engine, &folder, &mut seen);

    let mut flow = ask(&me, "teams.workflow", json!({ "team": "core" }));
    flow["intake"] = json!({ "introduction": "Tell us", "form": true });
    ask(&me, "teams.set_workflow", flow);
    let send = |title: &str, secret: &str, email: Value| {
        let hash = sha256_hex(secret.as_bytes());
        let form = json!({ "team": "core", "title": title, "text": "Since today", "email": email, "code_hash": hash });
        ask(&nobody, "intake.submit", form);
        let all = ask(&me, "tickets.list", json!({ "team": "core" }));
        let one =
            all["items"].as_array().unwrap().iter().find(|t| t["title"].as_str().unwrap().starts_with(&title[..5]));
        one.unwrap()["id"].as_str().unwrap().to_owned()
    };
    let ann = send("Checkout hangs", "the secret", json!("ann@example.com"));
    let quiet = send("Other thing", "another secret", Value::Null);
    let own = ask(&me, "tickets.create", json!({ "team": "core", "title": "Ours", "unrelated": true }));
    assert_eq!(new(), [], "nothing happened to it yet");

    // It moved: one letter, to that person only.
    for t in [&ann, &quiet, &own["id"].as_str().unwrap().to_owned()] {
        ask(&me, "tickets.set_status", json!({ "ticket": t, "status": "in_progress" }));
    }
    let got = new();
    assert_eq!(got.len(), 1, "{got:?}");
    let (to, subject, body) = &got[0];
    assert_eq!(to, "ann@example.com");
    assert!(subject.ends_with("has news about: Checkout hangs"), "{subject}");
    assert!(body.contains("is being worked on") && !body.contains("the secret") && !body.contains(&ann), "{body}");
    assert_eq!(new(), [], "sent once");

    // The team answered, and what it wrote is in the letter but in no event.
    ask(&me, "intake.tell", json!({ "ticket": ann, "text": "Which browser do you use?" }));
    let got = new();
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].1.contains("answered: Checkout hangs") && got[0].2.starts_with("Which browser do you use?"));
    let events = ask(&me, "tickets.history", json!({ "ticket": ann })).to_string();
    assert!(events.contains("ticket.submitter_told") && !events.contains("Which browser"), "{events}");

    // Their own words are not sent back to them.
    ask(&nobody, "intake.add", json!({ "code": "the secret", "text": "Firefox" }));
    assert_eq!(new(), []);
    ask(&me, "tickets.finish", json!({ "ticket": ann, "anyway": "Fixed" }));
    let got = new();
    assert!(got.len() == 1 && got[0].2.contains("is done"), "{got:?}");
    std::fs::remove_dir_all(&folder).unwrap();
}
