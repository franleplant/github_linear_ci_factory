//! Random previews and terminals, with machines that die, a store that fails, time that passes, and
//! people with different access who open, visit and close them.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::{self, World};
use kernel::log::sha256_hex;
use kernel::{Actor, Engine, Fault, View};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use workflows::doors::{self, Door, DoorKind, DoorState};
use workflows::model::{Run, RunState, StepRun, StepState};
use workflows::vault::Vault;

const REALM: &str = "doors";

const OPENED: usize = 0;
const TERMINALS: usize = 1;
const VISITS: usize = 2;
const BY_HAND: usize = 3;
const BY_NEWER: usize = 4;
const BY_TIME: usize = 5;
const OVER: usize = 6;
const AGAIN: usize = 7;
const LOST: usize = 8;

fn server(store: &Arc<FaultyStore>) -> Engine {
    app::engine(store.clone(), files::store::Files::memory()).with(Vault::new(vec![[3; 32]]).unwrap())
}

struct Sim {
    e: Engine,
    store: Arc<FaultyStore>,
    rng: Rng,
    /// Manages the place, writes in it, reads in it, and an agent that manages it.
    people: [Actor; 4],
    now: u64,
    seed: u64,
    calls: u64,
    machine: Value,
    doing: Vec<Value>,
    /// Doors that a machine made ready, so what is said of them can be compared.
    ready: BTreeSet<String>,
    tally: [usize; 9],
}
impl Sim {
    fn say(&mut self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        self.calls += 1;
        let key = format!("k{}", self.calls);
        world::insist(&self.e, REALM, who, op, input, &key, self.now).map(|r| r.output)
    }
    fn must(&mut self, op: &str, input: Value) -> Value {
        let boss = self.people[0].clone();
        self.say(&boss, op, input.clone()).unwrap_or_else(|e| panic!("seed {}: {op} {input}: {e:?}", self.seed))
    }
    fn may(&mut self, who: &Actor, op: &str, input: Value) -> Option<Value> {
        match self.say(who, op, input) {
            Ok(v) => Some(v),
            Err(Fault::Refused(_)) => None,
            Err(e) => panic!("seed {}: {op}: {e:?}", self.seed),
        }
    }
    fn machine(&mut self, op: &str, mut input: Value) -> Option<Value> {
        input["machine"] = self.machine.clone();
        input["key"] = "key".into();
        self.may(&Actor::nobody("api"), op, input)
    }
    fn upkeep(&mut self, most: usize) -> bool {
        for _ in 0..most {
            if self.rng.one_in(30) {
                self.e = server(&self.store);
            }
            let mut did = false;
            for kind in self.e.registry().timers.keys() {
                did |= match self.e.ring(REALM, kind, self.now) {
                    Ok(did) => did,
                    Err(Fault::Store(_)) => true,
                    Err(e) => panic!("seed {}: {kind}: {e:?}", self.seed),
                };
            }
            if !did {
                return true;
            }
        }
        false
    }
    fn items<R: kernel::Record>(&self) -> Vec<R> {
        let all = |v: &View| Ok(v.list::<R>(&(), None, usize::MAX)?.items);
        self.e.look(REALM, self.people[0].clone(), self.now, all).unwrap().0
    }
    fn door(&self, id: &str) -> Door {
        self.items::<Door>().into_iter().find(|d| d.id == id).unwrap()
    }

    fn machine_turn(&mut self, good: bool) {
        let seed = self.seed;
        if self.doing.is_empty() || self.rng.one_in(3) {
            let doing: Vec<Value> = self.doing.iter().map(|w| w["attempt"].clone()).collect();
            let w = self.machine("machines.take", json!({ "doing": doing })).unwrap()["work"].clone();
            if w.is_object() {
                // CI-17: whoever types in a terminal finds no secret there.
                let terminal = w["door"]["kind"] == "terminal";
                let secrets = w["secrets"].as_array().unwrap().len();
                assert_eq!(secrets, usize::from(!terminal && w["command"] != "true"), "seed {seed}: {w}");
                self.doing.push(w);
            }
            return;
        }
        if !good && self.rng.one_in(25) {
            self.doing.clear();
            self.tally[LOST] += 1;
            return;
        }
        let at = self.rng.below(self.doing.len());
        let w = self.doing[at].clone();
        let attempt = json!({ "attempt": w["attempt"] });
        let goes_on = self.machine("machines.renew", attempt.clone()).unwrap()["go_on"] == true;
        if !goes_on {
            assert!(self.machine("machines.line", attempt).is_none(), "seed {seed}: a line to what was stopped");
            self.doing.remove(at);
            return;
        }
        if let Some(id) = w["door"]["id"].as_str().map(str::to_owned) {
            assert_eq!(self.machine("machines.line", attempt.clone()).unwrap()["id"], id, "seed {seed}");
            if !self.rng.one_in(6) {
                self.machine("machines.ready", attempt).unwrap();
                if self.ready.insert(id.clone()) {
                    self.tally[OPENED] += 1;
                    self.tally[TERMINALS] += usize::from(self.door(&id).kind == DoorKind::Terminal);
                }
                return;
            }
        } else {
            assert!(self.machine("machines.line", attempt).is_none(), "seed {seed}: a line to an ordinary step");
        }
        self.doing.remove(at);
        let ok = !self.rng.one_in(2);
        let done = json!({ "attempt": w["attempt"], "ok": ok, "note": "Went wrong.", "by_command": true });
        self.machine("machines.finish", done);
    }

