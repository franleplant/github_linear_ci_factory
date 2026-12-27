//! What one area hears from another, one test for each promise: runs that ask people.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;

const HOUR: u64 = 3_600_000;

struct Org {
    engine: Engine,
    now: Cell<u64>,
    owner: String,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = world::found(&engine, "r").owner;
        Org { engine, now: Cell::new(1_000_000), owner }
    }
    fn try_as(&self, who: &str, op: &str, input: Value) -> Result<Value, String> {
        self.now.set(self.now.get() + 1);
        match world::ask(&self.engine, "r", &Actor::member(who, "web"), op, input, None, self.now.get()) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ask(&self, who: &str, op: &str, input: Value) -> Value {
        self.try_as(who, op, input.clone()).unwrap_or_else(|e| panic!("{op} {input}: {e}"))
    }
    fn person(&self, name: &str) -> String {
        id(&self.ask(&self.owner, "access.add_member", json!({ "name": name, "kind": "person" })))
    }
    fn teammate(&self, name: &str) -> String {
        let p = self.person(name);
        self.ask(&self.owner, "access.add_to_team", json!({ "team": "core", "member": p }));
        p
    }
    /// Starts a workflow with one question.
    fn start(&self, who: &str, ask: &Value) -> String {
        self.start_steps(who, &json!([{ "id": "ship", "ask": ask }]))
    }
    fn start_steps(&self, who: &str, steps: &Value) -> String {
        self.start_with(who, steps, &json!({}))
    }
    fn start_with(&self, who: &str, steps: &Value, may: &Value) -> String {
        let on = json!([{ "by_hand": true }]);
        let d: workflows::definition::Definition =
            serde_json::from_value(json!({ "name": "Release", "on": on, "may": may, "steps": steps })).unwrap();
        let text = workflows::definition::write(&d).unwrap();
        let w = id(&self.ask(&self.owner, "workflows.save", json!({ "place": "team:core", "text": text })));
        self.ask(&self.owner, "workflows.turn_on", json!({ "workflow": w }));
        let run = id(&self.ask(who, "workflows.start", json!({ "workflow": w })));
        self.ring();
        run
    }
    fn run(&self, run: &str) -> Value {
        self.ask(&self.owner, "runs.get", json!({ "run": run }))
    }
    /// The open decisions about something.
    fn decisions(&self, who: &str, about: &str) -> Vec<Value> {
        let all = self.ask(who, "decisions.list", json!({ "about": about }));
        all["items"].as_array().unwrap().iter().map(|d| d["decision"].clone()).collect()
    }
    fn alerts(&self, who: &str) -> usize {
        self.ask(who, "chat.mentions", json!({}))["items"].as_array().unwrap().len()
    }
    fn ring(&self) {
        for kind in ["decisions.deadline", workflows::engine::ALARM, workflows::engine::QUEUE] {
            while self.engine.ring("r", kind, self.now.get()).unwrap() {}
        }
    }
    /// Lets steps that act do so.
    fn work(&self) {
        for work in self.engine.registry().workers.values() {
            while work(&self.engine, "r", self.now.get()).unwrap() {}
        }
        self.ring();
    }
}
fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}
fn question(of: &[&str]) -> Value {
    json!({ "question": "Ship {{ run.workflow }}?", "options": ["Ship", "Hold"], "recommend": "Hold", "of": of, "hours": 2 })
}

#[test]
fn a_run_asks_in_its_own_discussion_and_goes_on_with_the_answer() {
    let o = Org::new();
    let (ada, ben) = (o.teammate("Ada"), o.teammate("Ben"));
    let run = o.start(&ada, &question(&[&ben]));
    let about = format!("run:{run}");
    let [d] = o.decisions(&ben, &about).try_into().unwrap();
    assert_eq!((&d["run"], &d["recommended"], &d["state"]), (&json!(run), &json!(1), &json!("open")));
    assert!(!d["question"].as_str().unwrap().contains("{{"), "{d}");
    assert_eq!((o.alerts(&ben), o.alerts(&ada)), (1, 0));
    assert_eq!(o.run(&run)["run"]["state"], "waiting");
    let talk = o.ask(&ben, "chat.read", json!({ "conversation": about }));
    assert_eq!(talk["messages"][0]["decision"], d["id"]);

    assert!(o.try_as(&ada, "decisions.answer", json!({ "decision": d["id"], "option": 0 })).is_err());
    o.ask(&ben, "decisions.answer", json!({ "decision": d["id"], "option": 0 }));
    let after = o.run(&run);
    assert_eq!(after["run"]["state"], "succeeded", "{after}");
    assert_eq!(after["steps"][0]["output"]["answer"], "Ship");
    assert_eq!(o.ask(&ada, "decisions.get", json!({ "decision": d["id"] }))["decision"]["state"], "answered");
}

