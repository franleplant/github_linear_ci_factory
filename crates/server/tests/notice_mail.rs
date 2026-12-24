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
const DAY: u64 = 24 * 60 * MINUTE;

/// Carries out what waits at a moment, and returns the letters in the folder, oldest first.
fn letters(engine: &Engine, at: u64, folder: &Path) -> Vec<(String, String, String)> {
    let post = Post::new(None, None, folder.to_str()).unwrap();
    while world::follow(engine, "r", at).unwrap() {}
    for kind in engine.registry().timers.keys() {
        while engine.ring("r", kind, at).unwrap() {}
    }
    while mail::work_at(engine, "r", &post, &|| at).unwrap() {}
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    let read = |f: std::path::PathBuf| {
        let v: Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        let part = |k: &str| v[k].as_str().unwrap().to_owned();
        (part("to"), part("subject"), part("body"))
    };
    files.into_iter().map(read).collect()
}

struct Org {
    engine: Engine,
    folder: std::path::PathBuf,
    start: u64,
    boss: Actor,
    ana: Actor,
}
impl Org {
    /// With Ana, who has a mailbox.
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("notice-mail-{name}-{}", std::process::id()));
        let front = Front::new("https://plumbline.example", &[[7; 32]]).unwrap();
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory()).with(front);
        let start = now();
        let boss = Actor::member(&world::found(&engine, "r").owner, "web");
        let mut o = Org { engine, folder, start, ana: boss.clone(), boss };
        let added = o.ask(&o.boss, start, "access.add_member", json!({ "name": "Ana", "kind": "person" }));
        o.ana = Actor::member(added["id"].as_str().unwrap(), "web");
        let to = json!({ "place": "team:core", "to": { "member": o.ana.member }, "level": "read" });
        o.ask(&o.boss, start, "access.give", to);
        let account = json!({ "id": "ana", "emails": ["ana@example.com", "old@example.com"], "created": start });
        let account: Account = serde_json::from_value(account).unwrap();
        o.engine.system(ACCOUNTS, "test", start, move |tx| tx.put(&account).map(|()| Value::Null)).unwrap();
        let id = o.ana.member.clone();
        let join = move |tx: &mut kernel::Tx| {
            let m = tx.get::<Member>(&id)?.unwrap();
            tx.put(&Member { account: Some("ana".into()), ..m }).map(|()| Value::Null)
        };
        o.engine.system("r", "test", start, join).unwrap();
        o
    }
    fn ask(&self, who: &Actor, at: u64, op: &str, input: Value) -> Value {
        world::ask(&self.engine, "r", who, op, input, None, at).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
    }
    fn letters(&self, after: u64) -> Vec<(String, String, String)> {
        letters(&self.engine, self.start + after, &self.folder)
    }
}

/// CHAT-11: nothing calls them before then. It is in their inbox all the same.
#[test]
fn an_email_about_a_message_waits_until_its_reader_wants_to_be_disturbed() {
    let o = Org::new("quiet");
    let ways = json!({ "app": true, "browser": true, "email": true, "summary": false });
    let routes: Vec<Value> =
        ["request", "mention"].iter().map(|k| json!({ "kind": k, "source": "person", "routes": ways })).collect();
    o.ask(&o.ana, o.start, "inbox.choose", json!({ "routes": routes }));
    o.ask(&o.ana, o.start, "chat.set_quiet", json!({ "do_not_disturb_until": o.start + 8 * 60 * MINUTE }));
    let new = json!({ "name": "night-shift", "members": [o.ana.member] });
    let channel = o.ask(&o.boss, o.start, "chat.create_channel", new)["id"].as_str().unwrap().to_owned();
    let text = format!("@member:{} the door sticks", o.ana.member);
    o.ask(&o.boss, o.start, "chat.post", json!({ "conversation": format!("channel:{channel}"), "text": text }));

    assert_eq!(o.letters(30 * MINUTE), []);
    let at = o.start + 30 * MINUTE;
    let arrived = o.ask(&o.ana, at, "inbox.arrived", json!({}));
    assert!(!arrived.to_string().contains("mentioned"), "{arrived}");
    assert_eq!(o.ask(&o.ana, at, "inbox.count", json!({}))["open"], 1);
    // What does not have to wait is not held back with it.
    let t = json!({ "team": "core", "title": "Fix the door", "assignee": o.ana.member });
    o.ask(&o.boss, at, "tickets.create", t);
    assert_eq!(o.letters(30 * MINUTE), []);
    let got = o.letters(60 * MINUTE);
    assert!(got.len() == 1 && got[0].1 == "Fix the door" && !got[0].2.contains("mentioned"), "{got:?}");
    let got = o.letters(8 * 60 * MINUTE + 5 * MINUTE);
    assert!(got.len() == 2 && got[1].1 == "night-shift" && got[1].2.contains("mentioned"), "{got:?}");
    assert_eq!(o.letters(20 * 60 * MINUTE).len(), 2, "sent once");
    std::fs::remove_dir_all(&o.folder).unwrap();
}

