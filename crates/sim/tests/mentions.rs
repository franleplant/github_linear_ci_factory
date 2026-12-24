//! Agents that are mentioned in chat, from end to end, with a model that says what each test wants
//! it to say (CHAT-8).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::{Minds, Turn};
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use sim::script::Script;
use sim::world;
use std::cell::Cell;
use std::sync::Arc;
use workflows::vault::Vault;

type Lines = Vec<Vec<(&'static str, Value)>>;

struct Org {
    engine: Engine,
    script: Arc<Script>,
    now: Cell<u64>,
    owner: String,
}
impl Org {
    fn new() -> Self {
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let engine = engine.with(Vault::new(vec![[7; 32]]).unwrap()).with(Minds::new(script.clone()));
        let owner = world::found(&engine, "r").owner;
        let o = Org { engine, script, now: Cell::new(1_000_000), owner };
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] });
        o.ask(&o.owner, "providers.connect", input);
        o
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
    /// An agent of the owner, who can see everything that is not private to others.
    fn agent(&self) -> String {
        let text = "name = 'Scout'\ninstructions = 'Help.'\ntools = ['tickets.*', 'chat.*']\nmay = { write = ['team:core', 'team:secret'] }";
        self.ask(&self.owner, "access.create_team", json!({ "handle": "secret", "name": "Secret" }));
        self.ask(&self.owner, "access.change_team", json!({ "team": "secret", "visibility": "private" }));
        let saved = self.ask(&self.owner, "agents.save", json!({ "text": text }));
        saved["agent"]["id"].as_str().unwrap().to_owned()
    }
    fn channel(&self, who: &str, name: &str, kind: &str, with: &[&str]) -> String {
        let c = self.ask(who, "chat.create_channel", json!({ "name": name, "private": kind == "private" }));
        if !with.is_empty() {
            self.ask(who, "chat.add_members", json!({ "channel": id(&c), "members": with }));
        }
        format!("channel:{}", id(&c))
    }
    fn post(&self, who: &str, conversation: &str, text: &str) -> String {
        id(&self.ask(who, "chat.post", json!({ "conversation": conversation, "text": text }))["message"])
    }
    fn read(&self, who: &str, conversation: &str) -> Vec<Value> {
        self.ask(who, "chat.read", json!({ "conversation": conversation }))["messages"].as_array().unwrap().clone()
    }
    fn says(&self, lines: Lines) {
        self.script.says(lines);
    }
    fn next(&self) -> bool {
        let e = &self.engine;
        let now = self.now.get();
        e.registry().timers.keys().any(|kind| e.ring("r", kind, now).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", now).unwrap())
    }
    fn settle(&self) {
        while self.next() {}
    }
    /// What the model was told in its first message, for each time it was asked.
    fn tasks(&self) -> Vec<String> {
        let heard = self.script.heard.lock().unwrap();
        let first = |a: &agents::talk::Ask| match &a.turns[0] {
            Turn::Told(t) => t.clone(),
            other => panic!("{other:?}"),
        };
        heard.iter().map(first).collect()
    }
    fn last_results(&self) -> String {
        let heard = self.script.heard.lock().unwrap();
        format!("{:?}", heard.last().unwrap().turns)
    }
    fn alerts(&self, who: &str) -> Vec<Value> {
        self.ask(who, "chat.mentions", json!({}))["items"].as_array().unwrap().clone()
    }
}
fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}
fn finish(summary: &str) -> Vec<(&'static str, Value)> {
    vec![("finish", json!({ "outcome": "done", "summary": summary, "produced": [], "not_done": ["The rest"] }))]
}
fn plan(done: bool) -> (&'static str, Value) {
    let all = json!([{ "text": "Look around", "done": done }, { "text": "Write it up", "done": false }]);
    ("plan", json!({ "milestones": all }))
}
fn uses(op: &str, input: &Value) -> (&'static str, Value) {
    ("use", json!({ "operation": op, "input": input }))
}

