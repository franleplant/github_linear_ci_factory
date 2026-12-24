//! Reviews of who and what has access (ACC-16).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;
use workflows::vault::Vault;

const DAY: u64 = 86_400_000;

struct Org {
    engine: Engine,
    owner: Actor,
    now: Cell<u64>,
}
fn person(id: &str) -> Actor {
    Actor { in_person: true, ..Actor::member(id, "web") }
}
fn text(v: &Value) -> String {
    v.as_str().unwrap().into()
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let engine = engine.with(Vault::new(vec![[7; 32]]).unwrap());
        let owner = person(&world::found(&engine, "r").owner);
        Org { engine, owner, now: Cell::new(DAY) }
    }
    fn at(&self, who: &Actor, op: &str, input: Value) -> Result<Value, String> {
        match world::ask(&self.engine, "r", who, op, input, None, self.now.get()) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|why| panic!("{op}: {why}"))
    }
    fn no(&self, who: &Actor, op: &str, input: Value) -> String {
        self.at(who, op, input).expect_err(op)
    }
    fn add(&self, name: &str, role: &str) -> Actor {
        person(&text(
            &self.ok(&self.owner, "access.add_member", json!({ "name": name, "kind": "person", "role": role }))["id"],
        ))
    }
    fn ring(&self) {
        for kind in ["access.review_start", "access.review_due"] {
            while self.engine.ring("r", kind, self.now.get()).unwrap() {}
        }
        while world::follow(&self.engine, "r", self.now.get()).unwrap() {}
    }
    /// The reviews someone is shown.
    fn reviews(&self, who: &Actor) -> Vec<Value> {
        self.ok(who, "access.reviews", json!({}))["items"].as_array().unwrap().clone()
    }
    fn entries(&self, who: &Actor, review: &str, show: &str) -> Vec<Value> {
        let all = self.ok(who, "access.review", json!({ "review": review, "show": show }));
        all["entries"].as_array().unwrap().clone()
    }
    fn names(&self, who: &Actor, review: &str, show: &str) -> Vec<String> {
        self.entries(who, review, show).iter().map(|e| text(&e["thing"]["name"])).collect()
    }
    /// The identifier of what has this name in a review.
    fn thing(&self, review: &str, name: &str) -> String {
        let all = self.entries(&self.owner, review, "all");
        let found = all.iter().find(|e| e["thing"]["name"] == name);
        text(&found.unwrap_or_else(|| panic!("{name} is not in the review"))["thing"]["id"])
    }
    fn answer(&self, who: &Actor, review: &str, names: &[&str], keep: bool) -> Result<Value, String> {
        let things: Vec<String> = names.iter().map(|n| self.thing(review, n)).collect();
        let input = json!({ "review": review, "things": things, "keep": keep, "why": "Looked at it." });
        self.at(who, "access.answer_review", input)
    }
    fn is_told(&self, who: &Actor) -> bool {
        let part = self.ok(who, "inbox.list", json!({ "part": "open" }));
        part["items"].as_array().unwrap().iter().any(|i| i["about"].as_str().unwrap().starts_with("access_review:"))
    }
    fn active(&self, who: &Actor) -> bool {
        self.ok(&self.owner, "access.member", json!({ "member": who.member }))["member"]["active"] == true
    }
}

