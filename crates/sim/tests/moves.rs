//! FAC-38: work with an agent moves from someone's machine to here, and back.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::Minds;
use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::script::Script;
use sim::world;
use std::sync::Arc;
use workflows::vault::Vault;

const NOW: u64 = 10_000;

struct Org {
    engine: Engine,
    script: Arc<Script>,
    boss: Actor,
    ana: Actor,
    ben: Actor,
    helper: Value,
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
        let nobody = Actor::nobody("api");
        let mut o = Org { engine, script, boss, ana: nobody.clone(), ben: nobody, helper: Value::Null };
        let model = json!({ "name": "big", "context": 100_000, "output": 4000 });
        o.ok(&o.boss, "providers.connect", json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] }));
        let text = "name = 'Helper'\ninstructions = 'Help.'\ntools = ['tickets.*']\nmay = { write = ['team:core'] }";
        o.helper = o.ok(&o.boss, "agents.save", json!({ "text": text }))["agent"]["id"].clone();
        let to = json!({ "place": "team:core", "to": { "member": o.helper }, "level": "write" });
        o.ok(&o.boss, "access.give", to);
        o.ana = o.person("Ana");
        o.ben = o.person("Ben");
        o
    }
    fn person(&self, name: &str) -> Actor {
        let id = self.ok(&self.boss, "access.add_member", json!({ "name": name, "kind": "person", "role": "member" }))
            ["id"]
            .clone();
        self.ok(&self.boss, "access.give", json!({ "place": "team:core", "to": { "member": id }, "level": "write" }));
        Actor { in_person: true, ..Actor::member(id.as_str().unwrap(), "web") }
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, String> {
        world::ask(&self.engine, "r", who, op, input, None, NOW).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => format!("{} {}", r.message, r.detail),
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.ask(who, op, input).unwrap_or_else(|e| panic!("{op}: {e}"))
    }
    fn settle(&self) {
        let e = &self.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, NOW).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", NOW).unwrap())
        {}
    }
    /// A ticket that is ready, held by whoever is given.
    fn ticket(&self, title: &str, holder: Option<&Actor>) -> Value {
        let id = self.ok(&self.boss, "tickets.create", json!({ "team": "core", "title": title }))["id"].clone();
        if let Some(who) = holder {
            self.ok(who, "tickets.claim", json!({ "ticket": id }));
        }
        id
    }
    fn holder(&self, ticket: &Value) -> Value {
        let t = self.ok(&self.boss, "tickets.get", json!({ "ticket": ticket }));
        t["ticket"]["hold"]["holder"].clone()
    }
}
fn token() -> String {
    format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8")
}
fn work(ticket: &Value) -> Value {
    let said = |by: &str, text: String| json!({ "by": by, "text": text });
    json!({
        "agent": "Helper", "place": "team:core",
        "work": {
            "next": "Finish the second half.",
            "conversation": [said("person", "Sort the list.".into()), said("tool", format!("TOKEN={}", token())), said("agent", "Half of it is sorted.".into())],
            "plan": [{ "text": "Sort the first half", "done": true }, { "text": "Sort the rest" }],
            "ticket": ticket,
        },
    })
}

#[test]
fn work_goes_on_here_only_after_its_person_read_it_and_takes_the_hold_along() {
    let o = Org::new();
    let t = o.ticket("Sort it", Some(&o.ana));
    // Her client sends it. That is a program, and starts nothing.
    let client = Actor { in_person: false, ..o.ana.clone() };
    let m = o.ok(&client, "moves.send", work(&t));
    o.settle();
    assert_eq!((&m["state"], &m["run"], &m["left"]["credentials"]), (&json!("waits"), &Value::Null, &json!(1)));
    assert!(!m.to_string().contains(&token()), "{m}");
    assert_eq!(o.holder(&t), json!(o.ana.member));
    let needs = o.ok(&o.ana, "home.show", json!({}))["needs"].to_string();
    assert!(needs.contains("go on with your work"), "{needs}");

    let yes = json!({ "move": m["id"], "digest": m["digest"] });
    // Neither the client, nor someone else, nor something other than what she read.
    o.ask(&client, "moves.accept", yes.clone()).unwrap_err();
    o.ask(&o.ben, "moves.accept", yes.clone()).unwrap_err();
    o.ask(&o.boss, "moves.get", json!({ "move": m["id"] })).unwrap_err();
    let other = json!({ "move": m["id"], "digest": "x" });
    assert!(o.ask(&o.ana, "moves.accept", other).unwrap_err().contains("not what you were shown"));

    o.script.says(vec![vec![("finish", json!({ "outcome": "done", "summary": "Sorted.", "produced": [] }))]]);
    let done = o.ok(&o.ana, "moves.accept", yes.clone());
    // In the same moment, so there are never two.
    assert_eq!(o.holder(&t), o.helper);
    assert!(o.ask(&o.ana, "moves.accept", yes).unwrap_err().contains("already"));
    o.settle();
    let r = o.ok(&o.ana, "runs.get", json!({ "run": done["run"] }));
    assert_eq!(r["run"]["state"], "succeeded", "{r}");
    let heard = o.script.heard.lock().unwrap();
    let agents::talk::Turn::Told(told) = &heard[0].turns[0] else { panic!("no task") };
    assert!(told.contains("Finish the second half.") && told.contains("Half of it is sorted."), "{told}");
    assert!(told.contains("did not record it") && told.contains("- [x] Sort the first half"), "{told}");
}

