//! Every order of events, up to a bound, on the shipped code of workflow runs (G11, WF-11, WF-15,
//! WF-16, LIFE-4, LIFE-5): machines die, answer late or twice, servers die or are slow between any two
//! commits, holds and time limits run out, and people answer, pause, resume and cancel at any moment.
//!
//! What is real: the engine, the outbox, the timers, and all of `workflows`, `tickets` and `chat` that
//! a run uses. What is made up is the network, the clock, and the programs on the machines.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use agents::talk::{Block, Failure, Kind, Minds, Models, Raw, Stop, Trouble, Turn, Use, Used};
use files::store::Files;
use kernel::log::{LogRecord, sha256_hex};
use kernel::store::{Realm, Snapshot};
use kernel::{Actor, Engine, Fault, key};
use serde_json::{Value, json};
use sim::every::{World, every};
use sim::faults::FaultyStore;
use sim::mind;
use sim::world;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use workflows::outside::{Answer, Ask, Network, Outside, Unanswered};
use workflows::vault::Vault;

const REALM: &str = "r";
/// So late that no other number is taken for a time.
const MINUTE: u64 = 60_000;
/// Longer than any server holds what it does.
const SLOW: u64 = 12 * MINUTE;
const START: u64 = 1_000_000_000_000;

/// What the other service does with the next call, and what arrived there.
#[derive(Default)]
struct Service {
    does: Mutex<Does>,
    arrived: Mutex<Vec<String>>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Does {
    #[default]
    Work,
    /// It works, and nobody hears of it.
    LoseTheAnswer,
    Refuse,
}
impl Network for Service {
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered> {
        let does = *self.does.lock().unwrap();
        if does == Does::Refuse {
            return Ok(Answer { status: 500, media: "text/plain".into(), ..Answer::default() });
        }
        self.arrived.lock().unwrap().push(ask.url.rsplit('/').next().unwrap().to_owned());
        match does {
            Does::LoseTheAnswer => Err(Unanswered { may_have_arrived: true, why: "The line went dead.".into() }),
            _ => Ok(Answer { status: 200, media: "text/plain".into(), ..Answer::default() }),
        }
    }
}

/// The model that the agent asks. It does the next thing of a fixed list, whatever it is told.
impl Models for Service {
    fn answer(&self, ask: &agents::talk::Ask) -> Result<agents::talk::Answer, Failure> {
        mind::check(None, ask);
        let does = *self.does.lock().unwrap();
        if does != Does::Work {
            let may_cost = does == Does::LoseTheAnswer;
            return Err(Failure { trouble: Trouble::Busy, why: "It is a stand-in.".into(), may_cost });
        }
        let Turn::Told(task) = &ask.turns[0] else { panic!("a conversation begins with its task") };
        let question = json!({ "question": "Ship it?", "looked_up": [], "options": [
            { "label": "Yes", "consequence": "It ships." }, { "label": "No", "consequence": "It does not." },
        ] });
        let ticket = json!({ "team": "core", "title": "made by an agent" });
        let ticket = json!({ "operation": "tickets.create", "input": ticket });
        let report = json!({ "outcome": "done", "summary": "All of it." });
        let all = [("ask", question), ("use", ticket), ("finish", report)];
        let said = ask.turns.iter().filter(|t| matches!(t, Turn::Model { .. })).count();
        // Either one after another, or everything before the report at once.
        let now = match (task.starts_with("At once"), said) {
            (true, 0) => &all[..2],
            (true, _) => &all[2..],
            (false, n) => &all[n..=n],
        };
        let one = |(name, input): &(&str, Value)| {
            Block::Use(Use { id: format!("{name}{said}"), name: (*name).to_owned(), input: input.clone() })
        };
        let blocks: Vec<Block> = now.iter().map(one).collect();
        let raw = Raw { kind: Kind::Compatible, content: json!(blocks) };
        let used = Used { input: 100, output: 100, cache_read: 0, cache_write: 0 };
        Ok(agents::talk::Answer { blocks, raw, stop: Stop::Use, used })
    }
}

/// One turn of the loop in a server.
type Work = Arc<dyn Fn(&Engine, u64) -> Result<bool, Fault> + Send + Sync>;

struct Site {
    store: Arc<FaultyStore>,
    /// The second is there for what another server does in the middle of what the first does.
    servers: [Arc<Engine>; 2],
    service: Arc<Service>,
    owner: Actor,
    workflow: String,
    machines: [Value; 2],
    overlap: &'static str,
    /// An agent does the work.
    agent: bool,
    at_once: bool,
    /// What is further away than this does not come.
    far: u64,
}

/// How often what can go wrong does, in one history, and what people do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Left {
    /// Runs that someone still starts.
    starts: u8,
    /// A machine dies, and what it was doing may still answer.
    machine_deaths: u8,
    /// A server dies between two commits.
    server_deaths: u8,
    /// Another server does something between two commits of the first.
    between: u8,
    /// A reply does not reach a machine, or an answer of the other service does not reach the server.
    lost: u8,
    /// A command fails, or the other service refuses.
    failures: u8,
    pauses: u8,
    cancels: u8,
}

