//! Corrections that last (FAC-32): where one can be kept, who may agree, which runs were given it, and
//! what happens when it did not help.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::Minds;
use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::script::Script;
use sim::world;
use std::cell::Cell;
use std::sync::Arc;
use workflows::vault::Vault;

struct Org {
    engine: Engine,
    script: Arc<Script>,
    owner: String,
    repo: String,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let script = Arc::new(Script::default());
        let engine =
            app::engine(Arc::new(MemStore::default()), Files::memory()).with(Vault::new(vec![[7; 32]]).unwrap());
        let engine = engine.with(Minds::new(script.clone()));
        let owner = world::found(&engine, "r").owner;
        let mut o = Org { engine, script, owner, repo: String::new(), now: Cell::new(10) };
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] });
        o.ok(&o.owner, "providers.connect", input);
        o.repo = o.ok(&o.owner, "code.create", json!({ "name": "shop" }))["id"].as_str().unwrap().into();
        let files = json!([{ "do": "add", "path": "prices.toml", "text": "tea = 9\n" }]);
        o.ok(&o.owner, "code.edit", json!({ "repo": o.repo, "message": "Begin", "changes": files }));
        o
    }
    fn at(&self, who: &str, op: &str, input: Value) -> Result<Value, Refusal> {
        self.now.set(self.now.get() + 1);
        let who = Actor { in_person: true, ..Actor::member(who, "web") };
        world::ask(&self.engine, "r", &who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, who: &str, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|r| panic!("{op}: {} {}", r.message, r.detail))
    }
    fn me(&self, op: &str, input: Value) -> Value {
        self.ok(&self.owner, op, input)
    }
    fn person(&self, name: &str, level: &str) -> String {
        let input = json!({ "name": name, "kind": "person", "role": "member" });
        let id = self.me("access.add_member", input)["id"].as_str().unwrap().to_owned();
        let place = format!("repo:{}", self.repo);
        self.me("access.give", json!({ "place": place, "to": { "member": id }, "level": level }));
        id
    }
    fn agent(&self) -> String {
        let text = format!(
            "name = 'Helper'\ninstructions = 'Help.'\nmemory = true\ntools = ['code.*']\nmay = {{ write = ['repo:{}'] }}",
            self.repo
        );
        self.me("agents.save", json!({ "text": text }))["agent"]["id"].as_str().unwrap().into()
    }
    /// Has the agent do something about the repository. Gives the run and what the agent was told first.
    fn task(&self, agent: &str) -> (String, String) {
        self.script.says(vec![vec![("finish", json!({ "outcome": "done", "summary": "Did it." }))]]);
        let place = format!("repo:{}", self.repo);
        self.me("agents.assign", json!({ "agent": agent, "task": "Set the prices.", "place": place }));
        let e = &self.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, self.now.get()).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", self.now.get()).unwrap())
        {}
        let run = self.me("runs.list", json!({ "place": place }))["items"][0]["id"].as_str().unwrap().to_owned();
        let told = self.me("agents.transcript", json!({ "run": run, "at": 0 }))["items"].to_string();
        (run, told)
    }
}
const SAYS: &str = "Always round prices to whole cents.";

