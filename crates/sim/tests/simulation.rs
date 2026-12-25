//! Kernel and ticket guarantees under simulated failures.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::log::first_tampered;
use kernel::store::MemStore;
use kernel::{Actor, Level, Scope};
use proptest::prelude::*;
use serde_json::json;
use sim::{
    access, added, approvals, code, deployments, doors, evidence, exchanges, find, inbox, leaks, memories, pulls,
    queue, rulebook, runs, tickets, trust, world,
};
use std::sync::Arc;

/// Runs one history for each seed. Set SIM_SEED to replay one, or SIM_SEEDS to try more. Says
/// whether there were enough for the tally to mean something.
fn histories<T: Send>(usual: u64, one: impl Fn(u64) -> T + Sync) -> (Vec<T>, bool) {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let (from, to) = match number("SIM_SEED") {
        Some(s) => (s, s + 1),
        None => (0, number("SIM_SEEDS").unwrap_or(usual)),
    };
    // Each history has one thread and one seed. Different histories can run side by side.
    let next = std::sync::atomic::AtomicU64::new(from);
    let some = || {
        let mut done = Vec::new();
        loop {
            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if seed >= to {
                return done;
            }
            done.push(one(seed));
        }
    };
    let done = std::thread::scope(|s| {
        let threads: Vec<_> = (0..4).map(|_| s.spawn(some)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    (done, to - from >= 100)
}

#[test]
fn tickets_agree_with_the_model_through_failures() {
    let mut total = tickets::Tally::default();
    let (done, enough) = histories(400, |seed| tickets::run(seed, 80));
    for t in done {
        total.add(t);
    }
    println!("{total:?}");
    // A simulation that never reaches the interesting cases proves nothing.
    if enough {
        assert!(
            total.accepted > 5000
                && total.refused > 2000
                && total.repeated > 2000
                && total.expired > 500
                && total.circles > 500
                && total.completed > 300
                && total.by_pulls > 100
                && total.stopped > 500
                && total.judged > 5000,
            "{total:?}"
        );
    }
}

/// ACC-3, ACC-5, ACC-12, G9: who may change access, and what everyone can then do.
#[test]
fn access_agrees_with_the_model_through_failures() {
    let mut total = access::Tally::default();
    let (done, enough) = histories(300, |seed| access::run(seed, 70));
    for t in done {
        total.changed += t.changed;
        total.refused += t.refused;
        total.agent_stopped_from_raising += t.agent_stopped_from_raising;
        total.agent_stopped_from_taking += t.agent_stopped_from_taking;
        total.paused += t.paused;
        total.taken_over += t.taken_over;
        total.kept_the_last_owner += t.kept_the_last_owner;
        total.placed += t.placed;
        total.circles += t.circles;
    }
    println!("{total:?}");
    if enough {
        let least = [
            total.changed,
            total.refused,
            total.agent_stopped_from_raising,
            // Rare, because an agent has to manage everyone, and a person something.
            total.agent_stopped_from_taking * 2,
            total.paused,
            // Rare, because someone has to have left first.
            total.taken_over * 4,
            total.kept_the_last_owner,
            total.placed,
            total.circles,
        ];
        assert!(least.iter().all(|n| *n > 50), "{total:?}");
    }
}

/// ACC-1, ACC-2, ACC-9, ACC-10: who is signed in as whom, and where they belong.
#[test]
fn accounts_agree_with_the_model_through_failures() {
    let mut total = sim::accounts::Tally::default();
    let (done, enough) = histories(300, |seed| sim::accounts::run(seed, 120));
    for t in done {
        total.signed_up += t.signed_up;
        total.signed_in += t.signed_in;
        total.kept_out += t.kept_out;
        total.needs_person += t.needs_person;
        total.joined += t.joined;
        total.recovered += t.recovered;
        total.recovery_stopped += t.recovery_stopped;
        total.deleted += t.deleted;
        total.needs_owner += t.needs_owner;
    }
    println!("{total:?}");
    if enough {
        let least = [
            total.signed_up,
            total.signed_in,
            total.kept_out,
            total.needs_person,
            total.joined,
            total.recovered,
            total.recovery_stopped,
            total.deleted,
            total.needs_owner * 5,
        ];
        assert!(least.iter().all(|n| *n > 50), "{total:?}");
    }
}

/// ACC-14: content is untrusted, and stays so, exactly when a separately written model says.
#[test]
fn trust_agrees_with_the_model_through_failures() {
    let mut total = trust::Tally::default();
    let (done, enough) = histories(400, |seed| trust::run(seed, 60));
    for t in done {
        total.untrusted_read += t.untrusted_read;
        total.accepted += t.accepted;
        total.not_accepted += t.not_accepted;
        total.kept_by_rewriting += t.kept_by_rewriting;
        total.clean_runs += t.clean_runs;
    }
    println!("{total:?}");
    if enough {
        let least =
            [total.untrusted_read, total.accepted, total.not_accepted, total.kept_by_rewriting, total.clean_runs];
        assert!(least.iter().all(|n| *n > 300), "{total:?}");
    }
}

/// FAC-27: nobody can read what a run wrote without being able to read all that it read, except by the
/// two exceptions. FAC-13: what each run read is exactly what a separately written model says.
#[test]
fn results_do_not_leak_through_failures() {
    let mut total = leaks::Tally::default();
    let (done, enough) = histories(400, |seed| leaks::run(seed, 60));
    for t in done {
        total.written += t.written;
        total.written_elsewhere += t.written_elsewhere;
        total.refused += t.refused;
        total.allowed += t.allowed;
        total.approved += t.approved;
        total.known += t.known;
        total.unknown += t.unknown;
    }
    println!("{total:?}");
    if enough {
        let least = [
            total.written,
            total.written_elsewhere,
            total.refused,
            total.allowed,
            total.approved,
            total.known,
            total.unknown,
        ];
        assert!(least.iter().all(|n| *n > 100), "{total:?}");
    }
}

/// FAC-28: only what a person who manages the repository agreed to counts, word for word, whoever
/// proposes, changes, declines and agrees meanwhile.
#[test]
fn only_rules_that_a_person_agreed_to_count() {
    let (done, enough) = histories(200, |seed| rulebook::run(seed, 60));
    let sum = |f: fn(&rulebook::Tally) -> usize| done.iter().map(f).sum::<usize>();
    println!("{} proposed, {} agreed to", sum(|t| t.proposed), sum(|t| t.agreed));
    if enough {
        for (what, n) in [
            ("agreed to", sum(|t| t.agreed)),
            ("tried by a program", sum(|t| t.not_a_person)),
            ("agreed to with an older text", sum(|t| t.other_text)),
            ("written for an older rule", sum(|t| t.other_rule)),
            ("ended", sum(|t| t.ended)),
        ] {
            assert!(n > 20, "only {n} were {what}");
        }
    }
}

/// CODE-18: an agent does no more than every agent that added it, directly or through others, may do now
/// and could do then, until a person takes it over.
#[test]
fn an_agent_does_no_more_than_whoever_added_it() {
    let (done, enough) = histories(200, |seed| added::run(seed, 40));
    let sum = |f: fn(&added::Tally) -> usize| done.iter().map(f).sum::<usize>();
    println!("{} added by agents, {} held back", sum(|t| t.added), sum(|t| t.held_back));
    if enough {
        for (what, n) in [
            ("added through others", sum(|t| t.deep)),
            ("held back", sum(|t| t.held_back)),
            ("taken over", sum(|t| t.taken_over)),
        ] {
            assert!(n > 20, "only {n} were {what}");
        }
    }
}

/// FAC-9: what needs an approval is done once, as a person approved it, and only while nothing that it
/// touches has changed.
#[test]
fn an_action_that_needs_approval_happens_only_as_approved() {
    let (done, enough) = histories(200, |seed| approvals::run(seed, 80));
    let sum = |f: fn(&approvals::Tally) -> usize| done.iter().map(f).sum::<usize>();
    println!("{} asked, {} answered, {} done", sum(|t| t.asked), sum(|t| t.answered), sum(|t| t.done));
    if enough {
        for (what, n) in [
            ("done with an approval", sum(|t| t.done)),
            ("refused again", sum(|t| t.refused)),
            ("too late or about something that changed", sum(|t| t.late)),
        ] {
            assert!(n > 20, "only {n} were {what}");
        }
    }
}

/// FAC-29: what agents told each other is grouped and counted as a separately written model has it,
/// and nobody is shown a message, or a retelling of one, that they cannot read where it was written.
#[test]
fn what_agents_told_each_other_is_counted_right_and_shown_only_to_those_who_can_read_it() {
    let (done, enough) = histories(150, |seed| exchanges::run(seed, 60));
    let sum = |f: fn(&exchanges::Tally) -> usize| done.iter().map(f).sum::<usize>();
    let least = [
        ("shown", sum(|t| t.shown)),
        ("hidden", sum(|t| t.hidden)),
        ("groups of several conversations", sum(|t| t.joined)),
        ("retold and shown", sum(|t| t.retold)),
        ("retold for others only", sum(|t| t.withheld)),
        ("retold from something that is gone", sum(|t| t.gone)),
        ("not retold, because the server stopped", sum(|t| t.failed)),
    ];
    println!("{least:?}");
    if enough {
        for (what, n) in least {
            assert!(n > 20, "only {n} were {what}");
        }
    }
}

/// FAC-18: what an agent remembers is shown to, and used for, exactly those that a separately written
/// model allows, while access, sponsors and places change.
#[test]
fn memories_stay_with_those_who_may_know() {
    let (done, enough) = histories(400, |seed| memories::run(seed, 80));
    let sum = |f: fn(&memories::Tally) -> usize| done.iter().map(f).sum::<usize>();
    let least = [
        ("shown", sum(|t| t.shown)),
        ("hidden", sum(|t| t.hidden)),
        ("of removed places", sum(|t| t.of_removed)),
        ("hidden by the sponsor", sum(|t| t.by_sponsor)),
        ("held back", sum(|t| t.held_back)),
        ("removed", sum(|t| t.removed)),
        ("accepted", sum(|t| t.accepted)),
        ("refused", sum(|t| t.refused)),
    ];
    println!("{least:?}");
    assert!(!enough || least.iter().all(|(_, n)| *n > 30), "{least:?}");
}

/// Random workflows keep every promise while machines die, replies are lost and people interfere.
#[test]
fn runs_keep_their_promises_through_failures() {
    let mut t = runs::Tally::default();
    let (done, enough) = histories(600, |seed| runs::run(seed, 80));
    done.into_iter().for_each(|one| t.add(one));
    println!("{t:?}");
    if enough {
        let common = [
            t.succeeded,
            t.failed,
            t.cancelled,
            t.not_started,
            t.acts,
            t.lost_machines,
            t.cleaned_up,
            t.scheduled,
            t.calls,
            t.unknown,
            t.secrets,
            t.answers,
            t.commands,
        ];
        let rare = [
            t.loops,
            t.late_results,
            t.paused,
            t.retried,
            t.out_of_money,
            t.emergencies,
            t.not_cleaned_up,
            t.folded,
            t.unused_answers,
            t.refused_things,
            t.fell_back,
            t.steered,
            t.agents_done,
            t.helped,
            t.lost_commands,
        ];
        assert!(common.iter().all(|n| *n > 200) && rare.iter().all(|n| *n >= 10), "{t:?}");
        assert!(t.judged > 10_000 && t.caught.len() == 6 && t.caught.values().all(|n| *n >= 10), "{t:?}");
    }
}

#[test]
fn branches_move_only_as_their_rules_allow_through_failures() {
    // With 600, about 300 branches move under a rule with a check, which is as few as are asked for below.
    let (done, many) = histories(800, |seed| code::run(seed, 80));
    let mut total = code::Tally::default();
    for t in done {
        total.moved += t.moved;
        total.refused += t.refused;
        total.checked += t.checked;
        total.unchecked += t.unchecked;
        total.queued += t.queued;
        total.waived += t.waived;
        total.edited += t.edited;
        total.overtaken += t.overtaken;
        total.unsigned += t.unsigned;
        total.critical += t.critical;
    }
    println!("{total:?}");
    if many {
        let edits = total.edited > 500 && total.overtaken > 200 && total.unsigned > 200 && total.critical > 100;
        assert!(edits, "{total:?}");
        let enough = total.moved > 3000 && total.refused > 3000 && total.checked > 300 && total.unchecked > 300;
        assert!(enough && total.queued > 200 && total.waived > 100, "{total:?}");
    }
}

/// G6, G7, EV-4 to EV-9, EV-11, EV-26: what the page says about a claim is what follows from what
/// happened, and from nothing else.
#[test]
fn claims_stand_as_the_model_says_through_failures() {
    let mut total = evidence::Tally::default();
    let (done, enough) = histories(300, |seed| evidence::run(seed, 40, &mut evidence::judge));
    for t in done {
        total.add(t);
    }
    println!("{total:?}");
    if enough {
        assert!(total.least() > 100, "{total:?}");
    }
}

#[test]
fn the_reference_store_keeps_its_own_contract() {
    sim::contract::check(&[&MemStore::default()], "r");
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

/// G12, CHAT-16: every device ends up with the same conversation, whatever it missed.
#[test]
fn chat_agrees_with_the_model_through_failures_and_lost_connections() {
    let mut total = sim::chat::Tally::default();
    let (done, enough) = histories(400, |seed| sim::chat::run(seed, 80));
    for t in done {
        total.accepted += t.accepted;
        total.refused += t.refused;
        total.caught_up += t.caught_up;
        total.in_parts += t.in_parts;
        total.expired += t.expired;
        total.corrected += t.corrected;
        total.scheduled += t.scheduled;
        total.found += t.found;
    }
    println!("{total:?}");
    if enough {
        let least = [
            total.accepted,
            total.refused,
            total.caught_up,
            total.in_parts,
            total.expired,
            total.corrected,
            total.scheduled,
            total.found,
        ];
        assert!(least.iter().all(|n| *n > 500), "{total:?}");
    }
}

/// How much happened in all is no secret, because every answer says its position in the log. This
/// makes it the same in both.
fn as_long(one: &kernel::Engine, other: &kernel::Engine, owner: &str) {
    let length = |e: &kernel::Engine| e.look("r", Actor::nobody("system"), 1, |v| v.position()).unwrap().0;
    let most = length(one).max(length(other));
    for e in [one, other] {
        while length(e) < most {
            let name = format!("Core {}", length(e));
            let rename = json!({ "team": "core", "name": name });
            world::ask(e, "r", &Actor::member(owner, "api"), "access.change_team", rename, None, 1).unwrap();
        }
    }
}

/// G8 over the whole registry: whatever is asked, someone with no access to a private team gets
/// the same answer whether or not the thing they name exists.
#[test]
fn an_outsider_cannot_tell_what_is_there() {
    let build = |secret: bool| {
        let vault = workflows::vault::Vault::new(vec![[7; 32]]).unwrap();
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone()).with(vault);
        let w = world::found(&engine, "r");
        let boss = Actor { in_person: true, ..Actor::member(&w.owner, "api") };
        let ask = |op: &str, input, now| world::ask(&engine, "r", &boss, op, input, None, now).unwrap().output;
        let guest = ask("access.add_member", json!({ "name": "G", "kind": "person", "role": "guest" }), 1)["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let team = if secret { "hidden" } else { "elsewhere" };
        ask("access.create_team", json!({ "name": "H", "handle": team, "visibility": "private" }), 1);
        let repo = if secret { "secret-code" } else { "other-code" };
        ask(
            "connections.connect",
            json!({ "service": "jira", "id": team, "address": "https://x.example", "key": "a@b.c:key", "private": true }),
            1,
        );
        let repo = ask("code.create", json!({ "name": repo, "visibility": "private" }), 1)["id"].clone();
        let mut entry = String::from("none");
        if secret {
            let push = |branch, parents: &[objects::Oid], text| {
                let p =
                    world::Pushing { repo: repo.as_str().unwrap(), branch, from: None, parents, files: &[("a", text)] };
                world::push(&engine, &files, "r", &boss, &p, 1).unwrap()
            };
            let first = push("main", &[], "1");
            let head = push("topic", &[first], "2");
            ask("pulls.create", json!({ "repo": repo, "branch": "topic", "title": "P", "description": "D" }), 1);
            let rule = json!({ "pattern": "main", "queue": true, "checks": ["test"] });
            ask("code.set_rule", json!({ "repo": repo, "rule": rule, "reason": "We agreed on it." }), 1);
            entry = ask("queue.add", json!({ "pull": 1, "head": head }), 1)["entry"]["id"].as_str().unwrap().to_owned();
        }
        let t = ask("tickets.create", json!({ "team": team, "title": "Secret" }), 1)["id"].as_str().unwrap().to_owned();
        let text = "name = 'Secret'\n[[on]]\nby_hand = true\n[[steps]]\nid = 'a'\nrun = 'true'\n";
        let saved = ask("workflows.save", json!({ "place": format!("team:{team}"), "text": text }), 1);
        let workflow = saved["id"].as_str().unwrap().to_owned();
        ask("workflows.turn_on", json!({ "workflow": workflow }), 1);
        let run = ask("workflows.start", json!({ "workflow": workflow }), 1)["id"].as_str().unwrap().to_owned();
        (engine, (w.owner, guest), [t, workflow, run, entry])
    };
    let (with, (owner, guest), hidden) = build(true);
    let (without, same_people, _) = build(false);
    assert_eq!((&owner, &guest), (&same_people.0, &same_people.1));
    let actor = Actor::member(&guest, "mcp");
    for op in app::registry().ops.values() {
        {
            let input = |[t, w, r, e]: [&str; 4]| {
                json!({
                    "ticket": t, "other": t, "team": "hidden", "place": "team:hidden", "kind": "blocked_by", "epoch": 1,
                    "workflow": w, "run": r, "connection": "hidden", "tools": [], "at": 0, "ok": true, "text": "name = 'N'",
                    "title": "T", "name": "N", "handle": "new", "hash": "a".repeat(64), "to": { "member": guest }, "level": "read",
                    "repo": "secret-code", "rule": { "pattern": "main" }, "id": "none", "moves": [{ "name": "refs/heads/x" }],
                    "pull": 1, "branch": "topic", "review": 1, "reason": "R", "head": "0".repeat(40), "who": [], "on": true, "closes": [t],
                    "entry": e, "subject": format!("ticket:{t}"), "about": [format!("ticket:{t}")], "choice": "follow", "seen": 1, "until": 1000, "urgent": true, "days": 7,
                })
            };
            as_long(&with, &without, &owner);
            let a = world::ask(&with, "r", &actor, op.name, input(hidden.each_ref().map(String::as_str)), None, 5);
            let b = world::ask(&without, "r", &actor, op.name, input(["zzzzz"; 4]), None, 5);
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
        let agent = ask("access.add_member", json!({ "name": "A", "kind": "agent", "sponsor": { "member": person } }))["id"].as_str().unwrap().to_owned();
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

/// LIFE-7, CI-12, CI-13: one deployment at a time, none without approval, and what is called live is
/// what runs there.
#[test]
fn deployments_keep_their_promises_through_failures() {
    let (done, enough) = histories(120, |seed| deployments::run(seed, 400));
    let mut total = [0; 10];
    for t in &done {
        for (sum, n) in total.iter_mut().zip(t.all()) {
            *sum += n;
        }
    }
    println!("live, rolled back, after live, failed, withdrawn, rejected, gave way, paused, promoted, lost: {total:?}");
    assert!(!enough || total.iter().all(|n| *n >= 10), "{total:?}");
}

#[test]
fn previews_and_terminals_are_open_only_for_as_long_and_whom_they_should() {
    let (done, enough) = histories(120, |seed| doors::run(seed, 300));
    let mut total = [0; 9];
    for t in &done {
        for (sum, n) in total.iter_mut().zip(t) {
            *sum += n;
        }
    }
    println!("opened, terminals, visits, by hand, by newer, by time, over, again, lost: {total:?}");
    assert!(!enough || total.iter().all(|n| *n >= 10), "{total:?}");
}

#[test]
fn pull_requests_merge_exactly_when_nothing_is_missing_through_failures() {
    let (done, many) = histories(300, |seed| pulls::run(seed, 150));
    let mut t = pulls::Tally::default();
    done.into_iter().for_each(|d| t.add(d));
    println!("{t:?}");
    if many {
        let merged = t.opened > 700 && t.merged > 100 && t.by_itself > 80 && t.waived > 8;
        let ruled = t.held > 300 && t.discounted > 1000 && t.approved > 60 && t.checked > 50 && t.conflicts > 500;
        assert!(merged && ruled, "{t:?}");
    }
}

/// G1, G2, MQ-1 to MQ-7, MQ-10, MQ-13, MQ-14, LIFE-2.
#[test]
fn only_what_passed_lands_and_only_the_responsible_leave_through_failures() {
    let (done, many) = histories(200, |seed| queue::run(seed, 150));
    let mut t = queue::Tally::default();
    done.into_iter().for_each(|d| t.add(d));
    println!("{t:?}");
    if many {
        let landed = t.merged > 400 && t.together > 50 && t.retried > 70 && t.by_itself > 60;
        let left = t.failed > 90 && t.conflicts > 100 && t.explained > 120 && t.policy > 130 && t.changed > 200;
        let rare = t.unlucky > 4 && t.timed_out > 10 && t.worn_out > 10 && t.retested > 200 && t.overtaken > 100;
        assert!(landed && left && rare && t.judged > 1000, "{t:?}");
    }
}

/// NAV-3, NAV-11, G8 for notifications.
#[test]
fn everyone_is_told_what_concerns_them_once_through_failures() {
    let (done, many) = histories(200, |seed| inbox::run(seed, 150));
    let mut t = inbox::Tally::default();
    done.into_iter().for_each(|d| t.add(d));
    println!("{t:?}");
    if many {
        let quiet = t.muted > 300 && t.off > 300 && t.hidden > 100;
        let moved = t.settled > 500 && t.unseen > 80 && t.cleared > 600 && t.put_off > 120 && t.came_back > 80;
        assert!(t.told > 2000 && quiet && moved && t.brought_back > 50 && t.again > 5, "{t:?}");
    }
}

/// NAV-5, G8. Once the log was read, everyone finds exactly what they can read, and before that
/// nobody is shown anything they cannot, or as it was.
#[test]
fn everyone_finds_all_they_can_read_and_nothing_else_through_failures() {
    let (done, many) = histories(150, |seed| find::run(seed, 60));
    let sum = |f: fn(&find::Tally) -> usize| done.iter().map(f).sum::<usize>();
    let counts = [sum(|t| t.found), sum(|t| t.hidden), sum(|t| t.old), sum(|t| usize::try_from(t.failed).unwrap())];
    println!("found, hidden, old, failed: {counts:?}");
    assert!(!many || counts[0] > 2000 && counts[1..].iter().all(|n| *n > 200), "{counts:?}");
}