#[test]
fn work_with_a_ticket_that_someone_else_holds_does_not_move() {
    let o = Org::new();
    let t = o.ticket("Sort it", None);
    let m = o.ok(&o.ana, "moves.send", work(&t));
    // Ben took it meanwhile.
    o.ok(&o.ben, "tickets.claim", json!({ "ticket": t }));
    let yes = json!({ "move": m["id"], "digest": m["digest"] });
    assert!(o.ask(&o.ana, "moves.accept", yes).unwrap_err().contains("Someone else holds"));
    assert_eq!(o.holder(&t), json!(o.ben.member));
    o.ok(&o.ana, "moves.decline", json!({ "move": m["id"] }));
    // Nor where the person could not work, or on a branch that is not here.
    let mut there = work(&Value::Null);
    there["place"] = json!("team:nowhere");
    o.ask(&o.ana, "moves.send", there).unwrap_err();
    let mut code = work(&Value::Null);
    code["work"]["changes"] = json!([{ "repo": "gone", "branch": "b", "commit": "0" }]);
    o.ask(&o.ana, "moves.send", code).unwrap_err();
}

#[test]
fn someone_takes_the_work_of_an_agent_with_them_as_they_saw_it() {
    let o = Org::new();
    let t = o.ticket("Sort it", Some(&o.ana));
    let m = o.ok(&o.ana, "moves.send", work(&t));
    let steps = json!({ "milestones": [{ "text": "Sort the rest", "done": false }] });
    let post = json!({ "operation": "tickets.comment", "input": { "ticket": t, "text": "I am at it." } });
    o.script.says(vec![vec![("plan", steps), ("use", post)], vec![("say", json!("never said"))]]);
    let run = o.ok(&o.ana, "moves.accept", json!({ "move": m["id"], "digest": m["digest"] }))["run"].clone();
    let e = &o.engine;
    let step = || {
        let any = e.registry().timers.keys().any(|kind| e.ring("r", kind, NOW).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", NOW).unwrap());
        assert!(any, "nothing goes on");
    };
    // It begins, and is asked nothing yet.
    let look = json!({ "run": run });
    while o.ask(&o.ana, "moves.look", look.clone()).is_err() {
        step();
    }
    let before = o.ok(&o.ana, "moves.look", look.clone());
    o.ask(&o.ben, "moves.look", look).unwrap_err();
    // It goes on by one answer while she reads.
    while o.script.heard.lock().unwrap().is_empty() {
        step();
    }
    let take = |of: &Value| json!({ "run": run, "digest": of["digest"] });
    assert!(o.ask(&o.ana, "moves.take", take(&before)).unwrap_err().contains("Look at it again"));
    let now = o.ok(&o.ana, "moves.look", json!({ "run": run }));
    assert_eq!(now["work"]["ticket"], t, "{now}");
    let taken = o.ok(&o.ana, "moves.take", take(&now));
    assert_eq!(taken["work"], now["work"]);
    assert!(taken["work"]["conversation"].to_string().contains("Half of it is sorted."), "{taken}");
    assert_eq!(o.holder(&t), json!(o.ana.member));
    o.settle();
    assert_eq!(o.ok(&o.ana, "runs.get", json!({ "run": run }))["run"]["state"], "cancelled");
    assert_eq!(o.script.heard.lock().unwrap().len(), 1);
    o.ask(&o.ana, "moves.take", take(&now)).unwrap_err();
}
