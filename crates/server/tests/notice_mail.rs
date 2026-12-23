//! What someone chose to get by email and in the daily summary (NAV-4), up to the mailbox.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use access::account::model::Account;
use files::store::Files;
use kernel::op::ACCOUNTS;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Member};
use serde_json::{Value, json};
use server::front::Front;
use server::mail::{self, Post};
use server::now;
use sim::world;
use std::path::Path;
use std::sync::Arc;

const MINUTE: u64 = 60_000;

/// Carries out what waits at a moment, and returns the letters in the folder, oldest first.
fn letters(engine: &Engine, at: u64, folder: &Path) -> Vec<(String, String, String)> {
    let post = Post::new(None, None, folder.to_str()).unwrap();
    while inbox::sort::work(engine, "r", at).unwrap() {}
    for kind in engine.registry().timers.keys() {
        while engine.ring("r", kind, at).unwrap() {}
    }
    while mail::work(engine, "r", &post).unwrap() {}
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    let read = |f: std::path::PathBuf| {
        let v: Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        let part = |k: &str| v[k].as_str().unwrap().to_owned();
        (part("to"), part("subject"), part("body"))
    };
    files.into_iter().map(read).collect()
}

#[test]
fn email_and_the_daily_summary_reach_the_mailbox_of_whoever_chose_them() {
    let folder = std::env::temp_dir().join(format!("notice-mail-{}", std::process::id()));
    let front = Front::new("https://plumbline.example", &[[7; 32]]).unwrap();
    let engine = app::engine(Arc::new(MemStore::default()), Files::memory()).with(front);
    // Two days ago, so that what waits has its time by the clock that the server sends by.
    let start = now() - 48 * 60 * MINUTE;
    let boss = Actor::member(&world::found(&engine, "r").owner, "web");
    let ask = |who: &Actor, at: u64, op: &str, input: Value| {
        world::ask(&engine, "r", who, op, input, None, at).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
    };
    let added = ask(&boss, start, "access.add_member", json!({ "name": "Ana", "kind": "person" }));
    let ana = Actor::member(added["id"].as_str().unwrap(), "web");
    let to = json!({ "place": "team:core", "to": { "member": ana.member }, "level": "read" });
    ask(&boss, start, "access.give", to);
    let account = json!({ "id": "ana", "emails": ["ana@example.com", "old@example.com"], "created": start });
    let account: Account = serde_json::from_value(account).unwrap();
    engine.system(ACCOUNTS, "test", start, move |tx| tx.put(&account).map(|()| Value::Null)).unwrap();
    let id = ana.member.clone();
    let join = move |tx: &mut kernel::Tx| {
        let m = tx.get::<Member>(&id)?.unwrap();
        tx.put(&Member { account: Some("ana".into()), ..m }).map(|()| Value::Null)
    };
    engine.system("r", "test", start, join).unwrap();

    let ways = json!({ "app": true, "browser": false, "email": true, "summary": true });
    let routes = json!([{ "kind": "request", "source": "person", "routes": ways }]);
    ask(&ana, start, "inbox.choose", json!({ "routes": routes }));
    let give = |title: &str| {
        let t = json!({ "team": "core", "title": title, "assignee": ana.member, "unrelated": true });
        ask(&boss, start, "tickets.create", t)["id"].as_str().unwrap().to_owned()
    };
    let (door, lamp, gone) = (give("The door sticks"), give("The lamp flickers"), give("Not hers after all"));

    assert_eq!(letters(&engine, start, &folder), [], "a moment is left for more to happen");
    ask(&boss, start, "tickets.update", json!({ "ticket": gone, "assignee": boss.member }));
    let got = letters(&engine, start + 30 * MINUTE, &folder);
    assert_eq!(got.len(), 1, "{got:?}");
    let (to, subject, body) = &got[0];
    assert_eq!(to, "ana@example.com");
    assert_eq!(subject, "The lamp flickers and 1 more");
    for t in [&door, &lamp] {
        assert!(body.contains(&format!("https://plumbline.example/r/at/ticket:{t}")), "{body}");
    }
    assert!(!body.contains("Not hers") && body.contains("https://plumbline.example/r/inbox/settings"), "{body}");

    // The summary comes once, a day later at the most.
    let got = letters(&engine, start + 25 * 60 * MINUTE, &folder);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got[1].1 == "Your day in r" && got[1].2.contains("The door sticks"), "{got:?}");
    assert_eq!(letters(&engine, start + 47 * 60 * MINUTE, &folder).len(), 2, "sent once");
    std::fs::remove_dir_all(&folder).unwrap();
}