#[test]
fn email_and_the_daily_summary_reach_the_mailbox_of_whoever_chose_them() {
    let o = Org::new("daily");
    let (start, boss, ana) = (o.start, &o.boss, &o.ana);
    let ways = json!({ "app": true, "browser": false, "email": true, "summary": true });
    let routes = json!([{ "kind": "request", "source": "person", "routes": ways }]);
    o.ask(ana, start, "inbox.choose", json!({ "routes": routes }));
    let give = |title: &str| {
        let t = json!({ "team": "core", "title": title, "assignee": ana.member, "unrelated": true });
        o.ask(boss, start, "tickets.create", t)["id"].as_str().unwrap().to_owned()
    };
    let (door, lamp, gone) = (give("The door sticks"), give("The lamp flickers"), give("Not hers after all"));

    assert_eq!(o.letters(0), [], "a moment is left for more to happen");
    o.ask(boss, start, "tickets.update", json!({ "ticket": gone, "assignee": boss.member }));
    let got = o.letters(30 * MINUTE);
    assert_eq!(got.len(), 1, "{got:?}");
    let (to, subject, body) = &got[0];
    assert_eq!(to, "ana@example.com");
    assert_eq!(subject, "The lamp flickers and 1 more");
    for t in [&door, &lamp] {
        assert!(body.contains(&format!("https://plumbline.example/r/at/ticket:{t}")), "{body}");
    }
    assert!(!body.contains("Not hers") && body.contains("https://plumbline.example/r/inbox/settings"), "{body}");

    // The summary comes once, a day later at the most.
    let got = o.letters(25 * 60 * MINUTE);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got[1].1 == "Your day in r" && got[1].2.contains("The door sticks"), "{got:?}");
    assert_eq!(o.letters(47 * 60 * MINUTE).len(), 2, "sent once");
    std::fs::remove_dir_all(&o.folder).unwrap();
}

/// NAV-13: the screen that tells what happened without them, as a letter.
#[test]
fn what_happened_without_someone_reaches_their_mailbox_every_day_or_every_monday() {
    let o = Org::new("away");
    let choose = |at: u64, weekly: bool, away: bool| {
        let summary = json!({ "hour": 8, "zone": "UTC", "weekly": weekly, "away": away });
        o.ask(&o.ana, o.start + at, "inbox.choose", json!({ "summary": summary }))
    };
    let ways = json!({ "app": true, "browser": false, "email": false, "summary": false });
    let routes = json!([{ "kind": "request", "source": "person", "routes": ways }]);
    o.ask(&o.ana, o.start, "inbox.choose", json!({ "routes": routes }));
    let next = choose(0, false, true)["next_summary"].as_u64().unwrap();
    assert!(next > o.start && next <= o.start + DAY, "it comes although nothing waits for it");
    assert_eq!(o.letters(DAY), [], "nothing happened");

    let t = json!({ "team": "core", "title": "Ask Ana\nabout it", "assignee": o.ana.member });
    let t = o.ask(&o.boss, o.start + DAY, "tickets.create", t)["id"].as_str().unwrap().to_owned();
    let got = o.letters(2 * DAY);
    assert_eq!(got.len(), 1, "{got:?}");
    let (to, subject, body) = &got[0];
    assert_eq!((to.as_str(), subject.as_str()), ("ana@example.com", "Your day in r"));
    assert!(body.starts_with("Waits for you now\n- Ask Ana about it: "), "{body}");
    assert!(body.contains(&format!("https://plumbline.example/r/at/ticket:{t}")), "{body}");
    assert!(body.contains("https://plumbline.example/r/home/away") && !body.contains("What reached you"), "{body}");
    assert_eq!(o.letters(3 * DAY).len(), 2, "and the next day again");

    // Every Monday: 1970 began on a Thursday, so Mondays are 4 days after its weeks begin.
    let next = choose(3 * DAY, true, true)["next_summary"].as_u64().unwrap();
    assert_eq!((next / DAY % 7, next % DAY), (4, 8 * 60 * MINUTE));
    assert_eq!(o.letters(next - 1 - o.start).len(), 2);
    let got = o.letters(next - o.start);
    assert!(got.len() == 3 && got[2].1 == "Your week in r", "{got:?}");
    let after = next - o.start + 7 * DAY;
    assert_eq!((o.letters(after - 1).len(), o.letters(after).len()), (3, 4));

    assert!(choose(after, true, false)["next_summary"].is_null());
    assert_eq!(o.letters(after + 8 * DAY).len(), 4, "they no longer want it");
    std::fs::remove_dir_all(&o.folder).unwrap();
}