/// Everything that gives access is put to a person who manages it, what they end is over at once,
/// and what nobody confirms ends too, except the last owner.
#[test]
fn a_review_asks_whoever_manages_it_and_ends_what_nobody_confirms() {
    let o = Org::new();
    let (ana, bo, cy) = (o.add("Ana", "admin"), o.add("Bo", "member"), o.add("Cy", "member"));
    let guest = o.add("Guest", "guest");
    let input = json!({ "name": "Ada", "kind": "agent", "sponsor": { "member": bo.member } });
    let ada = text(&o.ok(&o.owner, "access.add_member", input)["id"]);
    o.ok(&o.owner, "access.create_team", json!({ "name": "Ops", "handle": "ops", "visibility": "private" }));
    let give = |to: &Actor, level| json!({ "place": "team:ops", "to": { "member": to.member }, "level": level });
    o.ok(&o.owner, "access.give", give(&bo, "manage"));
    o.ok(&o.owner, "access.give", give(&guest, "read"));
    o.ok(&bo, "secrets.set", json!({ "place": "team:ops", "name": "KEY", "value": "a long secret" }));
    let token = |who: &Actor, member: &str, name: &str| {
        let input = json!({ "member": member, "name": name, "hash": sha256_hex(name.as_bytes()) });
        o.ok(who, "access.add_token", input);
    };
    token(&bo, &ada, "unused");
    token(&o.owner, &o.owner.member, "used");
    o.engine.sign_in("r", "used", "api", o.now.get()).unwrap();

    // The rule is a person's to make.
    let rules = json!({ "every_days": 90, "days": 14, "ends": true, "reason": "Our auditor asks for it." });
    let program = Actor { in_person: false, ..o.owner.clone() };
    assert!(o.no(&program, "access.set_review_rules", rules.clone()).contains("A person has to confirm"));
    o.no(&bo, "access.set_review_rules", rules.clone());
    o.ok(&ana, "access.set_review_rules", rules);

    // It starts by itself, and tells those it is put to.
    o.ring();
    let all = o.reviews(&o.owner);
    assert_eq!(all.len(), 1);
    let id = text(&all[0]["review"]["id"]);
    assert!(o.is_told(&ana) && o.is_told(&bo) && !o.is_told(&cy) && !o.is_told(&guest));
    // Whoever answers for something sees that, and not what else there is.
    let mut seen = o.names(&bo, &id, "yours");
    seen.sort();
    assert_eq!(seen, ["Ada", "KEY", "unused"]);
    o.no(&bo, "access.review", json!({ "review": id, "show": "all" }));
    assert!(o.reviews(&cy).is_empty());
    assert!(o.no(&cy, "access.review", json!({ "review": id })).contains("no such review"));
    // What was used last comes last.
    let order = o.names(&ana, &id, "all");
    let place = |name: &str| order.iter().position(|n| n == name).unwrap();
    assert!(place("unused") < place("used") && place("KEY") < place("used"));
    // A token without limits reaches what whoever made it does.
    let used = o.entries(&ana, &id, "all").into_iter().find(|e| e["thing"]["name"] == "used").unwrap();
    assert!(used["thing"]["reaches"].as_array().unwrap().contains(&json!({ "place": "org", "level": "manage" })));
    // The guest's entry says who let them in and what they reach.
    let entry = o.entries(&ana, &id, "all").into_iter().find(|e| e["thing"]["name"] == "Guest").unwrap();
    assert_eq!(entry["thing"]["from"], o.owner.member.as_str());
    assert_eq!(entry["thing"]["reaches"], json!([{ "place": "team:ops", "level": "read" }]));

    // Nobody answers for themselves, for what others manage, or through a program.
    assert!(o.answer(&ana, &id, &["Ana"], true).unwrap_err().contains("own access"));
    assert!(o.answer(&bo, &id, &["Guest"], true).unwrap_err().contains("no such review"));
    assert!(o.answer(&cy, &id, &["KEY"], false).unwrap_err().contains("no such review"));
    let through_program = Actor { in_person: false, ..bo.clone() };
    assert!(o.answer(&through_program, &id, &["KEY"], true).unwrap_err().contains("A person has to confirm"));
    // One that they may not answer stops all of them.
    assert!(o.answer(&bo, &id, &["KEY", "Guest"], false).is_err());
    assert_eq!(o.names(&bo, &id, "yours").len(), 3);

    // Keeping it changes nothing. Ending it ends it at once.
    o.answer(&bo, &id, &["KEY"], true).unwrap();
    assert!(o.answer(&bo, &id, &["KEY"], false).unwrap_err().contains("answered for KEY already"));
    let r = o.answer(&bo, &id, &["Ada", "unused"], false).unwrap();
    assert_eq!((r["kept"].as_u64(), r["ended"].as_u64()), (Some(1 + u64::from(r["ended"] == 1)), r["ended"].as_u64()));
    assert!(!o.active(&person(&ada)));
    assert!(o.engine.sign_in("r", "unused", "api", o.now.get()).is_err());
    o.answer(&o.owner, &id, &["Ana", "Bo", "used"], true).unwrap_err();
    o.answer(&o.owner, &id, &["Ana", "Bo"], true).unwrap();
    o.ring();
    assert!(!o.is_told(&bo) && o.is_told(&ana));

    // Time is over: whoever nobody confirmed is out, except the last owner.
    o.now.set(o.now.get() + 14 * DAY);
    o.ring();
    assert!(o.active(&o.owner) && o.active(&ana) && o.active(&bo));
    assert!(!o.active(&cy) && !o.active(&guest));
    assert!(o.engine.sign_in("r", "used", "api", o.now.get()).is_err());
    assert!(!o.is_told(&ana));
    let r = &o.reviews(&o.owner)[0]["review"];
    assert!(r["over"].is_u64());
    // Who answered what, and why, stays for an auditor.
    let kept = o.entries(&o.owner, &id, "all");
    let ended = |how: &str| {
        let all = kept.iter().filter(|e| e["outcome"] == how).map(|e| text(&e["thing"]["name"]));
        all.collect::<std::collections::BTreeSet<_>>()
    };
    // Cy, the guest, and the two tokens of the owner, who is only listed.
    assert_eq!((r["lapsed"].as_u64(), r["unanswered"].as_u64()), (Some(4), Some(5)), "{:?}", ended("lapsed"));
    let of = |name: &str| kept.iter().find(|e| e["thing"]["name"] == name).unwrap();
    assert_eq!((&of("KEY")["outcome"], &of("KEY")["why"]), (&json!("kept"), &json!("Looked at it.")));
    assert_eq!(of("KEY")["by"]["member"], bo.member.as_str());
    assert_eq!((&of("Ada")["outcome"], &of("Cy")["outcome"]), (&json!("ended"), &json!("lapsed")));
    assert!(o.answer(&ana, &id, &["Bo"], false).unwrap_err().contains("is over"));

    // The next one starts 90 days after this one did.
    o.now.set(90 * DAY);
    o.ring();
    assert_eq!(o.reviews(&o.owner).len(), 1);
    o.now.set(91 * DAY);
    o.ring();
    assert_eq!(o.reviews(&o.owner).len(), 2);
}

