//! Many agents on two servers work through tickets and pull requests while the store fails,
//! replies are lost, requests are repeated, and time jumps. A simple model written separately from
//! the product says what each answer should have been.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::{self, World};
use files::store::Files;
use kernel::log::first_tampered;
use kernel::op::RefusalCode;
use kernel::{Actor, Engine, Fault, Reply, Scope};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tickets::model::{Pull, PullState};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
enum Now {
    Backlog,
    NotStarted,
    InProgress,
    InReview,
    Done,
    Cancelled,
    Duplicate,
}
impl Now {
    fn name(self) -> &'static str {
        match self {
            Now::Backlog => "backlog",
            Now::NotStarted => "not_started",
            Now::InProgress => "in_progress",
            Now::InReview => "in_review",
            Now::Done => "done",
            Now::Cancelled => "cancelled",
            Now::Duplicate => "duplicate",
        }
    }
    fn is_closed(self) -> bool {
        self >= Now::Done
    }
}
/// Who holds it, the number of the claim, how long it lasts, and when it ends if its clock runs.
#[derive(Clone, Debug, PartialEq)]
struct Held {
    by: String,
    epoch: u64,
    length: u64,
    until: Option<u64>,
}
#[derive(Clone, Debug)]
struct T {
    id: String,
    now: Now,
    held: Option<Held>,
    claims: u64,
    put_off: u64,
    assignee: Option<String>,
    /// It asks for evidence for its one criterion, and whether it has any.
    support: Option<bool>,
    /// Pull requests that merged before it was last reopened.
    spent: BTreeSet<String>,
}
#[derive(Clone, Debug, PartialEq)]
struct P {
    state: PullState,
    needs_work: bool,
    closes: BTreeSet<String>,
    after: BTreeSet<String>,
}
#[derive(Clone, Default)]
struct Model {
    all: Vec<T>,
    pulls: BTreeMap<String, P>,
    parent: BTreeMap<String, String>,
    duplicate: BTreeMap<String, String>,
    /// (blocker, blocked)
    blocks: BTreeSet<(String, String)>,
    /// (ticket, pull request)
    awaits: BTreeSet<(String, String)>,
}
impl Model {
    fn t(&self, id: &str) -> &T {
        self.all.iter().find(|t| t.id == id).unwrap()
    }
    fn change(&mut self, id: &str) -> &mut T {
        self.all.iter_mut().find(|t| t.id == id).unwrap()
    }
    fn line(&self, id: &str) -> Vec<String> {
        let mut line = vec![id.to_owned()];
        while let Some(p) = self.parent.get(&line[line.len() - 1]).filter(|p| !line.contains(p)) {
            line.push(p.clone());
        }
        line
    }
    /// Everything ticket `id` waits on that is a ticket, finished or not.
    fn on_tickets(&self, id: &str) -> BTreeSet<String> {
        let line = self.line(id);
        let blockers = self.blocks.iter().filter(|(_, b)| line.contains(b)).map(|(a, _)| a);
        let children = self.parent.iter().filter(|(_, p)| *p == id).map(|(c, _)| c);
        blockers.chain(children).chain(self.duplicate.get(id)).cloned().collect()
    }
    fn on_pulls(&self, id: &str) -> BTreeSet<String> {
        let line = self.line(id);
        self.awaits.iter().filter(|(t, _)| line.contains(t)).map(|(_, p)| p.clone()).collect()
    }
    fn finished(&self, id: &str) -> bool {
        match self.t(id).now {
            Now::Done | Now::Cancelled => true,
            Now::Duplicate => self.finished(&self.duplicate[id]),
            _ => false,
        }
    }
    fn waits(&self, id: &str) -> bool {
        self.on_tickets(id).iter().any(|t| !self.finished(t))
            || self.on_pulls(id).iter().any(|p| self.pulls[p].state != PullState::Merged)
    }
    fn is_ready(&self, t: &T, now: u64) -> bool {
        let off = self.line(&t.id).iter().any(|a| now < self.t(a).put_off);
        t.now == Now::NotStarted && !off && !self.waits(&t.id)
    }
    fn ready(&self, me: &str, now: u64) -> Vec<String> {
        let mine = |t: &&T| t.assignee.as_ref().is_none_or(|a| a == me);
        self.all.iter().filter(mine).filter(|t| self.is_ready(t, now)).map(|t| t.id.clone()).collect()
    }
    /// What they get when they ask for the next one: what is assigned to them, before the rest.
    fn next(&self, me: &str, now: u64) -> Option<String> {
        let line = self.ready(me, now);
        line.iter().find(|id| self.t(id).assignee.is_some()).or(line.first()).cloned()
    }
    /// TKT-7 as it is written: everything and what it waits on, taking away what waits on nothing.
    fn goes_round(&self) -> bool {
        let mut left: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for t in &self.all {
            let mut on: BTreeSet<String> = self.on_tickets(&t.id);
            on.extend(self.on_pulls(&t.id));
            on.extend(self.pulls.iter().filter(|(_, p)| p.closes.contains(&t.id)).map(|(id, _)| id.clone()));
            left.insert(t.id.clone(), on);
        }
        for (id, p) in &self.pulls {
            let mut on = p.after.clone();
            for t in &p.closes {
                on.extend(self.on_tickets(t).difference(&p.closes).cloned());
                on.extend(self.on_pulls(t));
            }
            left.insert(id.clone(), on);
        }
        loop {
            let before = left.len();
            let keys: BTreeSet<String> = left.keys().cloned().collect();
            left.retain(|_, on| on.iter().any(|x| keys.contains(x)));
            if left.len() == before {
                return before > 0;
            }
        }
    }

