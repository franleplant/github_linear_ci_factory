//! Proposed rules and the proved rule for putting them in force are given the same requests. They
//! have to agree on every answer, and on what every rule says afterwards.

use super::{Oracle, REALM, Seen};
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Fault};
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::world;
use std::collections::BTreeMap;
use std::sync::Arc;

struct Proposal {
    id: String,
    /// What the rule is called there.
    rule: String,
    /// The rule it changes, which a new one does not have.
    changes: Option<String>,
    texts: Vec<Option<u64>>,
    open: bool,
}

pub fn compare(seed: u64, oracle: &mut Oracle, seen: &mut Seen) {
    let mut rng = Rng(seed);
    oracle.ask("reset", "s", 0, &json!({}));
    let e = app::engine(Arc::new(MemStore::default()), Files::memory());
    let boss = Actor { in_person: true, ..Actor::member(&world::found(&e, REALM).owner, "web") };
    let ask = |who: &Actor, op: &str, input: Value| match world::ask(&e, REALM, who, op, input, None, 1000) {
        Ok(r) => Ok(r.output),
        Err(Fault::Refused(r)) => Err(r.message),
        Err(e) => panic!("{op}: {e:?}"),
    };
    let repo = ask(&boss, "code.create", json!({ "name": "shop" })).unwrap()["id"].clone();
    let place = format!("repo:{}", repo.as_str().unwrap());
    let mut everyone = Vec::new();
    for level in ["write", "manage"] {
        let m = ask(&boss, "access.add_member", json!({ "name": level, "kind": "person" })).unwrap();
        ask(&boss, "access.give", json!({ "place": place, "to": { "member": m["id"] }, "level": level })).unwrap();
        for in_person in [true, false] {
            everyone.push((Actor { in_person, ..Actor::member(m["id"].as_str().unwrap(), "web") }, level));
        }
    }
    let text = |n: Option<u64>| n.map(|n| format!("t{n}"));
    // What each rule is called in the product, by its name there.
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut all: Vec<Proposal> = Vec::new();
    for step in 0..60 {
        let (who, level) = everyone[rng.below(everyone.len())].clone();
        let n = rng.below(20) as u64;
        let of = |changes: &Option<String>, n: Option<u64>| {
            let id = changes.as_ref().map(|r| r.trim_start_matches("branch_rule:"));
            match n {
                Some(n) => json!({ "repo": repo, "id": id, "rule": { "pattern": "main", "approvals": n } }),
                None => json!({ "repo": repo, "id": id }),
            }
        };
        let mut told = json!({ "person": who.in_person, "level": level, "reason": true });
        let (op, spec, answer) = match rng.below(6) {
            0 | 1 => {
                let old = (!names.is_empty() && rng.one_in(2))
                    .then(|| names.iter().nth(rng.below(names.len())).map(|(a, b)| (a.clone(), b.clone())).unwrap());
                let n = (old.is_none() || !rng.one_in(4)).then_some(n);
                let (rule, changes) = old.map_or((format!("r{step}"), None), |(rule, id)| (rule, Some(id)));
                let gives = !rng.one_in(6);
                (told["rule"], told["text"], told["reason"]) = (json!(rule), json!(text(n)), json!(gives));
                let op = if n.is_some() { "code.set_rule" } else { "code.remove_rule" };
                let reason = if gives { "Because." } else { " " };
                let answer =
                    ask(&who, "rules.propose", json!({ "op": op, "input": of(&changes, n), "reason": reason }));
                if let Ok(p) = &answer {
                    let id = p["id"].as_str().unwrap().to_owned();
                    all.push(Proposal { id, rule, changes, texts: vec![n], open: true });
                }
                ("rules.propose", "rule.propose", answer)
            }
            2 if !all.is_empty() => {
                let i = rng.below(all.len());
                let p = &mut all[i];
                // Changing a text also brings it up to date here. There it has to be proposed again.
                let up_to_date =
                    ask(&boss, "rules.get", json!({ "rule": p.id })).unwrap()["proposal"]["out_of_date"] == false;
                if !p.open || p.texts[0].is_none() || !up_to_date {
                    continue;
                }
                (told["proposal"], told["text"]) = (json!(i), json!(text(Some(n))));
                let input = json!({ "proposal": p.id, "input": of(&p.changes, Some(n)), "reason": "Better." });
                p.texts.push(Some(n));
                ("rules.amend", "rule.amend", ask(&who, "rules.amend", input))
            }
            _ if !all.is_empty() => {
                let i = rng.below(all.len());
                let p = &mut all[i];
                let now = p.texts.len();
                let shown = if rng.one_in(3) { 1 } else { now };
                // The same text again is another version of it here, which has to be read again.
                if shown != now && p.texts[shown - 1] == p.texts[now - 1] {
                    continue;
                }
                (told["proposal"], told["text"]) = (json!(i), json!(text(p.texts[shown - 1])));
                let answer = ask(&who, "rules.agree", json!({ "proposal": p.id, "version": shown }));
                if let Ok(r) = &answer {
                    p.open = false;
                    match p.texts[now - 1] {
                        Some(_) => drop(names.insert(p.rule.clone(), r["id"].as_str().unwrap().into())),
                        None => drop(names.remove(&p.rule)),
                    }
                }
                ("rules.agree", "rule.agree", answer)
            }
            _ => continue,
        };
        let (accepts, reply) = oracle.ask(spec, &who.member, 1000, &told);
        let at = format!("seed {seed}, step {step}, {op}");
        assert_eq!(answer.is_ok(), accepts, "{at}: {told}: {answer:?}, but the rule says {reply}");
        seen.entry(op).or_default()[usize::from(!accepts)] += 1;
        let refused =
            [("text_changed", "another text"), ("out_of_date", "another rule"), ("not_allowed", "not allowed")];
        if let Some((_, what)) = refused.into_iter().find(|(r, _)| reply["refused"] == *r) {
            seen.entry(what).or_default()[1] += 1;
        }
        let say: BTreeMap<String, String> = reply["state"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["rule"].as_str().unwrap().to_owned(), r["text"].as_str().unwrap().to_owned()))
            .collect();
        let rules = ask(&boss, "code.rules", json!({ "repo": repo })).unwrap();
        let is: BTreeMap<String, String> = names
            .iter()
            .map(|(rule, id)| {
                let r = rules["rules"].as_array().unwrap().iter().find(|r| id.ends_with(r["id"].as_str().unwrap()));
                (rule.clone(), format!("t{}", r.unwrap()["approvals"]))
            })
            .collect();
        assert_eq!((is, rules["rules"].as_array().unwrap().len()), (say, names.len()), "{at}");
    }
}