    fn person(&mut self) {
        let seed = self.seed;
        let n = self.rng.below(4);
        let who = self.people[n].clone();
        let all: Vec<Door> = self.items();
        if self.rng.one_in(3) {
            let steps: Vec<StepRun> = self.items();
            let step = steps[self.rng.below(steps.len().max(1)).min(steps.len() - 1)].clone();
            let input = json!({ "run": step.run, "at": step.at, "minutes": 1 + self.rng.below(60) });
            if self.may(&who, "runs.open_terminal", input).is_some() {
                assert_eq!(n, 0, "seed {seed}: someone opened a terminal who does not manage the place in person");
            }
            return;
        }
        if all.is_empty() {
            return;
        }
        // Mostly something that happened lately.
        let d = all.iter().filter(|_| self.rng.one_in(2)).max_by_key(|d| d.created_seq).unwrap_or(&all[0]).clone();
        let which = json!({ "preview": d.id });
        let writes = n != 2 && (d.kind == DoorKind::Preview || n == 0);
        match self.rng.below(8) {
            0 => {
                let done = self.may(&who, "previews.close", which).is_some();
                assert_eq!(done, writes, "seed {seed}: closing {d:?}");
                self.tally[BY_HAND] += usize::from(done && d.state != DoorState::Closed);
            }
            1 | 2 => {
                let done = self.may(&who, "previews.start_again", which).is_some();
                assert!(!done || (writes && d.state == DoorState::Closed), "seed {seed}: starting {d:?}");
                if done {
                    self.ready.remove(&d.id);
                    self.tally[AGAIN] += 1;
                }
            }
            3 if self.rng.one_in(4) => {
                let about = d.about.clone();
                loop {
                    let about = about.clone();
                    let over = move |tx: &mut kernel::Tx| {
                        doors::over(tx, &about, "It was merged.")?;
                        Ok(json!({}))
                    };
                    // Doing it twice is the same as once.
                    match self.e.system(REALM, "over", self.now, over) {
                        Ok(_) => break,
                        Err(e) => assert!(matches!(e, Fault::Store(_)), "seed {seed}: {e:?}"),
                    }
                }
                let left = self.items::<Door>().into_iter().any(|x| x.about == d.about && x.state != DoorState::Closed);
                assert!(!left, "seed {seed}: something about {} is still open", d.about);
                self.tally[OVER] += 1;
            }
            _ => {
                let done = self.may(&who, "previews.enter", which).is_some();
                let open = d.state == DoorState::Open;
                assert_eq!(done, open && (d.kind == DoorKind::Preview || n == 0), "seed {seed}: person {n}, {d:?}");
                let stay = self.e.look(REALM, who, self.now, |v| doors::may_stay(v, &d.id));
                assert_eq!(done, matches!(stay, Ok((true, _))), "seed {seed}: person {n}, {d:?}");
                self.tally[VISITS] += usize::from(done);
            }
        }
    }

    /// What has to hold after every single change.
    fn check(&self, quiet: bool) {
        let seed = self.seed;
        let (all, runs): (Vec<Door>, Vec<Run>) = (self.items(), self.items());
        for d in &all {
            let run = runs.iter().find(|r| r.id == d.run).unwrap();
            let over = run.state.is_final() || run.state == RunState::Cancelling;
            assert_eq!(d.state == DoorState::Closed, over, "seed {seed}: {d:?} and {run:?}");
            assert_eq!(d.state == DoorState::Open, d.until.is_some() && d.closed_at.is_none(), "seed {seed}: {d:?}");
            assert!(d.state != DoorState::Open || self.ready.contains(&d.id), "seed {seed}: nobody opened {d:?}");
            let late = d.state == DoorState::Open && d.until.is_some_and(|u| u <= self.now);
            assert!(!(quiet && late), "seed {seed}: open for too long: {d:?}");
        }
        // Each run that keeps something open does so for the door that knows it.
        for r in runs.iter().filter(|r| !r.state.is_final() && r.state != RunState::Cancelling) {
            if let Some(b) = &r.behind {
                assert!(all.iter().any(|d| d.id == b.door && d.run == r.id), "seed {seed}: a run for nothing: {r:?}");
            }
        }
        let open = all.iter().filter(|d| d.state == DoorState::Open && d.kind == DoorKind::Preview);
        let mut seen = BTreeSet::new();
        for d in open {
            assert!(seen.insert((&d.workflow, &d.step, &d.about)), "seed {seed}: two versions of the same are open");
        }
    }
}