    fn let_go(&mut self, id: &str) {
        let t = self.change(id);
        (t.held, t.assignee, t.now) = (None, None, Now::NotStarted);
    }
    fn time(&mut self, now: u64) -> usize {
        let over = |t: &&T| t.held.as_ref().is_some_and(|h| h.until.is_some_and(|u| u <= now));
        let over: Vec<String> = self.all.iter().filter(over).map(|t| t.id.clone()).collect();
        for id in &over {
            self.let_go(id);
        }
        over.len()
    }
    fn hold(&mut self, id: &str, by: &str, length: u64, now: u64) {
        let t = self.change(id);
        t.claims += 1;
        t.held = Some(Held { by: by.into(), epoch: t.claims, length, until: Some(now + length) });
        (t.assignee, t.now) = (Some(by.into()), Now::InProgress);
    }
    fn clock(&mut self, id: &str, runs: bool, now: u64) {
        if let Some(h) = &mut self.change(id).held {
            h.until = if runs { h.until.or(Some(now + h.length)) } else { None };
        }
    }
    fn close(&mut self, id: &str, to: Now) {
        let t = self.change(id);
        (t.held, t.now) = (None, to);
    }
    /// PLAN-10 and TKT-24 for one ticket. `supplied`: what a pull request needed was just supplied.
    fn follow(&mut self, id: &str, supplied: bool, now: u64) {
        let t = self.t(id).clone();
        if t.now.is_closed() {
            return;
        }
        let closing: Vec<&P> = self.pulls.values().filter(|p| p.closes.contains(id)).collect();
        let open = closing.iter().any(|p| matches!(p.state, PullState::Open | PullState::Queued));
        let draft = closing.iter().any(|p| p.state == PullState::Draft);
        let work = closing.iter().any(|p| matches!(p.state, PullState::Open | PullState::Queued) && p.needs_work);
        let merged = self
            .pulls
            .iter()
            .any(|(n, p)| p.closes.contains(id) && p.state == PullState::Merged && !t.spent.contains(n));
        let supported = t.support != Some(false);
        if merged && !open && !draft && supported {
            if !self.waits(id) {
                self.close(id, Now::Done);
            } else if t.held.is_some() {
                self.change(id).now = Now::InReview;
                self.clock(id, false, now);
            }
            return;
        }
        match t.now {
            Now::InReview if open => self.clock(id, work, now),
            Now::InReview => {
                self.change(id).now = Now::InProgress;
                self.clock(id, true, now);
            }
            Now::InProgress if open && supplied && !work => {
                self.change(id).now = Now::InReview;
                self.clock(id, false, now);
            }
            _ => {}
        }
    }
    /// Whatever stopped waiting since `before` follows its pull requests, until nothing changes.
    fn spread(&mut self, mut before: BTreeMap<String, bool>, now: u64) {
        loop {
            let after = self.waiting();
            let freed: Vec<String> = after
                .iter()
                .filter(|(id, w)| !**w && before.get(*id) == Some(&true))
                .map(|(id, _)| id.clone())
                .collect();
            before = after;
            if freed.is_empty() {
                return;
            }
            for id in freed {
                self.follow(&id, false, now);
            }
        }
    }
    fn waiting(&self) -> BTreeMap<String, bool> {
        self.all.iter().map(|t| (t.id.clone(), self.waits(&t.id))).collect()
    }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub accepted: usize,
    pub refused: usize,
    pub repeated: usize,
    pub expired: usize,
    pub circles: usize,
    pub completed: usize,
    /// Of those, by a pull request merging or by what it still waited on finishing.
    pub by_pulls: usize,
    pub stopped: usize,
    /// Steps in the log that the TLA+ model was asked about.
    pub judged: u64,
}
impl Tally {
    pub fn add(&mut self, t: Tally) {
        self.accepted += t.accepted;
        self.refused += t.refused;
        self.repeated += t.repeated;
        self.expired += t.expired;
        self.circles += t.circles;
        self.completed += t.completed;
        self.by_pulls += t.by_pulls;
        self.stopped += t.stopped;
        self.judged += t.judged;
    }
}

