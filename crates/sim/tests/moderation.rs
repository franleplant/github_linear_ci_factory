//! Order in public places (ADM-13): who can take part after any sequence of decisions, what is left
//! to read of what was hidden, and that outsiders cannot flood a place.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods, clippy::disallowed_types)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, Member, MemberKind, Role};
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::world::{self, Pushing};
use std::cell::Cell;
use std::sync::Arc;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;

struct Org {
    engine: Engine,
    boss: Actor,
    /// Manages the repository, and not the organization.
    ada: Actor,
    /// Two people from elsewhere, who only see what is public.
    outsiders: [Actor; 2],
    /// A guest who may write in the repository.
    guest: Actor,
    repo: String,
    now: Cell<u64>,
}
impl Org {
    /// A public repository with two pull requests.
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let person = |id: &str| Actor { in_person: true, ..Actor::member(id, "web") };
        let mut o = Org {
            ada: boss.clone(),
            guest: boss.clone(),
            outsiders: [person("mallory"), person("eve")],
            repo: String::new(),
            now: Cell::new(10),
            boss,
            engine,
        };
        for a in &o.outsiders {
            let m = Member::new(a.member.clone(), a.member.clone(), MemberKind::Person, Role::Outsider);
            let add = move |tx: &mut kernel::Tx| tx.put(&m).map(|()| Value::Null);
            o.engine.system("r", "sim.outsider", 10, add).unwrap();
        }
        let add = |input| o.ok(&o.boss, "access.add_member", input)["id"].as_str().unwrap().to_owned();
        let ada = add(json!({ "name": "Ada", "kind": "person", "role": "member" }));
        let guest = add(json!({ "name": "Gil", "kind": "person", "role": "guest" }));
        (o.ada, o.guest) = (person(&ada), person(&guest));
        let made = o.ok(&o.ada, "code.create", json!({ "name": "site", "visibility": "public" }));
        o.repo = made["id"].as_str().unwrap().to_owned();
        let subject = json!({ "member": guest });
        o.ok(&o.ada, "access.give", json!({ "place": o.place(), "to": subject, "level": "read" }));
        let push = |branch: &str, parents: &[objects::Oid], text: &str| {
            let files_in = [("a", text)];
            let p = Pushing { repo: &o.repo, branch, from: None, parents, files: &files_in };
            world::push(&o.engine, &files, "r", &o.ada, &p, o.now.get()).unwrap()
        };
        let base = push("main", &[], "1");
        for (branch, text) in [("one", "2"), ("two", "3")] {
            push(branch, &[base], text);
            o.ok(
                &o.ada,
                "pulls.create",
                json!({ "repo": "site", "branch": branch, "title": branch, "description": "Another number." }),
            );
        }
        o
    }
    fn place(&self) -> String {
        format!("repo:{}", self.repo)
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        self.now.set(self.now.get() + 1);
        let now = self.now.get();
        world::ask(&self.engine, "r", who, op, input, Some(format!("{now}")), now).map(|r| r.output)
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.ask(who, op, input.clone()).unwrap_or_else(|f| panic!("{op} {input}: {f:?}"))
    }
    fn no(&self, who: &Actor, op: &str, input: Value) -> String {
        match self.ask(who, op, input.clone()) {
            Err(Fault::Refused(r)) => r.message,
            other => panic!("{op} {input}: {other:?}"),
        }
    }
    fn say(&self, who: &Actor, pull: u64, text: &str) -> Result<String, Fault> {
        let sent = self.ask(who, "chat.post", json!({ "conversation": format!("pull:{pull}"), "text": text }))?;
        Ok(sent["message"]["id"].as_str().unwrap().to_owned())
    }
    fn wait(&self, time: u64) {
        self.now.set(self.now.get() + time);
        for kind in self.engine.registry().timers.keys() {
            while self.engine.ring("r", kind, self.now.get()).unwrap() {}
        }
        while world::follow(&self.engine, "r", self.now.get()).unwrap() {}
    }
}

/// What was decided last, and until when. The product is compared with this after each step.
#[derive(Clone, Debug, Default)]
struct Model {
    /// For each outsider, in the repository and in the whole organization.
    blocked: [[Option<u64>; 2]; 2],
    limited: Option<(u64, bool)>,
    locked: [bool; 2],
}

