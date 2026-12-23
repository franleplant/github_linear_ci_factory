//! Pages are only given something new when what they read was written to (`kernel::watch`). Here
//! every operation is used at random, and each answer that is said to be the same still is.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::Actor;
use kernel::engine::Answered;
use kernel::op::Run;
use kernel::store::MemStore;
use kernel::watch::Watched;
use serde_json::{Value, json};
use sim::inputs::{self, Seen};
use sim::rng::Rng;
use sim::world;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Always the same, because time passing is not something that is written.
const NOW: u64 = 1_800_000_000_000;

struct Open {
    who: Actor,
    op: String,
    input: Value,
    answer: Answered,
}

#[test]
fn an_answer_changes_only_when_something_it_read_was_written() {
    let mut same = 0;
    let (mut changed, mut asked, mut done) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    // Enough that what is asserted at the end still holds with every operation the product has gained.
    for seed in 0..40 {
        let mut rng = Rng(seed);
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = Actor::member(&world::found(&engine, "r").owner, "api");
        let mut seen = Seen::first();
        let mut people = vec![owner.clone()];
        // One in the team, one who is only in the organization, and an agent.
        for (n, kind) in ["person", "person", "agent"].into_iter().enumerate() {
            let input = json!({ "name": format!("Someone {n}"), "kind": kind });
            let m = world::ask(&engine, "r", &owner, "access.add_member", input, None, NOW).unwrap().output;
            let id = m["id"].as_str().unwrap();
            seen.add("member", id);
            people.push(Actor::member(id, "api"));
            if n != 1 {
                let input = json!({ "team": "core", "member": id });
                world::ask(&engine, "r", &owner, "access.add_to_team", input, None, NOW).unwrap();
            }
        }
        let ops: Vec<_> = engine.registry().ops.values().filter(|o| !o.personal).cloned().collect();
        let (questions, changes): (Vec<_>, Vec<_>) = ops.iter().partition(|o| matches!(o.run, Run::Query(_)));
        let mut open: BTreeMap<u64, Open> = BTreeMap::new();
        let mut watched = Watched::default();
        let mut version = engine.written("r", 0).unwrap().version;
        // As many tries for each, however many operations there are.
        for step in 0..4 * ops.len() as u64 {
            // The owner most of the time, because others are refused more often.
            let who = if rng.one_in(3) { people[rng.below(people.len())].clone() } else { owner.clone() };
            let of = if rng.one_in(2) { &questions } else { &changes };
            let op = of[rng.below(of.len())];
            let schema = op.input.clone().to_value();
            let input = inputs::make(&mut rng, &seen, &schema, &schema, "");
            if let Run::Query(_) = op.run {
                let Ok(answer) = engine.answer("r", who.clone(), op.name, &input, NOW) else { continue };
                seen.learn_from(op.name, &op.output.clone().to_value(), &answer.output);
                asked.insert(op.name);
                watched.put(step, answer.from.clone());
                open.insert(step, Open { who, op: op.name.into(), input, answer });
                if open.len() > 60 {
                    let oldest = *open.keys().next().unwrap();
                    open.remove(&oldest);
                    watched.remove(oldest);
                }
                continue;
            }
            let Ok(reply) = world::ask(&engine, "r", &who, op.name, input, None, NOW) else { continue };
            seen.learn_from(op.name, &op.output.clone().to_value(), &reply.output);
            done.insert(op.name);
            let written = engine.written("r", version).unwrap();
            version = written.version;
            let touched = watched.touched(&written.keys.unwrap());
            let mut refused = Vec::new();
            for (id, o) in &mut open {
                let again = engine.answer("r", o.who.clone(), &o.op, &o.input, NOW);
                if again.as_ref().is_ok_and(|a| a.output == o.answer.output) {
                    same += usize::from(!touched.contains(id));
                } else {
                    let what = format!(
                        "{} {} after {}, seed {seed}: {:?} was {}",
                        o.op,
                        o.input,
                        op.name,
                        again.as_ref().map(|a| a.output.to_string()),
                        o.answer.output
                    );
                    assert!(touched.contains(id), "nobody was told of a change to {what}");
                    changed.insert(o.op.clone());
                }
                match again {
                    _ if !touched.contains(id) => {}
                    Ok(a) => {
                        watched.put(*id, a.from.clone());
                        o.answer = a;
                    }
                    Err(_) => refused.push(*id),
                }
            }
            // The page asks again itself, and shows the refusal.
            for id in refused {
                open.remove(&id);
                watched.remove(id);
            }
        }
    }
    println!(
        "{} questions were asked, {} changed by {} operations, {same} times nothing was read again",
        asked.len(),
        changed.len(),
        done.len()
    );
    assert!(asked.len() > 70 && changed.len() > 30 && done.len() > 60 && same > 100_000);
}