const REALM: &str = "sim";
const MINUTE: u64 = 60_000;

/// What the product is told, and what the model makes of it.
struct Ask {
    who: Actor,
    op: &'static str,
    input: Value,
    /// The model after it, or `None` if it has to be refused.
    then: Option<Model>,
}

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

    let mut m = Model::default();
    let mut now = 1000;
    let mut tally = Tally::default();
    let mut done = BTreeSet::new();
    let mut last: Option<(Actor, &str, Value, String, Reply)> = None;

    for step in 0..steps {
        let at = || format!("seed {seed}, step {step}");
        now += [0, 1, 1000, 5000, 40_000][rng.below(5)];
        tally.expired += m.time(now);
        let s = rng.below(2);
        if rng.one_in(20) {
            // The server is killed. Everything it had in memory is gone.
            servers[s] = server();
        }
        if rng.one_in(4) {
            // Timers only announce what is already so. Whether they ring changes no answer.
            for kind in ["tickets.hold", "tickets.date"] {
                while !matches!(servers[s].ring(REALM, kind, now), Ok(false)) {}
            }
        }
        let who = agents[rng.below(agents.len())].clone();
        let key = format!("{step}");

        if m.all.len() > 2 && rng.one_in(3) {
            tally.stopped += pull_step(&mut rng, &servers[s], &mut m, &who, &team, now, &at, &mut tally.circles);
        } else {
            let ask = choose(&mut rng, &m, &who, &boss, &team, step, now);
            let answer = world::insist(&servers[s], REALM, &ask.who, ask.op, ask.input.clone(), &key, now);
            match (answer, ask.then) {
                (Ok(reply), Some(mut then)) => {
                    tally.accepted += 1;
                    let t = reply.output.get("ticket").unwrap_or(&reply.output);
                    if ask.op == "tickets.create" {
                        then.all.last_mut().unwrap().id = t["id"].as_str().unwrap().into();
                    } else if ask.op == "tickets.claim_next" {
                        let first = m.next(&ask.who.member, now).unwrap_or_default();
                        assert_eq!(t["id"].as_str().unwrap_or_default(), first, "{}: wrong ticket", at());
                    }
                    m = then;
                    last = Some((ask.who, ask.op, ask.input, key, reply));
                }
                (Err(Fault::Refused(r)), None) => {
                    // Moving a ticket one holds without naming the hold is a mistake in the request.
                    let unnamed = ask.op == "tickets.set_status" && r.code == RefusalCode::Invalid;
                    let known = matches!(r.code, RefusalCode::Conflict | RefusalCode::NotFound);
                    assert!(known || unnamed, "{}: {}: {r:?}", at(), ask.op);
                    tally.refused += 1;
                    tally.circles += usize::from(r.message.contains("circle"));
                }
                (Ok(r), None) => {
                    panic!("{}: {} {} by {} was accepted: {}", at(), ask.op, ask.input, ask.who.member, r.output)
                }
                (Err(e), _) => panic!("{}: {} {}: {e:?}", at(), ask.op, ask.input),
            }
        }

        // A late repeat of an earlier request, on either server, answers the same and does nothing.
        if let Some((who, op, input, key, first)) = &last
            && rng.one_in(3)
        {
            let again = world::insist(&servers[rng.below(2)], REALM, who, op, input.clone(), key, now).unwrap();
            assert_eq!((&again.output, again.seq, again.repeated), (&first.output, first.seq, true), "{}", at());
            tally.repeated += 1;
        }
        for t in m.all.iter().filter(|t| t.now == Now::Done && !done.contains(&t.id)) {
            tally.completed += 1;
            let merged = |(n, p): (&String, &P)| {
                p.state == PullState::Merged && p.closes.contains(&t.id) && !t.spent.contains(n)
            };
            tally.by_pulls += usize::from(m.pulls.iter().any(merged));
        }
        done = m.all.iter().filter(|t| t.now == Now::Done).map(|t| t.id.clone()).collect();
        compare(&servers[rng.below(2)], &boss, &m, &team, now, &at);
    }
    let (log, _) = servers[0].look(REALM, boss, now, |v| v.log(0, usize::MAX)).unwrap();
    assert_eq!(first_tampered(&log), None, "seed {seed}");
    let [judged, ..] = world::conforms(&servers[0], REALM, now);
    assert_eq!((judged.unknown, judged.too_large), (0, 0), "seed {seed}");
    tally.judged += judged.allowed;
    tally
}