#[derive(Clone, Debug, PartialEq)]
struct Job {
    attempt: Value,
    /// Its result was taken, but the machine did not learn that.
    counted: bool,
}

#[derive(Clone)]
struct Going {
    site: Arc<Site>,
    realm: Arc<Realm>,
    now: u64,
    left: Left,
    hands: [Option<Job>; 2],
    /// What machines that died were doing.
    late: Vec<(usize, Job)>,
    /// What each run did so far, worked out from what happened and not from what the engine says.
    did: BTreeMap<String, Did>,
    broken: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Did {
    /// The newest attempt that was given out, for each step.
    given: BTreeMap<String, u64>,
    /// The results that counted and were good.
    good: Vec<String>,
    answered: bool,
    yes: bool,
    tickets: usize,
    calls: usize,
    /// As the log says.
    state: String,
}

fn rows(realm: &Realm, table: &str) -> Vec<Value> {
    let all = realm.scan(&key::encode(&("r", table)), None, usize::MAX).unwrap();
    all.into_iter().map(|(_, v)| serde_json::from_slice(&v).unwrap()).collect()
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn place_of(a: &Value) -> String {
    format!("{}/{}", a["at"], a["item"])
}
fn is_over(state: &str) -> bool {
    matches!(state, "succeeded" | "failed" | "cancelled")
}

impl Going {
    fn start(steps: Value, overlap: &'static str, left: Left, far: u64) -> Self {
        let store = Arc::new(FaultyStore::new(0, 0));
        let service = Arc::new(Service::default());
        let server = || {
            Arc::new(
                app::engine(store.clone(), Files::memory())
                    .with(Outside(service.clone()))
                    .with(Minds::new(service.clone()))
                    .with(Vault::new(vec![[9; 32]]).unwrap()),
            )
        };
        let servers = [server(), server()];
        let owner = Actor { in_person: true, ..Actor::member(&world::found(&servers[0], REALM).owner, "web") };
        let ask =
            |op: &str, input: Value| world::ask(&servers[0], REALM, &owner, op, input, None, START).unwrap().output;
        let costs = json!({ "input": 1, "output": 5, "cache_read": 0.1 });
        let model = json!({ "name": "big", "context": 200_000, "output": 4000, "costs": costs });
        let at = "https://models.example.com";
        let provider = json!({ "kind": "compatible", "name": "Mine", "address": at, "key": sim::runs::MODEL_KEY, "models": [model] });
        ask("providers.connect", provider);
        let agent = json!({
            "name": "a", "model": "big", "tools": ["tickets.*"], "may": { "write": ["team:core"] },
            "limits": { "dollars": 1, "dollars_a_month": 20, "requests": 12 }, "instructions": "Do it.",
        });
        let agent: agents::definition::Definition = serde_json::from_value(agent).unwrap();
        ask("agents.save", json!({ "text": agents::definition::write(&agent).unwrap() }));
        let d = json!({
            "name": "W", "on": [{ "by_hand": true }], "subject": "same", "steps": steps,
            "may": { "write": ["team:core"], "reach": ["api.example.com"] },
            "limits": { "overlap": overlap, "paused_hours": 1, "minutes": 600 },
        });
        let (agent, at_once) = (!d["steps"][0]["agent"].is_null(), text(&d["steps"][0]["agent"]["task"]) == "At once");
        let d: workflows::definition::Definition = serde_json::from_value(d).unwrap();
        let written = workflows::definition::write(&d).unwrap();
        let workflow = ask("workflows.save", json!({ "place": "team:core", "text": written }))["id"].clone();
        ask("workflows.turn_on", json!({ "workflow": workflow }));
        let machines = ["a", "b"].map(|key| {
            let hash = sha256_hex(key.as_bytes());
            let m = ask("machines.add", json!({ "place": "org", "name": key, "hash": hash }));
            json!({ "machine": m["id"], "key": key })
        });
        // What everything else does once, so that only the runs have something left to do.
        for _ in 0..100 {
            for kind in servers[0].timers_due(REALM, START).unwrap() {
                servers[0].ring(REALM, kind, START).unwrap();
            }
        }
        let realm = store.inner().moment(REALM);
        let workflow = workflow.as_str().unwrap().to_owned();
        let site = Arc::new(Site { store, servers, service, owner, workflow, machines, overlap, agent, at_once, far });
        Going { site, realm, now: START, left, hands: [None, None], late: vec![], did: BTreeMap::new(), broken: None }
    }

    /// Does something from here, and looks at what came of it.
    fn then<T>(&self, f: impl FnOnce(&Site) -> T) -> (T, Self) {
        self.site.store.inner().go_back(REALM, self.realm.clone());
        self.site.service.arrived.lock().unwrap().clear();
        let answer = f(&self.site);
        self.site.store.goes_after(None);
        self.site.store.no_more();
        let mut then = Going { realm: self.site.store.inner().moment(REALM), ..self.clone() };
        for run in self.site.service.arrived.lock().unwrap().iter() {
            then.happened(run, |d| d.calls += 1);
        }
        let new = then.realm.log(self.realm.log_end(), usize::MAX).unwrap();
        for r in &new {
            then.read(r);
        }
        (answer, then)
    }
    fn happened(&mut self, run: &str, what: impl FnOnce(&mut Did)) {
        what(self.did.entry(run.to_owned()).or_default());
    }
    fn wrong_if(&mut self, bad: bool, what: impl FnOnce() -> String) {
        if bad && self.broken.is_none() {
            self.broken = Some(what());
        }
    }
    /// One commit, as anyone could read it.
    fn read(&mut self, r: &LogRecord) {
        for e in &r.events {
            match e.kind.as_str() {
                "run.changed" | "run.finished" | "run.created" => {
                    let (run, state) = (text(&e.data["run"]).to_owned(), text(&e.data["state"]).to_owned());
                    if state.is_empty() {
                        continue;
                    }
                    let was = self.did.get(&run).map(|d| d.state.clone()).unwrap_or_default();
                    self.wrong_if(is_over(&was) && was != state, || format!("A run that had {was} is {state}"));
                    self.happened(&run, |d| d.state = state);
                }
                "ticket.created" => {
                    let run = r.actor.run.clone().unwrap_or_default();
                    let d = self.did.get(&run).cloned().unwrap_or_default();
                    if self.site.agent {
                        self.wrong_if(d.state != "running", || format!("An agent acts while its run is {}", d.state));
                        self.wrong_if(!d.answered && !self.site.at_once, || {
                            "An agent goes on without an answer".into()
                        });
                        self.wrong_if(d.tickets > 0, || "An agent acts twice".into());
                        self.happened(&run, |d| d.tickets += 1);
                        continue;
                    }
                    self.wrong_if(d.state != "running", || format!("It acts while its run is {}", d.state));
                    self.wrong_if(!d.yes, || "It acts and nobody said yes".into());
                    self.wrong_if(d.good.is_empty(), || "It acts although what it needs did not succeed".into());
                    self.wrong_if(d.tickets > 0, || "It acts twice".into());
                    self.happened(&run, |d| d.tickets += 1);
                }
                _ => {}
            }
        }
    }
    fn say(&self, who: &Actor, op: &str, input: Value) -> Option<(Value, Self)> {
        let (answer, then) = self.then(|s| world::ask(&s.servers[0], REALM, who, op, input.clone(), None, self.now));
        match answer {
            Ok(a) => Some((a.output, then)),
            Err(Fault::Refused(_)) => None,
            Err(f) => panic!("{op} {input}: {f:?}"),
        }
    }
    fn machine(&self, n: usize, op: &str, more: Value) -> Option<(Value, Self)> {
        let mut input = self.site.machines[n].clone();
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.say(&Actor::nobody("api"), op, input)
    }
    fn with(&self, name: impl Into<String>, change: impl FnOnce(&mut Self)) -> (String, Self) {
        let mut then = self.clone();
        change(&mut then);
        (name.into(), then)
    }

    fn take(&self, n: usize, out: &mut Vec<(String, Self)>) {
        let Some((given, then)) = self.machine(n, "machines.take", json!({})) else { return };
        let a = given["work"]["attempt"].clone();
        if a.is_null() {
            return;
        }
        let (_, mut then) = then.with("", |t| {
            t.happened(text(&a["run"]), |d| {
                let newest = d.given.entry(place_of(&a)).or_default();
                *newest = (*newest).max(a["attempt"].as_u64().unwrap());
            });
        });
        let state = then.did[text(&a["run"])].state.clone();
        then.wrong_if(state != "running" && state != "cancelling", || format!("Work of a run that is {state}"));
        if self.left.lost > 0 {
            out.push(then.with(format!("machine {n} takes work, and does not learn that it has"), |t| {
                t.left.lost -= 1;
            }));
        }
        out.push(then.with(format!("machine {n} takes work"), |t| {
            t.hands[n] = Some(Job { attempt: a, counted: false });
        }));
    }
    /// The state after a machine said how it went, and whether that counted.
    fn result(&self, n: usize, job: &Job, ok: bool) -> Option<(bool, Self)> {
        let a = &job.attempt;
        let (said, mut then) = self.machine(n, "machines.finish", json!({ "attempt": a, "ok": ok }))?;
        let counted = said["counted"] == true;
        if counted {
            let before = &self.did[text(&a["run"])];
            then.wrong_if(job.counted, || "One result counts twice".into());
            let newest = before.given[&place_of(a)] == a["attempt"].as_u64().unwrap();
            then.wrong_if(!newest, || "The result of an earlier attempt counts".into());
            let state = before.state.clone();
            let takes = state == "running" || state == "cancelling";
            then.wrong_if(!takes, || format!("A result counts while its run is {state}"));
            if ok {
                let step = place_of(a);
                then.happened(text(&a["run"]), |d| d.good.push(step));
            }
        }
        Some((counted, then))
    }
    fn working(&self, n: usize, job: &Job, out: &mut Vec<(String, Self)>) {
        for ok in [true, false] {
            if !ok && self.left.failures == 0 {
                continue;
            }
            let Some((counted, then)) = self.result(n, job, ok) else { continue };
            let how = if ok { "is done" } else { "says that it failed" };
            let (_, then) = then.with("", |t| t.left.failures -= u8::from(!ok));
            if self.left.lost > 0 && ok {
                out.push(then.with(format!("machine {n} {how}, and does not learn that it was heard"), |t| {
                    t.left.lost -= 1;
                    t.hands[n].as_mut().unwrap().counted |= counted;
                }));
            }
            out.push(then.with(format!("machine {n} {how}"), |t| t.hands[n] = None));
        }
        if let Some((said, then)) = self.machine(n, "machines.renew", json!({ "attempt": job.attempt })) {
            let go_on = said["go_on"] == true;
            out.push(then.with(format!("machine {n} says that it still works"), |t| {
                if !go_on {
                    t.hands[n] = None;
                }
            }));
        }
        if self.left.machine_deaths > 0 {
            out.push(self.with(format!("machine {n} dies"), |t| {
                t.left.machine_deaths -= 1;
                t.hands[n] = None;
                t.late.push((n, job.clone()));
            }));
        }
    }
    /// What the loop in a server does: a step that acts, a call, or a timer. Whole, or cut off after any
    /// of its commits, or with something else between two of them.
    fn upkeep(&self, out: &mut Vec<(String, Self)>) {
        let registry = self.site.servers[0].registry();
        let mut all: Vec<(String, Work, usize)> = Vec::new();
        for kind in registry.timers.keys().filter(|k| self.rings(k)) {
            // An alarm of a run that is over changes nothing, so the next one belongs to the same event.
            let mut then = self.clone();
            while then.key() == self.key() && then.rings(kind) {
                then = then.then(|s| s.servers[0].ring(REALM, kind, self.now).unwrap()).1;
            }
            out.push((format!("the timer {kind} rings"), then));
        }
        let agents = [("agents.think.1", 3), ("agents.act.1", 3)].into_iter().filter(|_| self.site.agent);
        for (name, commits) in [("workflows.act", 3), ("workflows.call.1", 4)].into_iter().chain(agents) {
            let worker = registry.workers[name];
            all.push((format!("the server does {name}"), Arc::new(move |e, now| worker(e, REALM, now)), commits));
        }
        for (name, work, commits) in all {
            let calls = name.ends_with("call.1") || name.ends_with("think.1");
            let mut ways = vec![(Does::Work, "")];
            if calls && self.left.lost > 0 {
                ways.push((Does::LoseTheAnswer, ", and the answer is lost"));
            }
            if calls && self.left.failures > 0 {
                ways.push((Does::Refuse, ", and is refused"));
            }
            for (does, how) in ways {
                *self.site.service.does.lock().unwrap() = does;
                let (did, then) = self.then(|s| work(&s.servers[0], self.now));
                if !did.unwrap_or_else(|e| panic!("{name}: {e:?}")) {
                    break;
                }
                out.push(then.with(format!("{name}{how}"), |t| match does {
                    Does::Work => {}
                    Does::LoseTheAnswer => t.left.lost -= 1,
                    Does::Refuse => t.left.failures -= 1,
                }));
            }
            *self.site.service.does.lock().unwrap() = Does::Work;
            if !self.then(|s| work(&s.servers[0], self.now)).0.unwrap() {
                continue;
            }
            if self.left.server_deaths > 0 {
                for k in 1..commits {
                    let (_, then) = self.then(|s| {
                        s.store.goes_after(Some(k));
                        let _ = work(&s.servers[0], self.now);
                    });
                    out.push(then.with(format!("{name}, and dies after {k} commits"), |t| t.left.server_deaths -= 1));
                }
            }
            if self.left.between > 0 {
                self.between(&name, &work, commits, out);
            }
        }
    }
    fn rings(&self, kind: &str) -> bool {
        let due = |e: &Value| e["kind"] == kind && e["due"].as_u64().max(e["until"].as_u64()) <= Some(self.now);
        rows(&self.realm, "effect").iter().any(due)
    }
    fn between(&self, name: &str, work: &Work, commits: usize, out: &mut Vec<(String, Self)>) {
        for k in 1..commits {
            for other in ["runs.cancel", "runs.pause", "itself"] {
                for run in self.did.keys() {
                    let (_, then) = self.then(|s| {
                        let (e, owner, now) = (s.servers[1].clone(), s.owner.clone(), self.now);
                        let again = work.clone();
                        let run = run.clone();
                        s.store.meanwhile(k, move || {
                            // The first server was so slow that its hold ran out.
                            if other == "itself" {
                                again(&e, now + SLOW).unwrap();
                            } else {
                                let _ = world::ask(&e, REALM, &owner, other, json!({ "run": run }), None, now);
                            }
                        });
                        work(&s.servers[0], self.now).unwrap();
                    });
                    let what = format!("{name}, and after {k} commits comes {other}");
                    out.push(then.with(what, |t| {
                        t.left.between -= 1;
                        if other == "itself" {
                            t.now += SLOW;
                        }
                    }));
                    if other == "itself" {
                        break;
                    }
                }
            }
        }
    }
    fn people(&self, out: &mut Vec<(String, Self)>) {
        let owner = &self.site.owner;
        if self.left.starts > 0 {
            match self.say(owner, "workflows.start", json!({ "workflow": self.site.workflow })) {
                Some((run, then)) => out.push(then.with("someone starts it", |t| {
                    t.left.starts -= 1;
                    t.happened(text(&run["id"]), |_| {});
                })),
                None => out.push(self.with("someone cannot start it", |t| t.left.starts -= 1)),
            }
        }
        for d in rows(&self.realm, "decision").iter().filter(|d| d["state"] == "open") {
            for (option, name) in [(0, "yes"), (1, "no")] {
                let answer = json!({ "decision": d["id"], "option": option });
                let Some((_, then)) = self.say(owner, "decisions.answer", answer) else { continue };
                let run = text(&d["about"]).to_owned();
                let run = if run.is_empty() { run_of(d) } else { run };
                out.push(then.with(format!("someone answers {name}"), |t| {
                    t.happened(&run, |d| {
                        d.answered = true;
                        d.yes |= option == 0;
                    })
                }));
            }
        }
        for s in rows(&self.realm, "run_step").iter().filter(|s| s["state"] == "unknown") {
            // They looked, and say what is so.
            let done = self.did[text(&s["run"])].calls > 0;
            let what = json!({ "run": s["run"], "at": s["at"], "item": s["item"], "done": done });
            if let Some((_, then)) = self.say(owner, "runs.record_step", what) {
                out.push(("someone says how it went".into(), then));
            }
        }
        for (run, d) in self.did.iter().filter(|(_, d)| !is_over(&d.state)) {
            let mut may = Vec::new();
            if self.left.cancels > 0 {
                may.push(("runs.cancel", 1, 0));
            }
            if self.left.pauses > 0 {
                may.push(("runs.pause", 0, 1));
            }
            if d.state == "paused" {
                may.push(("runs.resume", 0, 0));
            }
            for (op, cancels, pauses) in may {
                if let Some((_, then)) = self.say(owner, op, json!({ "run": run })) {
                    out.push(then.with(op, |t| {
                        t.left.cancels -= cancels;
                        t.left.pauses -= pauses;
                    }));
                }
            }
        }
    }
    /// Every time that something waits for.
    fn times(&self) -> Vec<u64> {
        let mut all = Vec::new();
        for e in rows(&self.realm, "effect") {
            all.push(e["due"].as_u64().max(e["until"].as_u64()).unwrap());
        }
        all.extend(rows(&self.realm, "run_step").iter().filter_map(|s| s["hold"]["until"].as_u64()));
        all.retain(|t| *t > self.now && t - self.now <= self.site.far);
        all
    }
}
fn run_of(decision: &Value) -> String {
    text(&decision["conversation"]).trim_start_matches("run:").to_owned()
}

/// Ids in the order in which they are met, times from now, and nothing that only people read.
struct Plain {
    now: u64,
    far: u64,
    ids: Vec<String>,
}
impl Plain {
    fn id(&mut self, id: &str) -> String {
        let n = self.ids.iter().position(|i| i == id).unwrap_or(self.ids.len());
        if n == self.ids.len() {
            self.ids.push(id.into());
        }
        format!("#{n}")
    }
    fn time(&self, t: u64) -> String {
        match t.saturating_sub(self.now) {
            0 => "past".into(),
            t if t > self.far => "far".into(),
            t => format!("+{t}"),
        }
    }
    fn of(&mut self, v: &Value) -> Value {
        match v {
            Value::Number(n) if n.as_u64().is_some_and(|n| n >= START) => self.time(n.as_u64().unwrap()).into(),
            Value::String(s) if s.len() == 12 && s.chars().any(|c| c.is_ascii_digit()) => self.id(s).into(),
            Value::String(s) if s.starts_with("run:") => format!("run:{}", self.id(&s[4..])).into(),
            Value::Array(a) => a.iter().map(|v| self.of(v)).collect(),
            Value::Object(o) => o
                .iter()
                .filter(|(k, _)| !LEFT_OUT.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), self.of(v)))
                .collect::<serde_json::Map<_, _>>()
                .into(),
            v => v.clone(),
        }
    }
}
/// What people read, what things cost, and how long they took. Nothing decides by these here, except
/// the time that a run has left, which is far from over.
const LEFT_OUT: [&str; 13] = [
    "note",
    "cost",
    "worked",
    "waited",
    "created_seq",
    "created_at",
    "started_at",
    "ended_at",
    "offered_at",
    "since",
    "cause",
    "limits",
    "worker",
];