#[test]
fn a_mentioned_agent_answers_in_the_thread_with_one_message_that_changes() {
    let o = Org::new();
    let (ada, ben, scout) = (o.teammate("Ada"), o.teammate("Ben"), o.agent());
    let c = o.channel(&ada, "general", "public", &[&ben]);
    o.post(&ben, &c, "The build is slow since Monday.");
    let m = o.post(&ada, &c, "@scout why is that?");
    let thread = format!("thread:{m}");
    o.says(vec![vec![plan(false)], vec![plan(true)], finish("The cache was off.")]);
    let mut notes: Vec<String> = Vec::new();
    while o.next() {
        let all = if o.read(&ada, &c)[1]["thread"].is_null() { Vec::new() } else { o.read(&ada, &thread) };
        assert!(all.len() <= 1, "{all:?}");
        if let Some(a) = all.first() {
            assert!(a["run"].is_string());
            let note = a["progress"]["note"].as_str().unwrap().to_owned();
            if notes.last() != Some(&note) {
                notes.push(note);
            }
        }
    }
    assert_eq!(notes, ["Reading what you wrote", "Look around (0 of 2)", "Write it up (1 of 2)", "Done"]);
    let [a] = o.read(&ada, &thread).try_into().unwrap();
    assert_eq!((&a["by"], &a["progress"]["state"], &a["asked_by"]), (&json!(scout), &json!("done"), &json!(ada)));
    // It is its own word, and not what a workflow posts.
    assert_eq!(a["workflow"], Value::Null);
    assert_eq!(a["text"], "The cache was off.\n\nNot done:\n- The rest");
    assert_eq!(a["edited_at"], Value::Null);
    // It knew what was said before, and which part of that was meant for it.
    let task = &o.tasks()[0];
    let (asked, before) = task.split_once("<information").unwrap();
    assert!(asked.contains("why is that?") && !asked.contains("slow since"), "{task}");
    assert!(before.contains("Ben (message") && before.contains("slow since Monday"), "{task}");
    // Whoever asked hears of the answer once, and nobody else does.
    let alerts = o.alerts(&ada);
    assert_eq!((alerts.len(), &alerts[0]["alert"]["why"]), (1, &json!("answer")));
    assert!(o.alerts(&ben).is_empty());
}

#[test]
fn who_asks_again_while_it_works_is_heard_and_others_start_work_of_their_own() {
    let o = Org::new();
    let (ada, ben) = (o.teammate("Ada"), o.teammate("Ben"));
    o.agent();
    let c = o.channel(&ada, "general", "public", &[&ben]);
    let m = o.post(&ada, &c, "@scout count the tickets");
    let thread = format!("thread:{m}");
    o.says(vec![vec![plan(false)], finish("There are none."), finish("None, and none closed.")]);
    while o.script.heard.lock().unwrap().is_empty() {
        assert!(o.next());
    }
    o.post(&ada, &thread, "@scout the closed ones too");
    o.settle();
    let runs = || o.ask(&ada, "runs.list", json!({ "place": c }))["items"].as_array().unwrap().len();
    assert_eq!(runs(), 1);
    assert!(o.last_results().contains("the closed ones too"));
    assert_eq!(o.read(&ada, &thread).len(), 2);

    // Ben cannot steer what Ada asked for, since it works with her access.
    o.says(vec![finish("For Ben.")]);
    o.post(&ben, &thread, "@scout and mine?");
    o.settle();
    assert_eq!(runs(), 2);
    // Once it is done, asking again is new work, that knows what was said.
    o.says(vec![finish("Again.")]);
    o.post(&ada, &thread, "@scout again please");
    o.settle();
    assert_eq!(runs(), 3);
    let tasks = o.tasks();
    assert!(tasks.last().unwrap().contains("For Ben."), "{tasks:?}");
}

#[test]
fn it_sees_only_what_everyone_who_reads_its_answer_may_see() {
    let o = Org::new();
    let ben = o.teammate("Ben");
    let scout = o.agent();
    let t = o.ask(&o.owner, "tickets.create", json!({ "team": "secret", "title": "Buy the rival" }));
    let look = || vec![vec![uses("tickets.get", &json!({ "ticket": t["id"] }))], finish("That is all.")];
    // The owner and the agent both see the ticket. Ben, who reads along, does not.
    let c = o.channel(&o.owner, "general", "private", &[&scout, &ben]);
    o.says(look());
    o.post(&o.owner, &c, "@scout what is the plan?");
    o.settle();
    assert!(!o.last_results().contains("Buy the rival"), "{}", o.last_results());
    // Without him, it does.
    let c = o.channel(&o.owner, "owners", "private", &[&scout]);
    o.says(look());
    o.post(&o.owner, &c, "@scout what is the plan?");
    o.settle();
    assert!(o.last_results().contains("Buy the rival"), "{}", o.last_results());
}

#[test]
fn nobody_gets_more_out_of_it_than_they_could_do_themselves() {
    let o = Org::new();
    let (ada, cleo) = (o.teammate("Ada"), o.person("Cleo"));
    let scout = o.agent();
    let secret = o.ask(&o.owner, "tickets.create", json!({ "team": "secret", "title": "Buy the rival" }));
    let c = o.channel(&ada, "general", "private", &[&o.owner, &scout]);
    o.says(vec![vec![uses("tickets.get", &json!({ "ticket": secret["id"] }))], finish("No.")]);
    o.post(&ada, &c, "@scout read the secret");
    o.settle();
    assert!(!o.last_results().contains("Buy the rival"), "{}", o.last_results());

    // Someone who may only read a ticket may comment on it, but starts no work that costs money.
    let t = o.ask(&o.owner, "tickets.create", json!({ "team": "core", "title": "Slow" }));
    let about = format!("ticket:{}", id(&t));
    let before = o.tasks().len();
    let m = o.post(&cleo, &about, "@scout fix it");
    o.settle();
    assert_eq!(o.tasks().len(), before);
    let answer = &o.read(&cleo, &format!("thread:{m}"))[0];
    assert_eq!(answer["progress"]["state"], "failed", "{answer}");
}

