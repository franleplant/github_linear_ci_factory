//! FAC-7: a person takes over the machine of an agent at work, and hands it back. The machine is played
//! by these tests. The real one runs in `crates/runner/tests/steps.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::Minds;
use files::store::Files;
use kernel::log::sha256_hex;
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
    boss: Actor,
    machine: Value,
    now: Cell<u64>,
}
impl Drop for Org {
    fn drop(&mut self) {
        world::conforms_after_all(&self.engine, "r");
    }
}
impl Org {
    fn new() -> Self {
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let engine = engine.with(Vault::new(vec![[7; 32]]).unwrap()).with(Minds::new(script.clone()));
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let mut o = Org { engine, script, boss, machine: Value::Null, now: Cell::new(10_000) };
        let machine = json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") });
        o.machine = o.ok("machines.add", machine)["id"].clone();
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "sees": true });
        o.ok(
            "providers.connect",
            json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] }),
        );
        let text = "name = 'Helper'\ninstructions = 'Help.'\nhands = ['run', 'browse']\ntools = ['tickets.*']\nmay = { write = ['team:core'] }";
        o.ok("agents.save", json!({ "text": text }));
        o
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        world::ask(&self.engine, "r", who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.ask(&self.boss, op, input).unwrap_or_else(|e| panic!("{op}: {} {}", e.message, e.detail))
    }
    fn person(&self, name: &str, level: &str) -> Actor {
        let id =
            self.ok("access.add_member", json!({ "name": name, "kind": "person", "role": "member" }))["id"].clone();
        self.ok("access.give", json!({ "place": "team:core", "to": { "member": id }, "level": level }));
        Actor { in_person: true, ..Actor::member(id.as_str().unwrap(), "web") }
    }
    fn settle(&self) {
        let (e, now) = (&self.engine, self.now.get());
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, now).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", now).unwrap())
        {}
    }
    fn on_machine(&self, op: &str, mut input: Value) -> Result<Value, Refusal> {
        input["machine"] = self.machine.clone();
        input["key"] = "key".into();
        self.ask(&Actor::nobody("api"), op, input)
    }
    fn errand(&self, a: &Value) -> Value {
        self.on_machine("machines.errand", json!({ "attempt": a })).unwrap()
    }
    fn done(&self, a: &Value, errand: &Value) {
        let done = json!({ "attempt": a, "number": errand["errand"]["number"], "text": "Done.", "failed": false });
        assert_eq!(self.on_machine("machines.errand_done", done).unwrap()["counted"], true);
        self.settle();
    }
    /// Starts a workflow with this agent, whose machine has its first command. Answers with the run and the
    /// attempt.
    fn begin(&self, who: &Actor, more: &str) -> (Value, Value) {
        let text = format!(
            "name = 'Look'\n[[on]]\nby_hand = true\n[may]\nwrite = ['team:core']\n{more}\n[steps.agent]\nagent = 'Helper'\ntask = 'Look.'\n"
        );
        let w = self.ok("workflows.save", json!({ "place": "team:core", "text": text, "on": true }))["id"].clone();
        let run =
            self.ask(who, "workflows.start", json!({ "workflow": w })).map_err(|e| e.message).unwrap()["id"].clone();
        self.settle();
        let work = self.on_machine("machines.take", json!({ "doing": [] })).unwrap()["work"].clone();
        (run, work["attempt"].clone())
    }
    fn titles(&self) -> usize {
        self.ok("tickets.list", json!({ "team": "core" }))["items"].as_array().unwrap().len()
    }
}
const STEP: &str = "[[steps]]\nid = 'look'";
fn run(command: &str) -> (&'static str, Value) {
    ("run", json!({ "command": command }))
}
fn finish() -> (&'static str, Value) {
    ("finish", json!({ "outcome": "done", "summary": "Looked." }))
}