impl World for Going {
    fn key(&self) -> String {
        let mut p = Plain { now: self.now, far: self.site.far, ids: vec![] };
        let mut runs = rows(&self.realm, "run");
        runs.sort_by_key(|r| r["created_seq"].as_u64());
        let ids: Vec<String> = runs.iter().map(|r| text(&r["id"]).to_owned()).collect();
        let runs_open: Vec<String> =
            runs.iter().filter(|r| !is_over(text(&r["state"]))).map(|r| text(&r["id"]).to_owned()).collect();
        let runs: Vec<Value> = runs.iter().map(|r| p.of(r)).collect();
        let mut steps = rows(&self.realm, "run_step");
        // The order in which they were offered counts, not when.
        let mut offers: Vec<u64> = steps.iter().filter_map(|s| s["offered"].as_u64()).collect();
        offers.sort_unstable();
        for s in &mut steps {
            if let Some(o) = s["offered"].as_u64() {
                s["offered"] = offers.binary_search(&o).unwrap().into();
            }
        }
        // Whether it is the newest attempt counts, and not how many there were.
        let newest = |a: &Value| {
            let same = |s: &&Value| s["run"] == a["run"] && s["at"] == a["at"] && s["item"] == a["item"];
            steps.iter().find(same).is_some_and(|s| s["attempt"] == a["attempt"])
        };
        let is_open = |run: &Value| runs_open.contains(&text(run).to_owned());
        let mut effects = rows(&self.realm, "effect");
        effects.sort_by_key(|e| (e["due"].as_u64().max(e["until"].as_u64()), text(&e["id"]).to_owned()));
        let mut sessions = rows(&self.realm, "agent_session");
        for a in &mut sessions {
            a["live"] = newest(a).into();
        }
        let mut waiting: Vec<Value> = Vec::new();
        for e in &effects {
            let next = e["due"].as_u64().max(e["until"].as_u64()).unwrap_or_default();
            // An alarm makes a run look at itself. After its end there is nothing to see.
            if next > self.now + self.site.far || e["kind"] == "workflows.alarm" && !is_open(&e["payload"]["run"]) {
                continue;
            }
            let mut about = e["payload"].clone();
            if about["attempt"].is_u64() {
                about["attempt"] = newest(&about).into();
            }
            if about["request"].is_u64() {
                about["request"] = sessions.iter().any(|a| a["request"] == about["request"]).into();
            }
            let taken = e["attempts"].as_u64().min(Some(2));
            let e = json!([e["kind"], about, e["due"], e["until"], taken]);
            if e[0] != "workflows.alarm" || !waiting.contains(&e) {
                waiting.push(e);
            }
        }
        for s in &mut steps {
            s["attempt"] = (s["attempt"] != 0).into();
        }
        steps.sort_by_key(|s| (ids.iter().position(|r| s["run"] == **r), s["at"].as_u64()));
        // A machine that does nothing is like any other. One that has something is known by that.
        let steps: Vec<Value> = steps.iter().map(|s| p.of(s)).collect();
        let effects: Vec<Value> = waiting.iter().map(|e| p.of(e)).collect();
        // An agent goes on from what it asked for, what came of that, and how often its model answered.
        let sessions: Vec<Value> = sessions
            .iter()
            .map(|a| {
                let said = |e: &&Value| e["run"] == a["run"] && e["part"]["said"]["raw"].is_object();
                let said = rows(&self.realm, "agent_entry").iter().filter(said).count();
                let wanted = a["wanted"].as_array().unwrap().iter();
                let wanted: Vec<Value> =
                    wanted.map(|w| json!([w["what"]["name"], w["result"]["failed"], w["awaits"]])).collect();
                let (phase, aside, failures) = (&a["phase"], a["aside"] != 0, &a["failures"]);
                p.of(&json!([
                    a["run"],
                    a["live"],
                    phase,
                    aside,
                    failures,
                    wanted,
                    said,
                    a["news"].as_array().map(Vec::len)
                ]))
            })
            .collect();
        let decisions: Vec<Value> =
            rows(&self.realm, "decision").iter().map(|d| p.of(&json!([run_of(d), d["state"]]))).collect();
        let budgets: Vec<Value> =
            rows(&self.realm, "budget").iter().map(|b| p.of(&json!([b["id"], b["aside"]]))).collect();
        let mut job = |n: usize, j: &Job| {
            let machine = p.of(&self.site.machines[n]["machine"]);
            let mut a = j.attempt.clone();
            let newest = self.did[text(&a["run"])].given[&place_of(&a)];
            a["attempt"] = (a["attempt"] == newest).into();
            format!("{machine}{}{}", p.of(&a), j.counted)
        };
        let mut hands: Vec<_> = (0..2).map(|n| self.hands[n].as_ref().map(|j| job(n, j))).collect();
        hands.sort();
        let late: Vec<_> = self.late.iter().map(|(n, j)| job(*n, j)).collect();
        let did: Vec<_> =
            ids.iter().map(|r| &self.did[r]).map(|d| (d.good.len(), d.answered, d.yes, d.tickets, d.calls)).collect();
        format!(
            "{:?}{:?}{runs:?}{steps:?}{effects:?}{decisions:?}{budgets:?}{sessions:?}{hands:?}{late:?}{did:?}",
            self.left, self.broken
        )
    }
    fn next(&self) -> Vec<(String, Self)> {
        let mut out = Vec::new();
        for n in 0..2 {
            match &self.hands[n] {
                None => self.take(n, &mut out),
                Some(job) => self.working(n, job, &mut out),
            }
        }
        for (at, (n, job)) in self.late.iter().enumerate() {
            if let Some((_, then)) = self.result(*n, job, true) {
                out.push(then.with(format!("a late answer comes from machine {n}"), |t| {
                    t.late.remove(at);
                }));
            }
        }
        self.upkeep(&mut out);
        self.people(&mut out);
        if let Some(t) = self.times().into_iter().min() {
            out.push(self.with(format!("{} seconds pass", (t - self.now) / 1000), |s| s.now = t));
        }
        out
    }
    fn wrong(&self) -> Option<String> {
        if self.broken.is_some() {
            return self.broken.clone();
        }
        let steps = rows(&self.realm, "run_step");
        let runs = rows(&self.realm, "run");
        let busy = |r: &&Value| matches!(text(&r["state"]), "running" | "waiting" | "cancelling" | "paused" if r["started"] == true);
        if self.site.overlap != "both" && runs.iter().filter(busy).count() > 1 {
            return Some("Two runs about the same thing are under way".into());
        }
        // Everything that was due was done.
        if !self.site.servers[0].registry().timers.keys().any(|k| self.rings(k)) {
            if steps
                .iter()
                .any(|s| s["state"] == "running" && s["hold"]["until"].as_u64().is_some_and(|t| t <= self.now))
            {
                return Some("A machine is silent for too long, and nobody noticed".into());
            }
            let mut open = runs.iter().map(|r| text(&r["state"])).filter(|s| !is_over(s)).peekable();
            if open.peek().is_some() && open.all(|s| s == "queued") {
                return Some("A run is in line behind nobody, and does not start".into());
            }
        }
        let decisions = rows(&self.realm, "decision");
        for r in &runs {
            if decisions.iter().filter(|d| run_of(d) == text(&r["id"])).count() > 1 {
                return Some("People are asked the same thing twice".into());
            }
            let (state, did) = (text(&r["state"]), &self.did[text(&r["id"])]);
            if state != did.state {
                return Some(format!("The log says {:?}, and the run {state:?}", did.state));
            }
            let of: Vec<&Value> = steps.iter().filter(|s| s["run"] == r["id"]).collect();
            let has = |id: &str| of.iter().find(|s| s["id"] == id).copied();
            if is_over(state) {
                if of.iter().any(|s| matches!(text(&s["state"]), "pending" | "running" | "waiting")) {
                    return Some(format!("A run is {state}, and a step of it is not over"));
                }
                if r["started"] == true && has("clean").is_some_and(|s| s["attempt"] == 0) {
                    return Some(format!("A run is {state}, and nobody tried to clean up"));
                }
            }
            if state == "succeeded" && has("ship").is_some_and(|s| s["state"] == "succeeded") && did.tickets != 1 {
                return Some("It says that it acted, and it did not".into());
            }
            if let Some(call) = has("call") {
                if did.calls > 1 {
                    return Some("A call that must not be repeated was".into());
                }
                if call["state"] == "succeeded" && did.calls == 0 {
                    return Some("It says that it called, and it did not".into());
                }
            }
        }
        // An answer that is still out is paid for when it comes, also after the end.
        let out = rows(&self.realm, "agent_session").iter().any(|a| a["phase"] == "thinking");
        if !out
            && runs.iter().all(|r| is_over(text(&r["state"])))
            && rows(&self.realm, "budget").iter().any(|b| b["aside"] != 0)
        {
            return Some("Money is set aside, and nothing needs it".into());
        }
        None
    }
    fn at_rest(&self) -> bool {
        self.left.starts == 0
            && self.did.values().all(|d| is_over(&d.state))
            && self.hands == [None, None]
            && self.late.is_empty()
            && rows(&self.realm, "effect")
                .iter()
                .all(|e| e["kind"] == "workflows.alarm" || e["due"].as_u64() > Some(self.now + self.site.far))
    }
}

