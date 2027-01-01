//! Random workflows on two servers, with machines that die or answer late, a store that fails,
//! lost replies, jumps in time, and people who pause, cancel and repeat things.
//!
//! What has to be true is worked out here from the log and from the workflows as generated, not
//! by asking the engine what it meant to do.

use crate::faults::FaultyStore;
use crate::mind::{Mind, hidden};
use crate::rng::Rng;
use crate::world::{self, World};
use agents::talk::Minds;
use agents::work::{Entry, How, Outcome as Report, Part, Phase, Session};
use files::store::Files;
use kernel::log::LogRecord;
use kernel::log::sha256_hex;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use workflows::definition::Kind;
use workflows::outside::{Answer, Ask, Network, Outside, Unanswered};
use workflows::vault::Vault;

const REALM: &str = "runs";
const MINUTE: u64 = 60_000;

#[derive(Default, Debug, Clone)]
pub struct Tally {
    pub calls: usize,
    /// Calls of which nobody knows whether they were made.
    pub unknown: usize,
    pub secrets: usize,
    /// Times of a schedule that came.
    pub scheduled: usize,
    pub runs: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub not_started: usize,
    pub loops: usize,
    pub acts: usize,
    pub lost_machines: usize,
    pub late_results: usize,
    pub paused: usize,
    pub retried: usize,
    pub out_of_money: usize,
    pub cleaned_up: usize,
    pub emergencies: usize,
    pub not_cleaned_up: usize,
    pub steered: usize,
    pub agents_done: usize,
    /// Agents that others asked for help, and that finished.
    pub helped: usize,
    pub refused_things: usize,
    pub fell_back: usize,
    pub folded: usize,
    pub unused_answers: usize,
    pub answers: usize,
    /// Commands that agents ran on machines, and those of which nobody knows how far they got.
    pub commands: usize,
    pub lost_commands: usize,
    /// Steps that the model of workflow runs allows.
    pub judged: u64,
    /// Altered logs of which it noticed that something is wrong, by what was altered.
    pub caught: BTreeMap<&'static str, usize>,
}
impl Tally {
    pub fn add(&mut self, o: Tally) {
        self.calls += o.calls;
        self.judged += o.judged;
        o.caught.into_iter().for_each(|(what, n)| *self.caught.entry(what).or_default() += n);
        self.unknown += o.unknown;
        self.secrets += o.secrets;
        self.runs += o.runs;
        self.scheduled += o.scheduled;
        self.succeeded += o.succeeded;
        self.failed += o.failed;
        self.cancelled += o.cancelled;
        self.not_started += o.not_started;
        self.loops += o.loops;
        self.acts += o.acts;
        self.lost_machines += o.lost_machines;
        self.late_results += o.late_results;
        self.paused += o.paused;
        self.retried += o.retried;
        self.out_of_money += o.out_of_money;
        self.cleaned_up += o.cleaned_up;
        self.emergencies += o.emergencies;
        self.not_cleaned_up += o.not_cleaned_up;
        self.steered += o.steered;
        self.agents_done += o.agents_done;
        self.helped += o.helped;
        self.refused_things += o.refused_things;
        self.fell_back += o.fell_back;
        self.folded += o.folded;
        self.unused_answers += o.unused_answers;
        self.answers += o.answers;
        self.commands += o.commands;
        self.lost_commands += o.lost_commands;
    }
}

struct Made {
    id: String,
    overlap: &'static str,
    /// Listens to every ticket, or only to those people made.
    everything: bool,
    on: bool,
    /// When it was turned on, if it also starts every two minutes.
    every_two_minutes: Option<u64>,
    steps: Vec<Value>,
}

fn random_workflow(rng: &mut Rng, name: usize) -> (Value, &'static str, bool) {
    let overlap = ["wait", "cancel_older", "skip", "both"][rng.below(4)];
    let everything = rng.one_in(3);
    let mut steps = Vec::new();
    let n = 1 + rng.below(4);
    for i in 0..n {
        let id = format!("s{i}");
        let mut s = json!({ "id": id });
        if i > 0 && rng.one_in(2) {
            let needs: Vec<String> = (0..i).filter(|_| rng.one_in(2)).map(|j| format!("s{j}")).collect();
            s["needs"] = json!(needs);
        }
        // Agents and tickets come up most: few histories let an agent finish or a loop close.
        match rng.below(10) {
            6 | 7 => {
                // Not safe to repeat, and it carries a secret that the service repeats back.
                s["call"] = json!({
                    "url": "https://api.example.com/x/{{ run.id }}", "method": "POST", "body": "key={{ secrets.KEY }}",
                    "ignore_answer": rng.one_in(2),
                });
                s["if_unknown"] = ["ask", "ask", "fail", "retry"][rng.below(4)].into();
                s["secrets"] = json!(["KEY"]);
            }
            0 | 1 => s["run"] = "make".into(),
            5 | 8 => {
                s["agent"] = json!({ "agent": "a", "task": format!("Work {{{{ run.id }}}} s{i} on {{{{ event.data }}}}"), "dollars": 0.2 })
            }
            2 | 3 | 9 => s["act"] = json!({ "op": "tickets.create", "input": { "team": "core" } }),
            _ => s["wait"] = json!({ "minutes": 1 + rng.below(3) }),
        }
        if s["wait"].is_null() && rng.one_in(3) {
            s["each"] = json!((0..rng.below(4)).map(|k| format!("i{k}")).collect::<Vec<_>>());
        }
        if s["agent"].is_object() && !s["each"].is_null() {
            s["agent"]["task"] = format!("Work {{{{ run.id }}}} s{i} {{{{ each }}}}").into();
        }
        if s["act"].is_object() {
            // The title says which step of which run made it, so that a second one would show.
            let item = if s["each"].is_null() { "" } else { " {{ each }}" };
            s["act"]["input"]["title"] = format!("made {{{{ run.id }}}} s{i}{item}").into();
        }
        if rng.one_in(3) {
            s["retries"] = (1 + rng.below(2)).into();
        }
        if rng.one_in(5) {
            s["may_fail"] = true.into();
        }
        if i > 0 {
            s["after"] = ["success", "success", "success", "failure", "any"][rng.below(5)].into();
        }
        steps.push(s);
    }
    if rng.one_in(2) {
        steps.push(json!({ "id": "clean", "cleanup": true, "run": "make clean", "minutes": 1 }));
    }
    let mut on = json!({ "event": "ticket.created" });
    if !everything {
        on["when"] = "event.data.ticket != null && event.actor != ''".into();
    }
    let mut on = vec![on];
    if rng.one_in(3) {
        on.push(json!({ "schedule": "*/2 * * * *" }));
    }
    let dollars = if rng.one_in(4) { 0.05 } else { 5.0 };
    let d = json!({
        "name": format!("W{name}"), "on": on, "subject": "same", "steps": steps,
        "may": { "write": ["team:core"], "reach": ["api.example.com"], "secrets": ["KEY"] },
        "limits": { "overlap": overlap, "at_once": 1 + rng.below(4), "dollars": dollars, "paused_hours": 1 },
    });
    (d, overlap, everything)
}

