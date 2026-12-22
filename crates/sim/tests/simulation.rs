//! Kernel and ticket guarantees under simulated failures.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use keel_kernel::Engine;
use keel_kernel::log::first_tampered;
use keel_kernel::store::MemStore;
use keel_kernel::{Actor, Level, Scope};
use keel_sim::{tickets, world};
use proptest::prelude::*;
use serde_json::json;
use std::sync::Arc;

/// Set KEEL_SEED to replay one history, or KEEL_SEEDS to try more.
#[test]
fn tickets_agree_with_the_model_through_failures() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let (from, to) = match number("KEEL_SEED") {
        Some(s) => (s, s + 1),
        None => (0, number("KEEL_SEEDS").unwrap_or(400)),
    };
    let mut total = tickets::Tally::default();
    // Each history has one thread and one seed. Different histories can run side by side.
    let next = std::sync::atomic::AtomicU64::new(from);
    let histories = || {
        let mut done = Vec::new();
        loop {
            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if seed >= to {
                return done;
            }
            done.push(tickets::run(seed, 60));
        }
    };
    let done: Vec<tickets::Tally> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..4).map(|_| s.spawn(histories)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    for t in done {
        total.accepted += t.accepted;
        total.refused += t.refused;
        total.repeated += t.repeated;
        total.expired += t.expired;
    }
    println!("seeds {from}..{to}: {total:?}");
    // A simulation that never reaches the interesting cases proves nothing.
    if to - from >= 100 {
        assert!(
            total.accepted > 1000 && total.refused > 1000 && total.repeated > 1000 && total.expired > 50,
            "{total:?}"
        );
    }
}

#[test]
fn the_reference_store_keeps_its_own_contract() {
    keel_sim::contract::check(&MemStore::default(), "r");
}

#[test]
fn any_change_to_history_shows() {
    let engine = Engine::new(keel_app::registry(), Arc::new(MemStore::default()));
    let w = world::found(&engine, "r");
    let boss = Actor::member(&w.owner, "api");
    for i in 0..5 {
        world::ask(&engine, "r", &boss, "tickets.create", json!({ "team": w.team, "title": "T" }), None, i).unwrap();
    }
    let (log, _) = engine.look("r", boss, 9, |v| v.log(0, 100)).unwrap();
    assert_eq!(first_tampered(&log), None);
    for i in 0..log.len() {
        let mut changed = log.clone();
        changed[i].actor.member = "someone else".into();
        assert_eq!(first_tampered(&changed), Some(i as u64 + 1));
        if i + 1 < log.len() {
            let mut shorter = log.clone();
            shorter.remove(i);
            assert!(first_tampered(&shorter).is_some());
        }
    }
}

/// G8 over the whole registry: whatever is asked, someone with no access to a private team gets
/// the same answer whether or not the thing they name exists.
#[test]
fn an_outsider_cannot_tell_what_is_there() {
    let build = |secret: bool| {
        let engine = Engine::new(keel_app::registry(), Arc::new(MemStore::default()));
        let w = world::found(&engine, "r");
        let boss = Actor::member(&w.owner, "api");
        let ask = |op: &str, input, now| world::ask(&engine, "r", &boss, op, input, None, now).unwrap().output;
        let guest = ask("access.add_member", json!({ "name": "G", "kind": "person", "role": "guest" }), 1)["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let team = if secret { "hidden" } else { "elsewhere" };
        ask("access.create_team", json!({ "name": "H", "handle": team, "visibility": "private" }), 1);
        let t = ask("tickets.create", json!({ "team": team, "title": "Secret" }), 1)["id"].as_str().unwrap().to_owned();
        (engine, guest, t)
    };
    let (with, guest, ticket) = build(true);
    let (without, same_guest, _) = build(false);
    assert_eq!(guest, same_guest);
    let actor = Actor::member(&guest, "mcp");
    for op in keel_app::registry().ops.values() {
        {
            let input = |t: &str| {
                json!({
                    "ticket": t, "other": t, "team": "hidden", "place": "team:hidden", "kind": "blocked_by", "epoch": 1,
                    "title": "T", "name": "N", "handle": "new", "hash": "a".repeat(64), "to": { "member": guest }, "level": "read",
                })
            };
            let a = world::ask(&with, "r", &actor, op.name, input(&ticket), None, 5);
            let b = world::ask(&without, "r", &actor, op.name, input("zzzzz"), None, 5);
            // Asked for its own things, such as a token, a guest succeeds in both.
            assert_eq!(a.map(|r| r.output), b.map(|r| r.output), "{} tells them apart", op.name);
        }
    }
}

fn level() -> impl Strategy<Value = (Level, &'static str)> {
    prop_oneof![
        Just((Level::None, "none")),
        Just((Level::Read, "read")),
        Just((Level::Write, "write")),
        Just((Level::Manage, "manage"))
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 200, failure_persistence: None, ..ProptestConfig::default() })]
    /// G9 through the real lookup: an agent is never above its sponsor, its own grant, or a limit.
    #[test]
    fn an_agent_is_never_above_its_sponsor_or_its_limits(own in level(), sponsor in level(), cap in level()) {
        let engine = Engine::new(keel_app::registry(), Arc::new(MemStore::default()));
        let w = world::found(&engine, "r");
        let boss = Actor::member(&w.owner, "api");
        let ask = |op: &str, input| world::ask(&engine, "r", &boss, op, input, None, 1).unwrap().output;
        let person = ask("access.add_member", json!({ "name": "P", "kind": "person" }))["id"].as_str().unwrap().to_owned();
        let agent = ask("access.add_member", json!({ "name": "A", "kind": "agent", "sponsor": person }))["id"].as_str().unwrap().to_owned();
        ask("access.create_team", json!({ "name": "H", "handle": "h", "visibility": "private" }));
        for (who, l) in [(&person, sponsor), (&agent, own)] {
            ask("access.give", json!({ "place": "team:h", "to": { "member": who }, "level": l.1 }));
        }
        let mut actor = Actor::member(&agent, "run");
        actor.caps.push(keel_kernel::Caps::only(cap.0));
        let (got, _) = engine.look("r", actor, 1, |v| v.level(&Scope::team("h"))).unwrap();
        prop_assert_eq!(got, own.0.min(sponsor.0).min(cap.0));
    }
}