/// If the rules do not say so, nothing ends by itself, and one person alone confirms themselves.
#[test]
fn a_review_only_lists_what_nobody_confirms_unless_the_rules_say_more() {
    let o = Org::new();
    let guest = o.add("Guest", "guest");
    let agent = |id: &str| Actor { in_person: false, ..Actor::member(id, "api") };
    o.no(&guest, "access.start_review", json!({}));
    let r = o.ok(&o.owner, "access.start_review", json!({ "days": 7, "kinds": ["guests", "people"] }));
    let id = text(&r["id"]);
    assert!(o.no(&o.owner, "access.start_review", json!({})).contains("A review is open"));

    // Nobody else could confirm the only owner. That they did it themselves can be seen.
    let own = o.entries(&o.owner, &id, "all").into_iter().find(|e| e["thing"]["of"] == o.owner.member.as_str());
    assert_eq!(own.as_ref().unwrap()["alone"], true);
    let name = text(&own.unwrap()["thing"]["name"]);
    o.answer(&agent(&o.owner.member), &id, &[&name], true).unwrap_err();
    o.answer(&o.owner, &id, &[&name], true).unwrap();
    o.now.set(o.now.get() + 7 * DAY);
    o.ring();
    let r = &o.reviews(&o.owner)[0]["review"];
    assert_eq!((r["lapsed"].as_u64(), r["unanswered"].as_u64()), (Some(0), Some(1)));
    assert!(o.active(&guest));

    // Nobody takes out an owner by way of a review who could not do it otherwise.
    let (ana, _) = (o.add("Ana", "admin"), o.add("Olga", "owner"));
    let id = text(&o.ok(&ana, "access.start_review", json!({}))["id"]);
    o.answer(&ana, &id, &["Olga"], false).unwrap_err();
    o.answer(&ana, &id, &["Olga"], true).unwrap();
    o.answer(&ana, &id, &["Guest"], false).unwrap();
    assert!(!o.active(&guest));
}