/// Everything anyone could read agrees with the model.
fn compare(server: &Engine, boss: &Actor, m: &Model, team: &str, now: u64, at: &dyn Fn() -> String) {
    let read = |op: &str, input| world::ask(server, REALM, boss, op, input, None, now).unwrap().output;
    let seen = read("tickets.ready", json!({ "team": team, "limit": 100 }));
    let seen: Vec<&str> = seen["tickets"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect();
    assert_eq!(seen, m.ready(&boss.member, now), "{}: ready work", at());
    for t in &m.all {
        let d = read("tickets.get", json!({ "ticket": t.id }));
        let id = &t.id;
        let is = &d["ticket"];
        assert_eq!(is["category"], t.now.name(), "{}: {id}", at());
        assert_eq!(is["waiting"], m.waits(id), "{}: whether {id} waits", at());
        assert_eq!(d["ready"], m.is_ready(t, now), "{}: whether {id} is ready", at());
        assert_eq!(is["assignee"], json!(t.assignee), "{}: {id}", at());
        let held = is["hold"].as_object().map(|h| Held {
            by: h["holder"].as_str().unwrap().into(),
            epoch: h["epoch"].as_u64().unwrap(),
            length: h["length"].as_u64().unwrap(),
            until: h["until"].as_u64(),
        });
        assert_eq!(held, t.held, "{}: the hold on {id}", at());
    }
}

/// Picks something to ask for and works out what should come of it.
fn choose(rng: &mut Rng, m: &Model, who: &Actor, boss: &Actor, team: &str, step: usize, now: u64) -> Ask {
    let some = |rng: &mut Rng| m.all.get(rng.below(m.all.len())).map_or_else(|| "none".into(), |t| t.id.clone());
    let (mut a, b) = (some(rng), some(rng));
    let me = who.member.clone();
    // Half the time an agent gets on with something it holds.
    let held: Vec<&T> = m.all.iter().filter(|t| t.held.as_ref().is_some_and(|h| h.by == me)).collect();
    if !held.is_empty() && rng.one_in(2) {
        a = held[rng.below(held.len())].id.clone();
    }
    let ask = |op, input, then| Ask { who: who.clone(), op, input, then };
    let mut then = m.clone();
    let before = m.waiting();
    if m.all.len() < 3 || (m.all.len() < 12 && rng.one_in(6)) {
        let (backlog, mine, support) = (rng.one_in(6), rng.one_in(6), rng.one_in(4));
        then.all.push(T {
            id: String::new(),
            now: if backlog { Now::Backlog } else { Now::NotStarted },
            held: None,
            claims: 0,
            put_off: 0,
            assignee: mine.then(|| me.clone()),
            support: support.then_some(false),
            spent: BTreeSet::new(),
        });
        let mut input = json!({ "team": team, "title": format!("T{step}"), "backlog": backlog, "unrelated": true });
        if mine {
            input["assignee"] = json!(me);
        }
        if support {
            (input["criteria"], input["proof"]) = (json!(["It works."]), json!("supported"));
        }
        return ask("tickets.create", input, Some(then));
    }
    let t = m.t(&a).clone();
    let epoch = match &t.held {
        // Mostly the right one, sometimes one from an earlier hold.
        Some(h) if !rng.one_in(4) => h.epoch,
        _ => rng.below(3) as u64,
    };
    let holds = t.held.as_ref().is_some_and(|h| h.by == me && h.epoch == epoch);
    let link = |kind: &str, other: &str| json!({ "ticket": a, "kind": kind, "other": other });
    match rng.below(21) {
        0 | 1 => {
            if let Some(first) = m.next(&me, now) {
                then.hold(&first, &me, MINUTE, now);
            }
            ask("tickets.claim_next", json!({ "team": team, "minutes": 1 }), Some(then))
        }
        2 | 3 => {
            let fits = m.is_ready(&t, now) && t.assignee.as_ref().is_none_or(|x| *x == me);
            then.hold(&a, &me, MINUTE, now);
            ask("tickets.claim", json!({ "ticket": a, "minutes": 1 }), fits.then_some(then))
        }
        4 => {
            then.blocks.insert((b.clone(), a.clone()));
            let fits = !then.goes_round();
            then.spread(before, now);
            ask("tickets.link", link("blocked_by", &b), fits.then_some(then))
        }
        6 => {
            let same = m.parent.get(&a) == Some(&b);
            let free = !m.parent.contains_key(&a);
            then.parent.insert(a.clone(), b.clone());
            let fits = same || (free && !then.goes_round());
            ask("tickets.link", link("child_of", &b), fits.then_some(then))
        }
        8 => {
            then.duplicate.insert(a.clone(), b.clone());
            let fits = !t.now.is_closed() && (t.held.is_none() || holds) && !then.goes_round();
            if fits {
                then.close(&a, Now::Duplicate);
                then.spread(before, now);
            }
            let mut input = link("duplicate_of", &b);
            if t.held.is_some() {
                input["epoch"] = json!(epoch);
            }
            ask("tickets.link", input, fits.then_some(then))
        }
        9 => {
            let (kind, other) = if rng.one_in(2) || !m.parent.contains_key(&a) {
                then.blocks.remove(&(b.clone(), a.clone()));
                ("blocked_by", b)
            } else {
                ("child_of", then.parent.remove(&a).unwrap())
            };
            then.spread(before, now);
            ask("tickets.unlink", link(kind, &other), Some(then))
        }
        10 => {
            let until = [0, now + 1, now + 50_000][rng.below(3)];
            then.change(&a).put_off = until;
            let input = if until == 0 { json!({ "ticket": a }) } else { json!({ "ticket": a, "until": until }) };
            ask("tickets.put_off", input, Some(then))
        }
        11 => {
            if let Some(h) = then.change(&a).held.as_mut() {
                h.length = 2 * MINUTE;
                h.until = h.until.map(|u| u.max(now + 2 * MINUTE));
            }
            ask("tickets.renew", json!({ "ticket": a, "epoch": epoch, "minutes": 2 }), holds.then_some(then))
        }
        12 => {
            then.let_go(&a);
            ask("tickets.release", json!({ "ticket": a, "epoch": epoch }), holds.then_some(then))
        }
        5 | 7 | 13 | 18 | 19 | 20 => {
            let pending = m
                .pulls
                .values()
                .any(|p| p.closes.contains(&a) && !matches!(p.state, PullState::Merged | PullState::Closed));
            let fits = holds && !m.waits(&a) && !pending && t.support != Some(false);
            then.close(&a, Now::Done);
            then.spread(before, now);
            ask("tickets.finish", json!({ "ticket": a, "epoch": epoch }), fits.then_some(then))
        }
        14 => {
            let mut input = json!({ "ticket": a, "reason": "Not needed." });
            if t.held.is_some() {
                input["epoch"] = json!(epoch);
            }
            let fits = !t.now.is_closed() && (t.held.is_none() || holds);
            then.close(&a, Now::Cancelled);
            then.spread(before, now);
            ask("tickets.cancel", input, fits.then_some(then))
        }
        15 => {
            then.duplicate.remove(&a);
            let merged = m.pulls.iter().filter(|(_, p)| p.state == PullState::Merged).map(|(id, _)| id.clone());
            let x = then.change(&a);
            (x.now, x.assignee) = (Now::NotStarted, None);
            x.spent = merged.collect();
            ask("tickets.reopen", json!({ "ticket": a }), t.now.is_closed().then_some(then))
        }
        16 => {
            let to = if rng.one_in(2) { Now::Backlog } else { Now::NotStarted };
            let fits = matches!(t.now, Now::Backlog | Now::NotStarted);
            then.change(&a).now = to;
            ask("tickets.set_status", json!({ "ticket": a, "status": to.name() }), fits.then_some(then))
        }
        _ => {
            let to = &me;
            then.hold(&a, to, MINUTE, now);
            let input = json!({ "ticket": a, "reason": "They are away.", "to": to, "minutes": 1 });
            Ask { who: boss.clone(), op: "tickets.take_over", input, then: t.held.is_some().then_some(then) }
        }
    }
}

/// Something happens to a pull request, or to the evidence for a ticket, and the area it belongs to
/// reports it. Returns how many clocks stand still afterwards.
#[allow(clippy::too_many_arguments)]
fn pull_step(
    rng: &mut Rng,
    server: &Engine,
    m: &mut Model,
    who: &Actor,
    team: &str,
    now: u64,
    at: &dyn Fn() -> String,
    circles: &mut usize,
) -> usize {
    let before = m.waiting();
    let mut then = m.clone();
    let ticket = m.all[rng.below(m.all.len())].id.clone();
    let ids: Vec<String> = m.pulls.keys().cloned().collect();
    match rng.below(8) {
        0 => {
            if let Some(has) = m.t(&ticket).support {
                then.change(&ticket).support = Some(!has);
                then.follow(&ticket, false, now);
                then.spread(before, now);
                report(server, now, {
                    let ticket = ticket.clone();
                    move |tx| {
                        let c = tx.get::<tickets::model::Ticket>(&ticket)?.unwrap().criteria[0].id.clone();
                        tickets::outside::support_changed(tx, &ticket, &c, !has, false)
                    }
                })
                .unwrap();
                *m = then;
            }
        }
        1 if !ids.is_empty() => {
            let p = ids[rng.below(ids.len())].clone();
            then.awaits.insert((ticket.clone(), p.clone()));
            let round = then.goes_round();
            let input = json!({ "ticket": ticket, "kind": "pull_request", "other": p });
            let key = at();
            let answer = world::insist(server, REALM, who, "tickets.link", input, &key, now);
            assert_eq!(answer.is_err(), round, "{}: {ticket} waiting on {p}: {answer:?}", at());
            if round {
                *circles += 1;
            } else {
                *m = then;
            }
        }
        _ => {
            let new = ids.is_empty() || (ids.len() < 4 && rng.one_in(3));
            let id = if new { format!("p{}", ids.len()) } else { ids[rng.below(ids.len())].clone() };
            let old = m.pulls.get(&id).cloned();
            let mut p = old.clone().unwrap_or(P {
                state: PullState::Draft,
                needs_work: false,
                closes: BTreeSet::from([ticket.clone()]),
                after: BTreeSet::new(),
            });
            match rng.below(if new { 2 } else { 10 }) {
                0 => {}
                1 if p.state != PullState::Merged => p.state = PullState::Open,
                2 | 3 if p.state != PullState::Merged => p.needs_work = !p.needs_work,
                4 | 8 | 9 if p.state == PullState::Open && !p.needs_work => p.state = PullState::Merged,
                5 if p.state != PullState::Merged => {
                    p.state = [PullState::Closed, PullState::Draft][rng.below(2)];
                }
                6 if !p.closes.remove(&ticket) => {
                    p.closes.insert(ticket.clone());
                }
                7 => {
                    p.after.insert(ids[rng.below(ids.len())].clone());
                }
                _ => {}
            }
            then.pulls.insert(id.clone(), p.clone());
            let round = then.goes_round();
            let open = |p: &P| p.state == PullState::Open;
            let opens = open(&p) && !old.as_ref().is_some_and(open);
            let supplied = open(&p) && !p.needs_work && old.as_ref().is_some_and(|o| open(o) && o.needs_work);
            let mut touched = p.closes.clone();
            touched.extend(old.into_iter().flat_map(|o| o.closes));
            for t in touched {
                let closes = p.closes.contains(&t);
                let x = then.t(&t).clone();
                if opens && closes && !x.now.is_closed() && x.held.as_ref().is_none_or(|h| h.by == who.member) {
                    if x.held.is_none() {
                        then.hold(&t, &who.member, 30 * MINUTE, now);
                    }
                    then.change(&t).now = Now::InReview;
                }
                then.follow(&t, supplied && closes, now);
            }
            then.spread(before, now);
            let (scope, opener) = (Scope::team(team), opens.then(|| who.clone()));
            let told = report(server, now, move |tx| {
                let pull = Pull {
                    id: id.clone(),
                    scope: scope.clone(),
                    title: id.clone(),
                    branch: id.clone(),
                    state: p.state,
                    needs_work: p.needs_work,
                    counts: true,
                    closes: p.closes.iter().cloned().collect(),
                    after: p.after.iter().cloned().collect(),
                    waiting_since: None,
                    given_back_at: None,
                    merged: None,
                };
                tickets::outside::pull_changed(tx, pull, opener.as_ref())
            });
            match told {
                Ok(()) => assert!(!round, "{}: a circle was accepted", at()),
                Err(Fault::Refused(r)) => {
                    assert!(round, "{}: refused: {}", at(), r.message);
                    *circles += 1;
                    return 0;
                }
                Err(e) => panic!("{}: {e:?}", at()),
            }
            *m = then;
        }
    }
    m.all.iter().filter(|t| t.held.as_ref().is_some_and(|h| h.until.is_none())).count()
}

/// Reports something from another area, again and again until the store answers. Reporting the same
/// thing twice has to change nothing.
fn report(
    server: &Engine,
    now: u64,
    f: impl Fn(&mut kernel::Tx) -> Result<(), Fault> + Clone + Send + 'static,
) -> Result<(), Fault> {
    loop {
        let f = f.clone();
        match server.system(REALM, "pulls.report", now, move |tx| f(tx).map(|()| Value::Null)) {
            Err(Fault::Store(_)) => {}
            answer => return answer.map(|_| ()),
        }
    }
}
