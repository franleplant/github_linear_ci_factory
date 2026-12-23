//! Random deployments to one target, with machines that die, health checks that fail, a store that
//! fails, and people who approve, pause, promote and roll back whenever they like.
//!
//! What runs at the target is worked out here from what the commands did, and compared with what
//! the product says is live.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::{self, World};
use kernel::log::sha256_hex;
use kernel::{Actor, Engine, Fault, Scope, View};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use workflows::deploy::{Deployment, Phase, Target};
use workflows::in_code::{Code, Repositories};
use workflows::model::{DeploymentState as S, Run, StepRun, StepState};
use workflows::vault::Vault;

const REALM: &str = "deploy";
const SECRET: &str = "only for production";

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub live: usize,
    pub rolled_back: usize,
    pub after_live: usize,
    pub failed: usize,
    pub withdrawn: usize,
    pub rejected: usize,
    pub gave_way: usize,
    pub paused: usize,
    pub promoted: usize,
    pub lost_machines: usize,
}
impl Tally {
    pub fn all(self) -> [usize; 10] {
        [
            self.live,
            self.rolled_back,
            self.after_live,
            self.failed,
            self.withdrawn,
            self.rejected,
            self.gave_way,
            self.paused,
            self.promoted,
            self.lost_machines,
        ]
    }
}

/// Code that can be relied on and is on every branch.
struct Good;
impl Code for Good {
    fn is_at_rest(&self, _: &View, _: &Scope) -> Result<bool, Fault> {
        Ok(false)
    }
    fn files(&self, _: &View, _: &str, _: &str) -> Result<Vec<String>, Fault> {
        Ok(Vec::new())
    }
    fn text(&self, _: &View, _: &str, _: &str, _: &str) -> Result<Option<String>, Fault> {
        Ok(None)
    }
    fn is_trusted(&self, _: &View, _: &str, _: &str) -> Result<bool, Fault> {
        Ok(true)
    }
    fn was_accepted(&self, _: &View, _: &Value) -> Result<bool, Fault> {
        Ok(false)
    }
    fn fingerprint(&self, _: &View, _: &str, _: &str, _: &[String]) -> Result<Option<String>, Fault> {
        Ok(None)
    }
    fn is_on(&self, _: &View, _: &str, _: &str, _: &[String]) -> Result<bool, Fault> {
        Ok(true)
    }
    fn newest(&self, _: &View, _: &str) -> Result<Option<String>, Fault> {
        Ok(None)
    }
    fn between(&self, _: &View, _: &str, _: Option<&str>, _: &str) -> Result<Vec<String>, Fault> {
        Ok(Vec::new())
    }
    fn changed(&self, _: &View, _: &str, _: Option<&str>, _: &str) -> Result<Vec<String>, Fault> {
        Ok(Vec::new())
    }
}
fn server(store: &Arc<FaultyStore>) -> Engine {
    let vault = Vault::new(vec![[3; 32]]).unwrap();
    app::engine(store.clone(), files::store::Files::memory()).with(vault).with(Repositories(Arc::new(Good)))
}

struct Sim {
    e: Engine,
    store: Arc<FaultyStore>,
    rng: Rng,
    boss: Actor,
    eve: Actor,
    now: u64,
    seed: u64,
    calls: u64,
    machine: Value,
    /// The version that the last whole part or restoration brought to the target.
    whole: Option<String>,
    doing: Vec<Value>,
    tally: Tally,
}
impl Sim {
    fn say(&mut self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        self.calls += 1;
        let key = format!("k{}", self.calls);
        world::insist(&self.e, REALM, who, op, input, &key, self.now).map(|r| r.output)
    }
    fn must(&mut self, op: &str, input: Value) -> Value {
        let boss = self.boss.clone();
        self.say(&boss, op, input.clone()).unwrap_or_else(|e| panic!("seed {}: {op} {input}: {e:?}", self.seed))
    }
    /// Something that may come too late. Answers whether it was done.
    fn may(&mut self, who: &Actor, op: &str, input: Value) -> bool {
        match self.say(who, op, input) {
            Ok(_) => true,
            Err(Fault::Refused(_)) => false,
            Err(e) => panic!("seed {}: {op}: {e:?}", self.seed),
        }
    }
    fn machine(&mut self, op: &str, mut input: Value) -> Result<Value, Fault> {
        input["machine"] = self.machine.clone();
        input["key"] = "key".into();
        self.say(&Actor::nobody("api"), op, input)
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
        self.e.look(REALM, self.boss.clone(), self.now, all).unwrap().0
    }

