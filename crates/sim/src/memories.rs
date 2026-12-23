//! What agents remember (FAC-18), while who can read what keeps changing: access is given and taken,
//! places are removed, and agents get new sponsors. A model written separately says who may be shown
//! each entry, and which of them a run may use.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::insist;
use agents::memory::{Entry, Source, source_goes};
use kernel::access::Place;
use kernel::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const REALM: &str = "memories";
const PLACES: usize = 4;
const PEOPLE: [&str; 4] = ["ana", "bo", "cy", "di"];
const AGENTS: [&str; 2] = ["bot", "other-bot"];

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub shown: usize,
    pub hidden: usize,
    /// Shown because they could read a place when it was removed.
    pub of_removed: usize,
    /// Hidden although the agent could read it, because its sponsor could not.
    pub by_sponsor: usize,
    /// Held back from a run that read nothing from outside.
    pub held_back: usize,
    pub removed: usize,
    pub accepted: usize,
    pub refused: usize,
}

#[derive(Clone)]
struct Known {
    agent: &'static str,
    from: BTreeSet<usize>,
    untrusted: bool,
    accepted: bool,
}
#[derive(Default)]
struct World {
    given: BTreeSet<(usize, &'static str)>,
    sponsors: BTreeMap<&'static str, &'static str>,
    /// Who could read a place when it was removed.
    gone: BTreeMap<usize, BTreeSet<&'static str>>,
    known: BTreeMap<String, Known>,
}
impl World {
    fn one_reads(&self, who: &str, place: usize) -> bool {
        match self.gone.get(&place) {
            Some(left) => left.contains(who),
            None => self.given.iter().any(|(p, w)| *p == place && *w == who),
        }
    }
    fn reads(&self, who: &str, place: usize) -> bool {
        self.one_reads(who, place) && self.sponsors.get(who).is_none_or(|s| self.one_reads(s, place))
    }
    fn all_read(&self, whom: &[&str], k: &Known) -> bool {
        k.from.iter().all(|p| whom.iter().all(|w| self.reads(w, *p)))
    }
}
fn at(n: usize) -> Scope {
    Scope::repo(&format!("p{n}"))
}
fn insist_on(e: &Engine, change: impl Fn(&mut Tx) -> Result<(), Fault> + Clone + Send + 'static) {
    loop {
        let change = change.clone();
        match e.system(REALM, "change", 1, move |tx| change(tx).map(|()| Value::Null)) {
            Err(Fault::Store(_)) => {}
            answer => return drop(answer.unwrap()),
        }
    }
}
fn member(id: &str, sponsor: Option<&str>) -> Member {
    let kind = if sponsor.is_some() { MemberKind::Agent } else { MemberKind::Person };
    let mut m = Member::new(id.into(), id.into(), kind, Role::Member);
    m.sponsor = sponsor.map(|s| Subject::Member(s.into()));
    m
}

fn change(rng: &mut Rng, e: &Engine, w: &mut World, step: usize) {
    let place = rng.below(PLACES);
    match rng.below(8) {
        0..=3 if !w.gone.contains_key(&place) => {
            let who = PEOPLE.into_iter().chain(AGENTS).nth(rng.below(6)).unwrap();
            let give = w.given.insert((place, who));
            if !give {
                w.given.remove(&(place, who));
            }
            insist_on(e, move |tx| {
                let g = Grant { scope: at(place), subject: Subject::Member(who.into()), level: Level::Read };
                if give { tx.put(&g) } else { tx.remove(&g) }
            });
        }
        4 => {
            let (agent, sponsor) = (AGENTS[rng.below(2)], PEOPLE[rng.below(4)]);
            w.sponsors.insert(agent, sponsor);
            insist_on(e, move |tx| tx.put(&member(agent, Some(sponsor))));
        }
        // At most two places go, so that there is still something to change.
        5 if rng.one_in(4) && w.gone.len() < 2 && !w.gone.contains_key(&place) => {
            let left = PEOPLE.into_iter().chain(AGENTS).filter(|who| w.reads(who, place)).collect();
            w.gone.insert(place, left);
            insist_on(e, move |tx| {
                source_goes(tx, &at(place))?;
                for g in tx.list::<Grant>(&(at(place).0,), None, usize::MAX)?.items {
                    tx.remove(&g)?;
                }
                tx.remove(&Place { scope: at(place), name: "Gone".into(), visibility: Visibility::Sealed })
            });
        }
        _ => {
            let from = (0..PLACES).filter(|p| !w.gone.contains_key(p) && rng.one_in(3)).collect::<BTreeSet<_>>();
            let k = Known { agent: AGENTS[rng.below(2)], from, untrusted: rng.one_in(3), accepted: false };
            let id = format!("m{step}");
            w.known.insert(id.clone(), k.clone());
            insist_on(e, move |tx| {
                tx.put(&Entry {
                    id: id.clone(),
                    agent: k.agent.into(),
                    text: id.clone(),
                    sources: k.from.iter().map(|p| Source { place: at(*p), left: None }).collect(),
                    untrusted: k.untrusted,
                    accepted: None,
                    run: "learned".into(),
                    corrected_by: None,
                    at: 1,
                    seq: step as u64,
                })
            });
        }
    }
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x3e3, [0, 4][rng.below(2)]));
    let e = Engine::new(app::registry(), store);
    let mut w = World { sponsors: AGENTS.into_iter().map(|a| (a, "ana")).collect(), ..World::default() };
    insist_on(&e, |tx| {
        PEOPLE.into_iter().try_for_each(|p| tx.put(&member(p, None)))?;
        AGENTS.into_iter().try_for_each(|a| tx.put(&member(a, Some("ana"))))?;
        for n in 0..PLACES {
            tx.put(&Place { scope: at(n), name: format!("Place {n}"), visibility: Visibility::Sealed })?;
        }
        ["clean", "tainted"].into_iter().try_for_each(|r| tx.begin_run(r, "w"))?;
        tx.mark_untrusted("tainted");
        Ok(())
    });
    let mut tally = Tally::default();
    for step in 0..steps {
        if rng.one_in(2) {
            change(&mut rng, &e, &mut w, step);
            continue;
        }
        let agent = AGENTS[rng.below(2)];
        let key = format!("{step}");
        if rng.one_in(4) && !w.known.is_empty() {
            // Someone accepts or removes one entry, whether they can see it or not.
            let who = PEOPLE[rng.below(4)];
            let id = w.known.keys().nth(rng.below(w.known.len())).unwrap().clone();
            let k = w.known[&id].clone();
            let actor = Actor { in_person: true, ..Actor::member(who, "web") };
            let accept = rng.one_in(2);
            let op = if accept { "agents.accept_memory" } else { "agents.forget" };
            let answer = insist(&e, REALM, &actor, op, json!({ "agent": k.agent, "memory": id }), &key, 2);
            let may = w.all_read(&[who], &k) && (!accept || w.sponsors[k.agent] == who);
            assert_eq!(answer.is_ok(), may, "seed {seed}, step {step}: {op} of {id} by {who}: {answer:?}");
            match (may, accept) {
                (false, _) => tally.refused += 1,
                (true, true) => {
                    tally.accepted += usize::from(k.untrusted);
                    w.known.get_mut(&id).unwrap().accepted = true;
                }
                (true, false) => {
                    tally.removed += 1;
                    w.known.remove(&id);
                }
            }
            continue;
        }
        // Someone looks, or the agent does in a run for someone.
        let person = PEOPLE[rng.below(4)];
        let run = [None, Some("clean"), Some("tainted")][rng.below(3)];
        let (actor, whom) = match run {
            None => (Actor::member(person, "web"), vec![person]),
            Some(run) => {
                let helps = PEOPLE[rng.below(4)];
                let mut actor = Actor { run: Some(run.into()), ..Actor::member(agent, "run") };
                let mut whom = vec![agent];
                if rng.one_in(2) {
                    actor.asked_by = Some(person.into());
                    whom.push(person);
                }
                if rng.one_in(4) {
                    actor.helps = vec![helps.into()];
                    whom.push(helps);
                }
                (actor, whom)
            }
        };
        let answer = insist(&e, REALM, &actor, "agents.memory", json!({ "agent": agent }), &key, 2).unwrap();
        let shown: BTreeSet<&str> =
            answer.output["items"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
        for (id, k) in w.known.iter().filter(|(_, k)| k.agent == agent) {
            let can_read = w.all_read(&whom, k);
            let held = run == Some("clean") && k.untrusted && !k.accepted;
            let why = format!("seed {seed}, step {step}: {id} from {:?} to {whom:?} in {run:?}", k.from);
            assert_eq!(shown.contains(id.as_str()), can_read && !held, "{why}");
            tally.shown += usize::from(can_read && !held);
            tally.hidden += usize::from(!can_read);
            tally.held_back += usize::from(can_read && held);
            tally.of_removed += usize::from(can_read && k.from.iter().any(|p| w.gone.contains_key(p)));
            let but_for_sponsor = whom == [agent] && k.from.iter().all(|p| w.one_reads(agent, *p));
            tally.by_sponsor += usize::from(!can_read && but_for_sponsor);
        }
        assert!(shown.iter().all(|id| w.known.contains_key(*id)), "seed {seed}, step {step}: {shown:?}");
        // What a run was shown counts as read by it, so it cannot pass that on to others.
        if let Some(run) = run {
            let read = loop {
                if let Ok((read, _)) = e.look(REALM, Actor::nobody("system"), 2, move |v: &View| v.read_by_run(run)) {
                    break read;
                }
            };
            for p in shown.iter().flat_map(|id| &w.known[*id].from) {
                assert!(read.contains(&at(*p)), "seed {seed}, step {step}: {run} was shown something of {p}");
            }
        }
    }
    tally
}