struct Machine {
    id: String,
    key: String,
    doing: Vec<Value>,
    /// The latest thing it did for an agent, by attempt, and what it has to say about it.
    did: BTreeMap<String, Value>,
}
/// The step an attempt is at, without the number of the attempt.
fn place_of(a: &Value) -> String {
    format!("{}/{}/{}", a["run"], a["at"], a["item"])
}

/// What the caller could tell about a call that arrived.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Heard {
    Nothing,
    Refused,
    Done,
}
/// An outside service that is sometimes away, slow, or cut off before it can answer.
struct Service {
    rng: Mutex<Rng>,
    /// What reached it, by what each call says identifies it.
    seen: Mutex<BTreeMap<String, Vec<Heard>>>,
}
const SECRET: &str = "correct horse battery";
impl Network for Service {
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered> {
        let what = self.rng.lock().unwrap().below(6);
        if what == 0 {
            return Err(Unanswered { may_have_arrived: false, why: "Nobody is there.".into() });
        }
        assert_eq!(ask.body.as_deref(), Some(format!("key={SECRET}").as_str()));
        let (heard, answer) = match what {
            1 => (Heard::Nothing, Err(Unanswered { may_have_arrived: true, why: "The line went dead.".into() })),
            2 => {
                let body = format!("not {SECRET}");
                (Heard::Refused, Ok(Answer { status: 500, media: "text/plain".into(), body, ..Answer::default() }))
            }
            _ => {
                let body = json!({ "you said": ask.body }).to_string();
                (Heard::Done, Ok(Answer { status: 200, media: "application/json".into(), body, ..Answer::default() }))
            }
        };
        self.seen.lock().unwrap().entry(ask.headers["idempotency-key"].clone()).or_default().push(heard);
        answer
    }
}
pub const MODEL_KEY: &str = "sk-stand-in-for-a-key";
fn server(store: &Arc<FaultyStore>, service: &Arc<Service>, mind: &Arc<Mind>) -> Engine {
    let vault = Vault::new(vec![[9; 32]]).unwrap();
    app::engine(store.clone(), Files::memory())
        .with(vault)
        .with(Outside(service.clone()))
        .with(Minds::new(mind.clone()))
}