#[test]
fn with_nobody_named_whoever_started_the_run_hears_of_the_question() {
    let o = Org::new();
    let (ada, ben) = (o.teammate("Ada"), o.teammate("Ben"));
    o.start(&ada, &question(&[]));
    assert_eq!((o.alerts(&ada), o.alerts(&ben)), (1, 0));
    let mine = |who: &str| o.ask(who, "decisions.list", json!({ "mine": true }))["items"].as_array().unwrap().len();
    assert_eq!((mine(&ada), mine(&ben)), (1, 0));
    // Also when the run works in their own name.
    o.start(&o.owner, &question(&[]));
    assert_eq!(o.alerts(&o.owner), 1);
}

#[test]
fn no_answer_in_time_fails_the_step_and_approves_nothing() {
    let o = Org::new();
    let ada = o.teammate("Ada");
    let run = o.start(&ada, &question(&[]));
    o.now.set(o.now.get() + 3 * HOUR);
    o.ring();
    let after = o.run(&run);
    assert_eq!(after["run"]["state"], "failed");
    assert!(after["steps"][0]["output"]["answer"].is_null());
    let d = &o.decisions(&ada, &format!("run:{run}"))[0];
    assert_ne!(d["state"], "open");
    assert!(o.try_as(&ada, "decisions.answer", json!({ "decision": d["id"], "option": 0 })).is_err());
}

#[test]
fn a_stopped_run_withdraws_its_question() {
    let o = Org::new();
    let ada = o.teammate("Ada");
    let run = o.start(&ada, &question(&[]));
    let d = id(&o.decisions(&ada, &format!("run:{run}"))[0]);
    o.ask(&o.owner, "runs.cancel", json!({ "run": run }));
    assert_eq!(o.ask(&ada, "decisions.get", json!({ "decision": d }))["decision"]["state"], "withdrawn");
    let why = o.try_as(&ada, "decisions.answer", json!({ "decision": d, "option": 0 })).unwrap_err();
    assert!(why.contains("withdrawn"), "{why}");
    assert_eq!(o.run(&run)["run"]["state"], "cancelled");
}

#[test]
fn a_question_that_cannot_be_asked_fails_with_the_reason() {
    let o = Org::new();
    let ada = o.teammate("Ada");
    let guest = json!({ "name": "Eve", "kind": "person", "role": "guest" });
    let eve = id(&o.ask(&o.owner, "access.add_member", guest));
    let run = o.start(&ada, &question(&[&eve]));
    let after = o.run(&run);
    assert_eq!(after["run"]["state"], "failed", "{after}");
    assert!(after["steps"][0]["note"].as_str().unwrap().contains("Eve cannot read"), "{after}");
    assert!(o.decisions(&ada, &format!("run:{run}")).is_empty());
}

/// Also while the run goes on for a moment to clean up.
#[test]
fn a_question_is_withdrawn_as_soon_as_its_step_has_ended() {
    let o = Org::new();
    let ada = o.teammate("Ada");
    let clean = json!({ "id": "clean", "cleanup": true, "wait": { "minutes": 5 } });
    let run = o.start_steps(&ada, &json!([{ "id": "ship", "ask": question(&[]) }, clean]));
    let d = id(&o.decisions(&ada, &format!("run:{run}"))[0]);
    o.ask(&o.owner, "runs.cancel", json!({ "run": run }));
    assert_eq!(o.run(&run)["run"]["state"], "cancelling");
    assert_eq!(o.ask(&ada, "decisions.get", json!({ "decision": d }))["decision"]["state"], "withdrawn");
}

/// A run in a message shows how it is doing, only to those who can see it.
#[test]
fn a_run_is_shown_where_it_is_talked_about() {
    let o = Org::new();
    let (ada, out) = (o.teammate("Ada"), o.person("Out"));
    let run = o.start(&ada, &question(&[]));
    let card = |who: &str| o.ask(who, "chat.previews", json!({ "objects": [format!("run:{run}")] }));
    assert!(card(&ada).to_string().contains("Waiting"), "{}", card(&ada));
    let public = card(&out);
    assert_eq!(public.to_string().contains("Release"), o.try_as(&out, "runs.get", json!({ "run": run })).is_ok());
}

/// Trying a workflow shows what it would ask, and disturbs nobody.
#[test]
fn a_test_of_a_workflow_asks_nobody() {
    let o = Org::new();
    let ada = o.teammate("Ada");
    let first = o.start(&ada, &question(&[&ada]));
    let before = o.alerts(&ada);
    let workflow = o.run(&first)["run"]["workflow"].clone();
    let run = id(&o.ask(&ada, "workflows.try", json!({ "workflow": workflow })));
    o.ring();
    let after = o.run(&run);
    assert_eq!(after["run"]["state"], "succeeded", "{after}");
    assert!(after["steps"][0]["would"]["what"].to_string().contains("Ship"), "{after}");
    // The test goes on as if somebody had answered, so that it shows what comes after.
    let options = after["steps"][0]["would"]["what"]["ask"].clone();
    let answer = options["recommend"].as_str().or(options["options"][0].as_str()).unwrap();
    assert_eq!(after["steps"][0]["output"]["answer"], answer, "{after}");
    assert!(o.decisions(&ada, &format!("run:{run}")).is_empty());
    assert_eq!(o.alerts(&ada), before);
}