#[test]
fn only_those_who_may_take_part_can_after_any_decisions() {
    let seeds = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    for seed in 0..seeds {
        let (o, mut rng, mut m) = (Org::new(), Rng(seed), Model::default());
        for step in 0..60 {
            let (one, at) = (rng.below(2), rng.below(2));
            let place = if at == 0 { o.place() } else { "org".into() };
            let whom = &o.outsiders[one].member;
            let on = format!("pull:{}", at + 1);
            match rng.below(8) {
                0 | 1 => {
                    let days = rng.below(3) as u64;
                    let input =
                        json!({ "place": place, "whom": whom, "days": (days > 0).then_some(days), "reason": "Spam" });
                    o.ok(&o.boss, "moderation.block", input);
                    m.blocked[one][at] = Some(if days > 0 { o.now.get() + days * DAY } else { u64::MAX });
                }
                2 if m.blocked[one][at].is_some() => {
                    o.ok(&o.boss, "moderation.unblock", json!({ "place": place, "whom": whom }));
                    m.blocked[one][at] = None;
                }
                3 => {
                    let (hours, only) = (1 + rng.below(40) as u64, rng.below(2) == 1);
                    let input =
                        json!({ "place": o.place(), "hours": hours, "only_members": only, "reason": "A crowd" });
                    o.ok(&o.ada, "moderation.limit", input);
                    m.limited = Some((o.now.get() + hours * HOUR, only));
                }
                4 if m.limited.is_some() => {
                    o.ok(&o.ada, "moderation.end_limit", json!({ "place": o.place() }));
                    m.limited = None;
                }
                5 if m.locked[at] => {
                    o.ok(&o.ada, "moderation.unlock", json!({ "on": on }));
                    m.locked[at] = false;
                }
                5 => {
                    o.ok(&o.ada, "moderation.lock", json!({ "on": on, "reason": "Settled" }));
                    m.locked[at] = true;
                }
                // Long enough that nobody is held back for being fast.
                _ => o.wait(HOUR * (1 + rng.below(30) as u64)),
            }
            let now = o.now.get();
            for b in m.blocked.as_flattened_mut() {
                *b = b.filter(|until| *until > now);
            }
            m.limited = m.limited.filter(|(until, _)| *until > now);
            for (i, who) in o.outsiders.iter().enumerate() {
                let blocked = m.blocked[i].iter().any(Option::is_some);
                for pull in 0..2 {
                    let may = !blocked && m.limited.is_none() && !m.locked[pull];
                    let said = o.say(who, pull as u64 + 1, "Hello");
                    assert_eq!(said.is_ok(), may, "seed {seed}, step {step}: {i} on {pull} with {m:?}: {said:?}");
                }
                // Nobody loses what everyone can read.
                o.ok(who, "pulls.get", json!({ "pull": 1 }));
            }
            for pull in 0..2 {
                let may = m.limited.is_none_or(|(_, only)| !only) && !m.locked[pull];
                let said = o.say(&o.guest, pull as u64 + 1, "Hi");
                assert_eq!(said.is_ok(), may, "seed {seed}, step {step}: the guest on {pull} with {m:?}: {said:?}");
                o.say(&o.ada, pull as u64 + 1, "Going on").unwrap();
            }
            o.wait(HOUR);
        }
    }
}

