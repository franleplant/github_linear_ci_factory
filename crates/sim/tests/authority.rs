//! A run has no more authority than its workflow and whoever is accountable for it have at the
//! moment of each action (G9), and stops when nobody is accountable any more (ACC-5, ACC-12).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, Refusal};
use serde_json::{Value, json};
use sim::world;
use std::sync::Arc;

const MINUTE: u64 = 60_000;

struct Org {
    engine: Engine,
    boss: String,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let boss = world::found(&engine, "r").owner;
        Org { engine, boss }
    }
    fn at(&self, now: u64, who: &str, op: &str, input: Value) -> Result<Value, Refusal> {
        match world::ask(&self.engine, "r", &Actor::member(who, "api"), op, input, None, now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(e) => panic!("{op}: {e:?}"),
        }
    }
    fn ok(&self, now: u64, who: &str, op: &str, input: Value) -> Value {
        self.at(now, who, op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn add(&self, name: &str, more: Value) -> String {
        let mut input = json!({ "name": name, "kind": "person" });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ok(1, &self.boss, "access.add_member", input)["id"].as_str().unwrap().into()
    }
    fn give(&self, now: u64, who: &str, level: &str) {
        let input = json!({ "place": "team:core", "to": { "member": who }, "level": level });
        self.ok(now, &self.boss, "access.give", input);
    }
    /// Everything the server does by itself until `now`.
    fn work(&self, now: u64) {
        let mut did = true;
        while did {
            did = false;
            for kind in self.engine.registry().timers.keys() {
                did |= self.engine.ring("r", kind, now).unwrap();
            }
            for work in self.engine.registry().workers.values() {
                did |= work(&self.engine, "r", now).unwrap();
            }
        }
    }
    /// A workflow of `owner` that waits for a minute and then edits a ticket, which takes write access. Someone
    /// else asks for a run of it, because a run also has no more than whoever asked (FAC-26).
    fn waiting_run(&self, owner: &str, may: Value) -> (String, String) {
        let ticket =
            self.ok(1, &self.boss, "tickets.create", json!({ "team": "core", "title": "Before" }))["id"].clone();
        let d = json!({
            "name": "Later", "on": [{ "by_hand": true }], "may": may,
            "steps": [
                { "id": "rest", "wait": { "minutes": 1 } },
                { "id": "tell", "act": { "op": "tickets.update", "input": { "ticket": ticket, "title": "After" } } },
            ],
        });
        let text = workflows::definition::write(&serde_json::from_value(d).unwrap()).unwrap();
        let w = self.ok(2, owner, "workflows.save", json!({ "place": "team:core", "text": text }))["id"].clone();
        self.ok(2, owner, "workflows.turn_on", json!({ "workflow": w }));
        let run = self.ok(3, &self.boss, "workflows.start", json!({ "workflow": w }))["id"].clone();
        self.work(4);
        (w.as_str().unwrap().into(), run.as_str().unwrap().into())
    }
    fn run(&self, now: u64, run: &str) -> Value {
        self.ok(now, &self.boss, "runs.get", json!({ "run": run }))["run"].clone()
    }
    /// Whether the run did what it was for.
    fn edited(&self) -> bool {
        self.ok(5, &self.boss, "tickets.list", json!({ "team": "core" }))["items"][0]["title"] == "After"
    }
}

#[test]
fn a_run_acts_with_what_its_owner_and_its_workflow_have_at_that_moment() {
    for (level, enough) in [("none", false), ("read", false), ("write", true), ("manage", true)] {
        for (may, asked) in [(json!({ "write": ["team:core"] }), true), (json!({ "read": ["team:core"] }), false)] {
            let o = Org::new();
            let paul = o.add("Paul", json!({}));
            o.give(1, &paul, "manage");
            let (_, run) = o.waiting_run(&paul, may);
            assert_eq!((o.edited(), &o.run(5, &run)["state"]), (false, &json!("waiting")), "{level}");
            // It was allowed when the run started. What counts is what is allowed when it acts.
            o.give(6, &paul, level);
            o.work(2 * MINUTE);
            let expected = enough && asked;
            assert_eq!(o.edited(), expected, "owner has {level}, workflow may write: {asked}");
            let end = if expected { "succeeded" } else { "failed" };
            assert_eq!(o.run(2 * MINUTE, &run)["state"], end, "{level}");
        }
    }
}

#[test]
fn a_run_stops_when_its_owner_leaves_until_someone_takes_it_over() {
    let o = Org::new();
    let paul = o.add("Paul", json!({}));
    o.give(1, &paul, "manage");
    let (workflow, run) = o.waiting_run(&paul, json!({ "write": ["team:core"] }));
    o.ok(6, &o.boss, "access.remove_member", json!({ "member": paul }));
    let paused = o.run(7, &run);
    assert_eq!((&paused["state"], &paused["pause"]["cause"]), (&json!("paused"), &json!("owner")));
    o.work(2 * MINUTE);
    assert!(!o.edited());
    let no = o.at(2 * MINUTE, &o.boss, "runs.resume", json!({ "run": run })).unwrap_err();
    assert!(no.message.contains("take it over"), "{}", no.message);

    o.ok(2 * MINUTE, &o.boss, "workflows.take_over", json!({ "workflow": workflow }));
    o.ok(2 * MINUTE, &o.boss, "runs.resume", json!({ "run": run }));
    o.work(4 * MINUTE);
    assert_eq!((o.edited(), &o.run(4 * MINUTE, &run)["state"]), (true, &json!("succeeded")));
}

#[test]
fn what_an_agent_owns_stops_when_nobody_answers_for_the_agent() {
    // Its sponsor leaves, or the last person leaves the team that sponsors it.
    for by_team in [false, true] {
        let o = Org::new();
        let paul = o.add("Paul", json!({}));
        o.ok(1, &o.boss, "access.create_team", json!({ "name": "Ops", "handle": "ops" }));
        o.ok(1, &o.boss, "access.remove_from_team", json!({ "team": "ops", "member": o.boss }));
        o.ok(1, &o.boss, "access.add_to_team", json!({ "team": "ops", "member": paul }));
        let sponsor = if by_team { json!({ "team": "ops" }) } else { json!({ "member": paul }) };
        let bot = o.add("Bot", json!({ "kind": "agent", "sponsor": sponsor }));
        o.give(1, &paul, "manage");
        o.ok(1, &o.boss, "access.give", json!({ "place": "team:core", "to": { "team": "ops" }, "level": "manage" }));
        o.give(1, &bot, "manage");
        let (_, run) = o.waiting_run(&bot, json!({ "write": ["team:core"] }));
        if by_team {
            o.ok(6, &o.boss, "access.remove_from_team", json!({ "team": "ops", "member": paul }));
        } else {
            o.ok(6, &o.boss, "access.remove_member", json!({ "member": paul }));
        }
        assert_eq!(o.run(7, &run)["pause"]["cause"], "owner", "by team: {by_team}");
        o.work(2 * MINUTE);
        assert!(!o.edited());
    }
}

#[test]
fn no_one_gives_a_workflow_what_they_do_not_have() {
    let o = Org::new();
    let paul = o.add("Paul", json!({}));
    o.give(1, &paul, "manage");
    o.ok(1, &o.boss, "access.create_team", json!({ "name": "Ops", "handle": "ops", "visibility": "private" }));
    let text = |may: Value| {
        let d = json!({ "name": "W", "on": [{ "by_hand": true }], "may": may, "steps": [{ "id": "a", "wait": { "minutes": 1 } }] });
        workflows::definition::write(&serde_json::from_value(d).unwrap()).unwrap()
    };
    for may in [json!({ "read": ["team:ops"] }), json!({ "write": ["team:ops"] }), json!({ "manage": ["team:ops"] })] {
        let input = json!({ "place": "team:core", "text": text(may) });
        let refused = match o.at(2, &paul, "workflows.save", input.clone()) {
            Ok(w) => o.at(2, &paul, "workflows.turn_on", json!({ "workflow": w["id"] })).is_err(),
            Err(_) => true,
        };
        assert!(refused, "{input}");
        // Someone who has it can turn it on. Paul cannot then become the one accountable for it.
        let w = o.ok(3, &o.boss, "workflows.save", input);
        o.ok(3, &o.boss, "workflows.turn_on", json!({ "workflow": w["id"] }));
        assert!(o.at(4, &paul, "workflows.take_over", json!({ "workflow": w["id"] })).is_err());
    }
}

/// ACC-12. Manage access is not enough for an agent to raise what limits it, whichever way in it takes.
#[test]
fn an_agent_never_raises_a_budget_that_holds_it() {
    let o = Org::new();
    let agent = |by: &str, name: &str| {
        let id =
            o.ok(1, by, "access.add_member", json!({ "name": name, "kind": "agent", "sponsor": { "member": o.boss } }))
                ["id"]
                .clone();
        o.ok(1, &o.boss, "access.set_role", json!({ "member": id, "role": "admin" }));
        id.as_str().unwrap().to_owned()
    };
    let (its, other) = (agent(&o.boss, "Iris"), agent(&o.boss, "Milo"));
    let made = agent(&its, "Helper");
    let below = agent(&made, "Helper of the helper");
    let d = json!({ "name": "W", "on": [{ "by_hand": true }], "steps": [{ "id": "a", "wait": { "minutes": 1 } }] });
    let text = workflows::definition::write(&serde_json::from_value(d).unwrap()).unwrap();
    let flow = |by: &str| {
        let w = o.ok(1, by, "workflows.save", json!({ "place": "team:core", "text": text }))["id"].clone();
        format!("workflow:{}", w.as_str().unwrap())
    };
    let its_own = ["org".to_owned(), "team:core".into(), flow(&its), flow(&below)]
        .into_iter()
        .chain([&its, &made, &below].map(|a| format!("agent:{a}")));
    let set = |who: &str, budget: &str, dollars: f64, days: u64| {
        o.at(2, who, "budgets.set", json!({ "budget": budget, "dollars": dollars, "days": days }))
    };
    for b in its_own {
        // The first limit there is takes something away, so an agent may set it.
        assert!(set(&its, &b, 10.0, 30).is_ok(), "{b}");
        let refused = set(&its, &b, 10.01, 30).expect_err(&b);
        assert!(refused.message.contains("Ask a person"), "{}", refused.message);
        assert!(set(&its, &b, 9.0, 29).is_err(), "{b}: starts again sooner");
        assert!(set(&its, &b, 9.0, 31).is_ok(), "{b}: lower");
        assert!(set(&its, &b, 10.0, 31).is_err(), "{b}: back to what it was");
        assert!(set(&o.boss, &b, 20.0, 7).is_ok(), "{b}: a person");
    }
    // What does not hold it is like any other thing it manages.
    for b in [format!("agent:{other}"), flow(&other)] {
        assert!(set(&its, &b, 10.0, 30).is_ok() && set(&its, &b, 20.0, 30).is_ok(), "{b}");
    }
    // The other way to say what an agent may spend.
    let say = |who: &str, agent: Option<&str>, dollars: f64| {
        let d = json!({ "name": "Rita", "about": "Reads.", "instructions": "Read.", "limits": { "dollars_a_month": dollars } });
        o.at(3, who, "agents.save", json!({ "agent": agent, "definition": d }))
    };
    let rita = say(&its, None, 1.0).unwrap()["agent"]["id"].as_str().unwrap().to_owned();
    o.ok(3, &o.boss, "access.set_role", json!({ "member": rita, "role": "admin" }));
    assert!(say(&its, Some(&rita), 2.0).is_err() && say(&rita, Some(&rita), 2.0).is_err());
    assert!(say(&o.boss, Some(&rita), 2.0).is_ok());
}

/// ACC-5 and ACC-11. Everything written about work keeps the program and the run it came through,
/// so that it can never be shown as written by the person.
#[test]
fn what_is_written_through_a_program_or_a_run_says_so_wherever_it_is_kept() {
    let o = Org::new();
    let boss = Actor::member(&o.boss, "api");
    let ways = [
        boss.clone(),
        Actor { client: Some("script".into()), ..boss.clone() },
        Actor { client: Some("runner".into()), run: Some("r7".into()), ..boss },
    ];
    for (n, who) in ways.iter().enumerate() {
        let ask = |op: &str, input: Value| {
            let r = world::ask(&o.engine, "r", who, op, input, None, 5);
            r.unwrap_or_else(|e| panic!("{op}: {e:?}")).output
        };
        let is = |v: &Value, field: &str| {
            let mut author = json!({ "member": o.boss });
            for (k, v) in [("client", &who.client), ("run", &who.run)] {
                if let Some(v) = v {
                    author[k] = json!(v);
                }
            }
            assert_eq!(v[field], author, "{field} of {v}");
        };
        let t = ask("tickets.create", json!({ "team": "core", "title": format!("Work {n}"), "unrelated": true }));
        is(&t, "created_by");
        let held = ask("tickets.claim", json!({ "ticket": t["id"] }));
        let note = json!({ "ticket": t["id"], "epoch": held["hold"]["epoch"], "progress": "Half" });
        is(&ask("tickets.note", note), "author");
        is(&ask("tickets.notes", json!({ "ticket": t["id"] }))["items"][0], "author");

        let place = json!({ "place": "team:core", "text": format!("Fact {n}") });
        let fact = ask("memory.save", place);
        is(&fact, "by");
        let fact = ask("memory.correct", json!({ "fact": fact["id"], "text": format!("Truth {n}") }));
        is(&fact, "by");
        is(&fact["earlier"][0], "by");
        is(&ask("memory.retire", json!({ "fact": fact["id"], "reason": "Over" }))["retired"], "by");

        let p = ask("proposals.ask", json!({ "goal": "Sell more", "team": "core" }));
        is(&p, "asked_by");
        let changes = json!([{ "create": { "title": "Call people" } }]);
        is(&ask("proposals.write", json!({ "proposal": p["id"], "changes": changes })), "written_by");
        let template = json!({ "team": "core", "name": format!("Plan {n}"), "parameters": [], "changes": changes });
        is(&ask("templates.save", template), "changed_by");

        let project = ask("projects.create", json!({ "name": format!("Shop {n}"), "teams": ["core"] }));
        is(&project, "created_by");
        let update = json!({ "project": project["id"], "health": "on_track", "text": "Going well" });
        is(&ask("projects.post_update", update), "by");

        let doc = ask("documents.create", json!({ "title": format!("Spec {n}"), "team": "core", "text": "Why\n" }));
        is(&doc, "created_by");
        is(&doc, "changed_by");
        is(&ask("documents.comment", json!({ "document": doc["id"], "text": "Really?" })), "by");
        let replace = json!([{ "find": "Why", "with": "What" }]);
        ask("documents.edit", json!({ "document": doc["id"], "replace": replace }));
        is(&ask("documents.history", json!({ "document": doc["id"] }))["sittings"][0], "by");
    }
}