/// CHAT-6 for runs.
#[test]
fn the_discussion_of_a_run_is_followed_in_a_channel() {
    let o = Org::new();
    let (ada, ben) = (o.teammate("Ada"), o.teammate("Ben"));
    let guest = json!({ "name": "Gus", "kind": "person", "role": "guest" });
    let gus = id(&o.ask(&o.owner, "access.add_member", guest));
    let about = format!("run:{}", o.start(&ada, &question(&[&ben])));
    let channel = id(&o.ask(&ada, "chat.create_channel", json!({ "name": "releases", "members": [ben, gus] })));
    let shown = id(&o.ask(&ada, "chat.show_discussion", json!({ "channel": channel, "object": about })));
    let thread = format!("thread:{shown}");
    o.ask(&ada, "chat.post", json!({ "conversation": about, "text": "From its page" }));
    o.ask(&ben, "chat.post", json!({ "conversation": thread, "text": "From the channel" }));
    // Both places have the question that the run asked, and both comments.
    let read = |at: &str| {
        let all = o.ask(&ben, "chat.read", json!({ "conversation": at }))["messages"].clone();
        all.as_array().unwrap().iter().map(|m| (id(m), m["text"].clone())).collect::<Vec<_>>()
    };
    assert_eq!(read(&about), read(&thread));
    assert_eq!(read(&about).len(), 3);
    assert_eq!((&read(&about)[1].1, &read(&about)[2].1), (&json!("From its page"), &json!("From the channel")));
    // A guest of the channel learns only that there is something private.
    let seen = o.ask(&gus, "chat.read", json!({ "conversation": format!("channel:{channel}") }));
    assert_eq!(seen["messages"][0]["private"], true);
    assert!(!seen.to_string().contains(&about), "{seen}");
    for at in [&about, &thread] {
        assert!(o.try_as(&gus, "chat.read", json!({ "conversation": at })).is_err());
    }
}

/// CHAT-14.
#[test]
fn what_a_workflow_posts_says_so_and_is_muted_without_muting_people() {
    let o = Org::new();
    let (ada, ben) = (o.teammate("Ada"), o.teammate("Ben"));
    let channel = id(&o.ask(&ada, "chat.create_channel", json!({ "name": "releases", "members": [ben, o.owner] })));
    let at = format!("channel:{channel}");
    let tell =
        json!([{ "id": "tell", "act": { "op": "chat.post", "input": { "conversation": at, "text": "Built" } } }]);
    let may = json!({ "write": [at] });
    let line = || {
        let all = o.ask(&ben, "chat.overview", json!({}));
        all["channels"].as_array().unwrap().iter().find(|c| c["channel"]["id"] == json!(channel)).unwrap()["unread"]
            .clone()
    };
    let run = o.start_with(&ada, &tell, &may);
    o.work();
    assert_eq!(o.run(&run)["run"]["state"], "succeeded", "{}", o.run(&run));
    o.ask(&ada, "chat.post", json!({ "conversation": at, "text": "Thanks" }));
    // Everyone can tell the workflow from a person, also when it works in that person's name.
    let read = o.ask(&ben, "chat.read", json!({ "conversation": at }));
    let marks: Vec<Value> = read["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!([m["text"], m["automatic"], m["workflow"], m["run"]]))
        .collect();
    assert_eq!(marks, [json!(["Built", true, true, run]), json!(["Thanks", false, null, null])]);
    assert_eq!(line(), 2);

    // Without automation, only what people write counts.
    o.ask(&ben, "chat.mark_read", json!({ "conversation": at }));
    o.ask(&ben, "chat.mute_channel", json!({ "channel": channel, "muted": false, "bots_muted": true }));
    o.start_with(&ada, &tell, &may);
    o.work();
    assert_eq!(line(), 0);
    o.ask(&ada, "chat.post", json!({ "conversation": at, "text": "Lunch?" }));
    assert_eq!(line(), 1);
    // Whoever did not ask for that still hears of both.
    o.ask(&ben, "chat.mark_read", json!({ "conversation": at }));
    o.ask(&ben, "chat.mute_channel", json!({ "channel": channel, "muted": false, "bots_muted": false }));
    o.start_with(&ada, &tell, &may);
    o.work();
    assert_eq!(line(), 1);
}