/// Goes through everything, and through no fewer states than there were when this was written, less some.
fn go(steps: Value, overlap: &'static str, left: Left, far: u64, least: usize) {
    let seen =
        every(Going::start(steps, overlap, left, far), 100_000).unwrap_or_else(|wrong| panic!("{left:?}: {wrong}"));
    println!("{left:?} {seen:?}");
    assert!(seen.states > least && seen.at_rest > 20, "it reached too little to say anything: {seen:?}");
}
/// A pause ends by itself only after an hour, and what is further away than this is not waited for.
const SOON: u64 = 20 * MINUTE;
const ONE: Left =
    Left { starts: 1, machine_deaths: 0, server_deaths: 0, between: 0, lost: 0, failures: 0, pauses: 0, cancels: 0 };
fn build(retries: u8) -> Value {
    json!({ "id": "build", "run": "make", "minutes": 1 + retries, "retries": retries })
}
fn ask() -> Value {
    json!({ "id": "ask", "ask": { "question": "Ship it?", "options": ["Yes", "No"] } })
}
fn ship() -> Value {
    let act = json!({ "op": "tickets.create", "input": { "team": "core", "title": "made {{ run.id }}" } });
    json!({ "id": "ship", "when": "steps.ask.output.answer == 'Yes'", "minutes": 2, "act": act })
}
fn call() -> Value {
    let url = "https://api.example.com/{{ run.id }}";
    let call = json!({ "url": url, "method": "POST", "body": "x", "ignore_answer": true });
    json!({ "id": "call", "minutes": 5, "if_unknown": "ask", "retries": 1, "call": call })
}
fn clean() -> Value {
    json!({ "id": "clean", "cleanup": true, "run": "make clean", "minutes": 1 })
}
fn whole() -> Value {
    json!([build(1), ask(), ship(), clean()])
}

