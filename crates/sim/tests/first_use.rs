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