/// Somebody is at the machine: the agent gets and does nothing, not even away from the machine. When it is
/// handed back, it does each thing it wanted once, and knows that someone was there.
#[test]
fn an_agent_waits_while_a_person_has_its_machine_and_then_goes_on() {
    let o = Org::new();
    let create = ("use", json!({ "operation": "tickets.create", "input": { "team": "core", "title": "Found" } }));
    o.script.says(vec![vec![run("one"), create, run("two")], vec![finish()]]);
    let (r, a) = o.begin(&o.boss, STEP);
    let which = json!({ "run": r, "at": 0 });
    let first = o.errand(&a);
    assert_eq!(first["errand"]["what"]["run"]["command"], "one");

    let door = o.ok("agents.take_machine", which.clone());
    assert_eq!((&door["state"], &door["kind"], &door["run"]), (&json!("starting"), &json!("terminal"), &r));
    // Whoever comes later goes to the same one.
    assert_eq!(o.ok("agents.take_machine", which.clone())["id"], door["id"]);
    let now = o.errand(&a);
    assert_eq!((&now["taken"], &now["errand"]), (&json!(true), &json!(null)));
    // Its machine lets them in, and nobody else's could.
    assert_eq!(o.on_machine("machines.line", json!({ "attempt": a })).unwrap()["id"], door["id"]);
    o.on_machine("machines.ready", json!({ "attempt": a })).unwrap();
    let there = json!({ "preview": door["id"] });
    assert_eq!(o.ok("previews.enter", there.clone())["state"], "open");
    // The command that ran already may end. Nothing comes after it.
    o.done(&a, &first);
    assert_eq!((o.titles(), &o.errand(&a)["errand"]), (0, &json!(null)));
    let work = o.ok("agents.work", which.clone())["work"].clone();
    assert_eq!((&work["now"], &work["taken"]["terminal"]), (&json!("Waiting for its machine"), &door["id"]));

    o.ok("agents.hand_back", which.clone());
    o.settle();
    assert_eq!(o.titles(), 1, "what it wanted is done once");
    let closed = o.ok("previews.get", there.clone());
    assert_eq!(closed["state"], "closed");
    assert!(closed["note"].as_str().unwrap().starts_with("Handed back by"), "{closed}");
    assert!(o.ask(&o.boss, "previews.enter", there.clone()).is_err());
    assert!(o.ask(&o.boss, "previews.start_again", there).is_err());
    let second = o.errand(&a);
    assert_eq!((&second["taken"], &second["errand"]["what"]["run"]["command"]), (&json!(false), &json!("two")));
    o.done(&a, &second);
    assert_eq!(o.ok("runs.get", json!({ "run": r }))["run"]["state"], "succeeded");
    let heard = format!("{:?}", o.script.heard.lock().unwrap().last().unwrap().turns);
    assert!(heard.contains("worked on your machine and handed it back"), "{heard}");
    assert!(o.ask(&o.boss, "agents.take_machine", which).is_err(), "it is over");
}

/// Nobody stays at a machine for longer than they asked for, or after the run is stopped.
#[test]
fn a_machine_that_was_taken_over_comes_back_by_itself() {
    let o = Org::new();
    o.script.says(vec![vec![run("one")], vec![finish()]]);
    let (r, a) = o.begin(&o.boss, STEP);
    let which = json!({ "run": r, "at": 0, "minutes": 1 });
    let state = |d: &Value| o.ok("previews.get", json!({ "preview": d["id"] }))["state"].clone();
    let door = o.ok("agents.take_machine", which.clone());
    o.on_machine("machines.ready", json!({ "attempt": a })).unwrap();
    o.now.set(o.now.get() + 50_000);
    assert_eq!(o.on_machine("machines.renew", json!({ "attempt": a })).unwrap()["go_on"], true);
    o.settle();
    assert_eq!(state(&door), "open");
    o.now.set(o.now.get() + 11_000);
    o.settle();
    assert_eq!((state(&door), &o.errand(&a)["taken"]), (json!("closed"), &json!(false)));

    let door = o.ok("agents.take_machine", which);
    o.ok("runs.pause", json!({ "run": r }));
    o.settle();
    assert_eq!(state(&door), "closed");
    assert!(o.on_machine("machines.line", json!({ "attempt": a })).is_err());
}

/// Only those who may steer it, in person.
#[test]
fn only_a_person_who_may_steer_an_agent_takes_its_machine() {
    let o = Org::new();
    let (ada, ben) = (o.person("Ada", "write"), o.person("Ben", "write"));
    o.script.says(vec![vec![run("one")], vec![run("one")]]);
    let (r, _) = o.begin(&ada, STEP);
    let which = json!({ "run": r, "at": 0 });
    assert!(o.ask(&ben, "agents.take_machine", which.clone()).is_err(), "neither started it nor answers for it");
    assert!(o.ask(&Actor { in_person: false, ..ada.clone() }, "agents.take_machine", which.clone()).is_err());
    let door = o.ask(&ada, "agents.take_machine", which.clone()).map_err(|e| e.message).unwrap();
    let there = json!({ "preview": door["id"] });
    assert!(o.ask(&ben, "previews.close", there.clone()).is_err());
    o.ask(&ada, "previews.close", there).map_err(|e| e.message).unwrap();
    o.ok("runs.cancel", json!({ "run": r }));
    o.settle();

    // Whoever is there finds no secrets, because an agent's step cannot be given any.
    let step = "name = 'Look'\n[[on]]\nby_hand = true\n[may]\nsecrets = ['TOKEN']\n[[steps]]\nid = 'look'\nsecrets = ['TOKEN']\n[steps.agent]\nagent = 'Helper'\ntask = 'Look.'\n";
    let refused =
        o.ask(&o.boss, "workflows.save", json!({ "place": "team:core", "text": step, "on": true })).unwrap_err();
    assert!(refused.message.contains("Only commands and calls can use secrets."), "{}", refused.message);
}