struct Sim {
    mind: Arc<Mind>,
    service: Arc<Service>,
    store: Arc<FaultyStore>,
    servers: [Engine; 2],
    rng: Rng,
    boss: Actor,
    now: u64,
    seed: u64,
    calls: u64,
    tally: Tally,
    /// The latest attempt given out for each step.
    given: BTreeMap<String, u64>,
    /// The attempts that are an agent's.
    of_agents: BTreeSet<String>,
    /// How often each command of an agent was run.
    ran: BTreeMap<String, usize>,
}
impl Sim {
    /// A machine brings back a result. Only the latest attempt may count.
    fn bring(&mut self, input: Value) {
        let a = input["attempt"].clone();
        let counted = self.say(&Actor::nobody("api"), "machines.finish", input).unwrap()["counted"] == true;
        let newest = self.given[&place_of(&a)] == a["attempt"].as_u64().unwrap();
        assert!(!counted || newest, "seed {}: an earlier attempt counted: {a}", self.seed);
        self.tally.late_results += usize::from(!counted);
    }
    fn say(&mut self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        self.calls += 1;
        let s = self.rng.below(2);
        let key = format!("k{}", self.calls);
        world::insist(&self.servers[s], REALM, who, op, input, &key, self.now).map(|r| r.output)
    }
    fn must(&mut self, op: &str, input: Value) -> Value {
        let boss = self.boss.clone();
        self.say(&boss, op, input.clone()).unwrap_or_else(|e| panic!("seed {}: {op} {input}: {e:?}", self.seed))
    }
    /// Rings timers and does steps that act, until nothing is left or it was enough for now.
    fn upkeep(&mut self, most: usize) -> bool {
        for _ in 0..most {
            let s = self.rng.below(2);
            if self.rng.one_in(30) {
                self.servers[s] = server(&self.store, &self.service, &self.mind);
            }
            let e = &self.servers[s];
            let mut did = false;
            for kind in e.registry().timers.keys() {
                did |= calm(e.ring(REALM, kind, self.now), self.seed);
            }
            for work in e.registry().workers.values() {
                did |= calm(work(e, REALM, self.now), self.seed);
            }
            if !did {
                return true;
            }
        }
        false
    }
}
/// A store that fails is part of the game. Anything else is a defect.
fn calm(r: Result<bool, Fault>, seed: u64) -> bool {
    match r {
        Ok(did) => did,
        Err(Fault::Store(_)) => true,
        Err(e) => panic!("seed {seed}: {e:?}"),
    }
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x77, [0, 4, 12][rng.below(3)]));
    let service = Arc::new(Service { rng: Mutex::new(Rng(seed ^ 0x55)), seen: Mutex::default() });
    let mind = Arc::new(Mind::new(seed ^ 0x33));
    let servers = [server(&store, &service, &mind), server(&store, &service, &mind)];
    let World { owner, .. } = world::found(&servers[0], REALM);
    let boss = Actor { in_person: true, ..Actor::member(&owner, "api") };
    let mut sim = Sim {
        mind,
        service,
        store,
        servers,
        rng,
        boss: boss.clone(),
        now: 1000,
        seed,
        calls: 0,
        tally: Tally::default(),
        given: BTreeMap::new(),
        of_agents: BTreeSet::new(),
        ran: BTreeMap::new(),
    };

    sim.must("secrets.set", json!({ "place": "team:core", "name": "KEY", "value": SECRET }));
    let model = |name: &str| json!({ "name": name, "context": 18_000, "output": 4000, "costs": { "input": 1, "output": 5, "cache_read": 0.1 } });
    let provider = json!({ "kind": "compatible", "name": "Mine", "address": "https://models.example.com", "key": MODEL_KEY, "models": [model("big"), model("small")] });
    sim.must("providers.connect", provider);
    let agent = json!({
        "name": "a", "model": "big", "fallback": "small", "tools": ["tickets.*"], "may": { "write": ["team:core"] }, "hands": ["run"], "machine": { "size": "medium" }, "helpers": ["b"],
        "limits": { "dollars": 0.3, "dollars_a_month": 20, "requests": 12 }, "instructions": "Do what the task says.",
    });
    let mut other = agent.clone();
    (other["name"], other["helpers"], other["hands"], other["machine"]) =
        ("b".into(), json!(["a"]), json!([]), json!({}));
    for agent in [agent, other] {
        let agent: agents::definition::Definition = serde_json::from_value(agent).unwrap();
        sim.must("agents.save", json!({ "text": agents::definition::write(&agent).unwrap() }));
    }
    let mut made = Vec::new();
    for i in 0..1 + sim.rng.below(3) {
        let (d, overlap, everything) = random_workflow(&mut sim.rng, i);
        let d: workflows::definition::Definition = serde_json::from_value(d).unwrap();
        let text = workflows::definition::write(&d).unwrap();
        let w = sim.must("workflows.save", json!({ "place": "team:core", "text": text }));
        let id = w["id"].as_str().unwrap().to_owned();
        sim.must("workflows.turn_on", json!({ "workflow": id }));
        let steps = d.steps.iter().map(|s| json!(s)).collect();
        let every_two_minutes = (d.on.len() > 1).then_some(sim.now);
        made.push(Made { id, overlap, everything, on: true, every_two_minutes, steps });
    }
    sim.must("budgets.set", json!({ "budget": "team:core", "dollars": 100 }));
    let mut machines = Vec::new();
    for i in 0..2 {
        let key = format!("key {i}");
        let input = json!({ "place": "org", "name": format!("M{i}"), "hash": sha256_hex(key.as_bytes()) });
        let id = sim.must("machines.add", input)["id"].as_str().unwrap().to_owned();
        machines.push(Machine { id, key, doing: vec![], did: BTreeMap::new() });
    }

    let mut stopped = false;
    // Results that a machine still means to send, though it was given up on.
    let mut late: Vec<(usize, Value)> = Vec::new();
    for _ in 0..steps {
        sim.now += [0, 500, 20_000, MINUTE, 90_000][sim.rng.below(5)];
        match sim.rng.below(16) {
            0 | 1 => {
                sim.must("tickets.create", json!({ "team": "core", "title": "By hand" }));
            }
            2..=4 => {
                let open = sim.must("runs.list", json!({ "place": "team:core", "open": true }));
                let open = open["items"].as_array().unwrap();
                if !open.is_empty() && sim.rng.one_in(2) {
                    // Someone on another server interferes while this one is in the middle.
                    let run = open[sim.rng.below(open.len())]["id"].clone();
                    let (engine, boss, now) = (server(&sim.store, &sim.service, &sim.mind), boss.clone(), sim.now);
                    let op = ["runs.cancel", "runs.pause"][sim.rng.below(2)];
                    let key = format!("m{}", sim.calls);
                    let act = move || {
                        let _ = world::insist(&engine, REALM, &boss, op, json!({ "run": run }), &key, now);
                    };
                    sim.store.meanwhile(sim.rng.below(8), act);
                }
                sim.upkeep(6);
                sim.store.no_more();
            }
            5..=8 => {
                let m = sim.rng.below(2);
                machine_turn(&mut sim, &mut machines[m], m, &mut late);
            }
            9 => {
                if let Some((m, a)) = late.pop() {
                    let ok = sim.rng.one_in(2);
                    let input = json!({ "machine": machines[m].id, "key": machines[m].key, "attempt": a, "ok": ok });
                    sim.bring(input);
                }
            }
            10 => {
                let w = sim.rng.below(made.len());
                let op = if made[w].on { "workflows.pause" } else { "workflows.turn_on" };
                let at = sim.must(op, json!({ "workflow": made[w].id }));
                assert_eq!(at["status"], if made[w].on { "paused" } else { "on" });
                made[w].on = !made[w].on;
            }
            11..=13 => {
                let open = sim.must("runs.list", json!({ "place": "team:core", "open": true }));
                let open = open["items"].as_array().unwrap();
                if !open.is_empty() {
                    let r = &open[sim.rng.below(open.len())];
                    let op = ["runs.cancel", "runs.pause", "runs.resume", "runs.resume"][sim.rng.below(4)];
                    let boss = boss.clone();
                    match sim.say(&boss, op, json!({ "run": r["id"] })) {
                        Ok(_) if op == "runs.pause" => sim.tally.paused += 1,
                        Ok(_) | Err(Fault::Refused(_)) => {}
                        Err(e) => panic!("seed {seed}: {op}: {e:?}"),
                    }
                }
            }
            14 if sim.rng.one_in(2) => {
                let all = hidden::<Session>(&sim.servers[0], sim.now);
                let working: Vec<&Session> = all.iter().filter(|s| s.phase != Phase::Ended).collect();
                if !working.is_empty() {
                    let w = working[sim.rng.below(working.len())];
                    let mut input = json!({ "run": w.run, "at": w.at, "item": w.item });
                    let op = if sim.rng.one_in(2) { "agents.tell" } else { "agents.set_limit" };
                    match op {
                        "agents.tell" => input["text"] = "Hurry.".into(),
                        _ => input["dollars"] = 0.4.into(),
                    }
                    match sim.say(&boss, op, input) {
                        Ok(_) => sim.tally.steered += 1,
                        Err(Fault::Refused(_)) => {}
                        Err(e) => panic!("seed {seed}: {op}: {e:?}"),
                    }
                }
            }
            14 => {
                let all = sim.must("runs.list", json!({ "place": "team:core" }));
                let ended = |r: &&Value| r["ended_at"].is_u64();
                if let Some(r) = all["items"].as_array().unwrap().iter().find(ended) {
                    let from_failed = sim.rng.one_in(2);
                    let _ = sim.say(&boss, "runs.rerun", json!({ "run": r["id"], "from_failed": from_failed }));
                }
            }
            _ => {
                let place = ["team:core", "org"][usize::from(seed.is_multiple_of(2))];
                if stopped {
                    let resume = sim.rng.one_in(2);
                    sim.must("agents.lift_stop", json!({ "place": place, "resume": resume }));
                } else {
                    sim.must("agents.stop_all", json!({ "place": place }));
                    sim.tally.emergencies += 1;
                }
                stopped = !stopped;
            }
        }
        check_now(&sim, &made);
    }
    if stopped {
        let place = ["team:core", "org"][usize::from(seed.is_multiple_of(2))];
        sim.must("agents.lift_stop", json!({ "place": place }));
    }

    // Everything works again and time passes, so every run has to come to an end by itself (WF-16).
    for w in made.iter_mut().filter(|w| w.on) {
        sim.must("workflows.pause", json!({ "workflow": w.id }));
        w.on = false;
    }
    let mut settled = false;
    for _ in 0..3000 {
        let quiet = sim.upkeep(500);
        if quiet {
            on_schedule(&sim, &made);
            // A machine that went quiet is noticed as soon as its hold runs out.
            for s in items::<workflows::model::StepRun>(&sim.servers[0], &boss, sim.now) {
                assert!(s.hold.as_ref().is_none_or(|h| h.until > sim.now), "seed {seed}: {s:?}");
            }
        }
        // A person says how it went when nobody else can know.
        for s in items::<workflows::model::StepRun>(&sim.servers[0], &boss, sim.now) {
            if s.state == workflows::model::StepState::Unknown && sim.rng.one_in(3) {
                let input = json!({ "run": s.run, "at": s.at, "item": s.item, "done": sim.rng.one_in(2) });
                match sim.say(&boss, "runs.record_step", input) {
                    Ok(_) | Err(Fault::Refused(kernel::Refusal { code: kernel::op::RefusalCode::Conflict, .. })) => {}
                    Err(e) => panic!("seed {seed}: {e:?}"),
                }
            }
        }
        for (m, machine) in machines.iter_mut().enumerate() {
            for _ in 0..4 {
                machine_turn(&mut sim, machine, m, &mut late);
            }
        }
        check_now(&sim, &made);
        let open = sim.must("runs.list", json!({ "place": "team:core", "open": true }));
        if quiet && open["items"].as_array().unwrap().is_empty() {
            settled = true;
            break;
        }
        // Mostly slowly, so that machines can finish, and sometimes past the limit of a pause.
        // An agent at work with a machine needs some time, so it is mostly left some. One whose run was
        // stopped, or that waits for a person, does not: that can take days.
        let running = |run: &String| {
            open["items"].as_array().unwrap().iter().any(|r| r["id"] == json!(run) && r["state"] == "running")
        };
        let sessions = hidden::<Session>(&sim.servers[0], sim.now);
        let working = sessions.iter().any(|s| s.phase != Phase::Ended && running(&s.run));
        // Where all that is left is paused or waits, only time ends it, and a pause can last three days.
        let still = |r: &Value| r["state"] == "paused" || r["state"] == "waiting";
        let still = open["items"].as_array().unwrap().iter().all(still);
        let seldom = if working { 60 } else { 5 };
        sim.now += if sim.rng.one_in(if still { 2 } else { seldom }) { 61 * MINUTE } else { 30_000 };
    }
    assert!(
        settled,
        "seed {seed}: some runs never ended: {}",
        sim.must("runs.list", json!({ "place": "team:core", "open": true }))
    );
    check_history(&mut sim, &made);
    // The TLA+ model of workflow runs allows all of it, and notices when it is altered.
    let [.., judged] = world::conforms(&sim.servers[0], REALM, sim.now);
    assert_eq!((judged.unknown, judged.too_large), (0, 0), "seed {seed}");
    sim.tally.judged += judged.allowed;
    let log = |v: &kernel::View| v.as_system("a test", |v| Ok(v.events(0, usize::MAX)?.0));
    let (log, _) = sim.servers[0].look(REALM, Actor::nobody("test"), sim.now, log).unwrap();
    crate::runs_model::check_the_check(log, &mut sim.tally.caught);
    sim.tally
}

