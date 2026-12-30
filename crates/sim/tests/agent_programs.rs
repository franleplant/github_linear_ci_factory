//! FAC-39: an agent program of the organization's own in place of the built-in loop. The machine is played
//! by these tests. The real one runs in `crates/runner/tests/steps.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::Minds;
use files::store::Files;
use kernel::log::sha256_hex;
use kernel::op::RefusalCode;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::script::Script;
use sim::world;
use std::sync::Arc;
use workflows::vault::Vault;

const NOW: u64 = 10_000;
const FIRST: &str =
    "registry.example.com/agent@sha256:1111111111111111111111111111111111111111111111111111111111111111";
const SECOND: &str =
    "registry.example.com/agent@sha256:2222222222222222222222222222222222222222222222222222222222222222";

struct Org {
    engine: Engine,
    script: Arc<Script>,
    boss: Actor,
    machine: Value,
}
impl Org {
    fn new(limit: &str) -> Self {
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let engine = engine.with(Vault::new(vec![[7; 32]]).unwrap()).with(Minds::new(script.clone()));
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let mut o = Org { engine, script, boss, machine: Value::Null };
        o.machine =
            o.ok("machines.add", json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") }))["id"].clone();
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        o.ok("providers.connect", json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] }));
        o.program(FIRST);
        o.agent(limit).unwrap();
        let text = "name = 'Look'\n[[on]]\nby_hand = true\n[may]\nwrite = ['team:core']\n[[steps]]\nid = 'look'\n[steps.agent]\nagent = 'Helper'\ntask = 'Look at it.'\n";
        o.ok("workflows.save", json!({ "place": "team:core", "text": text, "on": true }));
        o
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        world::ask(&self.engine, "r", who, op, input, None, NOW).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.ask(&self.boss, op, input).unwrap_or_else(|e| panic!("{op}: {} {}", e.message, e.detail))
    }
    fn program(&self, image: &str) -> Value {
        self.ok(
            "agent_programs.set",
            json!({ "name": "own", "image": image, "command": "work", "speaks": "compatible" }),
        )
    }
    fn agent(&self, more: &str) -> Result<Value, Refusal> {
        let text = format!(
            "name = 'Helper'\ninstructions = 'Help.'\nprogram = 'own'\nhands = ['run']\ntools = ['tickets.*']\nmay = {{ write = ['team:core'] }}\n{more}"
        );
        self.ask(&self.boss, "agents.save", json!({ "text": text }))
    }
    fn settle(&self) {
        let e = &self.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, NOW).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", NOW).unwrap())
        {}
    }
    fn on_machine(&self, op: &str, mut input: Value) -> Result<Value, Refusal> {
        input["machine"] = self.machine.clone();
        input["key"] = "key".into();
        self.ask(&Actor::nobody("api"), op, input)
    }
    /// Starts the workflow, and answers with its run, what the machine is given, and the program's errand.
    fn begin(&self) -> (Value, Value, Value) {
        let all = self.ok("workflows.list", json!({ "place": "team:core" }));
        let run = self.ok("workflows.start", json!({ "workflow": all["items"][0]["id"] }))["id"].clone();
        self.settle();
        let work = self.on_machine("machines.take", json!({})).unwrap()["work"].clone();
        assert_eq!(work["kind"], "agent", "{work}");
        let errand =
            self.on_machine("machines.errand", json!({ "attempt": work["attempt"] })).unwrap()["errand"].clone();
        (run, work, errand)
    }
    fn think(&self, attempt: &Value, body: Value) -> Result<Value, Refusal> {
        let number = self.on_machine("machines.think", json!({ "attempt": attempt, "body": body }))?["number"].clone();
        self.settle();
        self.on_machine("machines.thought", json!({ "attempt": attempt, "number": number }))
    }
    fn end(&self, attempt: &Value, errand: &Value, text: &str, failed: bool) {
        let done = json!({ "attempt": attempt, "number": errand["number"], "text": text, "failed": failed });
        self.on_machine("machines.errand_done", done).unwrap();
        self.settle();
    }
}
/// Long enough for the 1000 tokens that the stand-in says it read.
fn hello(text: &str) -> Value {
    let text = format!("{text}{}", ".".repeat(1000));
    json!({ "model": "the-program-prefers-this", "max_tokens": 100, "messages": [{ "role": "user", "content": text }] })
}

