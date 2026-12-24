//! Legal holds (ADM-14): nothing under one is lost whatever people do and however long it takes,
//! nothing else is kept, and nobody but an owner learns of it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods, clippy::disallowed_types)]

use files::store::Files;
use kernel::hold::{Hold, Kept};
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::world;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

const DAY: u64 = 24 * 3_600_000;

struct Org {
    engine: Engine,
    owner: Actor,
    /// An administrator, and two members.
    others: Vec<Actor>,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let person = |id: &str| Actor { in_person: true, ..Actor::member(id, "web") };
        let owner = person(&world::found(&engine, "r").owner);
        let mut o = Org { engine, owner, others: vec![], now: Cell::new(10) };
        for (name, role) in [("Root", "admin"), ("Ada", "member"), ("Ben", "member")] {
            let m = o.ok(&o.owner, "access.add_member", json!({ "name": name, "kind": "person", "role": role }));
            o.others.push(person(m["id"].as_str().unwrap()));
        }
        o
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        self.now.set(self.now.get() + 1);
        let now = self.now.get();
        world::ask(&self.engine, "r", who, op, input, Some(format!("{now}")), now).map(|r| r.output)
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.ask(who, op, input.clone()).unwrap_or_else(|f| panic!("{op} {input}: {f:?}"))
    }
    fn wait(&self, time: u64) {
        self.now.set(self.now.get() + time);
        while world::follow(&self.engine, "r", self.now.get()).unwrap() {}
        for kind in self.engine.registry().timers.keys() {
            while self.engine.ring("r", kind, self.now.get()).unwrap() {}
        }
        while world::follow(&self.engine, "r", self.now.get()).unwrap() {}
    }
    fn hold(&self, on: Value) -> Hold {
        serde_json::from_value(self.ok(&self.owner, "holds.begin", json!({ "on": on, "reason": "Case 12" }))).unwrap()
    }
    fn kept(&self) -> Vec<Kept> {
        let read = |v: &kernel::View| Ok(v.list::<Kept>(&(), None, usize::MAX)?.items);
        self.engine.look("r", self.owner.clone(), self.now.get(), read).unwrap().0
    }
    /// What messages said that are kept, also in what is kept of how they were before an edit.
    fn texts(&self) -> BTreeSet<String> {
        self.kept().iter().filter_map(|k| k.content["text"].as_str().map(str::to_owned)).collect()
    }
}

#[test]
fn only_owners_in_person_look_after_holds_and_nobody_else_hears_of_them() {
    let o = Org::new();
    let [root, ada, ben] = &o.others[..] else { panic!() };
    let on = json!({ "member": ada.member });
    let begin = json!({ "on": on, "reason": "Case 12" });
    let program = Actor { in_person: false, ..o.owner.clone() };
    for who in [root, ada, ben, &program, &Actor::nobody("web")] {
        assert!(o.ask(who, "holds.begin", begin.clone()).is_err());
    }
    for bad in [
        json!({ "on": on, "reason": " " }),
        json!({ "on": { "member": "x" }, "reason": "a" }),
        json!({ "on": on, "reason": "a", "days": 0 }),
    ] {
        assert!(o.ask(&o.owner, "holds.begin", bad).is_err());
    }
    let h = o.hold(on.clone());
    assert!(o.ask(&o.owner, "holds.begin", begin).is_err(), "the same again");
    for who in [root, ada, ben, &Actor::nobody("web")] {
        assert!(o.ask(who, "holds.list", json!({})).is_err());
        for op in ["holds.confirm", "holds.end"] {
            assert!(o.ask(who, op, json!({ "hold": h.id, "reason": "a" })).is_err());
        }
        // Nor from what happened.
        let events = o.engine.look("r", who.clone(), o.now.get(), |v| v.events(0, 10_000)).unwrap().0.0;
        assert!(events.iter().all(|e| !e.event.kind.starts_with("hold.")));
    }
    assert!(o.ask(&program, "holds.end", json!({ "hold": h.id, "reason": "a" })).is_err());

    // Nothing can be erased while it stands.
    let name = json!({ "name": o.ok(&o.owner, "access.organization", json!({}))["name"] });
    let refused = o.ask(&o.owner, "access.delete_organization", name).unwrap_err();
    assert!(format!("{refused:?}").contains("legal hold"), "{refused:?}");
}

