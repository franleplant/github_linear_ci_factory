//! The product and the proved ticket rules in `spec/lean` are given the same requests, one after
//! another, and have to agree on every answer and every ticket. The Lean oracle runs the very
//! function its theorems are about.
//!
//! `scripts/check.sh spec` builds the oracle and runs this. Alone, it needs ORACLE to say where the
//! oracle is, so it is ignored in an ordinary test run.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, Scope};
use serde_json::{Value, json};
use sim::evidence::{Fact, Said, Verdict};
use sim::rng::Rng;
use sim::world;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use tickets::model::{Pull, PullState};

#[path = "oracle/queue.rs"]
mod merging;
#[path = "oracle/rules.rs"]
mod oversight;

struct Oracle(Child, ChildStdin, BufReader<ChildStdout>);
impl Oracle {
    fn start() -> Oracle {
        let path = std::env::var("ORACLE").expect("set ORACLE to the program built in spec/lean");
        let mut child = Command::new(path).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (to, from) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        Oracle(child, to, BufReader::new(from))
    }
    /// Whether it accepts, and every ticket afterwards.
    fn ask(&mut self, op: &str, actor: &str, now: u64, input: &Value) -> (bool, Value) {
        writeln!(self.1, "{}", json!({ "op": op, "actor": actor, "now": now, "input": input })).unwrap();
        if std::env::var("TRACE").is_ok() {
            eprintln!("> {op} {input}");
        }
        let mut line = String::new();
        self.2.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert!(reply.get("error").is_none(), "the oracle did not understand {op} {input}: {reply}");
        (reply["ok"] == true, reply)
    }
}
impl Drop for Oracle {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const REALM: &str = "r";

struct Product {
    engine: Engine,
    boss: Actor,
    team: String,
    agents: Vec<Actor>,
    keys: usize,
}
impl Product {
    fn start() -> Product {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let w = world::found(&engine, REALM);
        let boss = Actor::member(&w.owner, "api");
        let mut p = Product { engine, boss, team: w.team, agents: Vec::new(), keys: 0 };
        for i in 0..3 {
            let boss = p.boss.clone();
            let m = p.ask(&boss, "access.add_member", json!({ "name": format!("Agent {i}"), "kind": "agent" }), 0);
            let id = m.unwrap()["id"].as_str().unwrap().to_owned();
            let give = json!({ "place": format!("team:{}", p.team), "to": { "member": id }, "level": "write" });
            p.ask(&boss, "access.give", give, 0).unwrap();
            p.agents.push(Actor::member(&id, "mcp"));
        }
        p
    }
    fn ask(&mut self, who: &Actor, op: &str, input: Value, now: u64) -> Result<Value, String> {
        self.keys += 1;
        match world::ask(&self.engine, REALM, who, op, input, Some(self.keys.to_string()), now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(e) => panic!("{op}: {e:?}"),
        }
    }
    fn pull(&self, id: &str, ticket: &str, (state, needs_work): (PullState, bool), by: Option<&Actor>, now: u64) {
        let pull = Pull {
            id: id.into(),
            scope: Scope::team(&self.team),
            title: id.into(),
            branch: id.into(),
            state,
            needs_work,
            counts: true,
            closes: vec![ticket.into()],
            after: vec![],
            waiting_since: None,
            given_back_at: None,
            merged: None,
        };
        let by = by.cloned();
        self.engine
            .system(REALM, "pulls.report", now, move |tx| {
                tickets::outside::pull_changed(tx, pull.clone(), by.as_ref()).map(|()| Value::Null)
            })
            .unwrap();
    }
}

/// How often each request was accepted and refused.
type Seen = BTreeMap<&'static str, [usize; 2]>;

fn compare_one(seed: u64, oracle: &mut Oracle, seen: &mut Seen) {
    let mut rng = Rng(seed);
    let mut product = Product::start();
    oracle.ask("reset", "s", 0, &json!({}));
    let (mut now, mut ids) = (1000, Vec::<String>::new());
    // The pull request that has each ticket in review.
    let mut open: BTreeMap<String, String> = BTreeMap::new();
    let mut state = json!([]);
    let mut links: Vec<(usize, String, String)> = Vec::new();
    for step in 0..60 {
        now += [0, 1, 1000, 5000, 30_000][rng.below(5)];
        let (_, listed) = oracle.ask("ticket.list", "s", now, &json!({}));
        state = if listed["state"].is_null() { state } else { listed["state"].clone() };
        let mut who = product.agents[rng.below(3)].clone();
        let at = |what: &str| format!("seed {seed}, step {step}, {what}");
        if ids.len() < 3 || (ids.len() < 7 && rng.one_in(8)) {
            let input = json!({ "team": product.team, "title": format!("T{step}"), "unrelated": true });
            let made = product.ask(&who, "tickets.create", input, now).unwrap();
            let id = made.get("ticket").unwrap_or(&made)["id"].as_str().unwrap().to_owned();
            assert!(oracle.ask("ticket.create", "s", now, &json!({ "ticket": id })).0);
            ids.push(id);
            continue;
        }
        let (a, b) = (ids[rng.below(ids.len())].clone(), ids[rng.below(ids.len())].clone());
        let t = state.as_array().unwrap().iter().find(|t| t["id"] == a.as_str()).unwrap().clone();
        // Mostly the holder gets on with it.
        if let Some(h) = product.agents.iter().find(|x| t["holder"] == x.member.as_str())
            && !rng.one_in(4)
        {
            who = h.clone();
        }
        let me = who.member.clone();
        let mine = t["holder"] == me.as_str();
        let claim = if rng.one_in(5) { rng.below(4) as u64 } else { t["claim"].as_u64().unwrap() };
        let holder = |op: &'static str, spec: &'static str| {
            (op, spec, json!({ "ticket": a, "epoch": claim }), json!({ "ticket": a, "claim": claim }))
        };
        let (op, spec, input, told) = match rng.below(18) {
            0 | 1 => (
                "tickets.claim",
                "ticket.claim",
                json!({ "ticket": a, "minutes": 1 }),
                json!({ "ticket": a, "lease_ms": 60_000 }),
            ),
            2 | 3 => {
                let removes = rng.one_in(3);
                let (mut k, mut a, mut b) = (rng.below(2), a.clone(), b);
                if removes && !links.is_empty() && !rng.one_in(3) {
                    (k, a, b) = links[rng.below(links.len())].clone();
                }
                let (kind, theirs) = [("blocked_by", "blocks"), ("child_of", "parent")][k];
                let link = json!({ "ticket": a, "kind": kind, "other": b });
                let told = json!({ "kind": theirs, "from": a, "to": b });
                links.retain(|l| *l != (k, a.clone(), b.clone()));
                if !removes {
                    links.push((k, a, b));
                }
                if removes {
                    ("tickets.unlink", "ticket.unlink", link, told)
                } else {
                    ("tickets.link", "ticket.link", link, told)
                }
            }
            4 => (
                "tickets.link",
                "ticket.link",
                json!({ "ticket": a, "kind": "duplicate_of", "other": b }),
                json!({ "kind": "duplicate", "from": a, "to": b }),
            ),
            5 => {
                let until = now + [1, 50_000][rng.below(2)];
                (
                    "tickets.put_off",
                    "ticket.put_off",
                    json!({ "ticket": a, "until": until }),
                    json!({ "ticket": a, "until": until }),
                )
            }
            6 => {
                let (op, spec, mut input, told) = holder("tickets.renew", "ticket.renew");
                input["minutes"] = json!(1);
                (op, spec, input, told)
            }
            7 => holder("tickets.release", "ticket.release"),
            8 | 9 => holder("tickets.finish", "ticket.finish"),
            10 => {
                let (op, spec, mut input, told) = holder("tickets.cancel", "ticket.cancel");
                input["reason"] = json!("Not needed.");
                // Someone who never held it sends no number.
                if claim == 0 {
                    input.as_object_mut().unwrap().remove("epoch");
                }
                (op, spec, input, told)
            }
            11 => ("tickets.reopen", "ticket.reopen", json!({ "ticket": a }), json!({ "ticket": a })),
            // The rest are what pull requests do.
            12..=15 if t["status"] == "in_progress" && mine => {
                assert!(oracle.ask("ticket.review", &me, now, &json!({ "ticket": a, "claim": t["claim"] })).0);
                let id = format!("p{step}");
                product.pull(&id, &a, (PullState::Open, false), Some(&who), now);
                open.insert(a.clone(), id);
                seen.entry("opened").or_default()[0] += 1;
                state = same(&mut product, oracle, now, &at("review"));
                continue;
            }
            // A reviewer asks for changes, or the author answers and waits again.
            12..=14 if t["status"] == "in_review" => {
                let changes = rng.one_in(2);
                let spec = if changes { "ticket.needs_work" } else { "ticket.waiting" };
                assert!(oracle.ask(spec, &me, now, &json!({ "ticket": a })).0);
                product.pull(&open[&a], &a, (PullState::Open, changes), None, now);
                seen.entry(if changes { "needs work" } else { "waits again" }).or_default()[0] += 1;
                state = same(&mut product, oracle, now, &at(spec));
                continue;
            }
            _ if t["status"] == "in_review" => {
                let id = open.remove(&a).unwrap();
                let merges = rng.one_in(2) && oracle.ask("ticket.complete", &me, now, &json!({ "ticket": a })).0;
                if merges {
                    product.pull(&id, &a, (PullState::Merged, false), None, now);
                } else {
                    assert!(oracle.ask("ticket.closed_unmerged", &me, now, &json!({ "ticket": a })).0);
                    product.pull(&id, &a, (PullState::Closed, false), None, now);
                }
                seen.entry(if merges { "merged" } else { "closed" }).or_default()[0] += 1;
                state = same(&mut product, oracle, now, &at("a pull request"));
                continue;
            }
            _ => continue,
        };
        // Only the holder's own requests are compared: here everyone in the oracle has the holder's rights.
        if input.get("epoch").is_some() && t["holder"].is_string() && !mine && claim == t["claim"] {
            continue;
        }
        let (accepts, reply) = oracle.ask(spec, &me, now, &told);
        let answer = product.ask(&who, op, input.clone(), now);
        // Asking for a link that is already so, or removing one that is not there, changes nothing.
        // The oracle calls that a refusal and the product does not.
        let nothing = match reply["refused"].as_str() {
            Some("exists") => answer.is_ok(),
            Some("bad_input") => op == "tickets.unlink",
            _ => false,
        };
        assert!(nothing || answer.is_ok() == accepts, "{}: {input}: {answer:?}, but the rules say {reply}", at(op));
        seen.entry(op).or_default()[usize::from(!accepts)] += 1;
        // A ticket that leaves review by other means leaves its pull request behind. Close it.
        for (t, id) in std::mem::take(&mut open) {
            let is = reply["state"].as_array().unwrap().iter().find(|x| x["id"] == t.as_str()).unwrap();
            if is["status"] == "in_review" {
                open.insert(t, id);
            } else {
                product.pull(&id, &t, (PullState::Closed, false), None, now);
            }
        }
        state = same(&mut product, oracle, now, &at(op));
    }
}

/// Every ticket is the same in both. Returns the oracle's.
fn same(product: &mut Product, oracle: &mut Oracle, now: u64, at: &str) -> Value {
    let state = oracle.ask("ticket.list", "s", now, &json!({})).1["state"].clone();
    let boss = product.boss.clone();
    for t in state.as_array().unwrap() {
        let d = product.ask(&boss, "tickets.get", json!({ "ticket": t["id"] }), now).unwrap();
        let is = &d["ticket"];
        let hold = &is["hold"];
        assert_eq!(is["category"], t["status"], "{at}: {t}");
        assert_eq!(hold["holder"], t["holder"], "{at}: {t}");
        assert_eq!(hold["until"], t["expires"], "{at}: {t}");
        assert_eq!(d["ready"], t["ready"], "{at}: {t}");
        if !hold.is_null() {
            assert_eq!(hold["epoch"], t["claim"], "{at}: {t}");
        }
    }
    state
}

#[test]
#[ignore = "needs the Lean oracle: run scripts/check.sh spec"]
fn the_product_agrees_with_the_proved_ticket_rules() {
    let from = std::env::var("SIM_SEED").ok().and_then(|s| s.parse().ok());
    let seeds: Vec<u64> = from.map_or(0..600, |s| s..s + 1).collect();
    let run = |seeds: &[u64]| {
        let (mut oracle, mut seen) = (Oracle::start(), Seen::new());
        for seed in seeds {
            compare_one(*seed, &mut oracle, &mut seen);
        }
        seen
    };
    let parts: Vec<Seen> = std::thread::scope(|s| {
        let parts: Vec<_> = seeds.chunks(seeds.len().div_ceil(4)).map(|c| s.spawn(move || run(c))).collect();
        parts.into_iter().map(|p| p.join().unwrap()).collect()
    });
    let mut seen = Seen::new();
    for (what, [accepted, refused]) in parts.into_iter().flatten() {
        let n = seen.entry(what).or_default();
        *n = [n[0] + accepted, n[1] + refused];
    }
    println!("accepted and refused: {seen:?}");
    if from.is_none() {
        for (what, [accepted, refused]) in &seen {
            let enough = *accepted >= 50
                && (*refused >= 50
                    || matches!(
                        *what,
                        "tickets.put_off" | "opened" | "merged" | "closed" | "needs work" | "waits again"
                    ));
            assert!(enough, "{what} was hardly tried: {seen:?}");
        }
        assert_eq!(seen.len(), 14, "{seen:?}");
    }
}

/// What the proved rule says about the same facts.
fn proved(oracle: &mut Oracle, facts: &[Fact]) -> Verdict {
    const LEVELS: [&str; 6] = ["asserted", "reviewed", "demonstrated", "tested", "checked", "proved"];
    let evidence: Vec<Value> = facts
        .iter()
        .enumerate()
        .map(|(n, f)| {
            // Each one has inputs of its own, so that nothing is taken for another.
            let inputs = 2 * n;
            json!({
                "level": LEVELS[usize::from(f.level)],
                "outcome": match f.said { Said::Pass => "pass", Said::Fail => "fail", Said::Nothing => "none" },
                "origin": if f.ours { "plumbline" } else if f.trusted { "reported_accepted" } else { "reported" },
                "version": usize::from(f.exact),
                "inputs": inputs,
                "inputs_now": if f.current && !f.exact { inputs } else { inputs + 1 },
                "model": f.model, "tied": f.tied, "by_producer": f.by_producer, "matched": f.matched,
                "against": f.against,
            })
        })
        .collect();
    let (ok, reply) = oracle.ask("evidence.headline", "s", 0, &json!({ "version": 1, "evidence": evidence }));
    assert!(ok, "{reply}");
    let r = &reply["result"];
    let level = match r["headline"].as_str().unwrap() {
        "failing" | "none" => 0,
        l => LEVELS.iter().position(|x| *x == l).unwrap() as u8,
    };
    let is = |f: &str| r[f] == true;
    Verdict { failing: r["headline"] == "failing", level, matched: is("match_reviewed"), supported: is("supported") }
}
/// G6, G7: in random histories, the page says what the proved rule says about what happened.
#[test]
#[ignore = "needs the Lean oracle: run scripts/check.sh spec"]
fn the_evidence_page_agrees_with_the_proved_rule() {
    let from = std::env::var("SIM_SEED").ok().and_then(|s| s.parse::<u64>().ok());
    let seeds: Vec<u64> = from.map_or(1000..1240, |s| s..s + 1).collect();
    let total = std::thread::scope(|s| {
        let run = |seeds: &[u64]| {
            let mut oracle = Oracle::start();
            let mut total = sim::evidence::Tally::default();
            for seed in seeds {
                total.add(sim::evidence::run(*seed, 40, &mut |f| proved(&mut oracle, f)));
            }
            total
        };
        let parts: Vec<_> = seeds.chunks(seeds.len().div_ceil(4)).map(|c| s.spawn(move || run(c))).collect();
        parts.into_iter().map(|p| p.join().unwrap()).fold(sim::evidence::Tally::default(), |mut a, b| {
            a.add(b);
            a
        })
    });
    println!("{total:?}");
    assert!(from.is_some() || total.least() > 100, "{total:?}");
}

#[test]
#[ignore = "needs the Lean oracle: run scripts/check.sh spec"]
fn the_merge_queue_agrees_with_the_proved_rule_for_moving_a_branch() {
    let from = std::env::var("SIM_SEED").ok().and_then(|s| s.parse().ok());
    let seeds: Vec<u64> = from.map_or(0..300, |s| s..s + 1).collect();
    let run = |seeds: &[u64]| {
        let (mut oracle, mut seen) = (Oracle::start(), Seen::new());
        for seed in seeds {
            merging::compare(*seed, &mut oracle, &mut seen);
        }
        seen
    };
    let parts: Vec<Seen> = std::thread::scope(|s| {
        let parts: Vec<_> = seeds.chunks(seeds.len().div_ceil(4)).map(|c| s.spawn(move || run(c))).collect();
        parts.into_iter().map(|p| p.join().unwrap()).collect()
    });
    let mut seen = Seen::new();
    for (what, [accepted, refused]) in parts.into_iter().flatten() {
        let n = seen.entry(what).or_default();
        *n = [n[0] + accepted, n[1] + refused];
    }
    println!("accepted and refused: {seen:?}");
    if from.is_none() {
        let enough = [
            ("landed", 500),
            ("landed together", 40),
            ("removed for a failure", 150),
            ("queued_too_often", 50),
            ("not_approved", 500),
            ("one more try", 10),
            ("merge.record_case", 100),
        ];
        for (what, least) in enough {
            let [accepted, refused] = seen.get(what).copied().unwrap_or_default();
            assert!(accepted + refused >= least, "only {} times: {what}", accepted + refused);
        }
    }
}

#[test]
#[ignore = "needs the Lean oracle: run scripts/check.sh spec"]
fn proposed_rules_agree_with_the_proved_rule_for_putting_them_in_force() {
    let from = std::env::var("SIM_SEED").ok().and_then(|s| s.parse().ok());
    let seeds: Vec<u64> = from.map_or(0..300, |s| s..s + 1).collect();
    let (mut oracle, mut seen) = (Oracle::start(), Seen::new());
    for seed in seeds {
        oversight::compare(seed, &mut oracle, &mut seen);
    }
    println!("accepted and refused: {seen:?}");
    if from.is_none() {
        for (what, column, least) in [
            ("rules.propose", 0, 1000),
            ("rules.propose", 1, 100),
            ("rules.amend", 0, 300),
            ("rules.agree", 0, 300),
            ("another text", 1, 50),
            ("another rule", 1, 50),
            ("not allowed", 1, 300),
        ] {
            let n = seen.get(what).copied().unwrap_or_default()[column];
            assert!(n >= least, "{what}: only {n}: {seen:?}");
        }
    }
}