/// FAC-3 and FAC-6: what an agent asks of its browser reaches its machine as it asked, and whoever follows it
/// finds the last page it saw, also when the picture after it failed.
#[test]
fn the_last_page_that_an_agent_saw_can_be_followed() {
    let o = Org::new();
    let steps = json!([{ "do": "go", "on": "localhost:3000" }, { "do": "type", "on": "Name", "text": "Ada" }]);
    o.script.says(vec![
        vec![("browse", json!({ "steps": steps, "save": "after.jpg" }))],
        vec![("browse", json!({ "steps": [{ "do": "jump" }] })), ("browse", json!({ "steps": [] }))],
        vec![run("three")],
    ]);
    let (r, a) = o.begin(&o.boss, STEP);
    let which = json!({ "run": r, "at": 0 });
    let screen = || o.ok("agents.work", which.clone())["work"]["screen"].clone();
    let first = o.errand(&a);
    let what = &first["errand"]["what"]["browse"];
    assert_eq!((&what["steps"][1]["text"], &what["save"]), (&json!("Ada"), &json!("after.jpg")));
    assert_eq!(screen(), Value::Null);
    let done = json!({ "attempt": a, "number": first["errand"]["number"], "text": "Shop\nhttp://localhost:3000/", "failed": false,
        "picture": { "media": "image/jpeg", "data": "/9j/2Q==" } });
    o.on_machine("machines.errand_done", done).unwrap();
    o.settle();
    let line = screen();
    // A step that no browser knows never reaches the machine. The next look fails and shows nothing.
    let second = o.errand(&a);
    assert_eq!(second["errand"]["what"]["browse"]["steps"], json!([]));
    o.done(&a, &second);
    assert_eq!(screen(), line);
    let all = o.ok("agents.transcript", which.clone())["items"].clone();
    let seen = all.as_array().unwrap().iter().find(|e| e["number"] == line).unwrap();
    assert_eq!(seen["part"]["results"][0]["picture"]["media"], "image/jpeg", "{seen}");
    assert!(all.to_string().contains("These are no steps"), "{all}");
}

