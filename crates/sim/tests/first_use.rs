//! First use (NAV-10): the sample project is made by ordinary operations, has something real in each
//! area, and goes away again.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods, clippy::disallowed_types)]

use files::store::Files;
use kernel::store::{MemStore, Store};
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use sim::world;
use std::sync::Arc;

struct New {
    store: Arc<dyn Store>,
    files: Files,
    engine: Engine,
    me: Actor,
    now: u64,
}
impl New {
    fn found() -> Self {
        let (store, files): (Arc<dyn Store>, _) = (Arc::new(MemStore::default()), Files::memory());
        let engine = app::engine(store.clone(), files.clone());
        let me = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        New { store, files, engine, me, now: 10 }
    }
    fn ask(&mut self, op: &str, input: Value) -> Result<Value, Fault> {
        self.now += 1;
        let key = Some(format!("{} {op}", self.now));
        world::ask(&self.engine, "r", &self.me, op, input, key, self.now).map(|r| r.output)
    }
    fn all(&mut self, op: &str, input: Value) -> Vec<Value> {
        self.ask(op, input).unwrap()["items"].as_array().unwrap().clone()
    }
    /// Works until nothing is left to do. With `falls`, the server stops after each step, and
    /// another one goes on with what is stored.
    fn work(&mut self, falls: bool) -> usize {
        for n in 0.. {
            self.now += 1;
            if !app::sample::work(&self.engine, "r", self.now).unwrap() {
                return n;
            }
            while world::follow(&self.engine, "r", self.now).unwrap() {}
            if falls {
                self.engine = app::engine(self.store.clone(), self.files.clone());
            }
            assert!(n < 100, "it never ends");
        }
        0
    }
    fn state(&mut self) -> Value {
        self.ask("start.get", json!({})).unwrap()
    }
}

#[test]
fn the_sample_has_something_real_in_each_area_and_goes_away_again() {
    for falls in [false, true] {
        let mut l = New::found();
        let before = l.state();
        assert_eq!((&before["has"]["repository"], &before["sample"]), (&json!(false), &Value::Null), "{before}");
        l.ask("start.make_sample", json!({})).unwrap();
        assert!(l.ask("start.make_sample", json!({})).is_err(), "one is being made");
        l.work(falls);
        let s = l.state();
        assert_eq!(s["sample"]["state"], "ready", "{s}");
        let made = s["sample"]["made"].clone();
        // The sample's repository is not one that they brought.
        assert_eq!((&s["has"]["repository"], &s["has"]["agent"]), (&json!(false), &json!(true)));

        // The pull request is by the agent, closes the ticket, and its claims show the tests
        // of exactly this commit.
        let pull: u64 = made["pull"].as_str().unwrap().parse().unwrap();
        let p = l.ask("pulls.get", json!({ "pull": pull })).unwrap();
        assert_eq!(p["pull"]["author"]["member"], made["agent"]);
        let e = l.ask("evidence.view", json!({ "on": format!("pull:{pull}") })).unwrap();
        let claims = e["claims"].as_array().unwrap();
        // An agent handed in what it ran itself. The repository accepts it, and it stays labelled.
        let shown = |c: &Value| {
            let s = &c["support"][0];
            s["result"]["ended"] == "passed"
                && s["result"]["current"] == true
                && s["counts"] == true
                && s["result"]["source"].to_string().contains("reported")
        };
        assert!(claims.len() == 2 && claims.iter().all(shown), "{e}");
        let files = l.ask("decisions.get", json!({ "decision": made["decision"] })).unwrap();
        assert_eq!(files["decision"]["ask"][0], json!(l.me.member));
        assert_eq!(l.all("tickets.list", json!({ "team": "sample" })).len(), 4);

        // It can be merged, as any other, which is the first merged change.
        l.ask("pulls.merge", json!({ "pull": pull, "head": p["pull"]["head"] })).unwrap();
        assert_eq!(l.state()["has"]["merged"], true);
        assert_eq!(l.state()["has"]["merged_from_agent"], true);
        let t = l.ask("tickets.get", json!({ "ticket": made["ticket"] })).unwrap();
        assert_eq!(t["ticket"]["category"], "done", "{t}");

        l.ask("start.remove_sample", json!({})).unwrap();
        l.work(falls);
        let s = l.state();
        assert_eq!((&s["sample"]["state"], &s["has"]["agent"]), (&json!("removed"), &json!(false)), "{s}");
        assert!(l.all("code.repositories", json!({})).is_empty());
        for t in l.all("tickets.list", json!({ "team": "sample" })) {
            assert!(t["closed_at"].is_u64() || t["finished"] == true, "{t}");
        }

        // And again.
        l.ask("start.make_sample", json!({})).unwrap();
        l.work(falls);
        assert_eq!(l.state()["sample"]["state"], "ready");
    }
}