/// Hidden words reach nobody but whoever wrote them and those who manage the place, in any answer.
#[test]
fn what_was_hidden_is_read_by_nobody_else() {
    let o = Org::new();
    let [mallory, eve] = &o.outsiders;
    let id = o.say(mallory, 1, "Buy cheap gold").unwrap();
    let on = format!("message:{id}");
    let sees = |who: &Actor| {
        let read = o.ok(who, "chat.read", json!({ "conversation": "pull:1" })).to_string();
        let found = o.ok(who, "search.find", json!({ "text": "gold" }));
        (read.contains("cheap gold"), found.to_string().contains("cheap gold"))
    };
    while world::follow(&o.engine, "r", o.now.get()).unwrap() {}
    while find::follow::work(&o.engine, "r", o.now.get()).unwrap() {}
    assert_eq!(sees(eve), (true, true));
    o.no(eve, "moderation.hide", json!({ "on": on, "why": "spam" }));
    o.ok(eve, "moderation.report", json!({ "on": on, "why": "spam", "text": "An advertisement" }));
    assert_eq!(o.ok(eve, "moderation.report", json!({ "on": on, "why": "spam" }))["reports"], 1, "only one of each");
    assert_eq!(o.ok(&Actor::nobody("web"), "moderation.report", json!({ "on": on, "why": "abuse" }))["reports"], 2);
    // Those who manage it are told, and whoever wrote it is not.
    o.wait(1);
    let inbox = |who: &Actor| o.ok(who, "inbox.list", json!({})).to_string().contains("should not be here");
    assert!(inbox(&o.ada) && !inbox(mallory));
    o.no(mallory, "moderation.reports", json!({ "place": o.place() }));
    let reports = o.ok(&o.ada, "moderation.reports", json!({ "place": o.place() }));
    assert_eq!(reports["items"].as_array().unwrap().len(), 2);

    // Whoever has the page open asks for what changed since, and gets it hidden.
    let changes = |after: u64| o.ok(eve, "chat.changes", json!({ "conversation": "pull:1", "after": after }));
    let at = changes(0)["at"].as_u64().unwrap();
    o.ok(&o.ada, "moderation.hide", json!({ "on": on, "why": "spam" }));
    let now = changes(at);
    assert!(now["messages"].as_array().unwrap().len() == 1 && !now.to_string().contains("cheap gold"), "{now}");
    o.ok(&o.ada, "moderation.settle", json!({ "report": reports["items"][0]["id"], "acted": true }));
    o.wait(1);
    while world::follow(&o.engine, "r", o.now.get()).unwrap() {}
    while find::follow::work(&o.engine, "r", o.now.get()).unwrap() {}
    assert_eq!(sees(eve), (false, false));
    assert!(!sees(&Actor::nobody("web")).0);
    assert!(sees(mallory).0 && sees(&o.ada).0, "it was not deleted");
    assert!(!inbox(&o.ada), "one answer settles all reports about it");

    o.ok(&o.ada, "moderation.hide", json!({ "on": "pull:2", "why": "off_topic" }));
    let title = |who: &Actor| o.ok(who, "pulls.get", json!({ "pull": 2 }))["pull"]["title"].clone();
    assert_eq!((title(eve), title(&o.boss)), (json!("Hidden pull request"), json!("two")));
    o.ok(&o.ada, "moderation.show", json!({ "on": "pull:2" }));
    assert_eq!(title(eve), "two");
}

/// Nobody shuts out those who manage the same place, and what was decided holds for agents too.
#[test]
fn who_can_block_and_whom() {
    let o = Org::new();
    let block = |who: &str| json!({ "place": o.place(), "whom": who, "reason": "No more" });
    assert!(o.no(&o.ada, "moderation.block", block(&o.boss.member)).contains("manage this place too"));
    o.no(&o.outsiders[0], "moderation.block", block("eve"));
    let whole = json!({ "whom": "eve", "reason": "No more" });
    o.no(&o.ada, "moderation.block", whole);
    let bot = json!({ "name": "Bot", "kind": "agent", "sponsor": { "member": o.guest.member } });
    let bot = Actor::member(o.ok(&o.boss, "access.add_member", bot)["id"].as_str().unwrap(), "mcp");
    let subject = json!({ "member": bot.member });
    o.ok(&o.ada, "access.give", json!({ "place": o.place(), "to": subject, "level": "read" }));
    o.say(&bot, 1, "Working").unwrap();
    o.ok(&o.ada, "moderation.block", block(&o.guest.member));
    o.say(&bot, 1, "Still working").unwrap_err();
    o.say(&o.guest, 1, "But").unwrap_err();
}

/// Someone from outside who writes without end is stopped soon, a crowd of them later, and members
/// never by them.
#[test]
fn outsiders_are_held_back_before_members() {
    let o = Org::new();
    let sent = |who: &Actor| (0..200).filter(|_| o.say(who, 1, "More").is_ok()).count();
    let first = sent(&o.outsiders[0]);
    assert!((30..=61).contains(&first), "{first}");
    assert!(o.say(&o.outsiders[1], 1, "Hello").is_ok(), "one does not use up what others have");
    assert_eq!(sent(&o.guest), 200);
    o.wait(HOUR);
    assert!(o.say(&o.outsiders[0], 1, "Sorry").is_ok());
}
