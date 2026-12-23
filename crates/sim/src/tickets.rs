//! Many agents on two servers work through tickets while the store fails, replies are lost,
//! requests are repeated, and time jumps. A simple model written separately from the product
//! says what each answer should have been.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::{self, World};
use files::store::Files;
use kernel::log::first_tampered;
use kernel::op::RefusalCode;
use kernel::{Actor, Fault, Reply, Request};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Open,
    Closed,
}
struct Model {
    order: Vec<String>,
    state: BTreeMap<String, State>,
    parent: BTreeMap<String, String>,
    blocks: BTreeSet<(String, String)>,
    /// Holder, epoch, and when it ends.
    hold: BTreeMap<String, (String, u64, u64)>,
}
impl Model {
    fn held(&self, t: &str, now: u64) -> Option<&(String, u64, u64)> {
        self.hold.get(t).filter(|h| now < h.2)
    }
    fn waits(&self, t: &str) -> bool {
        let open = |t: &String| self.state[t] == State::Open;
        if self.parent.iter().any(|(c, p)| p == t && open(c)) {
            return true;
        }
        let mut at = Some(t.to_owned());
        // A link that makes a circle of parents is tried here before the product refuses it.
        for _ in 0..=self.order.len() {
            let Some(x) = at else { return false };
            if self.blocks.iter().any(|(a, b)| *b == x && open(a)) {
                return true;
            }
            at = self.parent.get(&x).cloned();
        }
        true
    }
    fn ready(&self, now: u64) -> Vec<String> {
        self.order
            .iter()
            .filter(|t| self.state[*t] == State::Open && self.held(t, now).is_none() && !self.waits(t))
            .cloned()
            .collect()
    }
    /// Whether everything could still be finished, by finishing it.
    fn possible(&self) -> bool {
        let mut m = Model {
            order: self.order.clone(),
            // From the beginning, because any finished ticket can be reopened.
            state: self.state.keys().map(|k| (k.clone(), State::Open)).collect(),
            parent: self.parent.clone(),
            blocks: self.blocks.clone(),
            hold: BTreeMap::new(),
        };
        loop {
            let ready = m.ready(0);
            if ready.is_empty() {
                return m.state.values().all(|s| *s == State::Closed);
            }
            for t in ready {
                m.state.insert(t, State::Closed);
            }
        }
    }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub accepted: usize,
    pub refused: usize,
    pub repeated: usize,
    pub expired: usize,
}

const REALM: &str = "sim";