    fn machine_turn(&mut self, good: bool) {
        if self.doing.is_empty() || self.rng.one_in(4) {
            let doing: Vec<Value> = self.doing.iter().map(|w| w["attempt"].clone()).collect();
            let w = self.machine("machines.take", json!({ "doing": doing })).unwrap()["work"].clone();
            if w.is_object() {
                self.secrets(&w);
                self.doing.push(w);
            }
            return;
        }
        if !good && self.rng.one_in(12) {
            self.doing.clear();
            self.tally.lost_machines += 1;
            return;
        }
        let w = self.doing.remove(0);
        let ok = good || !self.rng.one_in(7);
        let done = json!({ "attempt": w["attempt"], "ok": ok, "note": "Went wrong.", "by_command": true });
        let counted = self.machine("machines.finish", done).unwrap()["counted"] == true;
        if counted && ok && w["command"] == "./ship" && w["env"]["PERCENT"] == "100" {
            self.whole = Some(w["contents"]["commit"].as_str().unwrap().to_owned());
        }
    }
    /// WF-17: the target's secret is given only for a deployment that was approved and is under way.
    fn secrets(&mut self, w: &Value) {
        let got = self.machine("machines.secrets", json!({ "attempt": w["attempt"] }));
        let given = got.is_ok_and(|v| v["values"]["KEY"] == SECRET);
        let id = w["env"]["DEPLOYMENT"].as_str().unwrap_or_default();
        let d = self.items::<Deployment>().into_iter().find(|d| d.id == id);
        let under_way = d.as_ref().is_some_and(|d| {
            matches!(d.state, S::InProgress | S::Paused | S::RollingBack)
                && w["attempt"]["run"] == json!(d.doing)
                && d.approvals.iter().any(|a| a.approved && a.by.member == self.eve.member)
        });
        assert!(!given || under_way, "seed {}: the secret was given for {d:?}", self.seed);
        assert_eq!(given, under_way && w["command"] != "make", "seed {}: {w} {d:?}", self.seed);
    }

    fn person(&mut self) {
        let all: Vec<Deployment> = self.items();
        if all.is_empty() {
            return;
        }
        let (boss, eve) = (self.boss.clone(), self.eve.clone());
        let lately = || all.iter().max_by_key(|d| (d.state == S::Live, d.created_seq)).unwrap();
        let d = if self.rng.one_in(2) { lately().clone() } else { all[self.rng.below(all.len())].clone() };
        let busy = all.iter().find(|d| d.state == S::Approval).unwrap_or(&d).clone();
        let of = |d: &Deployment| json!({ "deployment": d.id, "why": "Because" });
        match self.rng.below(24) {
            0..=9 => {
                let approve = !self.rng.one_in(6);
                let input = json!({ "deployment": busy.id, "commit": busy.contents.commit, "approve": approve });
                assert!(
                    !self.may(&boss, "deployments.approve", input.clone()),
                    "seed {}: approved their own",
                    self.seed
                );
                self.may(&eve, "deployments.approve", input);
            }
            10 => self.tally.paused += usize::from(self.may(&boss, "deployments.pause", of(&d))),
            11..=13 => {
                self.may(&boss, "deployments.resume", json!({ "deployment": d.id }));
            }
            14 => {
                let input = json!({ "deployment": d.id });
                self.tally.promoted += usize::from(self.may(&boss, "deployments.promote", input));
            }
            15 | 16 => {
                let was_live = d.state == S::Live;
                let did = self.may(&boss, "deployments.roll_back", of(&d));
                self.tally.after_live += usize::from(did && was_live);
            }
            17..=20 => {
                let was = busy.state == S::Approval;
                let waits = all.iter().find(|d| d.state == S::Waiting).unwrap_or(&d);
                let did = self.may(&boss, "deployments.put_first", of(waits));
                self.tally.gave_way += usize::from(did && was);
            }
            21 => {
                self.may(&boss, "deployments.report", json!({ "deployment": d.id, "healthy": false, "note": "Slow" }));
            }
            _ if self.rng.one_in(2) => {
                self.may(&boss, "deployments.withdraw", json!({ "deployment": d.id }));
            }
            _ => {
                self.may(&boss, "runs.cancel", json!({ "run": d.run }));
            }
        }
    }