fn machine_turn(sim: &mut Sim, m: &mut Machine, index: usize, late: &mut Vec<(usize, Value)>) {
    let nobody = Actor::nobody("api");
    let me = json!({ "machine": m.id, "key": m.key });
    let with = |more: Value| {
        let mut v = me.clone();
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        v
    };
    if m.doing.is_empty() || sim.rng.one_in(4) {
        // Some can hold still while a run is paused.
        let ask = json!({ "doing": m.doing, "stills": sim.rng.one_in(2) });
        let out = sim.say(&nobody, "machines.take", with(ask)).unwrap();
        if out["work"].is_object() {
            let a = out["work"]["attempt"].clone();
            sim.given.insert(place_of(&a), a["attempt"].as_u64().unwrap());
            if out["work"]["kind"] == "agent" {
                assert_eq!((&out["work"]["size"], &out["work"]["command"]), (&json!("medium"), &Value::Null));
                sim.of_agents.insert(a.to_string());
            }
            m.doing.push(a);
        }
        return;
    }
    let a = m.doing[0].clone();
    match sim.rng.below(6) {
        // It dies, and a new one starts with nothing. What it was doing may still answer.
        0 => {
            sim.tally.lost_machines += 1;
            m.did.clear();
            late.extend(m.doing.drain(..).map(|a| (index, a)));
        }
        1 => {
            if sim.say(&nobody, "machines.renew", with(json!({ "attempt": a }))).unwrap()["go_on"] == false {
                m.doing.remove(0);
            }
        }
        _ if sim.of_agents.contains(&a.to_string()) => for_an_agent(sim, m, &a, &with),
        n => {
            m.doing.remove(0);
            let ok = n > 2;
            let input = with(json!({ "attempt": a, "ok": ok, "output": { "code": 0 }, "note": "Went wrong." }));
            sim.bring(input);
        }
    }
}

