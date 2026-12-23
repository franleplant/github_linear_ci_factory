//! Handing a repository to another organization (CODE-16), with a server that may stop anywhere.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::faults::FaultyStore;
use sim::world::{self, Pushing};
use std::cell::Cell;
use std::sync::Arc;

const DAY: u64 = 24 * 3_600_000;
const SECRET: &str = "0123456789abcdef0123456789abcdef";

struct Two {
    engine: Engine,
    files: Files,
    giver: Actor,
    taker: Actor,
    asked: Cell<u64>,
}
fn person(id: &str) -> Actor {
    Actor { in_person: true, ..Actor::member(id, "web") }
}
impl Two {
    fn on(store: Arc<dyn kernel::store::Store>) -> Self {
        let files = Files::memory();
        let engine = app::engine(store, files.clone());
        let giver = person(&world::found(&engine, "old").owner);
        let taker = person(&world::found(&engine, "new").owner);
        Two { engine, files, giver, taker, asked: Cell::new(0) }
    }
    fn at(&self, now: u64, realm: &str, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        // With a key, so that asking again after a lost answer does nothing twice.
        self.asked.set(self.asked.get() + 1);
        match world::insist(&self.engine, realm, who, op, input, &format!("{}", self.asked.get()), now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, realm: &str, who: &Actor, op: &str, input: Value) -> Value {
        self.at(10, realm, who, op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn add(&self, realm: &str, boss: &Actor, name: &str) -> Actor {
        let m = self.ok(realm, boss, "access.add_member", json!({ "name": name, "kind": "person" }));
        person(m["id"].as_str().unwrap())
    }
    fn push(&self, repo: &str, branch: &str, after: Option<Oid>, files: &[(&str, &str)]) -> Oid {
        let parents: Vec<Oid> = after.into_iter().collect();
        world::push(
            &self.engine,
            &self.files,
            "old",
            &self.giver,
            &Pushing { repo, branch, from: None, parents: &parents, files },
            10,
        )
        .unwrap()
    }
    fn offer(&self, now: u64, repo: &str) -> Result<Value, Refusal> {
        let input = json!({ "repo": repo, "hash": sha256_hex(SECRET.as_bytes()), "confirm": repo });
        self.at(now, "old", &self.giver, "code.offer_transfer", input)
    }
    /// Takes it over and lets the worker finish, however often the store fails on the way.
    fn take(&self, now: u64, code: &str, name: &str) -> Value {
        let a = self.at(now, "new", &self.taker, "code.take_over", json!({ "code": code, "name": name })).unwrap();
        while code::transfer::work(&self.engine, "new", now).unwrap_or(true) {}
        let all = self.at(now, "new", &self.taker, "code.arrivals", json!({})).unwrap();
        all.as_array().unwrap().iter().find(|x| x["repo"] == a["repo"]).unwrap().clone()
    }
}
fn code() -> String {
    format!("old.{SECRET}")
}

#[test]
fn a_repository_goes_to_another_organization_and_leaves_a_way_to_it() {
    let o = Two::on(Arc::new(MemStore::default()));
    let friend = o.add("old", &o.giver, "Friend");
    let other = o.add("new", &o.taker, "Other");
    let repo = o.ok("old", &o.giver, "code.create", json!({ "name": "app", "description": "Ours" }))["id"].clone();
    let id = repo.as_str().unwrap();
    let one = o.push(id, "main", None, &[("a", "1")]);
    let next = o.push(id, "next", Some(one), &[("a", "2")]);
    let rule = json!({ "pattern": "main", "approvals": 1, "push": { "only": [{ "member": friend.member }] }, "bypass": [{ "member": friend.member }] });
    o.ok("old", &o.giver, "code.set_rule", json!({ "repo": "app", "rule": rule, "reason": "We agreed on it." }));
    o.ok("old", &o.giver, "code.create_release", json!({ "repo": "app", "tag": "v1", "at": "next", "notes": "Good." }));
    let pull = json!({ "repo": "app", "branch": "next", "title": "Two", "description": "Why." });
    let pull = o.ok("old", &o.giver, "pulls.create", pull)["pull"]["id"].clone();

    // Only someone who manages it can give it away, and not a program in their name.
    let input = json!({ "repo": "app", "hash": sha256_hex(SECRET.as_bytes()), "confirm": "app" });
    assert!(o.at(10, "old", &friend, "code.offer_transfer", input.clone()).is_err());
    let program = Actor { in_person: false, ..o.giver.clone() };
    assert!(o.at(10, "old", &program, "code.offer_transfer", input).is_err());
    o.offer(10, "app").unwrap();

    // A code that is wrong changes nothing on either side, and gives the name back.
    let wrong = format!("old.{}", SECRET.replace('0', "f"));
    assert_eq!(o.take(10, &wrong, "taken")["state"], "refused");
    assert_eq!(o.take(10, &format!("nobody.{SECRET}"), "taken")["state"], "refused");
    assert_eq!(o.ok("old", &o.giver, "code.repository", json!({ "repo": "app" }))["state"], "active");

    let there = o.take(10, &code(), "taken");
    assert_eq!(there["state"], "arrived");
    let r = o.ok("new", &o.taker, "code.repository", json!({ "repo": "taken" }));
    assert_eq!(
        (&r["description"], &r["visibility"], &r["access"], &r["state"]),
        (&json!("Ours"), &json!("private"), &json!("manage"), &json!("active"))
    );
    let branches = o.ok("new", &o.taker, "code.branches", json!({ "repo": "taken" })).to_string();
    assert!(branches.contains(&one.to_string()) && branches.contains(&next.to_string()), "{branches}");
    assert_eq!(o.ok("new", &o.taker, "code.file", json!({ "repo": "taken", "path": "a", "at": "next" }))["text"], "2");
    // Nobody else sees it before they are invited.
    assert!(o.at(10, "new", &other, "code.repository", json!({ "repo": "taken" })).is_err());
    // The rule is as strict as before, and names nobody from there.
    let rules = o.ok("new", &o.taker, "code.rules", json!({ "repo": "taken" }));
    let rule = &rules["rules"][0];
    assert_eq!((&rule["approvals"], &rule["push"], &rule["bypass"]), (&json!(1), &json!("managers"), &json!([])));
    assert!(!rules.to_string().contains(&friend.member));
    let releases = o.ok("new", &o.taker, "code.releases", json!({ "repo": "taken" }));
    assert_eq!((&releases["items"][0]["tag"], &releases["items"][0]["notes"]), (&json!("v1"), &json!("Good.")));

    // Whoever could read it there is told where it is. Nothing more happens there.
    let old = o.ok("old", &friend, "code.repository", json!({ "repo": "app" }));
    assert_eq!(
        (&old["state"], &old["moved_to"]["org"], &old["moved_to"]["name"]),
        (&json!("moved"), &json!("new"), &json!("taken"))
    );
    assert_eq!(o.ok("old", &o.giver, "code.repositories", json!({}))["items"], json!([]));
    let edit =
        json!({ "repo": "app", "from": one, "message": "x", "changes": [{ "do": "write", "path": "a", "text": "3" }] });
    let e = o.at(10, "old", &o.giver, "code.edit", edit).unwrap_err();
    assert!(e.message.contains("taken in the organization new"), "{}", e.message);
    assert!(o.at(10, "old", &o.giver, "code.unarchive", json!({ "repo": "app" })).is_err());
    let p = o.ok("old", &friend, "pulls.get", json!({ "pull": pull }));
    assert_eq!(p["pull"]["state"], "closed");
    // Its page can still be read there.
    assert_eq!(p["pull"]["title"], "Two");

    // The code worked once.
    assert_eq!(o.take(11, &code(), "again")["state"], "refused");
    assert!(o.offer(12, "app").is_err());
    // Deleting what is left and changing one's mind brings back the sign, and not the repository.
    o.ok("old", &o.giver, "code.delete", json!({ "repo": "app", "confirm": "app" }));
    assert_eq!(o.ok("old", &o.giver, "code.restore", json!({ "repo": repo }))["state"], "moved");
}

#[test]
fn a_code_ends_when_it_is_cancelled_or_old_or_its_maker_may_not_any_more() {
    let o = Two::on(Arc::new(MemStore::default()));
    let friend = o.add("old", &o.giver, "Friend");
    let repo = o.ok("old", &friend, "code.create", json!({ "name": "app" }))["id"].clone();
    o.offer(10, "app").unwrap();
    o.ok("old", &o.giver, "code.cancel_transfer", json!({ "repo": "app" }));
    assert_eq!(o.take(10, &code(), "a")["state"], "refused");
    o.offer(20, "app").unwrap();
    assert_eq!(o.take(20 + 7 * DAY, &code(), "a")["state"], "refused");

    let input = json!({ "repo": "app", "hash": sha256_hex(SECRET.as_bytes()), "confirm": "app" });
    o.at(30, "old", &friend, "code.offer_transfer", input).unwrap();
    let place = format!("repo:{}", repo.as_str().unwrap());
    let read = json!({ "place": place, "to": { "member": friend.member }, "level": "read" });
    o.ok("old", &o.giver, "access.give", read);
    assert_eq!(o.take(30, &code(), "a")["state"], "refused");
    assert_eq!(o.ok("old", &o.giver, "code.repository", json!({ "repo": "app" }))["state"], "active");
}

#[test]
fn a_server_that_stops_in_the_middle_neither_loses_nor_doubles_a_repository() {
    for seed in 0..40 {
        let store = Arc::new(FaultyStore::new(seed, 3));
        let o = Two::on(store);
        o.ok("old", &o.giver, "code.create", json!({ "name": "app" }));
        o.offer(10, "app").unwrap();
        let there = o.take(10, &code(), "taken");
        assert_eq!(there["state"], "arrived", "seed {seed}");
        let here = o.ok("new", &o.taker, "code.repositories", json!({}));
        assert_eq!(here["items"].as_array().unwrap().len(), 1, "seed {seed}");
        assert_eq!(o.ok("old", &o.giver, "code.repository", json!({ "repo": "app" }))["moved_to"]["name"], "taken");
    }
}
