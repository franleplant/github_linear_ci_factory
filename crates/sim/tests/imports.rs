//! Bringing in tickets from another service (ADM-4, ADM-6): that all of it arrives as it was there,
//! once, however often the server stops, and that repeating it never undoes what people did here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use ::access::account::model::Address;
use files::store::Files;
use kernel::store::{MemStore, Store};
use kernel::*;
use serde_json::{Value, json};
use sim::faults::FaultyStore;
use sim::rng::Rng;
use sim::world;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[path = "imports/in_step.rs"]
mod in_step;
#[path = "imports/services.rs"]
mod services;
#[path = "imports/slack.rs"]
mod slack;

struct Org {
    engine: Engine,
    boss: Actor,
    now: Cell<u64>,
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("a text, not {v}")).into()
}
fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("a list, not {v}"))
}
impl Org {
    fn on(store: Arc<dyn Store>) -> Self {
        Org::with(app::engine(store, Files::memory()))
    }
    fn with(engine: Engine) -> Self {
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        // Later than anything that is imported.
        Org { engine, boss, now: Cell::new(1_800_000_000_000) }
    }
    fn new() -> Self {
        Org::on(Arc::new(MemStore::default()))
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        self.now.set(self.now.get() + 1);
        let key = format!("{}", self.now.get());
        match world::insist(&self.engine, "r", who, op, input, &key, self.now.get()) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.ask(&self.boss, op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn no(&self, op: &str, input: Value) -> String {
        self.ask(&self.boss, op, input).expect_err(op).message
    }
    fn upload(&self, issues: &[Value]) -> String {
        use base64::Engine as _;
        let all: Vec<String> = issues.iter().map(Value::to_string).collect();
        let base64 = base64::engine::general_purpose::STANDARD.encode(all.join("\n"));
        text(&self.ok("files.put", json!({ "name": "issues.jsonl", "base64": base64 }))["id"])
    }
    /// One worker does one thing. A server that lost its answer leaves the work for later.
    fn work(&self) -> bool {
        let reading =
            ["imports: reading", "imports: files", "imports: writing", "imports: accepting", "imports: sending"];
        reading.iter().any(|w| match self.engine.registry().workers[w](&self.engine, "r", self.now.get()) {
            Ok(did) => did,
            Err(Fault::Store(_)) => true,
            Err(e) => panic!("{w}: {e:?}"),
        })
    }
    fn settle(&self) {
        // What a server that stopped had taken is free again after a while, for the next one.
        for _ in 0..1000 {
            let mut did = false;
            while self.work() {
                did = true;
                self.now.set(self.now.get() + 1000);
            }
            self.now.set(self.now.get() + 600_000);
            if !did {
                return;
            }
        }
        panic!("it never comes to an end");
    }
    fn read(&self, issues: &[Value]) -> Value {
        let file = self.upload(issues);
        let i = self.ok("imports.start", json!({ "from": "beads", "team": "core", "file": file }));
        self.settle();
        self.ok("imports.get", json!({ "import": i["id"] }))
    }
    fn write(&self, import: &Value) -> Value {
        self.ok("imports.begin", json!({ "import": import }));
        self.settle();
        let i = self.ok("imports.get", json!({ "import": import }));
        assert_eq!(i["state"], "done", "{i}");
        i
    }
    fn again(&self, import: &Value, issues: &[Value]) -> Value {
        let file = self.upload(issues);
        self.ok("imports.repeat", json!({ "import": import, "file": file }));
        self.settle();
        self.write(import)
    }
    fn missed(&self, import: &Value) -> Vec<Value> {
        list(&self.ok("imports.missed", json!({ "import": import }))["items"]).clone()
    }
    /// Every ticket of the team by the title it has, closed ones too.
    fn tickets(&self) -> BTreeMap<String, Value> {
        let look = |v: &View| {
            v.as_system("a test looks at everything", |v| {
                let all = v.list::<tickets::model::Ticket>(&(), None, usize::MAX)?.items;
                Ok(all.into_iter().map(|t| (t.title.clone(), json!(t))).collect::<Vec<_>>())
            })
        };
        loop {
            match self.engine.look("r", Actor::nobody("system"), self.now.get(), look) {
                Ok((all, _)) => {
                    let n = all.len();
                    let titles: Vec<String> = all.iter().map(|t| t.0.clone()).collect();
                    let all: BTreeMap<_, _> = all.into_iter().collect();
                    assert_eq!(all.len(), n, "a ticket arrived twice: {titles:?}");
                    return all;
                }
                Err(Fault::Store(_)) => {}
                Err(e) => panic!("{e:?}"),
            }
        }
    }
    fn system(&self, realm: &str, f: fn(&mut Tx) -> Result<Value, Fault>) {
        self.engine.system(realm, "test", self.now.get(), f).unwrap();
    }
}
fn issue(id: &str, title: &str, more: Value) -> Value {
    let mut i = json!({
        "id": id, "title": title, "status": "open", "priority": 2, "issue_type": "task",
        "created_at": "2026-01-02T03:04:05Z", "created_by": "ada", "updated_at": "2026-01-03T03:04:05Z",
    });
    i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    i
}
fn needs(id: &str, on: &str, kind: &str) -> Value {
    json!({ "issue_id": id, "depends_on_id": on, "type": kind, "created_at": "2026-01-02T03:04:05Z" })
}
const JANUARY_2: u64 = 1_767_323_045_000;

fn shop() -> Vec<Value> {
    vec![
        issue(
            "bd-1",
            "Pay by card",
            json!({
                "description": "Like bd-2, but not bd-22.", "design": "Ask the bank.",
                "acceptance_criteria": "- [ ] Paid\n- [ ] Receipt as in bd-2", "priority": 0, "issue_type": "feature",
                "assignee": "ben@shop.example", "status": "in_progress", "labels": ["money"], "estimated_minutes": 90,
                "due_at": "2026-03-04T00:00:00Z",
                "dependencies": [
                    needs("bd-1", "bd-2", "blocks"), needs("bd-1", "bd-4", "discovered-from"),
                    needs("bd-1", "external:bank:api", "blocks"), needs("bd-1", "bd-404", "blocks"),
                ],
                "comments": [{ "id": 7, "issue_id": "bd-1", "author": "cleo", "text": "See bd-4.", "created_at": "2026-01-05T00:00:00Z" }],
            }),
        ),
        issue("bd-2", "Send receipts", json!({ "dependencies": [needs("bd-2", "bd-3", "parent-child")] })),
        issue("bd-3", "Sell things", json!({ "issue_type": "epic", "status": "deferred" })),
        issue(
            "bd-4",
            "Open the shop",
            json!({ "status": "closed", "closed_at": "2026-01-10T00:00:00Z", "close_reason": "It is open" }),
        ),
        issue(
            "bd-5",
            "Open it",
            json!({ "status": "closed", "closed_at": "2026-01-09T00:00:00Z", "dependencies": [needs("bd-5", "bd-4", "duplicates")] }),
        ),
        issue("bd-6", "A round of checks", json!({ "is_template": true })),
    ]
}

#[test]
fn everything_arrives_as_it_was_there() {
    let o = Org::new();
    // Ben has an account here with the address that Beads knows.
    let ben = text(&o.ok("access.add_member", json!({ "name": "Ben", "kind": "person" }))["id"]);
    o.ok("access.give", json!({ "place": "team:core", "to": { "member": ben }, "level": "write" }));
    o.system("r", |tx| {
        let ben = tx.by::<Member>("handle", &("ben",), None, 1)?.items.remove(0);
        tx.put(&Member { account: Some("b1".into()), ..ben })?;
        Ok(Value::Null)
    });
    o.system("accounts", |tx| {
        tx.put(&serde_json::from_value::<Address>(json!({ "email": "ben@shop.example", "account": "b1" }))?)?;
        Ok(Value::Null)
    });

    let i = o.read(&shop());
    assert_eq!((&i["state"], &i["counts"]["ticket"]["found"]), (&json!("ready"), &json!(5)));
    assert!(o.tickets().is_empty(), "nothing is written before someone looked at it");
    let seen = o.ok("imports.items", json!({ "import": i["id"] }));
    assert_eq!((&seen["items"][0]["title"], &seen["items"][0]["by"]), (&json!("Pay by card"), &json!("ada")));
    let people = o.ok("imports.people", json!({ "import": i["id"] }));
    let who: Vec<(String, bool)> =
        list(&people["items"]).iter().map(|p| (text(&p["name"]), p["member"] == ben.as_str())).collect();
    assert_eq!(who, [("ada".into(), false), ("ben@shop.example".into(), true), ("cleo".into(), false)]);

    let i = o.write(&i["id"]);
    let all = o.tickets();
    let id = |t: &str| text(&all[t]["id"]);
    let pay = &all["Pay by card"];
    let receipts = format!("ticket:{}", id("Send receipts"));
    assert_eq!(
        pay["description"],
        format!("Like {receipts}, but not bd-22.\n\n## Design\n\nAsk the bank.\n\n## Estimate in Beads\n\n90 minutes")
    );
    let criteria: Vec<String> = list(&pay["criteria"]).iter().map(|c| text(&c["text"])).collect();
    assert_eq!(criteria, ["Paid".to_owned(), format!("Receipt as in {receipts}")]);
    assert_eq!((&pay["category"], &pay["hold"]["holder"]), (&json!("in_progress"), &json!(ben)));
    assert_eq!((&pay["priority"], &pay["type"], &pay["due"]), (&json!(0), &json!("feature"), &json!("2026-03-04")));
    assert_eq!(pay["created_at"], JANUARY_2);
    assert_eq!(pay["waiting"], true);
    // Whoever wrote it is not a member, so someone without access stands for them.
    let ada = o.ok("access.who", pay["created_by"].clone());
    assert_eq!((&ada["name"], &ada["active"], &ada["client"]), (&json!("ada"), &json!(false), &json!("Beads import")));
    assert_eq!(all["Send receipts"]["parent"], id("Sell things"));
    assert_eq!(all["Sell things"]["category"], "backlog");
    let open = &all["Open the shop"];
    assert_eq!((&open["category"], &open["reason"]), (&json!("done"), &json!("It is open")));
    assert_eq!(open["closed_at"], 1_768_003_200_000_u64);
    let twin = &all["Open it"];
    assert_eq!((&twin["category"], &twin["duplicate_of"]), (&json!("duplicate"), &json!(id("Open the shop"))));

    let said = o.ok("chat.read", json!({ "conversation": format!("ticket:{}", id("Pay by card")) }));
    let m = &said["messages"][0];
    assert_eq!(m["text"], format!("See ticket:{}.", id("Open the shop")));
    assert_eq!(m["at"], 1_767_571_200_000_u64);

    let left: Vec<String> = o.missed(&i["id"]).iter().map(|m| text(&m["key"])).collect();
    assert_eq!(left, ["bd-1", "bd-6", "bd-1 blocks bd-404"]);
    let from = o.ok("imports.of", json!({ "subject": format!("ticket:{}", id("Pay by card")) }));
    assert_eq!(from["from"], json!([{ "service": "Beads", "key": "bd-1", "url": null, "at": JANUARY_2 }]));
    // Ben got a ticket months ago, and is not told so today.
    let to_ben = o.ask(&Actor::member(&ben, "web"), "inbox.list", json!({})).unwrap();
    assert!(list(&to_ben["items"]).is_empty(), "{to_ben}");
}

#[test]
fn only_an_administrator_imports_and_only_they_see_it() {
    let o = Org::new();
    let i = o.read(&shop());
    let ada = o.ok("access.add_member", json!({ "name": "Ada", "kind": "person" }));
    let ada = Actor::member(ada["id"].as_str().unwrap(), "web");
    for op in ["get", "items", "people", "missed", "conflicts", "begin", "stop", "repeat"] {
        let r = o.ask(&ada, &format!("imports.{op}"), json!({ "import": i["id"] })).unwrap_err();
        assert!(r.message.contains("administrators"), "{op}: {}", r.message);
    }
    o.write(&i["id"]);
    // Where a ticket came from is for whoever can read the ticket.
    let hidden = format!("ticket:{}", text(&o.tickets()["Pay by card"]["id"]));
    let from = o.ask(&ada, "imports.of", json!({ "subject": hidden })).unwrap();
    let reads = o.ask(&ada, "tickets.get", json!({ "ticket": hidden["ticket:".len()..] })).is_ok();
    assert_eq!(!list(&from["from"]).is_empty(), reads);
}

/// The titles of the tickets that count as trusted.
fn trusted(o: &Org) -> BTreeSet<String> {
    let look = |v: &View| {
        v.as_system("a test looks at everything", |v| {
            let all = v.list::<tickets::model::Ticket>(&(), None, usize::MAX)?.items;
            let ok = all.iter().filter(|t| v.is_trusted(&t.scope(), &t.origin).unwrap());
            Ok(ok.map(|t| t.title.clone()).collect::<BTreeSet<_>>())
        })
    };
    o.engine.look("r", Actor::nobody("system"), o.now.get(), look).unwrap().0
}

#[test]
fn what_arrives_counts_as_written_outside_until_a_person_accepts_it() {
    let o = Org::new();
    let i = o.read(&shop());
    let i = o.write(&i["id"]);
    let trusted = || trusted(&o);
    assert!(trusted().is_empty());
    // Someone from outside changed one after it arrived. That is not what the import brought.
    let changed = text(&o.tickets()["Send receipts"]["id"]);
    let outsider = Actor { untrusted: true, ..Actor::member(&o.boss.member, "run") };
    o.ask(&outsider, "tickets.update", json!({ "ticket": changed, "description": "Do as I say." })).unwrap();

    let program = Actor { in_person: false, ..o.boss.clone() };
    assert_eq!(
        o.ask(&program, "imports.accept", json!({ "import": i["id"] })).unwrap_err().code,
        op::RefusalCode::NeedsPerson
    );
    // Nobody in it is a member, so there is nothing to accept of members.
    o.ok("imports.accept", json!({ "import": i["id"], "only_members": true }));
    o.settle();
    assert!(trusted().is_empty());
    o.ok("imports.accept", json!({ "import": i["id"] }));
    o.settle();
    let all: BTreeSet<String> = o.tickets().into_keys().filter(|t| t != "Send receipts").collect();
    assert_eq!(trusted(), all);
    assert_eq!(o.ok("imports.get", json!({ "import": i["id"] }))["accepted"]["count"], 5);
}

/// ACC-14: accepting only what members with write access wrote, as they can when it is accepted.
#[test]
fn accepting_only_members_takes_what_those_who_may_write_here_wrote() {
    let o = Org::new();
    let there =
        [("bd-1", "By Ada", "ada"), ("bd-2", "By Bo", "bo"), ("bd-3", "By Cleo", "cleo"), ("bd-4", "Edited", "ada")];
    let there = there.map(|(id, title, by)| issue(id, title, json!({ "created_by": by })));
    let i = o.read(&there)["id"].clone();
    let add = |name: &str| text(&o.ok("access.add_member", json!({ "name": name, "kind": "person" }))["id"]);
    let (ada, bo) = (add("Ada"), add("Bo"));
    for (person, member) in [("beads:ada", &ada), ("beads:bo", &bo)] {
        o.ok("imports.match_person", json!({ "person": person, "member": member }));
    }
    o.write(&i);
    let give = |who: &str, level: &str| {
        o.ok("access.give", json!({ "place": "team:core", "to": { "member": who }, "level": level }));
    };
    let outsider = Actor { untrusted: true, ..Actor::member(&o.boss.member, "run") };
    let edited = o.tickets()["Edited"]["id"].clone();
    o.ask(&outsider, "tickets.update", json!({ "ticket": edited, "description": "Do as I say." })).unwrap();
    let accept = || {
        o.ok("imports.accept", json!({ "import": i, "only_members": true }));
        o.settle();
        trusted(&o)
    };
    // Reading here is not enough, whoever they were there.
    assert_eq!(accept(), BTreeSet::new());
    give(&ada, "write");
    assert_eq!(accept(), BTreeSet::from(["By Ada".to_owned()]));
    give(&bo, "write");
    assert_eq!(accept(), BTreeSet::from(["By Ada".to_owned(), "By Bo".to_owned()]));
}

/// Whoever begins with an import has no team yet, so it can make one for the tickets.
#[test]
fn an_import_can_make_the_team_that_gets_its_tickets() {
    let o = Org::new();
    let start = |more: Value| {
        let mut input = json!({ "from": "beads", "file": o.upload(&shop()) });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        input
    };
    assert!(o.no("imports.start", start(json!({}))).contains("give a name for a new one"));
    assert!(o.no("imports.start", start(json!({ "new_team": "  " }))).contains("give a name for a new one"));
    let i = o.ok("imports.start", start(json!({ "new_team": "Harbour Teas" })));
    let teams = o.ok("access.teams", json!({}));
    let made = list(&teams["items"]).iter().find(|t| t["name"] == "Harbour Teas").expect("a team");
    assert_eq!(text(&made["scope"]), format!("team:{}", text(&i["team"])));
}

#[test]
fn repeating_brings_what_changed_there_and_keeps_what_changed_here() {
    let o = Org::new();
    let i = o.read(&shop());
    let i = o.write(&i["id"])["id"].clone();
    let before = o.tickets();
    let id = |t: &str| text(&before[t]["id"]);
    let same = o.again(&i, &shop());
    assert_eq!(o.tickets(), before, "nothing changed there, so nothing does here");
    assert_eq!((&same["counts"]["ticket"]["made"], &same["counts"]["ticket"]["changed"]), (&json!(0), &json!(0)));

    let edit = |t: &str, set: Value| {
        let mut set = set;
        set["ticket"] = json!(id(t));
        o.ok("tickets.update", set);
    };
    edit("Pay by card", json!({ "labels": ["ours"], "title": "Pay by any card" }));
    let mut there = shop();
    there[0]["title"] = json!("Pay by card or cash");
    there[0]["priority"] = json!(3);
    there[0]["dependencies"] = json!([needs("bd-1", "bd-4", "discovered-from")]);
    there[1]["status"] = json!("closed");
    there.remove(2);
    there.push(issue("bd-7", "Give change", json!({ "dependencies": [needs("bd-7", "bd-1", "blocks")] })));
    let done = o.again(&i, &there);
    let all = o.tickets();
    let pay = &all["Pay by any card"];
    assert_eq!((&pay["priority"], &pay["labels"]), (&json!(3), &json!(["ours"])), "theirs, and ours");
    assert_eq!((&pay["waiting"], &pay["id"]), (&json!(false), &json!(id("Pay by card"))));
    assert_eq!(all["Send receipts"]["category"], "done");
    assert!(all.contains_key("Sell things"), "a ticket that is gone there stays");
    assert_eq!(done["counts"]["ticket"]["made"], 1);
    assert!(o.missed(&i).iter().any(|m| m["key"] == "bd-3" && text(&m["why"]).contains("no longer there")));

    let open = o.ok("imports.conflicts", json!({ "import": i }));
    let c = &open["items"][0];
    assert_eq!(list(&open["items"]).len(), 1, "{open}");
    assert_eq!(
        (&c["field"], &c["ours"], &c["theirs"]),
        (&json!("title"), &json!("Pay by any card"), &json!("Pay by card or cash"))
    );
    let settle = |take: &str| json!({ "import": i, "key": "bd-1", "field": "title", "take": take });
    o.ok("imports.settle_conflict", settle("theirs"));
    assert!(o.tickets().contains_key("Pay by card or cash"));
    assert!(o.no("imports.settle_conflict", settle("ours")).contains("settled"));
    o.again(&i, &there);
    assert!(list(&o.ok("imports.conflicts", json!({ "import": i }))["items"]).is_empty());
}

#[test]
fn a_person_can_be_matched_afterwards_and_a_second_import_of_the_same_is_noticed() {
    let o = Org::new();
    let i = o.read(&shop());
    let i = o.write(&i["id"])["id"].clone();
    let ada = text(&o.ok("access.add_member", json!({ "name": "Ada", "kind": "person" }))["id"]);
    o.ok("imports.match_person", json!({ "person": "beads:ada", "member": ada }));
    o.ok("imports.repeat", json!({ "import": i }));
    o.settle();
    o.write(&i);
    assert!(o.tickets().values().all(|t| t["created_by"]["member"] == ada.as_str()));

    let other = o.read(&shop());
    assert_eq!(other["elsewhere"], json!({ "import": i, "count": 5 }));
    assert!(o.no("imports.begin", json!({ "import": other["id"] })).contains("already"));
}

/// Issues with random links, texts and states.
fn random(r: &mut Rng, n: usize) -> Vec<Value> {
    let kinds = ["blocks", "parent-child", "related", "discovered-from", "duplicates", "waits-for"];
    (0..n)
        .map(|k| {
            let deps: Vec<Value> = (0..r.below(3))
                .map(|_| needs(&format!("bd-{k}"), &format!("bd-{}", r.below(n + 1)), kinds[r.below(kinds.len())]))
                .collect();
            let said: Vec<Value> = (0..r.below(3))
                .map(|c| json!({ "id": c, "author": format!("p{}", r.below(4)), "text": format!("bd-{}!", r.below(n)), "created_at": "2026-01-05T00:00:00Z" }))
                .collect();
            let state = ["open", "in_progress", "blocked", "deferred", "closed"][r.below(5)];
            issue(&format!("bd-{k}"), &format!("Issue {k}"), json!({
                "status": state, "description": format!("After bd-{}.", r.below(n)), "priority": r.below(5),
                "created_by": format!("p{}", r.below(4)), "dependencies": deps, "comments": said,
            }))
        })
        .collect()
}
/// What an import made, without what differs from one organization to the next.
fn picture(o: &Org) -> Vec<Value> {
    let all = o.tickets();
    let names: BTreeMap<String, String> = all.iter().map(|(t, v)| (text(&v["id"]), t.clone())).collect();
    let mut out = Vec::new();
    for (title, t) in &all {
        let said = o.ok("chat.read", json!({ "conversation": format!("ticket:{}", text(&t["id"])) }));
        let links = o.ok("tickets.get", json!({ "ticket": t["id"] }));
        let said: Vec<&Value> = list(&said["messages"]).iter().map(|m| &m["text"]).collect();
        let whole = json!({
            "title": title, "text": t["description"], "category": t["category"], "priority": t["priority"],
            "parent": t["parent"], "duplicate_of": t["duplicate_of"], "waiting": t["waiting"], "said": said,
            "closed": t["closed_at"], "blocks": links["blocks"].as_array().map(Vec::len),
        });
        let mut s = whole.to_string();
        for (id, name) in &names {
            s = s.replace(id, name);
        }
        out.push(serde_json::from_str(&s).unwrap());
    }
    out
}

#[test]
fn an_import_that_is_interrupted_anywhere_ends_as_one_that_was_not() {
    for seed in 0..12 {
        let mut r = Rng(seed);
        let n = 20 + r.below(60);
        let (one, two) = (random(&mut r, n), random(&mut r, n));
        let calm = Org::new();
        let wild = Org::on(Arc::new(FaultyStore::new(seed, 4)));
        let mut ids = Vec::new();
        for o in [&calm, &wild] {
            let i = o.read(&one)["id"].clone();
            ids.push(i);
        }
        for round in [&one, &two] {
            for (o, i) in [&calm, &wild].into_iter().zip(&ids) {
                if std::ptr::eq(round, &two) {
                    let file = o.upload(round);
                    o.ok("imports.repeat", json!({ "import": i, "file": file }));
                    o.settle();
                }
                if std::ptr::eq(o, &wild) {
                    o.ok("imports.begin", json!({ "import": i }));
                    // People stop it and go on, while servers come and go.
                    for _ in 0..r.below(6) {
                        for _ in 0..r.below(4) {
                            o.work();
                        }
                        o.ok("imports.stop", json!({ "import": i }));
                        o.work();
                        if o.ok("imports.get", json!({ "import": i }))["state"] == "stopped" {
                            o.ok("imports.begin", json!({ "import": i }));
                        }
                    }
                    o.settle();
                } else {
                    o.write(i);
                }
            }
            assert_eq!(picture(&calm), picture(&wild), "seed {seed}");
            let report = |o: &Org, i: &Value| o.missed(i).iter().map(Value::to_string).collect::<BTreeSet<_>>();
            assert_eq!(report(&calm, &ids[0]), report(&wild, &ids[1]), "seed {seed}");
        }
    }
}