/// Runs one simulated history and stops with the seed at the first difference from the model.
pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0xabcd, [0, 3, 10][rng.below(3)]));
    let files = Files::memory();
    let server = || app::engine(store.clone(), files.clone());
    let mut servers = [server(), server()];
    let World { owner, team } = world::found(&servers[0], REALM);
    let boss = Actor::member(&owner, "api");
    let mut agents = Vec::new();
    for i in 0..3 {
        let input = json!({ "name": format!("Agent {i}"), "kind": "agent" });
        let m = world::insist(&servers[0], REALM, &boss, "access.add_member", input, &format!("agent {i}"), 1)
            .unwrap()
            .output;
        let id = m["id"].as_str().unwrap().to_owned();
        let give = json!({ "place": format!("team:{team}"), "to": { "member": id }, "level": "write" });
        world::insist(&servers[0], REALM, &boss, "access.give", give, &format!("give {i}"), 1).unwrap();
        agents.push(Actor::member(&id, "mcp"));
    }

    let mut m = Model {
        order: vec![],
        state: BTreeMap::new(),
        parent: BTreeMap::new(),
        blocks: BTreeSet::new(),
        hold: BTreeMap::new(),
    };
    let mut now = 1000;
    let mut tally = Tally::default();
    let mut last: Option<(Actor, String, Value, String, Reply)> = None;

    for step in 0..steps {
        let at = || format!("seed {seed}, step {step}");
        now += [0, 1, 30_000, 45_000][rng.below(4)];
        let s = rng.below(2);
        if rng.one_in(20) {
            // The server is killed. Everything it had in memory is gone.
            servers[s] = server();
        }
        let who = agents[rng.below(agents.len())].clone();
        let me = who.member.clone();
        let some = |rng: &mut Rng| m.order.get(rng.below(m.order.len())).cloned().unwrap_or_else(|| "none".into());
        let (a, b) = (some(&mut rng), some(&mut rng));
        let exists = m.state.contains_key(&a);
        let open = m.state.get(&a) == Some(&State::Open);
        let epoch = match m.hold.get(&a) {
            // Mostly the right one, sometimes one from an earlier hold.
            Some(h) if !rng.one_in(4) => h.1,
            _ => rng.below(3) as u64,
        };
        let holds = m.held(&a, now).is_some_and(|h| h.0 == me && h.1 == epoch);
        let had = m.hold.get(&a).is_some_and(|h| h.0 == me && h.1 == epoch && now >= h.2);

        let (op, input, expected): (&str, Value, bool) = match rng.below(if m.order.len() < 6 { 4 } else { 12 }) {
            0 | 1 if m.order.len() < 9 => {
                ("tickets.create", json!({ "team": team, "title": format!("T{step}") }), true)
            }
            2 => ("tickets.claim_next", json!({ "team": team, "minutes": 1 }), true),
            3 | 4 => {
                let before = (m.blocks.clone(), m.parent.clone());
                let blocks = rng.one_in(2);
                let input = json!({ "ticket": a, "kind": if blocks { "blocked_by" } else { "child_of" }, "other": b });
                let mut fits = exists;
                if exists && blocks {
                    m.blocks.insert((b.clone(), a.clone()));
                } else if exists && m.parent.get(&a) != Some(&b) {
                    fits = !m.parent.contains_key(&a);
                    if fits {
                        m.parent.insert(a.clone(), b.clone());
                    }
                }
                fits = fits && m.possible();
                (m.blocks, m.parent) = before;
                ("tickets.link", input, fits)
            }
            5 | 6 => {
                let fits = open && m.held(&a, now).is_none() && !m.waits(&a);
                ("tickets.claim", json!({ "ticket": a, "minutes": 1 }), fits)
            }
            7 => ("tickets.renew", json!({ "ticket": a, "epoch": epoch, "minutes": 1 }), holds),
            8 => ("tickets.release", json!({ "ticket": a, "epoch": epoch }), holds),
            9 | 10 => ("tickets.finish", json!({ "ticket": a, "epoch": epoch }), open && holds && !m.waits(&a)),
            _ => ("tickets.reopen", json!({ "ticket": a }), exists && !open),
        };
        if had && !expected && op != "tickets.link" {
            tally.expired += 1;
        }

        let key = format!("{step}");
        let answer = world::insist(&servers[s], REALM, &who, op, input.clone(), &key, now);
        match &answer {
            Ok(reply) => {
                assert!(expected, "{}: {op} {input} by {me} was accepted: {:?}", at(), reply.output);
                tally.accepted += 1;
                let t = reply.output.get("ticket").unwrap_or(&reply.output);
                let id = t["id"].as_str().unwrap_or_default().to_owned();
                match op {
                    "tickets.create" => {
                        assert!(m.state.insert(id.clone(), State::Open).is_none(), "{}: id used twice", at());
                        m.order.push(id);
                    }
                    "tickets.claim_next" => {
                        let first = m.ready(now).first().cloned().unwrap_or_default();
                        assert_eq!(id, first, "{}: wrong ticket", at());
                    }
                    "tickets.link" => {
                        if input["kind"] == "blocked_by" {
                            m.blocks.insert((b, a));
                        } else {
                            m.parent.insert(a, b);
                        }
                    }
                    "tickets.finish" => {
                        m.state.insert(a.clone(), State::Closed);
                        m.hold.remove(&a);
                    }
                    "tickets.reopen" => {
                        m.state.insert(a, State::Open);
                    }
                    "tickets.release" => {
                        m.hold.remove(&a);
                    }
                    _ => {}
                }
                if let Some(h) = t["hold"].as_object() {
                    let new = (
                        h["holder"].as_str().unwrap().to_owned(),
                        h["epoch"].as_u64().unwrap(),
                        h["until"].as_u64().unwrap(),
                    );
                    let id = t["id"].as_str().unwrap().to_owned();
                    assert_eq!(new.0, me, "{}", at());
                    if op == "tickets.renew" {
                        assert_eq!(new.1, epoch, "{}", at());
                    } else {
                        assert!(m.hold.get(&id).is_none_or(|old| new.1 > old.1), "{}: epoch did not grow", at());
                    }
                    assert_eq!(new.2, now + 60_000, "{}", at());
                    m.hold.insert(id, new);
                }
                last = Some((who, op.into(), input, key, reply.clone()));
            }
            Err(Fault::Refused(r)) => {
                assert!(!expected, "{}: {op} {input} by {me} was refused: {}", at(), r.message);
                assert!(matches!(r.code, RefusalCode::Conflict | RefusalCode::NotFound), "{}: {r:?}", at());
                tally.refused += 1;
            }
            Err(other) => panic!("{}: {op} {input}: {other:?}", at()),
        }

        // A late repeat of an earlier request, on either server, answers the same and does nothing.
        if let Some((who, op, input, key, first)) = &last
            && rng.one_in(3)
        {
            let again = world::insist(&servers[rng.below(2)], REALM, who, op, input.clone(), key, now).unwrap();
            assert_eq!((&again.output, again.seq, again.repeated), (&first.output, first.seq, true), "{}", at());
            tally.repeated += 1;
        }

        // What anyone reads next agrees with the model.
        let r = Request {
            actor: boss.clone(),
            op: "tickets.ready".into(),
            input: json!({ "team": team, "limit": 100 }),
            key: None,
            expect: None,
            preview: false,
        };
        let seen = servers[rng.below(2)].run(REALM, r, now).unwrap().output;
        let seen: Vec<&str> = seen["tickets"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect();
        assert_eq!(seen, m.ready(now), "{}: ready work", at());
    }
    let (log, _) = servers[0].look(REALM, boss, now, |v| v.log(0, usize::MAX)).unwrap();
    assert_eq!(first_tampered(&log), None, "seed {seed}");
    tally
}