/// What First steps ticks off is what was really done here, and not what came with an import or a sample.
#[test]
fn an_empty_organization_has_taken_no_step_and_each_step_shows() {
    let mut l = New::found();
    let has = l.state()["has"].clone();
    for done in ["repository", "provider", "agent", "merged", "machine", "checks", "others"] {
        assert_ne!(has[done], json!(true), "{done}: {has}");
    }
    for there in ["code", "to_accept", "builder", "run", "pull"] {
        assert_eq!(has[there], Value::Null, "{there}: {has}");
    }
    let repo = l.ask("code.create", json!({ "name": "shop" })).unwrap()["id"].as_str().unwrap().to_owned();
    l.ask("access.add_member", json!({ "name": "Ada", "kind": "person" })).unwrap();
    let mut places = json!({ "ready_made": "ticket-to-pull", "team": "team:core", "repo": format!("repo:{repo}") });
    let has = l.state()["has"].clone();
    assert_eq!((&has["others"], &has["code"], &has["builder"]), (&json!(true), &json!(repo), &Value::Null), "{has}");
    // An agent that nothing gives work to is not one that builds.
    l.ask("agents.add_ready_made", places.clone()).unwrap();
    assert_eq!(l.state()["has"]["builder"], Value::Null);
    places["turn_on"] = json!(true);
    let added = l.ask("agents.add_ready_made", places).unwrap();
    assert_eq!(l.state()["has"]["builder"], added["agents"][0]["id"]);
}

/// Work that waits because no machine was ever attached comes to whoever can attach one.
#[test]
fn work_that_waits_for_the_first_machine_is_on_now() {
    let mut l = New::found();
    let text = "name = 'Look'\non = [{ by_hand = true }]\n[[steps]]\nid = 'look'\nrun = 'true'\n";
    let w = l.ask("workflows.save", json!({ "place": "team:core", "text": text, "on": true })).unwrap();
    let waits = |l: &mut New| l.ask("home.show", json!({})).unwrap()["needs"].to_string().contains("none is attached");
    assert!(!waits(&mut l), "nothing waits yet");
    l.ask("workflows.start", json!({ "workflow": w["id"] })).unwrap();
    while world::follow(&l.engine, "r", l.now).unwrap() {}
    for kind in l.engine.registry().timers.keys() {
        while l.engine.ring("r", kind, l.now + 1).unwrap() {}
    }
    assert!(waits(&mut l), "{}", l.ask("home.show", json!({})).unwrap());
    let owner = l.me.clone();
    let ada = l.ask("access.add_member", json!({ "name": "Ada", "kind": "person" })).unwrap();
    l.me = Actor::member(ada["id"].as_str().unwrap(), "web");
    assert!(!waits(&mut l), "Ada can attach none");
    l.me = owner;
}

/// Only who manages the organization makes one, and no agent does it in someone's name.
#[test]
fn only_a_person_who_manages_the_organization_makes_one() {
    let mut l = New::found();
    let owner = l.me.clone();
    for (name, kind, role) in [("ben", "person", "member"), ("bot", "agent", "member")] {
        l.me = owner.clone();
        let mut input = json!({ "name": name, "kind": kind, "role": role });
        if kind == "agent" {
            input["sponsor"] = json!({ "member": owner.member });
        }
        let id = l.ask("access.add_member", input).unwrap()["id"].as_str().unwrap().to_owned();
        l.me = Actor::member(&id, "api");
        assert!(l.ask("start.make_sample", json!({})).is_err(), "{name}");
        assert_eq!(l.state()["yours"], false);
    }
    assert!(!app::sample::work(&l.engine, "r", l.now).unwrap());
}
