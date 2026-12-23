//! Random agents add agents, which add others, while a person changes what they may do, removes some
//! and takes some over. A model written apart from the product says what each may do (CODE-18).

use crate::faults::FaultyStore;
use crate::lab::Lab;
use crate::rng::Rng;
use kernel::{Actor, Level};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

struct Bot {
    actor: Actor,
    admin: bool,
    given: Level,
    gone: bool,
    /// Whoever counts for it, with what they could do then: in the organization, and in the team.
    /// Nobody in particular stands for the person who took it over, who can do everything.
    by: BTreeMap<usize, (Level, Level)>,
}
impl Bot {
    fn own(&self) -> (Level, Level) {
        match (self.gone, self.admin) {
            (true, _) => (Level::None, Level::None),
            (_, true) => (Level::Manage, Level::Manage),
            // Any member can read the team.
            _ => (Level::Read, self.given.max(Level::Read)),
        }
    }
}
fn may(all: &[Bot], n: usize) -> (Level, Level) {
    let least = |a: (Level, Level), b: (Level, Level)| (a.0.min(b.0), a.1.min(b.1));
    let (mut now, mut seen, mut next) = (all[n].own(), BTreeSet::from([n]), vec![n]);
    while let Some(x) = next.pop() {
        for (by, then) in &all[x].by {
            now = least(least(now, *then), all[*by].own());
            if seen.insert(*by) {
                next.push(*by);
            }
        }
    }
    now
}

#[derive(Debug, Default)]
pub struct Tally {
    pub added: usize,
    /// Added by an agent that was added itself.
    pub deep: usize,
    pub held_back: usize,
    pub taken_over: usize,
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let mut l = Lab::new(Arc::new(FaultyStore::new(seed ^ 0xadd, [0, 4][rng.below(2)])));
    let boss = l.boss.clone();
    let mut bots: Vec<Bot> = Vec::new();
    let mut tally = Tally::default();
    let levels = [Level::None, Level::Write, Level::Manage];
    for step in 0..steps {
        let why = format!("seed {seed}, step {step}");
        let n = rng.below(bots.len().max(1));
        match rng.below(10) {
            0..=2 if bots.len() < 8 => {
                // By a person, or by an agent that may.
                let by = (!bots.is_empty() && !rng.one_in(3)).then_some(n);
                let who = by.map_or(boss.clone(), |b| bots[b].actor.clone());
                let i = json!({ "name": format!("Bot {step}"), "kind": "agent", "sponsor": { "member": boss.member } });
                let got = l.ask(&who, "access.add_member", i);
                let can = by.map(|b| may(&bots, b));
                assert_eq!(got.is_ok(), can.is_none_or(|c| c.0 == Level::Manage), "{why}: {got:?}");
                let Ok(m) = got else { continue };
                let actor = Actor::member(m["id"].as_str().unwrap(), "api");
                tally.added += usize::from(by.is_some());
                tally.deep += usize::from(by.is_some_and(|b| !bots[b].by.is_empty()));
                let by = by.into_iter().zip(can).collect();
                bots.push(Bot { actor, admin: false, given: Level::None, gone: false, by });
            }
            _ if bots.is_empty() => {}
            3..=5 if !bots[n].gone => {
                let admin = rng.one_in(2);
                let role = if admin { "admin" } else { "member" };
                if admin != bots[n].admin {
                    l.ask(&boss, "access.set_role", json!({ "member": bots[n].actor.member, "role": role })).unwrap();
                    bots[n].admin = admin;
                }
            }
            6 | 7 if !bots[n].gone => {
                let given = levels[rng.below(3)];
                let level = json!(kernel::access::names::LevelName::from(given));
                let to = json!({ "member": bots[n].actor.member });
                l.ask(&boss, "access.give", json!({ "place": "team:core", "to": to, "level": level })).unwrap();
                bots[n].given = given;
            }
            8 if !bots[n].gone && rng.one_in(3) => {
                l.ask(&boss, "access.remove_member", json!({ "member": bots[n].actor.member })).unwrap();
                bots[n].gone = true;
            }
            9 if !bots[n].gone => {
                l.ask(&boss, "agents.take_over", json!({ "agent": bots[n].actor.member })).unwrap();
                tally.taken_over += usize::from(!bots[n].by.is_empty());
                bots[n].by.clear();
            }
            _ => {}
        }
        // Each does exactly what the model says, and no more.
        for n in 0..bots.len() {
            let i = json!({ "team": "core", "title": "Tried", "unrelated": true });
            let got = l.ask(&bots[n].actor.clone(), "tickets.create", i);
            let can = may(&bots, n).1 >= Level::Write;
            // Whoever can only read files it for the team to sort, which is no work in it.
            let did = got.as_ref().is_ok_and(|t| t["category"] != "triage");
            assert_eq!(did, can, "{why}, {}: {got:?}", bots[n].actor.member);
            tally.held_back += usize::from(!can && bots[n].own().1 >= Level::Write);
        }
    }
    tally
}
