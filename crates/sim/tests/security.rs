//! Private reports of vulnerabilities (CODE-20): who sees one, compared with a simple account of it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::world;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

struct Org {
    engine: Engine,
    boss: Actor,
    repo: String,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let id = world::found(&engine, "r").owner;
        let boss = Actor { in_person: true, ..Actor::member(&id, "web") };
        let mut o = Org { engine, boss, repo: String::new() };
        let made = o.ok(&o.boss, "code.create", json!({ "name": "till", "visibility": "public" }));
        o.repo = made["id"].as_str().unwrap().into();
        o
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        match world::ask(&self.engine, "r", who, op, input, None, 10) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.ask(who, op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn add(&self, name: &str, role: Role) -> Actor {
        let m = Member::new(name.to_lowercase(), name.into(), MemberKind::Person, role);
        let id = m.id.clone();
        self.engine.system("r", "add", 10, move |tx| tx.put(&m).map(|()| Value::Null)).unwrap();
        Actor { in_person: true, ..Actor::member(&id, "web") }
    }
    fn report(&self, who: &Actor) -> String {
        let input = json!({ "repo": "till", "title": "Prices can be negative", "description": "Send -1." });
        self.ok(who, "security.report", input)["id"].as_str().unwrap().into()
    }
    fn give(&self, to: &str, level: &str) {
        let place = format!("repo:{}", self.repo);
        self.ok(&self.boss, "access.give", json!({ "place": place, "to": { "member": to }, "level": level }));
    }
    /// Whether they see the copy in which it is fixed, if there is one.
    fn sees_fix(&self, who: &Actor, copy: &str) -> bool {
        let one = self.ask(who, "code.repository", json!({ "repo": copy }));
        let all = self.ok(who, "code.repositories", json!({}));
        assert_eq!(one.is_ok(), all.to_string().contains(copy), "{}", who.member);
        one.is_ok()
    }
    /// Whether they see it: itself, in the list, and what is said about it. All of them agree.
    fn sees(&self, who: &Actor, report: &str) -> bool {
        let one = self.ask(who, "security.get", json!({ "report": report }));
        if let Err(r) = &one {
            assert_eq!(r.code, op::RefusalCode::NotFound);
        }
        let listed = [false, true].iter().any(|closed| {
            let all = self.ok(who, "security.reports", json!({ "closed": closed }));
            all["items"].as_array().unwrap().iter().any(|r| r["id"] == report)
        });
        let talk = self.ask(who, "chat.read", json!({ "conversation": format!("vulnerability:{report}") }));
        assert_eq!((listed, talk.is_ok()), (one.is_ok(), one.is_ok()), "{}: {talk:?}", who.member);
        one.is_ok()
    }
}

/// CODE-20. Whatever happens to access, a report is seen by whoever wrote it, by those who manage the
/// repository, and by those let in, and by nobody else.
#[test]
fn only_the_reporter_the_managers_and_those_let_in_see_a_report() {
    let (mut seen, mut hidden, mut fixes) = (0, 0, 0);
    for seed in 0..12 {
        let (o, mut rng) = (Org::new(), Rng(seed));
        let roles = [Role::Admin, Role::Member, Role::Member, Role::Guest, Role::Outsider, Role::Outsider];
        let names = ["Ada", "Ben", "Cleo", "Dan", "Eve", "Finn"];
        let all: Vec<Actor> = names.iter().zip(roles).map(|(n, r)| o.add(n, r)).collect();
        let mut manages: BTreeSet<usize> = BTreeSet::new();
        let mut reports: BTreeMap<String, (usize, BTreeSet<usize>)> = BTreeMap::new();
        let mut copies: BTreeMap<String, String> = BTreeMap::new();
        let (mut deleted, mut public) = (false, true);
        for _ in 0..40 {
            let who = rng.below(all.len());
            let ids: Vec<String> = reports.keys().cloned().collect();
            let one = if ids.is_empty() { None } else { Some(ids[rng.below(ids.len())].clone()) };
            match (rng.below(8), one) {
                (0, _) if !deleted && public && reports.len() < 5 => {
                    reports.insert(o.report(&all[who]), (who, BTreeSet::new()));
                }
                // Members and no others can manage a repository.
                (1, _) if !deleted && (1..3).contains(&who) => {
                    let on = manages.insert(who) || !manages.remove(&who);
                    o.give(&all[who].member, if on { "manage" } else { "write" });
                }
                (2 | 3, Some(id)) if !deleted => {
                    let let_in = &mut reports.get_mut(&id).unwrap().1;
                    let remove = let_in.contains(&who);
                    let input = json!({ "report": id, "member": all[who].member, "remove": remove });
                    o.ok(&o.boss, "security.let_in", input);
                    if remove {
                        let_in.remove(&who)
                    } else {
                        let_in.insert(who)
                    };
                }
                (4, Some(id)) if !deleted => {
                    let input = json!({ "report": id, "reason": "It works as intended." });
                    if o.ask(&o.boss, "security.close_report", input).is_err() {
                        o.ok(&o.boss, "security.reopen_report", json!({ "report": id }));
                    }
                }
                (5, _) if rng.one_in(2) => {
                    let how = if deleted { "code.restore" } else { "code.delete" };
                    let name =
                        if deleted { json!({ "repo": o.repo }) } else { json!({ "repo": "till", "confirm": "till" }) };
                    o.ok(&o.boss, how, name);
                    deleted = !deleted;
                }
                (6, Some(id)) if !deleted => {
                    let r = o.ask(&o.boss, "security.start_fix", json!({ "report": id }));
                    if let Ok(r) = r {
                        copies.insert(id, r["fix"].as_str().unwrap().into());
                    }
                }
                (7, _) if !deleted => {
                    public = !public;
                    let to = if public { "public" } else { "private" };
                    o.ok(
                        &o.boss,
                        "code.set_visibility",
                        json!({ "repo": "till", "visibility": to, "confirm": "till" }),
                    );
                }
                _ => {}
            }
            for (id, (by, let_in)) in &reports {
                for (n, who) in all.iter().enumerate() {
                    let should = !deleted && (n == 0 || n == *by || let_in.contains(&n) || manages.contains(&n));
                    assert_eq!(o.sees(who, id), should, "seed {seed}: {} at {id}", who.member);
                    if let Some(copy) = copies.get(id) {
                        // Whoever only reported it can read the fix as long as they could read the code.
                        let helps = n == 0 || let_in.contains(&n) || manages.contains(&n);
                        let should = !deleted && (helps || (n == *by && public));
                        assert_eq!(o.sees_fix(who, copy), should, "seed {seed}: {} at the fix of {id}", who.member);
                        fixes += 1;
                    }
                    *(if should { &mut seen } else { &mut hidden }) += 1;
                }
                assert!(!deleted == o.sees(&o.boss, id));
                let nobody = o.ask(&Actor::nobody("web"), "security.get", json!({ "report": id }));
                assert!(nobody.is_err());
            }
        }
    }
    assert!(fixes > 500, "{fixes}");
    assert!(seen > 500 && hidden > 500, "both happen often: {seen}, {hidden}");
}

/// CODE-20 and ACC-14. Someone outside can report, answer, and say how they are thanked. They decide
/// nothing, and what they wrote does not count as said by a member.
#[test]
fn someone_from_outside_reports_and_answers_and_decides_nothing_else() {
    let o = Org::new();
    let (eve, cleo) = (o.add("Eve", Role::Outsider), o.add("Cleo", Role::Member));
    let id = o.report(&eve);
    let one = o.ok(&eve, "security.get", json!({ "report": id }));
    assert_eq!((&one["yours"], &one["can_manage"], &one["repo_name"]), (&json!(true), &json!(false), &json!("till")));
    assert!(!one["origin"]["untrusted"].is_null());
    // What a member reports counts as written outside too, because it can say what someone else said.
    let by_member = o.report(&cleo);
    assert!(!o.ok(&cleo, "security.get", json!({ "report": by_member }))["origin"]["untrusted"].is_null());
    let talk = format!("vulnerability:{id}");
    o.ok(&eve, "chat.post", json!({ "conversation": talk, "text": "It also happens with 0." }));
    o.ok(&o.boss, "chat.post", json!({ "conversation": talk, "text": "Thank you. We look at it now." }));
    let said = o.ok(&eve, "chat.read", json!({ "conversation": talk }));
    assert_eq!(said["messages"].as_array().unwrap().len(), 2);
    o.ok(&eve, "security.edit_report", json!({ "report": id, "severity": "high" }));
    o.ok(&eve, "security.set_credit", json!({ "report": id, "name": "Eve of Example" }));
    // Only they say how they are thanked.
    let r = o.ask(&o.boss, "security.set_credit", json!({ "report": id, "name": "Mallory" })).unwrap_err();
    assert_eq!(r.code, op::RefusalCode::Forbidden);
    for (op, input) in [
        ("security.close_report", json!({ "report": id, "reason": "No." })),
        ("security.let_in", json!({ "report": id, "member": "cleo" })),
        ("access.give", json!({ "place": talk, "to": { "member": "cleo" }, "level": "read" })),
    ] {
        assert!(o.ask(&eve, op, input).is_err(), "{op}");
    }
    assert!(o.ask(&cleo, "security.edit_report", json!({ "report": id, "title": "Nothing" })).is_err());
    // Nobody can bury those who read them.
    for _ in 1..10 {
        o.report(&eve);
    }
    let more = json!({ "repo": "till", "title": "One more", "description": "Again." });
    assert_eq!(o.ask(&eve, "security.report", more).unwrap_err().code, op::RefusalCode::Conflict);
}