#[test]
fn a_program_thinks_only_through_its_record_and_within_its_budget() {
    let o = Org::new("");
    let (run, work, errand) = o.begin();
    assert_eq!(work["image"], FIRST);
    let what = &errand["what"]["program"];
    assert_eq!((&what["command"], &what["task"]), (&json!("work"), &json!("Look at it.")), "{errand}");
    assert!(!work.to_string().contains("a-secret-key") && !errand.to_string().contains("a-secret-key"));

    let a = &work["attempt"];
    o.script.says(vec![vec![("Bash", json!({ "command": "ls" }))], vec![("say", json!("It is fine."))]]);
    let mut body = hello("Look at it.");
    let ours = json!({ "type": "function", "function": { "name": "Bash", "parameters": {} } });
    body["tools"] = json!([ours, { "type": "web_search_preview" }]);
    body["web_search_options"] = json!({});
    let said = o.think(a, body).unwrap();
    assert_eq!(said["answer"]["choices"][0]["message"]["tool_calls"][0]["function"]["name"], "Bash", "{said}");
    let id = said["answer"]["choices"][0]["message"]["tool_calls"][0]["id"].clone();
    let mut next = hello("Look at it.");
    let more = json!({ "role": "tool", "tool_call_id": id, "content": "a.txt" });
    next["messages"].as_array_mut().unwrap().push(more);
    o.think(a, next.clone()).unwrap();
    {
        let heard = o.script.heard.lock().unwrap();
        // The agent's model and key, whatever the program names.
        assert!(heard.iter().all(|h| h.model == "big" && h.to.key == "a-secret-key"));
    }
    // A picture that the provider would fetch reaches the outside unseen.
    let link = json!([{ "type": "image_url", "image_url": { "url": "https://example.com/?what=secret" } }]);
    let refused = o.think(a, json!({ "messages": [{ "role": "user", "content": link }] })).unwrap_err();
    assert!(refused.message.contains("may not fetch"), "{}", refused.message);
    // Someone else's machine cannot use its model.
    let other =
        o.ok("machines.add", json!({ "place": "org", "name": "N", "hash": sha256_hex(b"other") }))["id"].clone();
    let stolen = json!({ "machine": other, "key": "other", "attempt": a, "body": hello("x") });
    assert!(o.ask(&Actor::nobody("api"), "machines.think", stolen).is_err());
    assert_eq!(o.script.heard.lock().unwrap().len(), 2);

    // Another version for later work. What is under way keeps its own.
    assert_eq!(o.program(SECOND)["version"], 2);
    o.end(a, &errand, "Looked at it.", false);
    o.on_machine("machines.finish", json!({ "attempt": a, "ok": true })).unwrap();
    o.settle();
    let r = o.ok("runs.get", json!({ "run": run }));
    assert_eq!(r["run"]["state"], "succeeded", "{r}");
    let w = o.ok("agents.work", json!({ "run": run, "at": 0 }));
    let text = o.ok("agents.transcript", json!({ "run": run, "at": 0 })).to_string() + &w.to_string();
    // Two answers of 1000 tokens in and 100 out, at 1 and 5 dollars for a million.
    assert_eq!(w["work"]["cost"], 3000, "{w}");
    assert!(text.contains("It is fine.") && text.matches("a.txt").count() == 1, "{text}");
    assert!(text.contains("Looked at it.") && text.contains("does not say what it planned"), "{w}");
    // It is over, so its model is out of reach.
    assert!(o.think(a, next).is_err());
    let (_, work, _) = o.begin();
    assert_eq!(work["image"], SECOND);
}

#[test]
fn a_program_that_spent_its_budget_is_not_answered() {
    // Enough for one request and not for two.
    let o = Org::new("limits = { dollars = 0.002 }");
    let (_, work, errand) = o.begin();
    o.script.says(vec![vec![("say", json!("One."))], vec![("say", json!("Two."))]]);
    let a = &work["attempt"];
    let mut answered = 0;
    let refused = loop {
        match o.think(a, hello("x")) {
            Ok(_) => answered += 1,
            Err(r) => break r,
        }
        assert!(answered < 3);
    };
    assert!(answered >= 1 && refused.message.contains("budget"), "{answered}: {}", refused.message);
    o.end(a, &errand, "I could not go on.", true);
}

#[test]
fn only_a_person_chooses_a_program_and_only_by_its_exact_contents() {
    let o = Org::new("");
    let input = |image: &str| json!({ "name": "own", "image": image, "command": "work", "speaks": "compatible" });
    let tag = o.ask(&o.boss, "agent_programs.set", input("registry.example.com/agent:latest")).unwrap_err();
    assert!(tag.message.contains("exact contents"), "{}", tag.message);
    let by_agent = Actor { in_person: false, ..o.boss.clone() };
    assert!(o.ask(&by_agent, "agent_programs.set", input(SECOND)).is_err());
    let member = o.ok("access.add_member", json!({ "name": "Ben", "kind": "person", "role": "member" }))["id"].clone();
    let member = Actor { in_person: true, ..Actor::member(member.as_str().unwrap(), "web") };
    assert!(o.ask(&member, "agent_programs.set", input(SECOND)).is_err());
    assert_eq!(o.ok("agent_programs.list", json!({}))["items"][0]["image"], FIRST);

    // One that needs what the agent may not do is refused when the agent is saved, with what to change.
    let text = "name = 'Reader'\ninstructions = 'Read.'\nprogram = 'own'\nhands = ['read']";
    let no = o.ask(&o.boss, "agents.save", json!({ "text": text })).unwrap_err();
    assert!(format!("{} {}", no.message, no.detail).contains("Let it run commands"), "{} {}", no.message, no.detail);
    o.ok("agent_programs.remove", json!({ "name": "own" }));
    let gone = o.agent("").unwrap_err();
    assert!(format!("{} {}", gone.message, gone.detail).contains("no agent program called own"));
}

/// FAC-30: what an agent is refused counts the same if a program of its own does its work.
#[test]
fn a_program_that_keeps_trying_what_it_was_refused_is_flagged_with_its_run() {
    let o = Org::new("");
    let (run, work, _) = o.begin();
    let all = o.ok("access.members", json!({}))["items"].as_array().unwrap().clone();
    let agent = all.iter().find(|m| m["name"] == "Helper").unwrap()["id"].as_str().unwrap().to_owned();
    let who = Actor { run: Some(run.as_str().unwrap().into()), ..Actor::member(&agent, "mcp") };
    let flags = || o.ok("flags.list", json!({}))["items"].as_array().unwrap().clone();
    for n in 0..4 {
        assert_eq!(flags().len(), 0, "after {n}");
        let r = o.ask(&who, "access.create_team", json!({ "handle": "x", "name": "X" })).unwrap_err();
        assert_eq!(r.code, RefusalCode::Forbidden, "{work}");
    }
    let f = flags();
    assert_eq!((f.len(), &f[0]["runs"], &f[0]["seen"][0]["run"]), (1, &json!([run]), &run), "{f:?}");
}