/// Does the next thing an agent wants done, and sometimes forgets to say so at first.
fn for_an_agent(sim: &mut Sim, m: &mut Machine, a: &Value, with: &dyn Fn(Value) -> Value) {
    let nobody = Actor::nobody("api");
    let next = match sim.say(&nobody, "machines.errand", with(json!({ "attempt": a }))) {
        Ok(n) => n,
        Err(Fault::Refused(_)) => return m.doing.retain(|d| d != a),
        Err(e) => panic!("seed {}: {e:?}", sim.seed),
    };
    if next["done"] == true {
        m.doing.retain(|d| d != a);
        let ok = sim.rng.below(4) > 0;
        return sim.bring(with(json!({ "attempt": a, "ok": ok, "note": "A file was too large." })));
    }
    let number = &next["errand"]["number"];
    if !number.is_null() && m.did.get(&a.to_string()).is_none_or(|d| d["number"] != *number) {
        let id = next["errand"]["what"]["run"]["command"].as_str().unwrap().strip_prefix("do ").unwrap().to_owned();
        let answer = json!({ "attempt": a, "number": number, "text": format!("ran {id}"), "failed": false });
        *sim.ran.entry(id).or_default() += 1;
        m.did.insert(a.to_string(), with(answer));
    }
    if let Some(d) = m.did.get(&a.to_string()).filter(|_| sim.rng.below(4) > 0) {
        match sim.say(&nobody, "machines.errand_done", d.clone()) {
            Ok(_) | Err(Fault::Refused(_)) => {}
            Err(e) => panic!("seed {}: {e:?}", sim.seed),
        }
    }
}

fn items<R: kernel::Record>(e: &Engine, boss: &Actor, now: u64) -> Vec<R> {
    e.look(REALM, boss.clone(), now, |v| Ok(v.list::<R>(&(), None, usize::MAX)?.items)).unwrap().0
}

/// When everything due was done, no time of a schedule is left without an outcome (G10).
fn on_schedule(sim: &Sim, made: &[Made]) {
    let considered = items::<workflows::model::Considered>(&sim.servers[0], &sim.boss, sim.now);
    for w in made {
        let Some(since) = w.every_two_minutes else { continue };
        let latest_due = sim.now - sim.now % (2 * MINUTE);
        let of = considered.iter().filter(|c| c.workflow == w.id && c.event["kind"] == "schedule");
        let latest = of.filter_map(|c| c.event["at"].as_u64()).max();
        assert!(latest_due <= since || latest >= Some(latest_due), "seed {}: {} missed a time", sim.seed, w.id);
    }
}

/// What has to hold after every single change.
fn check_now(sim: &Sim, made: &[Made]) {
    use workflows::model::{Money, Run, RunState, StepRun, StepState};
    let at = format!("seed {}, time {}", sim.seed, sim.now);
    let e = &sim.servers[0];
    let runs: Vec<Run> = items(e, &sim.boss, sim.now);
    let steps: Vec<StepRun> = items(e, &sim.boss, sim.now);
    let money: Vec<Money> = items(e, &sim.boss, sim.now);
    let sessions: Vec<Session> = hidden(e, sim.now);
    // FAC-17: while agents are stopped, no run with an agent does anything.
    if !items::<workflows::model::Stop>(e, &sim.boss, sim.now).is_empty() {
        let quiet = |s: RunState| s == RunState::Paused || s == RunState::Queued || s.is_final();
        assert!(runs.iter().filter(|r| r.has_agent).all(|r| quiet(r.state)), "{at}: an agent works through a stop");
    }
    for s in &sessions {
        assert!(s.cost + s.aside + s.lent <= s.limit, "{at}: an agent went over its limit: {s:?}");
        assert!((s.phase == Phase::Thinking) == (s.aside > 0), "{at}: {s:?}");
    }
    // G16: no budget is passed, and what is set aside is exactly what is still promised.
    for m in &money {
        assert!(m.spent + m.aside <= m.limit, "{at}: {m:?}");
        let of: Vec<&Run> = runs.iter().filter(|r| r.draws.contains(&m.id)).collect();
        let promised: u64 = of.iter().map(|r| r.cleanup_aside).sum::<u64>()
            + steps
                .iter()
                .filter(|s| s.also_pays.contains(&m.id) || of.iter().any(|r| r.id == s.run))
                .map(|s| s.aside)
                .sum::<u64>()
            + sessions.iter().filter(|s| s.draws.contains(&m.id)).map(|s| s.aside).sum::<u64>();
        assert_eq!(m.aside, promised, "{at}: {}", m.id);
        let by = |s: &StepRun| sessions.iter().find(|x| (&x.run, x.at, x.item) == (&s.run, s.at, s.item));
        let agent = |s: &StepRun| m.id.strip_prefix("agent:").is_some_and(|a| by(s).is_some_and(|x| x.agent == a));
        let cost: u64 = steps.iter().filter(|s| agent(s) || of.iter().any(|r| r.id == s.run)).map(|s| s.cost).sum();
        assert_eq!(m.spent, cost, "{at}: {}", m.id);
    }
    // ADM-3: what was written down as spent is what the steps cost, for each workflow and agent.
    let spent: Vec<workflows::spending::DayOf> = items(e, &sim.boss, sim.now);
    let sum = |of: &dyn Fn(&workflows::spending::Spent) -> bool| -> u64 {
        spent.iter().filter(|d| of(&d.on)).map(|d| d.cost).sum()
    };
    assert_eq!(sum(&|_| true), steps.iter().map(|s| s.cost).sum::<u64>(), "{at}");
    for w in made {
        let ran = |s: &&StepRun| runs.iter().any(|r| r.id == s.run && r.workflow == w.id);
        let cost: u64 = steps.iter().filter(ran).map(|s| s.cost).sum();
        assert_eq!(sum(&|on| on.workflow == w.id), cost, "{at}: {}", w.id);
    }
    for m in &money {
        if let Some(agent) = m.id.strip_prefix("agent:") {
            // Its budget pays for those who help it too, whose work is written down as theirs.
            let its = |s: &&StepRun| {
                sessions.iter().any(|x| x.agent == agent && (&x.run, x.at, x.item) == (&s.run, s.at, s.item))
            };
            let cost: u64 = steps.iter().filter(its).map(|s| s.cost).sum();
            assert_eq!(sum(&|on| on.agent == agent), cost, "{at}: {agent}");
        }
        // Four fifths, and what did not fit, were told as soon as they came to be.
        let told = if m.spent * 5 >= m.limit * 4 { workflows::model::Told::Most } else { m.told };
        assert!(m.told == told || m.told == workflows::model::Told::Up, "{at}: {m:?}");
    }
    // FAC-10: whoever helps does nothing once what it helps is over.
    for r in runs.iter().filter(|r| r.within.is_some() && !r.state.is_final()) {
        let parent = runs.iter().find(|p| r.cause.run.as_ref() == Some(&p.id)).unwrap();
        assert!(!parent.state.is_final(), "{at}: {r:?} helps nobody");
    }
    for w in made {
        // WF-11: one at a time, unless the author chose both.
        let busy = |s: RunState| matches!(s, RunState::Running | RunState::Waiting | RunState::Cancelling);
        let active = runs.iter().filter(|r| r.workflow == w.id && busy(r.state)).count();
        assert!(w.overlap == "both" || active <= 1, "{at}: {active} runs of {} at once", w.id);
        // WF-10. A stopped run may clean up even when every place is taken.
        let working = |s: RunState| matches!(s, RunState::Running | RunState::Waiting);
        let working = runs.iter().filter(|r| r.workflow == w.id && working(r.state)).count() as u64;
        assert!(runs.iter().filter(|r| r.workflow == w.id).all(|r| working <= r.limits.at_once()), "{at}");
    }
    for s in &steps {
        let run = runs.iter().find(|r| r.id == s.run).unwrap();
        // G16: money is held only for what is being done or offered.
        assert!(s.aside == 0 || s.state == StepState::Running || s.offered.is_some(), "{at}: {s:?}");
        // Nothing is being done for a run that is paused or over. A machine that a pause holds still does nothing,
        // although it keeps its step.
        if s.state == StepState::Running && s.items.is_none() && s.stood.is_none() {
            assert!(matches!(run.state, RunState::Running | RunState::Cancelling), "{at}: {s:?} in {:?}", run.state);
        }
    }
}