/// What happened, in the order of the numbers above.
pub fn run(seed: u64, steps: usize) -> [usize; 9] {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x77, [0, 4, 12][rng.below(3)]));
    let e = server(&store);
    let World { owner, .. } = world::found(&e, REALM);
    let boss = Actor { in_person: true, ..Actor::member(&owner, "api") };
    let people = [boss.clone(), boss.clone(), boss.clone(), boss];
    let (machine, doing, ready) = (Value::Null, Vec::new(), BTreeSet::new());
    let mut sim = Sim { e, store, rng, people, now: 1000, seed, calls: 0, machine, doing, ready, tally: [0; 9] };
    for (n, name, kind, level) in
        [(1, "Eve", "person", "write"), (2, "Bob", "person", "read"), (3, "Bot", "agent", "manage")]
    {
        let mut member = json!({ "name": name, "kind": kind });
        if kind == "agent" {
            member["sponsor"] = json!({ "member": owner });
        }
        let id = sim.must("access.add_member", member)["id"].clone();
        sim.must("access.give", json!({ "place": "team:core", "to": { "member": id }, "level": level }));
        sim.people[n] = Actor::member(id.as_str().unwrap(), "api");
    }
    let hash = sha256_hex(b"key");
    sim.machine = sim.must("machines.add", json!({ "place": "org", "name": "M", "hash": hash }))["id"].clone();
    sim.must("secrets.set", json!({ "place": "team:core", "name": "KEY", "value": "a secret" }));
    let text = "name = 'Try'\non = [{ by_hand = true }]\nmay = { secrets = ['KEY'] }\nlimits = { at_once = 9 }\n\
                [[steps]]\nid = 'test'\nrun = 'make test'\nsecrets = ['KEY']\nmay_fail = true\n\
                [[steps]]\nid = 'show'\nrun = 'make serve'\nsecrets = ['KEY']\npreview = { port = 80, hours = 1 }\nneeds = []\n\
                [[steps]]\nid = 'after'\nrun = 'true'\nneeds = ['show']\n";
    let w = sim.must("workflows.save", json!({ "place": "team:core", "text": text }))["id"].clone();
    sim.must("workflows.turn_on", json!({ "workflow": w }));
    sim.must("workflows.start", json!({ "workflow": w }));

    for _ in 0..steps {
        sim.now += [0, 500, 500, 5000, 20_000, 61_000, 900_000][sim.rng.below(7)];
        let mut quiet = false;
        match sim.rng.below(20) {
            0 => {
                sim.must("workflows.start", json!({ "workflow": w }));
            }
            1..=7 => quiet = sim.upkeep(60),
            8..=14 => sim.machine_turn(false),
            _ => sim.person(),
        }
        sim.check(quiet);
    }
    // Nobody closes anything any more, and still nothing stays open.
    let mut settled = false;
    for _ in 0..3000 {
        let quiet = sim.upkeep(200);
        sim.machine_turn(true);
        sim.check(false);
        let runs: Vec<Run> = sim.items();
        if quiet && runs.iter().all(|r| r.state.is_final()) {
            settled = true;
            break;
        }
        sim.now += 5000;
    }
    assert!(settled, "seed {seed}: not settled");
    let all: Vec<Door> = sim.items();
    for d in &all {
        assert!(!d.note.is_empty(), "seed {seed}: closed without a reason: {d:?}");
        sim.tally[BY_NEWER] += usize::from(d.note.contains("newer version"));
        sim.tally[BY_TIME] += usize::from(d.note.contains("as long as"));
    }
    // The step that asked for a preview succeeded exactly if it could be visited at some time.
    for s in sim.items::<StepRun>().iter().filter(|s| s.door.is_some()) {
        let mine = s.door.as_ref();
        assert!(all.iter().any(|d| Some(&d.id) == mine) && s.state != StepState::Waiting, "seed {seed}: {s:?}");
    }
    sim.tally
}
