//! What a run is given to show to others: secrets that are for one branch only (WF-17).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::sync::Arc;
use workflows::vault::Vault;

const NOW: u64 = 10_000;

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
    repo: String,
    machine: String,
    publishes: String,
}
impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone()).with(Vault::new(vec![[1; 32]]).unwrap());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let mut o = Org { engine, files, boss, repo: String::new(), machine: String::new(), publishes: String::new() };
        o.repo = id(&o.ok("code.create", json!({ "name": "shop", "visibility": "private" })));
        o.machine = id(&o.ok("machines.add", json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") })));
        o
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        world::ask(&self.engine, "r", who, op, input, None, NOW).map(|r| r.output)
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.ask(&self.boss, op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn place(&self) -> String {
        format!("repo:{}", self.repo)
    }
    fn on(&self, text: &str) -> String {
        id(&self.ok("workflows.save", json!({ "place": self.place(), "text": text, "on": true })))
    }
    fn push(&self, branch: &str, from: Option<Oid>, parents: &[Oid], files: &[(&str, &str)]) -> Oid {
        let p = Pushing { repo: &self.repo, branch, from, parents, files };
        world::push(&self.engine, &self.files, "r", &self.boss, &p, NOW).unwrap()
    }
    fn settle(&self) {
        let e = &self.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, NOW).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", NOW).unwrap())
        {}
    }
    fn machine(&self, op: &str, mut input: Value) -> Result<Value, Fault> {
        input["machine"] = self.machine.clone().into();
        input["key"] = "key".into();
        self.ask(&Actor::nobody("api"), op, input)
    }
    /// What the machine is given to do next, once nothing more happens by itself.
    fn take(&self) -> Value {
        self.settle();
        self.machine("machines.take", json!({})).unwrap()["work"].clone()
    }
    /// Runs all that waits, and says how the step that is given the secret stands in the newest run
    /// for this kind of event.
    fn step_of(&self, kind: &str) -> Value {
        while let Some(attempt) = self.take().get("attempt") {
            self.machine("machines.finish", json!({ "attempt": attempt, "ok": true })).unwrap();
        }
        let all = self.ok("runs.list", json!({ "place": self.place() }))["items"].as_array().unwrap().clone();
        let run = all.into_iter().find(|r| r["workflow"] == self.publishes && r["cause"]["event"]["kind"] == kind);
        let run = run.unwrap_or_else(|| panic!("there is no run for {kind}"));
        self.ok("runs.get", json!({ "run": run["id"] }))["steps"][0].clone()
    }
}
fn id(of: &Value) -> String {
    of["id"].as_str().unwrap_or_else(|| panic!("{of}")).to_owned()
}

/// WF-17. The merge queue names the branch that a version is for, and that is not where it is yet.
#[test]
fn a_secret_of_a_branch_is_not_given_to_what_is_only_meant_for_it() {
    let mut o = Org::new();
    o.ok("secrets.set", json!({ "place": o.place(), "name": "KEY", "value": "a long secret", "branches": ["main"] }));
    o.publishes = o.on(
        "name = 'W'\non = [{ event = 'branch.moved' }, { event = 'queue.testing' }]\nmay = { secrets = ['KEY'] }\n\
          [[steps]]\nid = 'a'\nrun = 'publish'\nsecrets = ['KEY']\n",
    );
    let main = o.push("main", None, &[], &[("a", "1")]);
    assert_eq!(o.step_of("branch.moved")["state"], "succeeded");
    let next = o.push("next", None, &[main], &[("a", "1"), ("b", "2")]);
    let refused = |step: Value| {
        let note = step["note"].as_str().unwrap().to_owned();
        assert!(step["state"] == "failed" && note.contains("only for runs started by a change of main"), "{step}");
    };
    refused(o.step_of("branch.moved"));

    // The queue starts nothing for a version that no check is required for.
    o.on("name = 'T'\non = [{ event = 'branch.moved' }, { event = 'queue.testing' }]\n\
          [[steps]]\nid = 'a'\nrun = 'test'\ncheck = 'tests'\n");
    let rule = json!({ "pattern": "main", "queue": true, "checks": ["tests"] });
    o.ok("code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "One at a time." }));
    let pull = json!({ "repo": o.repo, "branch": "next", "title": "Next", "description": "D" });
    let pull = o.ok("pulls.create", pull)["pull"]["id"].clone();
    o.ok("queue.add", json!({ "pull": pull, "head": next }));
    refused(o.step_of("queue.testing"));
}