fn check_history(sim: &mut Sim, made: &[Made]) {
    use workflows::model::{Considered, Outcome, Reason, Run, RunState, StepRun, StepState};
    let seed = sim.seed;
    let e = &sim.servers[0];
    let boss = sim.boss.clone();
    let runs: Vec<Run> = items(e, &boss, sim.now);
    let steps: Vec<StepRun> = items(e, &boss, sim.now);
    let considered: Vec<Considered> = items(e, &boss, sim.now);
    let (log, _) = e.look(REALM, boss.clone(), sim.now, |v| v.log(0, usize::MAX)).unwrap();
    assert_eq!(kernel::log::first_tampered(&log), None, "seed {seed}");

    // G10: which workflows were on, read from the log itself.
    let mut on: BTreeSet<&str> = BTreeSet::new();
    let mut known: BTreeSet<&str> = BTreeSet::new();
    let mut expected: BTreeMap<(u64, &str), bool> = BTreeMap::new();
    // What was on after each change of that.
    let mut changes: BTreeMap<u64, BTreeSet<&str>> = BTreeMap::new();
    for r in &log {
        for ev in &r.events {
            let id = |ev: &kernel::Event| made.iter().position(|m| ev.data["workflow"] == *m.id);
            match ev.kind.as_str() {
                "workflow.turned_on" => {
                    let id = made[id(ev).unwrap()].id.as_str();
                    on.insert(id);
                    known.insert(id);
                }
                "workflow.paused" => {
                    on.remove(made[id(ev).unwrap()].id.as_str());
                }
                "ticket.created" => {
                    for w in known.iter() {
                        expected.insert((r.seq, w), on.contains(w));
                    }
                }
                _ => {}
            }
        }
        if changes.last_key_value().is_none_or(|(_, last)| *last != on) {
            changes.insert(r.seq, on.clone());
        }
    }
    let mut started = 0;
    let mut times: BTreeSet<(&str, u64)> = BTreeSet::new();
    for c in &considered {
        let id = made.iter().find(|m| m.id == c.workflow).unwrap().id.as_str();
        let was_on = if c.event["kind"] == "schedule" {
            sim.tally.scheduled += 1;
            let due = c.event["data"]["due"].as_u64().unwrap();
            assert!(due.is_multiple_of(2 * MINUTE) && due <= c.at, "seed {seed}: {c:?}");
            // One outcome for each time.
            times.insert((id, due)).then(|| changes.range(..c.seq).next_back().unwrap().1.contains(id))
        } else {
            expected.remove(&(c.seq, id))
        };
        let was_on = was_on.unwrap_or_else(|| panic!("seed {seed}: considered twice, or for no reason: {c:?}"));
        match &c.outcome {
            Outcome::Started { run } => {
                started += 1;
                assert!(was_on, "seed {seed}: started while paused");
                let run = runs.iter().find(|r| r.id == *run).unwrap();
                assert_eq!((run.created_seq, &run.workflow), (c.seq, &c.workflow));
            }
            Outcome::Not { reason, .. } => {
                sim.tally.not_started += 1;
                sim.tally.loops += usize::from(*reason == Reason::Loop);
                assert!((*reason == Reason::Paused) == !was_on, "seed {seed}: {c:?}");
            }
        }
    }
    assert!(expected.is_empty(), "seed {seed}: events without an outcome: {expected:?}");
    let repeats = runs.iter().filter(|r| r.cause.repeats.is_some()).count();
    let helping = runs.iter().filter(|r| r.within.is_some()).count();
    assert_eq!(runs.len(), started + repeats + helping, "seed {seed}");

    // G11 and WF-15: every ticket a step made was made once, for a step that succeeded in it, and
    // before its run was stopped.
    let stopped: BTreeMap<&str, u64> = log
        .iter()
        .flat_map(|r| r.events.iter().map(move |ev| (r.seq, ev)))
        .filter(|(_, ev)| ev.kind == "run.changed" && ev.data["state"] == "cancelling" || ev.kind == "run.finished")
        .fold(BTreeMap::new(), |mut all, (seq, ev)| {
            all.entry(ev.data["run"].as_str().unwrap()).or_insert(seq);
            all
        });
    let tickets: Vec<tickets::model::Ticket> = items(e, &boss, sim.now);
    let mut titles = BTreeSet::new();
    for t in tickets.iter().filter(|t| t.title.starts_with("made ")) {
        assert!(titles.insert(t.title.clone()), "seed {seed}: done twice: {}", t.title);
        let run = t.title.split(' ').nth(1).unwrap();
        assert!(t.created_seq <= stopped[run], "seed {seed}: {} was made after its run stopped", t.title);
    }
    agents_told_the_truth(sim, &tickets, &steps, &runs, &stopped);
    // WF-12: a call that is not safe to repeat is made again only after the service refused it, or
    // if the author allows more. And whoever reads the run is told the truth about it.
    let seen = sim.service.seen.lock().unwrap().clone();
    for s in steps.iter().filter(|s| s.kind == Kind::Call && s.reused_from.is_none() && s.items.is_none()) {
        let heard = seen.get(&format!("{}-{}-{}", s.run, s.at, s.item)).map_or(&[][..], Vec::as_slice);
        let w = made.iter().find(|m| runs.iter().any(|r| r.id == s.run && r.workflow == m.id)).unwrap();
        let may_repeat = w.steps[usize::try_from(s.at).unwrap()]["if_unknown"] == "retry";
        sim.tally.calls += heard.len();
        if let [before @ .., _] = heard {
            assert!(may_repeat || before.iter().all(|h| *h == Heard::Refused), "seed {seed}: {heard:?} for {s:?}");
        }
        let by_hand = s.output["recorded_by"].is_string();
        sim.tally.unknown += usize::from(by_hand);
        match s.state {
            StepState::Succeeded => assert!(by_hand || heard.last() == Some(&Heard::Done), "seed {seed}: {s:?}"),
            StepState::Skipped | StepState::Pending => assert!(heard.is_empty(), "seed {seed}: {s:?}"),
            _ => {}
        }
        if s.state == StepState::Cancelled && s.attempt == 0 {
            assert!(heard.is_empty(), "seed {seed}: {s:?}");
        }
    }
    // G14: the secret is nowhere, though the service said it back each time.
    for text in [json!(log).to_string(), json!(steps).to_string(), json!(runs).to_string()] {
        assert!(!text.contains(SECRET), "seed {seed}: a secret was kept in the open");
    }
    // And no run was given it after working with an answer from outside.
    let mut outside: BTreeSet<&str> = BTreeSet::new();
    for ev in log.iter().flat_map(|r| &r.events) {
        let run = ev.data["run"].as_str().unwrap_or_default();
        if ev.kind == "secret.used" {
            sim.tally.secrets += 1;
            assert!(!outside.contains(run), "seed {seed}: {run} was given a secret after reading an answer");
        }
        if ev.kind == "step.changed" && ev.data["state"] == "succeeded" {
            let r = runs.iter().find(|r| r.id == run).unwrap();
            // Help for an agent has one step, which calls nothing.
            let Some(w) = made.iter().find(|m| m.id == r.workflow) else { continue };
            let d = w.steps.iter().find(|d| ev.data["step"] == d["id"]).unwrap();
            let group = !d["each"].is_null() && ev.data["item"] == 0;
            let (id, item) = (ev.data["step"].as_str().unwrap(), ev.data["item"].as_u64().unwrap());
            let step = steps.iter().find(|s| s.run == run && s.id == id && s.item == item).unwrap();
            // Saying by hand that it was done brings nothing in from outside.
            if step.output["body"].is_null() && step.output["recorded_by"].is_string() {
                continue;
            }
            if d["call"].is_object() && d["call"]["ignore_answer"] != true && !group {
                outside.insert(run);
            }
        }
    }
    let own = |s: &&StepRun| s.reused_from.is_none() && s.items.is_none();
    let acted = steps.iter().filter(own).filter(|s| s.kind == Kind::Act);
    let acted: Vec<&StepRun> = acted.filter(|s| s.state == StepState::Succeeded).collect();
    assert_eq!(
        acted.len(),
        titles.len(),
        "seed {seed}: a step that succeeded had no effect, or one that did not had one"
    );

    for r in &runs {
        let of: Vec<&StepRun> = steps.iter().filter(|s| s.run == r.id).collect();
        let whole = |id: &str| of.iter().find(|s| s.id == id && s.item == 0).unwrap();
        let Some(w) = made.iter().find(|m| m.id == r.workflow) else { continue };
        assert_eq!(r.cleanup_aside, 0);
        for s in &of {
            assert!(
                !matches!(s.state, StepState::Pending | StepState::Running | StepState::Waiting),
                "seed {seed}: {s:?}"
            );
        }
        sim.tally.retried += of.iter().filter(|s| s.failures > 0 && s.state == StepState::Succeeded).count();
        let mut previous: Option<String> = None;
        let mut good = true;
        for d in &w.steps {
            let id = d["id"].as_str().unwrap();
            let s = whole(id);
            let cleanup = d["cleanup"] == true;
            let tolerated = d["may_fail"] == true;
            good &= s.state != StepState::Failed || tolerated;
            let needs: Vec<String> = match d["needs"].as_array() {
                Some(n) => n.iter().map(|n| n.as_str().unwrap().to_owned()).collect(),
                None => previous.iter().cloned().collect(),
            };
            // LIFE-5: a step was started only when what it needs had ended as required.
            if s.attempt > 0 && s.reused_from.is_none() && !cleanup {
                for n in &needs {
                    let n = whole(n);
                    assert!(
                        n.ended_at <= s.started_at || s.items.is_some(),
                        "seed {seed}: {id} of {} started early",
                        r.id
                    );
                    let fine = n.state == StepState::Succeeded
                        || n.state == StepState::Failed
                            && w.steps.iter().any(|d| d["id"] == *n.id && d["may_fail"] == true);
                    let after = d["after"].as_str().unwrap_or("success");
                    assert!(after != "success" || fine, "seed {seed}: {id} of {} after {n:?}", r.id);
                }
            }
            // WF-15: whatever was started is cleaned up.
            if cleanup && r.started && s.note.starts_with("Not cleaned up") {
                assert!(r.has_agent && r.state == RunState::Cancelled, "seed {seed}: {s:?}");
                sim.tally.not_cleaned_up += 1;
            } else if cleanup && r.started {
                assert!(s.attempt > 0, "seed {seed}: run {} was not cleaned up", r.id);
                sim.tally.cleaned_up += 1;
            }
            assert!(s.items.is_some() || s.failures <= d["retries"].as_u64().unwrap_or(0) + 1, "seed {seed}: {s:?}");
            if !cleanup {
                previous = Some(id.to_owned());
            }
        }
        match r.state {
            RunState::Succeeded => sim.tally.succeeded += 1,
            RunState::Failed => sim.tally.failed += 1,
            RunState::Cancelled => sim.tally.cancelled += 1,
            s => panic!("seed {seed}: {s:?}"),
        }
        if r.state != RunState::Cancelled {
            assert_eq!(r.state == RunState::Succeeded, good, "seed {seed}: run {}", r.id);
        }
    }
    let short = |r: &LogRecord| {
        r.events.iter().any(|e| e.kind == "run.changed" && e.data["state"] == "paused") && r.op == "timers.ring"
    };
    sim.tally.out_of_money += log.iter().filter(|r| short(r)).count();
    sim.tally.runs += runs.len();
    sim.tally.acts += titles.len();
    assert!(made.iter().all(|m| m.everything || !m.id.is_empty()));
}

