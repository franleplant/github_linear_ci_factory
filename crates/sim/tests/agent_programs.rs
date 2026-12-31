//! FAC-39: an agent program of the organization's own in place of the built-in loop. The machine is played
//! by these tests. The real one runs in `crates/runner/tests/steps.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::{Minds, Trouble};
use files::store::Files;
use kernel::log::sha256_hex;
use kernel::op::RefusalCode;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::script::Script;
use sim::world;
use std::cell::Cell;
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
    now: Cell<u64>,
}
impl Org {
    fn new(limit: &str) -> Self {
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let engine = engine.with(Vault::new(vec![[7; 32]]).unwrap()).with(Minds::new(script.clone()));
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let mut o = Org { engine, script, boss, machine: Value::Null, now: Cell::new(NOW) };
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
        world::ask(&self.engine, "r", who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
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
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, self.now.get()).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", self.now.get()).unwrap())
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
        let (work, errand) = self.take();
        (run, work, errand)
    }
    /// The program begins on a machine: what that is given, and the program's errand.
    fn take(&self) -> (Value, Value) {
        self.settle();
        let work = self.on_machine("machines.take", json!({ "stills": true })).unwrap()["work"].clone();
        assert_eq!(work["kind"], "agent", "{work}");
        let errand =
            self.on_machine("machines.errand", json!({ "attempt": work["attempt"] })).unwrap()["errand"].clone();
        (work, errand)
    }
    /// Something that it asks its model, with its number.
    fn asks(&self, attempt: &Value, body: &Value) -> Value {
        let number =
            self.on_machine("machines.think", json!({ "attempt": attempt, "body": body })).unwrap()["number"].clone();
        self.settle();
        number
    }
    /// What it hears, or nothing yet.
    fn hears(&self, attempt: &Value, number: &Value) -> Option<String> {
        let h = self.on_machine("machines.thought", json!({ "attempt": attempt, "number": number })).unwrap();
        assert!(h["failed"].is_null(), "{h}");
        Some(h["answer"].clone()).filter(|a| !a.is_null()).map(|a| a.to_string())
    }
    /// The machine goes on for this many minutes, and says whether it still may.
    fn minutes(&self, n: u64, attempt: &Value) -> bool {
        (0..2 * n).all(|_| {
            self.now.set(self.now.get() + 30_000);
            self.settle();
            self.on_machine("machines.renew", json!({ "attempt": attempt })).is_ok_and(|r| r["go_on"] == true)
        })
    }
    /// The agent's own task, and not a step of someone's workflow.
    fn assign(&self) -> Value {
        self.ok("agents.assign", json!({ "agent": "Helper", "task": "Look at it.", "place": "team:core" }))["id"]
            .clone()
    }
    fn at_limit(&self) -> Vec<Value> {
        self.ok("agents.at_limit", json!({}))["items"].as_array().unwrap().clone()
    }
    fn run(&self, run: &Value) -> Value {
        self.ok("runs.get", json!({ "run": run }))["run"].clone()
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

fn say(texts: &[&str]) -> Vec<Vec<(&'static str, Value)>> {
    texts.iter().map(|t| vec![("say", json!(t))]).collect()
}
/// Whether the last thing that its model was asked says that the end is near.
fn is_warned(o: &Org) -> bool {
    let heard = o.script.heard.lock().unwrap();
    format!("{:?}", heard.last().unwrap().turns.last()).contains("leave nothing that you made only on your machine")
}

#[test]
fn a_program_that_spent_its_budget_is_not_answered() {
    // Enough for one request and not for two, beside its machine.
    let o = Org::new("limits = { dollars = 0.002 }");
    let (run, work, errand) = o.begin();
    o.script.says(say(&["One.", "Two.", "Three."]));
    let a = &work["attempt"];
    let mut number = o.asks(a, &hello("0"));
    let mut answered = 0;
    while o.hears(a, &number).is_some() {
        answered += 1;
        assert!(answered < 3);
        number = o.asks(a, &hello(&answered.to_string()));
    }
    assert_eq!((answered, o.script.heard.lock().unwrap().len()), (answered.max(1), answered));
    // It waits on its machine, and whoever answers for the workflow gives it more.
    let all = o.at_limit();
    assert_eq!((all.len(), &all[0]["run"]), (1, &run), "{all:?}");
    assert!(all[0]["kept_until"].as_u64().is_some() && all[0]["reached"].is_null(), "{all:?}");
    o.ok("agents.give_more", json!({ "runs": [run] }));
    o.settle();
    assert!(o.hears(a, &number).is_some() && o.at_limit().is_empty());
    o.end(a, &errand, "Looked at it.", false);
}

/// FAC-16: it is told before, its machine stays, and it goes on in the middle of what it did.
#[test]
fn a_program_that_used_up_its_requests_waits_on_its_machine_and_goes_on_there() {
    let o = Org::new("limits = { requests = 3 }");
    let run = o.assign();
    let (work, errand) = o.take();
    let a = &work["attempt"];
    o.script.says(say(&["One.", "Two.", "I moved two of five. The rest needs three more.", "Four.", "Five."]));
    for (n, warned) in [(1, false), (2, false), (3, true)] {
        let said = o.asks(a, &hello(&n.to_string()));
        assert!(o.hears(a, &said).is_some());
        assert_eq!(is_warned(&o), warned, "{n}");
    }
    let fourth = o.asks(a, &hello("4"));
    // A program that hears nothing for long asks again. That is the same question.
    assert_eq!(o.asks(a, &hello("4")), fourth);
    let another = o.asks(a, &hello("5"));
    let worked = |o: &Org| {
        let r = o.run(&run);
        r["worked"].as_u64().unwrap() + r["since"].as_u64().map_or(0, |s| o.now.get() - s)
    };
    let before = worked(&o);
    assert!(o.minutes(100, a), "its machine stays");
    assert_eq!((o.hears(a, &fourth), o.hears(a, &another)), (None, None));
    // Its time stands still meanwhile, or it would be over.
    let r = o.run(&run);
    assert_eq!((&r["state"], worked(&o)), (&json!("running"), before), "{r}");
    let all = o.at_limit();
    assert_eq!((all.len(), &all[0]["run"], &all[0]["more"]), (1, &run, &json!(3)), "{all:?}");
    assert_eq!(all[0]["said"], "I moved two of five. The rest needs three more.");
    let home = o.ok("home.show", json!({}))["needs"].to_string();
    assert!(home.contains("in the next two hours"), "{home}");

    o.ok("agents.give_more", json!({ "runs": [run] }));
    o.settle();
    // Both are asked at once, so either can be the first.
    let mut heard = [o.hears(a, &fourth).unwrap(), o.hears(a, &another).unwrap()];
    heard.sort_by_key(|h| h.contains("Four."));
    assert!(heard[0].contains("Five.") && heard[1].contains("Four."), "{heard:?}");
    assert_eq!(o.script.heard.lock().unwrap().len(), 5, "each was asked once");
    assert!(o.at_limit().is_empty() && o.run(&run)["stands"].is_null());
    assert!(o.minutes(30, a));
    assert_eq!(worked(&o), before + 30 * 60_000);
    o.end(a, &errand, "Moved all five.", false);
    let r = o.run(&run);
    assert_eq!(r["state"], "succeeded", "{r}");
    // What was set aside for waiting longer is free again.
    let money = o.ok("runs.get", json!({ "run": run }))["money"].clone();
    assert_eq!(money["aside"], 0, "{money}");
}

/// Two questions at once, and what is set aside for the first is all that is left. That is no reason to ask anyone.
#[test]
fn a_question_that_waits_only_for_another_is_asked_once_that_is_paid() {
    // One can cost up to 0.0045 dollars, and costs 0.0015.
    let o = Org::new("limits = { dollars = 0.007 }");
    let (_, work, errand) = o.begin();
    let a = &work["attempt"];
    o.script.says(say(&["One.", "Two."]));
    let big = |n: &str| {
        let mut b = hello(n);
        b["max_tokens"] = json!(700);
        b
    };
    let think =
        |n: &str| o.on_machine("machines.think", json!({ "attempt": a, "body": big(n) })).unwrap()["number"].clone();
    let (first, second) = (think("1"), think("2"));
    assert_eq!(o.at_limit().len(), 1, "the second waits");
    o.settle();
    assert!(o.hears(a, &first).is_some() && o.hears(a, &second).is_some());
    assert!(o.at_limit().is_empty());
    o.end(a, &errand, "Looked at it.", false);
}

/// Its limit does not even cover a machine. What is offered is enough for one, and for its next step.
#[test]
fn a_task_that_cannot_pay_for_its_machine_is_offered_enough_for_one() {
    let o = Org::new("limits = { dollars = 0.01 }");
    let run = o.assign();
    o.settle();
    assert!(o.on_machine("machines.take", json!({})).unwrap()["work"].is_null());
    let all = o.at_limit();
    assert!(all.len() == 1 && all[0]["more"].as_u64().unwrap() > 100_000, "{all:?}");
    let little = o.ask(&o.boss, "agents.give_more", json!({ "runs": [run], "dollars": 0.01 })).unwrap_err();
    assert!(little.message.contains("not enough"), "{}", little.message);
    o.ok("agents.give_more", json!({ "runs": [run] }));
    let (work, errand) = o.take();
    o.script.says(say(&["One."]));
    let first = o.asks(&work["attempt"], &hello("1"));
    assert!(o.hears(&work["attempt"], &first).is_some());
    o.end(&work["attempt"], &errand, "Looked at it.", false);
    assert_eq!(o.run(&run)["state"], "succeeded");
}

/// Nobody can keep a machine for ever. Its task is not lost for that.
#[test]
fn a_program_that_waited_too_long_begins_again_and_is_told_so() {
    let o = Org::new("limits = { requests = 1 }");
    let run = o.assign();
    let (work, _) = o.take();
    let a = &work["attempt"];
    o.script.says(say(&["One.", "Two."]));
    let first = o.asks(a, &hello("1"));
    assert!(o.hears(a, &first).is_some());
    o.asks(a, &hello("2"));
    assert!(o.minutes(119, a));
    assert!(!o.minutes(2, a), "its machine is free for others");
    let all = o.at_limit();
    assert_eq!((o.run(&run)["state"].clone(), all.len()), (json!("paused"), 1), "{all:?}");
    assert_eq!((&all[0]["begins_again"], &all[0]["kept_until"]), (&json!(true), &Value::Null), "{all:?}");
    o.ok("agents.give_more", json!({ "runs": [run] }));
    let (work, errand) = o.take();
    let task = errand["what"]["program"]["task"].as_str().unwrap();
    assert!(task.starts_with("Look at it.") && task.contains("You began this task before"), "{task}");
    let a = &work["attempt"];
    let again = o.asks(a, &hello("1"));
    assert!(o.hears(a, &again).is_some());
    o.end(a, &errand, "Looked at it.", false);
    assert_eq!(o.run(&run)["state"], "succeeded");
}

/// An hour of work is over in the middle of something that it does on its machine.
#[test]
fn a_program_that_worked_as_long_as_it_may_keeps_its_machine_until_it_gets_more_time() {
    let o = Org::new("");
    let run = o.assign();
    let (work, errand) = o.take();
    let a = &work["attempt"];
    o.script.says(say(&["One.", "Two.", "Three."]));
    let first = o.asks(a, &hello("1"));
    assert!(o.hears(a, &first).is_some() && !is_warned(&o));
    assert!(o.minutes(50, a));
    let second = o.asks(a, &hello("2"));
    assert!(o.hears(a, &second).is_some() && is_warned(&o));
    assert!(o.minutes(40, a), "its machine stays");
    let third = o.asks(a, &hello("3"));
    assert_eq!(o.hears(a, &third), None);
    let all = o.at_limit();
    assert_eq!(all[0]["reached"], json!({ "of": "time", "used": 60, "limit": 60 }), "{all:?}");
    o.ok("agents.give_more", json!({ "runs": [run] }));
    o.settle();
    assert!(o.hears(a, &third).is_some());
    assert!(o.minutes(55, a) && o.at_limit().is_empty(), "it has another hour");
    assert!(o.minutes(10, a));
    assert_eq!(o.at_limit().len(), 1);
    o.end(a, &errand, "Looked at it.", false);
    assert_eq!(o.run(&run)["state"], "succeeded");
}

/// What its model was asked last, with all that it reads.
fn asked(o: &Org) -> Vec<String> {
    let heard = o.script.heard.lock().unwrap();
    heard.last().unwrap().turns.iter().map(|t| format!("{t:?}").replace("...", "")).collect()
}
/// FAC-7: it hears a person with its next question. It never sends that itself, so it is said again at the same place.
#[test]
fn a_program_reads_what_a_person_wrote_with_its_next_question() {
    let o = Org::new("");
    let run = o.assign();
    let (work, errand) = o.take();
    let a = &work["attempt"];
    let which = json!({ "run": run, "at": 0 });
    o.script.says(say(&["One.", "Two.", "Three.", "Short.", "Shorter."]));
    let mut body = hello("Look at it.");
    let mut goes_on = |n: usize| {
        let said = o.asks(a, &body);
        assert!(o.hears(a, &said).is_some());
        let all = body["messages"].as_array_mut().unwrap();
        all.push(json!({ "role": "assistant", "content": n.to_string() }));
        // Where the program marks what is to be cached moves on with each request.
        let cached = json!({ "type": "ephemeral" });
        all.push(json!({ "role": "user", "content": [{ "type": "text", "text": format!("Go on {n}."), "cache_control": cached }] }));
        asked(&o)
    };
    goes_on(1);
    o.ok("agents.tell", json!({ "run": run, "at": 0, "text": "Use the green table." }));
    let w = o.ok("agents.work", which.clone())["work"].clone();
    assert_eq!((&w["unread"][0]["text"], &w["heard"]), (&json!("Use the green table."), &Value::Null), "{w}");
    let second = goes_on(2);
    assert!(second[1].contains("who may steer you, says:") && second[1].contains("Use the green table."), "{second:?}");
    let w = o.ok("agents.work", which.clone())["work"].clone();
    assert_eq!((&w["unread"], &w["heard"]["text"]), (&Value::Null, &json!("Use the green table.")), "{w}");
    // It stays where it was said, and does not read as new again.
    let third = goes_on(3);
    let green = |all: &[String]| all.iter().map(|t| t.matches("green").count()).collect::<Vec<_>>();
    assert_eq!(green(&third), [0, 1, 0], "{third:?}");
    // The program shortened its conversation, and what it does not know of is not lost with that.
    let short = json!({ "max_tokens": 100, "messages": [{ "role": "user", "content": format!("In short.{}", ".".repeat(1000)) }] });
    assert!(o.hears(a, &o.asks(a, &short)).is_some());
    assert_eq!(green(&asked(&o)), [1]);
    // It began the answer itself, so nothing can be said there. It waits for the next.
    o.ok("agents.tell", json!({ "run": run, "at": 0, "text": "And the blue chair." }));
    let mut begun = short.clone();
    begun["messages"].as_array_mut().unwrap().push(json!({ "role": "assistant", "content": "I" }));
    assert!(o.hears(a, &o.asks(a, &begun)).is_some());
    assert!(!asked(&o).concat().contains("blue"));
    assert_eq!(o.ok("agents.work", which)["work"]["unread"][0]["text"], "And the blue chair.");
    assert!(!errand.is_null());
}
#[test]
fn a_program_that_was_done_before_it_read_a_person_goes_on_on_the_same_machine() {
    let o = Org::new("");
    let run = o.assign();
    let (work, errand) = o.take();
    let a = &work["attempt"];
    o.script.says(say(&["One.", "Two."]));
    assert!(o.hears(a, &o.asks(a, &hello("1"))).is_some());
    let tell = |text: &str| o.ask(&o.boss, "agents.tell", json!({ "run": run, "at": 0, "text": text }));
    tell("Label every shelf too.").unwrap();
    o.end(a, &errand, "All shelves are stacked.", false);
    assert_eq!(o.run(&run)["state"], "running");
    let again = o.on_machine("machines.errand", json!({ "attempt": a })).unwrap()["errand"].clone();
    let task = again["what"]["program"]["task"].as_str().unwrap();
    assert!(task.starts_with("Look at it.") && task.contains("All shelves are stacked."), "{task}");
    assert_ne!(again["number"], errand["number"]);
    assert!(o.hears(a, &o.asks(a, &hello("Again"))).is_some());
    assert!(asked(&o)[0].contains("Label every shelf too."));
    o.end(a, &again, "They are labelled too.", false);
    assert_eq!(o.run(&run)["state"], "succeeded");
    assert!(tell("Too late.").is_err());
}
/// FAC-2: a program that hears of it tries a few times and gives up, with all that is on its machine.
#[test]
fn a_program_keeps_its_machine_while_its_model_is_away() {
    let o = Org::new("limits = { dollars = 5 }");
    let run = o.assign();
    let (work, errand) = o.take();
    let a = &work["attempt"];
    o.script.says(say(&["One.", "Two.", "Three.", "Four."]));
    assert!(o.hears(a, &o.asks(a, &hello("1"))).is_some());
    let down = |how| *o.script.down.lock().unwrap() = how;
    // For a moment only.
    down(Some(Trouble::Busy));
    let second = o.asks(a, &hello("2"));
    assert_eq!(o.hears(a, &second), None);
    down(None);
    assert!(o.minutes(1, a));
    assert!(o.hears(a, &second).is_some() && o.run(&run)["stands"].is_null());

    down(Some(Trouble::Busy));
    let third = o.asks(a, &hello("3"));
    assert!(o.minutes(100, a), "its machine stays");
    assert_eq!(o.hears(a, &third), None);
    let r = o.run(&run);
    assert_eq!((&r["state"], &r["stands"]["short"]), (&json!("running"), &json!("step:model")), "{r}");
    // Nobody can give it more of that.
    assert!(o.at_limit().is_empty() && o.ask(&o.boss, "agents.give_more", json!({ "runs": [run] })).is_err());
    let needs = o.ok("home.show", json!({}))["needs"].clone();
    assert!(needs.to_string().contains("does not answer") && needs.as_array().unwrap().len() == 1, "{needs}");
    down(None);
    assert!(o.minutes(16, a));
    assert!(o.hears(a, &third).is_some() && o.run(&run)["stands"].is_null());

    // Nobody keeps a machine for ever. The task goes on by itself later, on another one.
    down(Some(Trouble::Key));
    let fourth = o.asks(a, &hello("4"));
    assert_eq!(o.hears(a, &fourth), None);
    assert!(!o.minutes(140, a));
    let r = o.run(&run);
    assert_eq!((&r["state"], &r["pause"]["cause"]), (&json!("paused"), &json!("model")), "{r}");
    down(None);
    for _ in 0..40 {
        o.now.set(o.now.get() + 30_000);
        o.settle();
    }
    let (work, begun) = o.take();
    assert!(begun["what"]["program"]["task"].as_str().unwrap().contains("You began this task before"));
    let a = &work["attempt"];
    assert!(o.hears(a, &o.asks(a, &hello("1"))).is_some());
    assert_ne!(errand["number"], Value::Null);
    o.end(a, &begun, "Looked at it.", false);
    assert_eq!(o.run(&run)["state"], "succeeded");
    let money = o.ok("runs.get", json!({ "run": run }))["money"].clone();
    assert_eq!(money["aside"], 0, "{money}");
}

/// TKT-12: what it took stays with it while its question waits, for more as well as for a model.
#[test]
fn a_program_keeps_its_ticket_while_it_waits_on_its_machine() {
    for by_model in [false, true] {
        let o = Org::new(if by_model { "" } else { "limits = { requests = 1 }" });
        let run = o.assign();
        let (work, errand) = o.take();
        let a = &work["attempt"];
        let all = o.ok("access.members", json!({}))["items"].as_array().unwrap().clone();
        let agent = all.iter().find(|m| m["name"] == "Helper").unwrap()["id"].as_str().unwrap().to_owned();
        let who = Actor { run: Some(run.as_str().unwrap().into()), ..Actor::member(&agent, "mcp") };
        let made = o.ok("tickets.create", json!({ "team": "core", "title": "Move the shelves", "unrelated": true }));
        o.ask(&who, "tickets.claim", json!({ "ticket": made["id"] })).unwrap();
        o.script.says(say(&["One.", "Two."]));
        assert!(o.hears(a, &o.asks(a, &hello("1"))).is_some());
        *o.script.down.lock().unwrap() = by_model.then_some(Trouble::Busy);
        let second = o.asks(a, &hello("2"));
        let hold = || {
            while world::follow(&o.engine, "r", o.now.get()).unwrap() {}
            o.ok("tickets.get", json!({ "ticket": made["id"] }))["ticket"]["hold"].clone()
        };
        for minute in 0..100 {
            assert!(o.minutes(1, a));
            assert_eq!(hold()["holder"], json!(agent), "after {minute} minutes, by model: {by_model}");
        }
        assert_eq!(o.hears(a, &second), None);
        *o.script.down.lock().unwrap() = None;
        if !by_model {
            o.ok("agents.give_more", json!({ "runs": [run] }));
        }
        assert!(o.minutes(16, a));
        assert!(o.hears(a, &second).is_some());
        // From then on its time counts again.
        let h = hold();
        assert!(h["paused"].is_null() && h["until"].as_u64().unwrap() > o.now.get(), "{h}");
        o.end(a, &errand, "Looked at it.", false);
    }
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

/// LIFE-4, FAC-34, FAC-39: the machine of a program holds still while its agent, its run or all agent work is paused.
/// It hears no answer and asks nothing meanwhile, and goes on there with the same questions.
#[test]
fn a_program_holds_still_while_it_is_paused_and_goes_on_with_its_files() {
    let o = Org::new("");
    let follow = || {
        while world::follow(&o.engine, "r", o.now.get()).unwrap() {}
        o.settle();
    };
    let (run, work, _) = o.begin();
    let a = &work["attempt"];
    o.script.says(vec![vec![("say", json!("One."))], vec![("say", json!("Two."))], vec![("say", json!("Three."))]]);
    let agent = o.ok("agents.list", json!({}))["items"][0]["member"]["id"].clone();
    let answered = o.asks(a, &hello("one"));
    let pauses: [(&str, Value, &str, Value); 3] = [
        ("runs.pause", json!({ "run": run }), "runs.resume", json!({ "run": run })),
        ("agents.pause", json!({ "agent": agent, "why": "To look." }), "agents.resume", json!({ "agent": agent })),
        ("fleet.steer", json!({ "of": "team:core", "kind": "pause", "why": "To look." }), "fleet.resume", json!({})),
    ];
    let mut number = answered;
    for (n, (op, input, end, mut with)) in pauses.into_iter().enumerate() {
        let did = o.ok(op, input);
        if end == "fleet.resume" {
            with = json!({ "steering": did["steering"]["id"] });
        }
        follow();
        assert_eq!(o.run(&run)["state"], "paused", "{op}");
        assert_eq!(o.on_machine("machines.errand", json!({ "attempt": a })).unwrap()["still"], true, "{op}");
        // The first question was answered before the pause, and the others are asked during it.
        assert!(o.hears(a, &number).is_none(), "{op}: it went on");
        assert!(o.minutes(5, a), "{op}: the machine was taken away");
        assert_eq!(o.script.heard.lock().unwrap().len(), n.max(1), "{op}: it asked");
        o.ok(end, with);
        follow();
        assert_eq!(o.run(&run)["state"], "running", "{end}");
        assert!(o.hears(a, &number).is_some(), "{end}: it does not go on");
        if n < 2 {
            // The next one is asked while the run is paused, as the runner may do just before it hears of that.
            o.ok("runs.pause", json!({ "run": run }));
            number = o.asks(a, &hello(&format!("more {n}")));
            assert_eq!(o.asks(a, &hello(&format!("more {n}"))), number, "it was put in line twice");
            o.ok("runs.resume", json!({ "run": run }));
        }
    }
    assert!(asked(&o).last().unwrap().contains("Your machine and its files are as you left them"));
}
