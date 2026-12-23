//! Kernel and ticket guarantees under simulated failures.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::log::first_tampered;
use kernel::store::MemStore;
use kernel::{Actor, Level, Scope};
use proptest::prelude::*;
use serde_json::json;
use sim::{runs, tickets, world};
use std::sync::Arc;

/// Set SIM_SEED to replay one history, or SIM_SEEDS to try more.
fn seeds(usual: u64) -> (u64, u64) {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    match number("SIM_SEED") {
        Some(s) => (s, s + 1),
        None => (0, number("SIM_SEEDS").unwrap_or(usual)),
    }
}
fn side_by_side<T: Send>(from: u64, to: u64, one: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicU64::new(from);
    let histories = || {
        let mut done = Vec::new();
        loop {
            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if seed >= to {
                return done;
            }
            done.push(one(seed));
        }
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..4).map(|_| s.spawn(histories)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

/// Random workflows keep every promise while machines die, replies are lost and people interfere.
#[test]
fn runs_keep_their_promises_through_failures() {
    let (from, to) = seeds(300);
    let mut total = runs::Tally::default();
    side_by_side(from, to, |seed| runs::run(seed, 80)).into_iter().for_each(|t| total.add(t));
    println!("seeds {from}..{to}: {total:?}");
    if to - from >= 100 {
        let t = total;
        let common = [t.succeeded, t.failed, t.cancelled, t.not_started, t.acts, t.lost_machines, t.cleaned_up];
        let rare = [t.loops, t.late_results, t.paused, t.retried, t.out_of_money, t.emergencies, t.not_cleaned_up];
        assert!(common.iter().all(|n| *n > 200) && rare.iter().all(|n| *n >= 10), "{t:?}");
    }
}

#[test]
fn tickets_agree_with_the_model_through_failures() {
    let (from, to) = seeds(400);
    let mut total = tickets::Tally::default();
    // Each history has one thread and one seed. Different histories can run side by side.
    for t in side_by_side(from, to, |seed| tickets::run(seed, 60)) {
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
    sim::contract::check(&MemStore::default(), "r");
}

#[test]
fn any_change_to_history_shows() {
    let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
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
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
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
    for op in app::registry().ops.values() {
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
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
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
        actor.caps.push(kernel::Caps::only(cap.0));
        let (got, _) = engine.look("r", actor, 1, |v| v.level(&Scope::team("h"))).unwrap();
        prop_assert_eq!(got, own.0.min(sponsor.0).min(cap.0));
    }
}