/// LIFE-4, FAC-17: while its run is paused, the machine of an agent holds still for up to two hours. Nothing is asked
/// or done meanwhile, and then the agent goes on there, with what it was told in between. An emergency stop, or a
/// machine that cannot hold still, ends it at once.
#[test]
fn a_paused_agent_goes_on_where_it_was_unless_everything_had_to_stop() {
    let o = Org::new();
    let create = ("use", json!({ "operation": "tickets.create", "input": { "team": "core", "title": "Found" } }));
    o.script.says(vec![vec![run("one"), create, run("two")], vec![run("three")]]);
    let text = format!(
        "name = 'Look'\n[[on]]\nby_hand = true\n[may]\nwrite = ['team:core']\n{STEP}\n[steps.agent]\nagent = 'Helper'\ntask = 'Look.'\n"
    );
    let w = o.ok("workflows.save", json!({ "place": "team:core", "text": text, "on": true }))["id"].clone();
    let start = || o.ok("workflows.start", json!({ "workflow": w }))["id"].clone();
    let take = |stills: bool| {
        o.settle();
        o.on_machine(
            "machines.take",
            json!({ "stills": stills, "token_hash": sha256_hex(o.now.get().to_string().as_bytes()) }),
        )
        .unwrap()["work"]["attempt"]
            .clone()
    };
    let renews = |a: &Value| o.on_machine("machines.renew", json!({ "attempt": a })).unwrap()["go_on"].clone();
    let pass = |minutes: u64, a: &Value| {
        (0..2 * minutes).all(|_| {
            o.now.set(o.now.get() + 30_000);
            o.settle();
            renews(a) == true
        })
    };
    let get = |r: &Value| o.ok("runs.get", json!({ "run": r }))["run"].clone();

    let r = start();
    let key = o.now.get().to_string();
    let a = take(true);
    let first = o.errand(&a);
    assert!(o.engine.sign_in("r", &key, "api", o.now.get()).is_ok());
    let p = o.ok("runs.pause", json!({ "run": r }));
    assert!(p["pause"]["machine_until"].as_u64().unwrap() > o.now.get(), "{p}");
    o.settle();
    let now = o.errand(&a);
    assert_eq!((&now["still"], &now["errand"]), (&json!(true), &json!(null)));
    let refused = o.engine.sign_in("r", &key, "api", o.now.get()).unwrap_err();
    assert!(format!("{refused:?}").contains("a run that is paused"), "{refused:?}");
    // What it was at may have ended just before. Nothing comes after it.
    o.done(&a, &first);
    assert!(pass(100, &a), "the machine was taken away");
    assert_eq!((o.titles(), o.script.heard.lock().unwrap().len()), (0, 1));
    o.ok("agents.tell", json!({ "run": r, "at": 0, "item": 0, "text": "Look twice." }));

    o.ok("runs.resume", json!({ "run": r }));
    o.settle();
    assert_eq!((o.titles(), &get(&r)["state"]), (1, &json!("running")));
    assert!(o.engine.sign_in("r", &key, "api", o.now.get()).is_ok());
    let second = o.errand(&a);
    assert_eq!((&second["still"], &second["errand"]["what"]["run"]["command"]), (&json!(false), &json!("two")));
    o.done(&a, &second);
    let heard = format!("{:?}", o.script.heard.lock().unwrap().last().unwrap().turns);
    assert!(heard.contains("paused for 100 minutes") && heard.contains("Look twice."), "{heard}");
    assert!(!heard.contains("is gone"), "{heard}");
    // Its hour did not go on either.
    assert!(pass(50, &a), "the pause counted for its time");

    // Whoever is at its machine gives it back then, and nobody gets in as long as it holds still.
    let which = json!({ "run": r, "at": 0, "minutes": 30 });
    let door = o.ok("agents.take_machine", which.clone());
    o.on_machine("machines.ready", json!({ "attempt": a })).unwrap();
    o.ok("runs.pause", json!({ "run": r }));
    o.settle();
    let closed = o.ok("previews.get", json!({ "preview": door["id"] }));
    assert!(closed["state"] == "closed" && closed["note"].as_str().unwrap().contains("holds still"), "{closed}");
    let refused = o.ask(&o.boss, "agents.take_machine", which).unwrap_err();
    assert!(refused.message.contains("The run is paused"), "{}", refused.message);
    let work = o.ok("agents.work", json!({ "run": r, "at": 0 }))["work"].clone();
    assert_eq!((&work["still"], &work["now"], &work["has_machine"]), (&json!(true), &json!("Paused"), &json!(false)));
    o.ok("runs.resume", json!({ "run": r }));
    o.settle();
    assert_eq!(o.errand(&a)["errand"]["what"]["run"]["command"], "three");

    // Longer than that, the machine is free for others, and the run says so.
    o.ok("runs.pause", json!({ "run": r }));
    assert!(!pass(121, &a), "it was kept for ever");
    let p = get(&r);
    assert!(p["state"] == "paused" && p["pause"]["machine_until"].as_u64().unwrap() <= o.now.get(), "{p}");
    o.script.says(vec![vec![run("four")], vec![run("five")]]);
    o.ok("runs.resume", json!({ "run": r }));
    let b = take(true);
    assert_eq!(b["attempt"], 2);

    // An emergency stop takes it away also if it held still already.
    o.ok("runs.pause", json!({ "run": r }));
    assert_eq!(renews(&b), true);
    o.ok("agents.stop_all", json!({ "place": "team:core" }));
    assert!(o.on_machine("machines.errand", json!({ "attempt": b })).is_err());
    assert_eq!(renews(&b), false);
    o.ok("agents.lift_stop", json!({ "place": "team:core", "resume": true }));
    o.ok("runs.resume", json!({ "run": r }));
    let c = take(false);
    // This one cannot hold still, so it is not kept.
    let p = o.ok("runs.pause", json!({ "run": r }));
    assert_eq!((renews(&c), &p["pause"]["machine_until"]), (json!(false), &json!(o.now.get())));
    o.ok("runs.cancel", json!({ "run": r }));
    o.settle();
}