    /// What has to hold after every single change.
    fn check(&self) {
        let seed = self.seed;
        let all: Vec<Deployment> = self.items();
        let t = self.items::<Target>().remove(0);
        let holds: Vec<&Deployment> = all
            .iter()
            .filter(|d| matches!(d.state, S::Approval | S::InProgress | S::Paused | S::RollingBack))
            .collect();
        assert!(holds.len() <= 1, "seed {seed}: two at once: {holds:?}");
        assert_eq!(t.busy.as_ref(), holds.first().map(|d| &d.id), "seed {seed}");
        let live: Vec<&Deployment> = all.iter().filter(|d| d.state == S::Live).collect();
        assert!(live.len() <= 1, "seed {seed}: two are live: {live:?}");
        if let Some(l) = &t.live {
            let l = all.iter().find(|d| d.id == *l).unwrap();
            assert!(matches!(l.state, S::Live | S::RollingBack), "seed {seed}: {l:?}");
        } else {
            assert!(live.is_empty(), "seed {seed}: {live:?}");
        }
        for d in &all {
            let approved = d.approvals.iter().any(|a| a.approved && a.by.member == self.eve.member);
            assert!(d.runs.is_empty() || approved, "seed {seed}: {d:?} went out without approval");
        }
        // Of the runs of one deployment, at most one works at a time.
        let mut busy: BTreeMap<&str, usize> = BTreeMap::new();
        let runs: Vec<Run> = self.items();
        for r in runs.iter().filter(|r| r.started_at.is_some() && !r.state.is_final()) {
            if let Some(p) = &r.deploys {
                *busy.entry(&p.deployment).or_default() += 1;
            }
        }
        assert!(busy.values().all(|n| *n <= 1), "seed {seed}: {busy:?}");
    }
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x99, [0, 4, 12][rng.below(3)]));
    let e = server(&store);
    let World { owner, .. } = world::found(&e, REALM);
    let boss = Actor { in_person: true, ..Actor::member(&owner, "api") };
    let mut sim = Sim {
        e,
        store,
        rng,
        eve: boss.clone(),
        boss,
        now: 1000,
        seed,
        calls: 0,
        machine: Value::Null,
        whole: None,
        doing: Vec::new(),
        tally: Tally::default(),
    };
    let eve = sim.must("access.add_member", json!({ "name": "Eve", "kind": "person" }))["id"].clone();
    sim.must("access.give", json!({ "place": "team:core", "to": { "member": eve }, "level": "manage" }));
    sim.eve = Actor { in_person: true, ..Actor::member(eve.as_str().unwrap(), "api") };
    let hash = sha256_hex(b"key");
    sim.machine = sim.must("machines.add", json!({ "place": "org", "name": "M", "hash": hash }))["id"].clone();
    let policy = json!({ "approvals": 1, "keep_older": sim.rng.one_in(2) });
    sim.must("targets.set", json!({ "place": "team:core", "name": "production", "policy": policy }));
    let key = json!({ "place": "team:core", "target": "production", "name": "KEY", "value": SECRET });
    sim.must("secrets.set", key);
    let parts = [json!([]), json!([50]), json!([10, 50, 100])][sim.rng.below(3)].clone();
    let mut deploy = json!({ "to": "production", "parts": parts, "minutes": sim.rng.below(3) });
    if !sim.rng.one_in(3) {
        deploy["healthy"] = "./check".into();
    }
    if sim.rng.one_in(3) {
        deploy["if_unhealthy"] = "pause".into();
    }
    let overlap = ["wait", "cancel_older", "both"][sim.rng.below(3)];
    let d = json!({
        "name": "Release", "on": [{ "by_hand": true }],
        "may": { "deploy": ["production"], "secrets": ["KEY"], "write": ["team:core"] },
        "steps": [
            { "id": "build", "run": "make" },
            { "id": "ship", "run": "./ship", "secrets": ["KEY"], "deploy": deploy, "retries": sim.rng.below(2) },
        ],
        "limits": { "overlap": overlap, "at_once": 1 + sim.rng.below(3) },
    });
    let d: workflows::definition::Definition = serde_json::from_value(d).unwrap();
    let text = workflows::definition::write(&d).unwrap();
    let w = sim.must("workflows.save", json!({ "place": "team:core", "text": text }))["id"].clone();
    sim.must("workflows.turn_on", json!({ "workflow": w }));

    let repo = sim.must("code.create", json!({ "name": "shop", "visibility": "private" }))["id"].clone();
    let mut version = 0;
    for _ in 0..steps {
        sim.now += [0, 500, 500, 5000, 20_000, 20_000, 61_000][sim.rng.below(7)];
        match sim.rng.below(20) {
            0 => {
                version += 1;
                let contents = json!({ "repo": repo, "commit": format!("c{version}") });
                sim.must("workflows.start", json!({ "workflow": w, "contents": contents }));
            }
            1..=7 => {
                sim.upkeep(20);
            }
            8..=15 => sim.machine_turn(false),
            _ => sim.person(),
        }
        sim.check();
    }

    // From here on everything works and nobody interferes, but for approvals and what was paused.
    let mut settled = false;
    let eve = sim.eve.clone();
    let boss = sim.boss.clone();
    for _ in 0..3000 {
        let quiet = sim.upkeep(200);
        sim.machine_turn(true);
        for d in sim.items::<Deployment>() {
            if d.state == S::Approval {
                let input = json!({ "deployment": d.id, "commit": d.contents.commit, "approve": true });
                sim.may(&eve, "deployments.approve", input);
            } else if d.state == S::Paused {
                sim.may(&boss, "deployments.resume", json!({ "deployment": d.id }));
            }
        }
        for r in sim.items::<Run>().iter().filter(|r| r.state == workflows::model::RunState::Paused) {
            sim.may(&boss, "runs.resume", json!({ "run": r.id }));
        }
        sim.check();
        let open = sim.must("runs.list", json!({ "place": "team:core", "open": true }));
        let t = sim.items::<Target>().remove(0);
        if quiet && open["items"].as_array().unwrap().is_empty() && t.busy.is_none() {
            settled = true;
            break;
        }
        sim.now += 30_000;
    }
    let all: Vec<Deployment> = sim.items();
    let left: Vec<_> = all.iter().filter(|d| matches!(d.state, S::Waiting | S::Approval | S::InProgress)).collect();
    assert!(settled && left.is_empty(), "seed {seed}: not settled: {left:?}");

    // What the product calls live is what the commands last brought there.
    let t = sim.items::<Target>().remove(0);
    let live = t.live.as_ref().map(|l| all.iter().find(|d| d.id == *l).unwrap().contents.commit.clone());
    if t.note.is_empty() {
        assert_eq!(live, sim.whole, "seed {seed}: something else runs than what is called live");
    }
    // And the step that waited for a deployment tells how it went.
    for s in sim.items::<StepRun>().iter().filter(|s| s.deployment.is_some()) {
        let d = all.iter().find(|d| Some(&d.id) == s.deployment.as_ref()).unwrap();
        let was_live = d.live_at.is_some();
        let told = matches!(s.state, StepState::Succeeded | StepState::Failed | StepState::Cancelled);
        assert!(told && (s.state != StepState::Succeeded || was_live), "seed {seed}: {s:?} {d:?}");
    }
    for d in &all {
        let back = d.runs.iter().any(|r| r.phase == Phase::Back);
        assert!(d.state != S::RolledBack || back, "seed {seed}: {d:?}");
        match d.state {
            S::Live | S::Replaced => sim.tally.live += 1,
            S::RolledBack => sim.tally.rolled_back += 1,
            S::Failed => sim.tally.failed += 1,
            S::Withdrawn => sim.tally.withdrawn += 1,
            S::Rejected => sim.tally.rejected += 1,
            _ => {}
        }
    }
    sim.tally
}