#[test]
fn a_run_goes_on_in_every_order_when_machines_die_fail_or_answer_late() {
    go(whole(), "wait", Left { machine_deaths: 1, ..ONE }, SOON, 2000);
    go(whole(), "wait", Left { lost: 1, failures: 1, ..ONE }, SOON, 8000);
}
#[test]
fn a_step_acts_once_in_every_order_when_servers_die_or_get_in_each_others_way() {
    go(whole(), "wait", Left { server_deaths: 1, between: 1, ..ONE }, SOON, 12_000);
}
#[test]
fn a_call_is_made_once_in_every_order_or_a_person_is_asked() {
    let left = Left { server_deaths: 1, between: 1, lost: 1, failures: 1, cancels: 1, ..ONE };
    go(json!([call(), clean()]), "wait", left, SOON, 17_000);
}
#[test]
fn a_run_can_be_paused_and_cancelled_in_every_order() {
    go(whole(), "wait", Left { pauses: 1, cancels: 1, ..ONE }, SOON, 14_000);
    // Here nobody continues it, and the pause comes to its limit.
    go(json!([ask(), clean()]), "wait", Left { pauses: 1, cancels: 1, ..ONE }, 61 * MINUTE, 600);
}
#[test]
fn a_run_can_be_cancelled_in_every_order_while_machines_die() {
    let left = Left { machine_deaths: 1, lost: 1, cancels: 1, ..ONE };
    go(json!([build(0), clean()]), "wait", left, SOON, 2000);
}
#[test]
fn runs_about_the_same_thing_take_turns_in_every_order() {
    go(json!([build(0)]), "wait", Left { starts: 2, pauses: 1, ..ONE }, SOON, 3000);
    go(json!([build(0), clean()]), "cancel_older", Left { starts: 2, ..ONE }, SOON, 10_000);
    go(json!([build(0)]), "skip", Left { starts: 2, cancels: 1, ..ONE }, SOON, 500);
    go(json!([build(0)]), "both", Left { starts: 2, cancels: 1, ..ONE }, SOON, 900);
}
fn agent(task: &str) -> Value {
    json!({ "id": "agent", "agent": { "agent": "a", "task": task }, "minutes": 15 })
}
#[test]
fn an_agent_does_and_asks_everything_once_in_every_order() {
    go(json!([agent("At once")]), "wait", Left { server_deaths: 1, between: 1, ..ONE }, SOON, 25_000);
}
#[test]
fn an_agent_goes_on_in_every_order_when_its_model_or_a_server_fails() {
    let left = Left { lost: 1, failures: 1, server_deaths: 1, ..ONE };
    go(json!([agent("At once")]), "wait", left, SOON, 6000);
}
#[test]
fn an_agent_can_be_paused_and_stopped_in_every_order() {
    go(json!([agent("One by one")]), "wait", Left { pauses: 1, cancels: 1, ..ONE }, SOON, 5000);
    go(json!([agent("At once")]), "wait", Left { pauses: 1, cancels: 1, ..ONE }, SOON, 1000);
}