/// Kept in the memory or the instructions of the agent, it reaches the next run, which says so. Said again
/// about a run that had it, a person learns that it did not work.
#[test]
fn a_correction_reaches_the_next_run_and_says_when_it_did_not_help() {
    for at in ["memory", "instructions"] {
        let o = Org::new();
        let agent = o.agent();
        let reader = o.person("Reader", "read");
        let (first, told) = o.task(&agent);
        assert!(!told.contains(SAYS));
        // Whoever cannot change anything there can say it too. It is marked, and not theirs to keep.
        let about = format!("run:{first}");
        let c = o.ok(&reader, "corrections.propose", json!({ "about": about, "text": SAYS }));
        assert_eq!((&c["agent"], &c["state"], &c["untrusted"]), (&json!(agent), &json!("proposed"), &json!(true)));
        assert!(c["choices"].as_array().unwrap().iter().all(|x| x["may"] == false), "{c}");
        let which = json!({ "correction": c["id"] });
        let keep = json!({ "correction": c["id"], "at": at, "text": SAYS });
        o.at(&reader, "corrections.keep", keep.clone()).unwrap_err();
        assert!(!o.task(&agent).1.contains(SAYS), "nobody agreed yet");
        o.at(&o.owner, "corrections.keep", json!({ "correction": c["id"], "at": at, "text": "Round up." }))
            .unwrap_err();
        let c = o.me("corrections.keep", keep.clone());
        assert_eq!((&c["state"], &c["given"]), (&json!("holds"), &json!(0)));
        o.at(&o.owner, "corrections.keep", keep).unwrap_err();

        let (second, told) = o.task(&agent);
        assert_eq!(told.matches(SAYS).count(), 1, "{told}");
        let of = |run: &str| o.me("corrections.list", json!({ "run": run }))["items"].as_array().unwrap().len();
        assert_eq!((of(&first), of(&second)), (0, 1));
        assert_eq!(o.me("corrections.get", which.clone())["runs"], json!([second]));

        // The same is needed again.
        let again =
            |run: &str, text: &str| o.me("corrections.propose", json!({ "about": format!("run:{run}"), "text": text }));
        let new = again(&second, "Round all prices to whole cents.");
        assert_eq!(new["before"], json!({ "correction": c["id"], "given": true }));
        assert_eq!(again(&first, "Prices are always rounded to whole cents.")["before"]["given"], false);
        // And the opposite is shown beside it.
        let not = again(&second, "Do not round prices to whole cents.");
        assert!(not["before"].is_null() && not["against"].as_array().unwrap().contains(&c["id"]), "{not}");

        // Changed, then retired.
        let words = "Always round prices up to whole cents.";
        o.me("corrections.change", json!({ "correction": c["id"], "text": words }));
        let told = o.task(&agent).1;
        assert!(told.contains(words) && !told.contains(SAYS), "{told}");
        let end = json!({ "correction": c["id"], "why": "The till does it now." });
        assert_eq!(o.me("corrections.retire", end.clone())["state"], "retired");
        assert!(!o.task(&agent).1.contains(words));
        o.at(&o.owner, "corrections.retire", end).unwrap_err();
    }
}

/// Kept in the guidance of a repository, it is a pull request like any other, and holds once that merged.
#[test]
fn a_correction_of_guidance_is_a_pull_request_that_has_to_merge() {
    let o = Org::new();
    let (agent, writer) = (o.agent(), o.person("Writer", "write"));
    let (run, _) = o.task(&agent);
    let c = o.ok(&writer, "corrections.propose", json!({ "about": format!("run:{run}"), "text": SAYS }));
    assert_eq!(c["untrusted"], false);
    let choice = c["choices"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((&choice["at"]["guidance"]["path"], &choice["may"]), (&json!("AGENTS.md"), &json!(true)));
    assert!(choice["reaches"].as_array().unwrap().contains(&json!(agent)));
    let c = o.ok(&writer, "corrections.keep", json!({ "correction": c["id"], "at": choice["at"], "text": SAYS }));
    assert_eq!(c["state"], "waits");
    let pull: u64 = c["kept"]["through"].as_str().unwrap()["pull:".len()..].parse().unwrap();
    assert!(!o.task(&agent).1.contains(SAYS), "it is not merged");
    let head = o.me("pulls.get", json!({ "pull": pull }))["pull"]["head"].clone();
    o.me("pulls.merge", json!({ "pull": pull, "head": head }));
    let get = || o.me("corrections.get", json!({ "correction": c["id"] }));
    assert_eq!(get()["state"], "holds");
    let (run, told) = o.task(&agent);
    assert!(told.contains(SAYS), "{told}");
    assert_eq!(get()["runs"], json!([run]));
}

/// Nobody learns of a correction of work that they cannot read, and no agent corrects one for good.
#[test]
fn only_people_correct_and_only_those_who_can_read_the_work_see_it() {
    let o = Org::new();
    let agent = o.agent();
    let (run, _) = o.task(&agent);
    let say = json!({ "about": format!("run:{run}"), "text": SAYS });
    let outside = o.me("access.add_member", json!({ "name": "Other", "kind": "person", "role": "member" }));
    let outside = outside["id"].as_str().unwrap();
    o.me("code.set_visibility", json!({ "repo": o.repo, "visibility": "private", "confirm": "shop" }));
    o.at(outside, "corrections.propose", say.clone()).unwrap_err();
    o.at(&agent, "corrections.propose", say.clone()).unwrap_err();
    let c = o.me("corrections.propose", say);
    o.at(outside, "corrections.get", json!({ "correction": c["id"] })).unwrap_err();
    assert_eq!(o.ok(outside, "corrections.list", json!({}))["items"], json!([]));
}