#[test]
fn a_direct_message_needs_no_mention_and_its_answer_is_new_once_it_is_there() {
    let o = Org::new();
    let (ada, ben, scout) = (o.teammate("Ada"), o.teammate("Ben"), o.agent());
    let d = o.ask(&ada, "chat.open_direct", json!({ "members": [scout] }));
    let d = format!("channel:{}", id(&d));
    o.says(vec![vec![plan(false)], finish("Hello.")]);
    o.post(&ada, &d, "Hi, what is new?");
    let unread = || o.ask(&ada, "chat.unread", json!({}))["conversations"].as_array().unwrap().len();
    while o.script.heard.lock().unwrap().is_empty() {
        assert!(o.next());
    }
    o.ask(&ada, "chat.mark_read", json!({ "conversation": d }));
    assert_eq!(unread(), 0);
    o.settle();
    assert_eq!(unread(), 1);
    let all = o.read(&ada, &d);
    assert_eq!((all.len(), &all[1]["text"]), (2, &json!("Hello.\n\nNot done:\n- The rest")));
    o.ask(&ada, "chat.mark_read", json!({ "conversation": d }));
    assert_eq!((unread(), o.alerts(&ada).iter().filter(|a| a["alert"]["read"] == false).count()), (0, 0));

    // Where several people talk, it waits until it is named.
    let group = id(&o.ask(&ada, "chat.open_direct", json!({ "members": [scout, ben] })));
    let group = format!("channel:{group}");
    o.post(&ada, &group, "Lunch?");
    o.settle();
    assert_eq!(o.read(&ada, &group).len(), 1);
}

#[test]
fn a_stopped_run_says_so_and_what_goes_wrong_is_said_in_words() {
    let o = Org::new();
    let ada = o.teammate("Ada");
    let scout = o.agent();
    let c = o.channel(&ada, "general", "public", &[]);
    let m = o.post(&ada, &c, "@scout look");
    o.says(vec![vec![plan(false)], finish("Too late.")]);
    while o.script.heard.lock().unwrap().is_empty() {
        assert!(o.next());
    }
    let run = o.read(&ada, &format!("thread:{m}"))[0]["run"].clone();
    o.ask(&ada, "runs.cancel", json!({ "run": run }));
    o.settle();
    let a = o.read(&ada, &format!("thread:{m}"))[0].clone();
    assert_eq!((&a["progress"]["state"], &a["progress"]["note"]), (&json!("failed"), &json!("Stopped")));

    // A message that was deleted before it began is not worked on.
    let before = o.tasks().len();
    let m = o.post(&ada, &c, "@scout never mind");
    o.ask(&ada, "chat.delete", json!({ "message": m }));
    o.settle();
    assert_eq!(o.tasks().len(), before);

    o.ask(&o.owner, "access.remove_member", json!({ "member": scout }));
    let m = o.post(&ada, &c, "@scout are you there?");
    o.settle();
    assert_eq!(o.read(&ada, &c).last().unwrap()["id"], json!(m));
}

#[test]
fn a_workflow_that_answers_for_it_here_does_so_instead() {
    let o = Org::new();
    let ada = o.teammate("Ada");
    let scout = o.agent();
    let c = o.channel(&ada, "general", "public", &[&o.owner]);
    let text = format!(
        "name = 'Bugs'\n[[on]]\nevent = 'message.mentioned'\n[[steps]]\nid = 'look'\n[steps.agent]\nagent = '{scout}'\ntask = 'Look.'\n"
    );
    o.ask(&ada, "access.give", json!({ "place": c, "to": { "member": o.owner }, "level": "manage" }));
    let w = o.ask(&o.owner, "workflows.save", json!({ "place": c, "text": text }));
    o.ask(&o.owner, "workflows.turn_on", json!({ "workflow": id(&w) }));
    o.says(vec![finish("By the workflow.")]);
    o.post(&ada, &c, "@scout look");
    o.settle();
    let runs = o.ask(&o.owner, "runs.list", json!({ "place": c }))["items"].as_array().unwrap().clone();
    assert_eq!((runs.len(), &runs[0]["workflow"]), (1, &w["id"]));
}