/// What agents did, held against what their records say they did (FAC-3, FAC-13, G11, G16).
fn agents_told_the_truth(
    sim: &mut Sim,
    tickets: &[tickets::model::Ticket],
    steps: &[workflows::model::StepRun],
    runs: &[workflows::model::Run],
    stopped: &BTreeMap<&str, u64>,
) {
    use workflows::model::StepState;
    let seed = sim.seed;
    let e = &sim.servers[0];
    let entries: Vec<Entry> = hidden(e, sim.now);
    let sessions: Vec<Session> = hidden(e, sim.now);
    // By the identifier of what the model asked for: how often it was done.
    let mut did: BTreeMap<&str, usize> = BTreeMap::new();
    for t in tickets.iter().filter(|t| t.title.starts_with("did ")) {
        let mut words = t.title.split(' ').skip(1);
        let (run, id) = (words.next().unwrap(), words.next().unwrap());
        *did.entry(id).or_default() += 1;
        assert!(t.created_seq <= stopped[run], "seed {seed}: {} was made after its run stopped", t.title);
        assert_ne!(t.created_by.member, sim.boss.member, "seed {seed}: an agent acts as itself");
    }
    assert!(did.values().all(|n| *n == 1), "seed {seed}: done twice: {did:?}");
    assert!(sim.ran.values().all(|n| *n == 1), "seed {seed}: a command was run twice: {:?}", sim.ran);
    let price =
        rules::agents::Price { input: 1_000_000, output: 5_000_000, cache_read: 100_000, cache_write: 1_000_000 };
    for x in &entries {
        match &x.part {
            Part::Results(all) => {
                for d in all.iter().filter(|d| d.text.contains("\"title\":\"did ")) {
                    assert!(!d.failed && did.remove(d.id.as_str()).is_some(), "seed {seed}: it was not done: {d:?}");
                }
                for d in all {
                    if let Some(id) = d.text.strip_prefix("ran ").and_then(|t| t.split_whitespace().next()) {
                        assert!(id == d.id && sim.ran.contains_key(id), "seed {seed}: told of something else: {d:?}");
                        sim.tally.commands += 1;
                    }
                    sim.tally.lost_commands += usize::from(d.text.contains("nobody knows how far"));
                }
                sim.tally.refused_things += all.iter().filter(|d| d.failed).count();
                assert!(
                    all.iter().all(|d| !did.contains_key(d.id.as_str())),
                    "seed {seed}: done, but not told: {all:?}"
                );
            }
            // Never cut down to what was set aside, so that was always enough.
            Part::Said { used, cost, raw, .. } => {
                assert_eq!(*cost, rules::agents::cost(&price, &(*used).into()), "seed {seed}: {x:?}");
                sim.tally.answers += 1;
                sim.tally.unused_answers += usize::from(raw.is_none());
            }
            Part::Began { task, .. } => sim.tally.folded += usize::from(task.contains("Your own notes so far")),
            Part::Note(n) => sim.tally.fell_back += usize::from(n.contains("It goes on with")),
            Part::Told { .. } | Part::Ended(_) => {}
        }
    }
    // What was done without a result in the record belongs to a run that was stopped or a step
    // that began again.
    for id in did.keys() {
        let left = |s: &&Session| s.wanted.iter().any(|w| w.what.id == *id && w.result.is_some());
        let title = tickets.iter().find(|t| t.title.ends_with(id)).unwrap().title.clone();
        let run = title.split(' ').nth(1).unwrap();
        let helps = |s: &str| s == run || runs.iter().any(|r| r.id == s && r.within.is_some());
        let again = steps.iter().any(|s| helps(&s.run) && s.kind == Kind::Agent && s.failures > 0);
        assert!(again || sessions.iter().any(|s| left(&s)), "seed {seed}: {title} is in no record");
    }
    for s in steps.iter().filter(|s| s.kind == Kind::Agent && s.reused_from.is_none() && s.items.is_none()) {
        let session = sessions.iter().find(|x| (&x.run, x.at, x.item) == (&s.run, s.at, s.item));
        if s.state == StepState::Succeeded {
            let report: Report = serde_json::from_value(s.output.clone()).unwrap();
            assert!(report.outcome != How::Failed && session.unwrap().phase == Phase::Ended, "seed {seed}: {s:?}");
            sim.tally.agents_done += 1;
            sim.tally.helped += usize::from(runs.iter().any(|r| r.id == s.run && r.within.is_some()));
        }
    }
}
