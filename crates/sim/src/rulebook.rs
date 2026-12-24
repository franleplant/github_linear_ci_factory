//! Rules that people and programs propose, change, agree to and end, in any order and with a store that
//! fails (FAC-28). A model written separately says what counts: only what a person who manages the
//! repository agreed to, word for word.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::{self, insist};
use kernel::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

const REALM: &str = "rules";

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub proposed: usize,
    pub agreed: usize,
    pub not_a_person: usize,
    pub other_text: usize,
    pub other_rule: usize,
    pub ended: usize,
}
struct Rule {
    approvals: u64,
    version: u64,
    proposed_by: String,
}
struct Proposal {
    rule: Option<String>,
    written_for: Option<u64>,
    /// Every text it had. None ends the rule.
    texts: Vec<Option<u64>>,
    by: String,
    open: bool,
    /// The rule it was written for is another one by now, or gone (LIFE-9).
    dropped: bool,
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x51e, [0, 4][rng.below(2)]));
    let e = app::engine(store, files::store::Files::memory());
    let boss = Actor { in_person: true, ..Actor::member(&world::found(&e, REALM).owner, "web") };
    let mut asked = 0;
    let mut ask = |who: &Actor, op: &str, input: Value| {
        asked += 1;
        insist(&e, REALM, who, op, input, &format!("{asked}"), 1000 + asked).map(|r| r.output)
    };
    let repo = ask(&boss, "code.create", json!({ "name": "shop" })).unwrap()["id"].clone();
    let place = json!(format!("repo:{}", repo.as_str().unwrap()));
    let mut add = |name: &str, level: &str| {
        let m = ask(&boss, "access.add_member", json!({ "name": name, "kind": "person" })).unwrap();
        ask(&boss, "access.give", json!({ "place": place, "to": { "member": m["id"] }, "level": level })).unwrap();
        m["id"].as_str().unwrap().to_owned()
    };
    let writer = Actor { in_person: true, ..Actor::member(&add("Writer", "write"), "web") };
    let reader = Actor { in_person: true, ..Actor::member(&add("Reader", "read"), "web") };
    let manager = Actor { in_person: true, ..Actor::member(&add("Manager", "manage"), "web") };
    // The same person, but a program asks for them.
    let program = Actor { in_person: false, ..manager.clone() };
    let people = [&boss, &writer, &reader, &manager, &program];

    let mut rules: BTreeMap<String, Rule> = BTreeMap::new();
    let mut proposals: BTreeMap<String, Proposal> = BTreeMap::new();
    let mut tally = Tally::default();
    for step in 0..steps {
        let why = format!("seed {seed}, step {step}");
        let who = people[rng.below(people.len())];
        let (writes, manages) =
            (who.member != reader.member, who.member == boss.member || who.member == manager.member);
        let rule =
            (!rules.is_empty() && rng.one_in(2)).then(|| rules.keys().nth(rng.below(rules.len())).unwrap().clone());
        // The text of a rule that asks for `n` approvals, or that ends it.
        let text = |id: &Option<String>, n: Option<u64>| {
            let id = id.as_ref().map(|r| r.trim_start_matches("branch_rule:").to_owned());
            match n {
                Some(n) => json!({ "repo": repo, "id": id, "rule": { "pattern": "main", "approvals": n } }),
                None => json!({ "repo": repo, "id": id }),
            }
        };
        let n = rng.below(20) as u64;
        match rng.below(10) {
            // Without a proposal, where the rule is set.
            0 | 1 => {
                let mut input = text(&rule, Some(n));
                input["reason"] = json!("Because.");
                let answer = ask(who, "code.set_rule", input);
                assert_eq!(answer.is_ok(), manages && who.in_person, "{why}: {answer:?}");
                if let Ok(r) = answer {
                    let id = format!("branch_rule:{}", r["id"].as_str().unwrap());
                    let version = rules.get(&id).map_or(1, |r| r.version + 1);
                    rules.insert(id, Rule { approvals: n, version, proposed_by: who.member.clone() });
                }
            }
            2..=4 => {
                let ends = rule.is_some() && rng.one_in(4);
                let n = (!ends).then_some(n);
                let op = if ends { "code.remove_rule" } else { "code.set_rule" };
                let input = json!({ "op": op, "input": text(&rule, n), "reason": "Because." });
                let answer = ask(who, "rules.propose", input);
                assert_eq!(answer.is_ok(), writes, "{why}: {answer:?}");
                if let Ok(p) = answer {
                    tally.proposed += 1;
                    let written_for = rule.as_ref().map(|r| rules[r].version);
                    let p = p["id"].as_str().unwrap().to_owned();
                    proposals.insert(
                        p,
                        Proposal {
                            rule,
                            written_for,
                            texts: vec![n],
                            by: who.member.clone(),
                            open: true,
                            dropped: false,
                        },
                    );
                }
            }
            what if !proposals.is_empty() => {
                let id = proposals.keys().nth(rng.below(proposals.len())).unwrap().clone();
                let p = proposals.get_mut(&id).unwrap();
                let in_force = p.rule.as_ref().and_then(|r| rules.get(r)).map(|r| r.version);
                match what {
                    5 if p.texts[0].is_some() => {
                        let input = json!({ "proposal": id, "input": text(&p.rule, Some(n)), "reason": "Better." });
                        let answer = ask(who, "rules.amend", input);
                        assert_eq!(answer.is_ok(), writes && p.open, "{why}: {answer:?}");
                        if answer.is_ok() {
                            p.texts.push(Some(n));
                            p.by = who.member.clone();
                        }
                    }
                    6 => {
                        let answer = ask(who, "rules.decline", json!({ "proposal": id, "reason": "No." }));
                        let may = p.by == who.member || manages && who.in_person;
                        assert_eq!(answer.is_ok(), p.open && may, "{why}: {answer:?}");
                        p.open &= answer.is_err();
                    }
                    _ => {
                        let now = p.texts.len();
                        let shown = if rng.one_in(4) { 1 } else { now };
                        let answer = ask(who, "rules.agree", json!({ "proposal": id, "version": shown }));
                        let may = manages && who.in_person;
                        let fits = p.written_for == in_force;
                        assert_eq!(answer.is_ok(), may && p.open && shown == now && fits, "{why}: {answer:?}");
                        tally.not_a_person += usize::from(manages && !who.in_person && p.open);
                        tally.other_text += usize::from(may && p.open && shown != now);
                        tally.other_rule += usize::from(may && p.dropped && shown == now && !fits);
                        if let Ok(r) = answer {
                            tally.agreed += 1;
                            p.open = false;
                            let rule = r["id"].as_str().unwrap().to_owned();
                            match p.texts[now - 1] {
                                Some(approvals) => {
                                    let version = in_force.map_or(1, |v| v + 1);
                                    rules.insert(rule, Rule { approvals, version, proposed_by: p.by.clone() });
                                }
                                None => {
                                    tally.ended += 1;
                                    rules.remove(&rule);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        for p in proposals.values_mut().filter(|p| p.open) {
            let now = p.rule.as_ref().and_then(|r| rules.get(r)).map(|r| r.version);
            p.dropped = p.written_for != now;
            p.open = !p.dropped;
        }
        // What holds is what was agreed to, and the page of all rules says the same.
        let hold = ask(&boss, "code.rules", json!({ "repo": repo })).unwrap();
        let hold: BTreeMap<String, u64> = hold["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (format!("branch_rule:{}", r["id"].as_str().unwrap()), r["approvals"].as_u64().unwrap()))
            .collect();
        assert_eq!(hold, rules.iter().map(|(id, r)| (id.clone(), r.approvals)).collect(), "{why}");
        let page = ask(&reader, "rules.list", json!({})).unwrap();
        let listed: BTreeMap<String, String> = page["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let by = r["steps"].as_array().unwrap().last().unwrap()["proposed_by"]["member"].as_str().unwrap();
                (r["id"].as_str().unwrap().to_owned(), by.to_owned())
            })
            .collect();
        assert_eq!(listed, rules.iter().map(|(id, r)| (id.clone(), r.proposed_by.clone())).collect(), "{why}");
        assert_eq!(page["proposed"].as_array().unwrap().len(), proposals.values().filter(|p| p.open).count(), "{why}");
    }
    tally
}