#[test]
fn an_owner_is_asked_from_time_to_time_and_ending_it_erases_what_it_kept() {
    let o = Org::new();
    let ada = &o.others[1];
    let h = o.hold(json!({ "member": ada.member }));
    let c = o.ok(ada, "chat.create_channel", json!({ "name": "all", "private": false }));
    let on = format!("channel:{}", c["id"].as_str().unwrap());
    let m = o.ok(ada, "chat.post", json!({ "conversation": on, "text": "Burn the papers" }));
    o.ok(ada, "chat.delete", json!({ "message": m["message"]["id"] }));
    assert_eq!(o.texts(), ["Burn the papers".to_owned()].into());

    let waits = |who: &Actor| o.ok(who, "home.count", json!({})).to_string();
    let quiet = (waits(&o.owner), waits(ada));
    o.wait(90 * DAY);
    assert_eq!(o.ok(&o.owner, "holds.list", json!({}))["holds"][0]["due"], true);
    assert_ne!(waits(&o.owner), quiet.0);
    assert_eq!(waits(ada), quiet.1);
    o.ok(&o.owner, "holds.confirm", json!({ "hold": h.id, "reason": "It goes on" }));
    o.wait(1);
    assert_eq!(waits(&o.owner), quiet.0);
    assert_eq!(o.ok(&o.owner, "holds.list", json!({}))["holds"][0]["due"], false);
    // Whoever does not answer loses nothing.
    o.wait(400 * DAY);
    assert_eq!(o.texts().len(), 1);

    o.ok(&o.owner, "holds.end", json!({ "hold": h.id, "reason": "It is settled" }));
    o.wait(1);
    assert!(o.kept().is_empty());
    let left = &o.ok(&o.owner, "holds.list", json!({}))["holds"][0];
    assert_eq!((&left["ended"]["reason"], &left["kept"]), (&json!("It is settled"), &json!(0)));
    let m = o.ok(ada, "chat.post", json!({ "conversation": on, "text": "Gone" }));
    o.ok(ada, "chat.delete", json!({ "message": m["message"]["id"] }));
    assert!(o.kept().is_empty());
}

/// Two people write, change and delete in two channels while time passes and removes what is old. One
/// of the people, or one of the channels, is under a hold.
#[test]
fn whatever_people_do_nothing_under_a_hold_is_lost_and_nothing_else_is_kept() {
    let seeds = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
    let mut all = 0;
    for seed in 0..seeds {
        let mut rng = Rng(seed);
        let o = Org::new();
        let people = [&o.others[1], &o.others[2]];
        o.ok(&o.owner, "chat.set_retention", json!({ "public": 5 }));
        let channels = ["one", "two"].map(|name| {
            let c = o.ok(people[0], "chat.create_channel", json!({ "name": name, "private": false }));
            o.ok(people[1], "chat.join_channel", json!({ "channel": c["id"] }));
            format!("channel:{}", c["id"].as_str().unwrap())
        });
        let by_person = rng.one_in(2);
        o.hold(if by_person { json!({ "member": people[0].member }) } else { json!({ "place": channels[0] }) });
        // Every text that was ever there, whether it is under the hold, and the message.
        let mut said: Vec<(String, bool)> = Vec::new();
        let mut there: Vec<(String, usize, bool)> = Vec::new();
        for step in 0..60 {
            let text = format!("text {step}");
            match rng.below(6) {
                0..=2 => {
                    let (who, at) = (rng.below(2), rng.below(2));
                    let held = if by_person { who == 0 } else { at == 0 };
                    let m = o.ok(people[who], "chat.post", json!({ "conversation": channels[at], "text": text }));
                    there.push((m["message"]["id"].as_str().unwrap().into(), who, held));
                    said.push((text, held));
                }
                3 if !there.is_empty() => {
                    let (id, who, held) = there[rng.below(there.len())].clone();
                    if o.ask(people[who], "chat.edit", json!({ "message": id, "text": text })).is_ok() {
                        said.push((text, held));
                    }
                }
                4 if !there.is_empty() => {
                    let (id, who, _) = there.remove(rng.below(there.len()));
                    let _ = o.ask(people[who], "chat.delete", json!({ "message": id }));
                }
                _ => o.wait(DAY),
            }
        }
        // By now all of it is past its time.
        o.wait(10 * DAY);
        o.wait(DAY);
        let (kept, whole) = (o.texts(), serde_json::to_string(&o.kept()).unwrap());
        for (text, held) in &said {
            let is_there = whole.contains(&format!("{text}\""));
            assert_eq!(is_there, *held, "seed {seed}, by person {by_person}: {text}, kept {kept:?}");
        }
        for c in &channels {
            let read = o.ok(&o.owner, "chat.read", json!({ "conversation": c }));
            assert!(!read.to_string().contains("text "), "to everyone it is gone: {read}");
        }
        all += said.len();
    }
    println!("{seeds} histories, {all} texts");
}
