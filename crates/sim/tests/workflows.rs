//! Workflows from end to end, each about one promise: what starts them, what their steps do and in
//! which order, their limits, and what happens to events while they are off.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::{Arc, Mutex};
use workflows::outside::{Answer, Ask, Network, Outside, Unanswered};
use workflows::vault::Vault;

const MINUTE: u64 = 60_000;

#[derive(Default)]
struct Site(Mutex<Vec<String>>);
impl Network for Site {
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered> {
        self.0.lock().unwrap().push(ask.url.clone());
        Ok(Answer { status: 200, media: "application/json".into(), body: r#"{"mood":"good"}"#.into() })
    }
}
struct Org {
    engine: Engine,
    site: Arc<Site>,
    owner: String,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let site = Arc::new(Site::default());
        let engine = Engine::new(app::registry(), Arc::new(MemStore::default()));
        let engine = engine.with(Vault::new(vec![[7; 32]]).unwrap()).with(Outside(site.clone()));
        let owner = world::found(&engine, "r").owner;
        let o = Org { engine, site, owner, now: Cell::new(10) };
        o.ok("machines.add", json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") }));
        o
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, String> {
        world::ask(&self.engine, "r", who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => format!("{} {}", r.message, r.detail),
            other => panic!("{op}: {other:?}"),
        })
    }
    fn try_to(&self, op: &str, input: Value) -> Result<Value, String> {
        self.ask(&Actor::member(&self.owner, "web"), op, input)
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.try_to(op, input).unwrap_or_else(|why| panic!("{op}: {why}"))
    }
    fn on(&self, text: &str) -> Value {
        self.ok("workflows.save", json!({ "place": "team:core", "text": text, "on": true }))["id"].clone()
    }
    fn settle(&self) {
        let (e, now) = (&self.engine, self.now.get());
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, now).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", now).unwrap())
        {}
    }
    fn later(&self, minutes: u64) {
        self.now.set(self.now.get() + minutes * MINUTE);
        self.settle();
    }
    fn machine(&self, name: &str, op: &str, mut input: Value) -> Value {
        let all = self.ok("machines.list", json!({}))["items"].clone();
        let m = all.as_array().unwrap().iter().find(|m| m["machine"]["name"] == name).unwrap();
        input["machine"] = m["machine"]["id"].clone();
        input["key"] = "key".into();
        self.ask(&Actor::nobody("api"), op, input).unwrap()
    }
    /// The commands that can be done now, side by side. They stay in the machine's hands.
    fn take(&self, name: &str) -> Vec<Value> {
        let mut all: Vec<Value> = Vec::new();
        loop {
            let doing: Vec<&Value> = all.iter().map(|w| &w["attempt"]).collect();
            match &self.machine(name, "machines.take", json!({ "doing": doing }))["work"] {
                Value::Null => return all,
                work => all.push(work.clone()),
            }
        }
    }
    fn finish(&self, work: &Value, output: &Value) {
        self.machine("M", "machines.finish", json!({ "attempt": work["attempt"], "ok": true, "output": output }));
        self.settle();
    }
    fn runs(&self, workflow: &Value) -> Vec<Value> {
        self.ok("runs.list", json!({ "workflow": workflow }))["items"].as_array().unwrap().clone()
    }
    fn ticket(&self, title: &str) {
        self.ok("tickets.create", json!({ "team": "core", "title": title }));
        self.settle();
    }
}
fn names(all: &[Value]) -> Vec<&str> {
    all.iter().map(|w| w["command"].as_str().unwrap()).collect()
}

/// WF-1, WF-3
#[test]
fn steps_of_each_kind_go_in_order_side_by_side_or_for_each_item() {
    let o = Org::new();
    let called = o.on("name = 'Called'\non = [{ called = true }]\ninputs = [{ name = 'n', kind = 'number' }]\n\
         [[steps]]\nid = 'in'\nrun = 'inner'\n[outputs]\ntwice = '{{ steps.in.output.twice }}'\n");
    let text = format!(
        r#"
name = 'All'
on = [{{ by_hand = true }}]
may = {{ write = ['team:core'], reach = ['site.example'] }}
[[steps]]
id = 'first'
run = 'first'
[[steps]]
id = 'left'
run = 'left'
[[steps]]
id = 'right'
needs = ['first']
run = 'right'
[[steps]]
id = 'many'
needs = ['left', 'right']
each = '{{{{ steps.first.output.list }}}}'
run = 'one of many'
env = {{ IT = '{{{{ each }}}}' }}
[[steps]]
id = 'call'
call = {{ url = 'https://site.example/mood' }}
[[steps]]
id = 'act'
when = "steps.call.output.body.mood == 'good'"
act = {{ op = 'tickets.create', input = {{ team = 'core', title = 'Made by step' }} }}
[[steps]]
id = 'not'
when = "steps.call.output.body.mood == 'bad'"
run = 'never'
[[steps]]
id = 'time'
needs = ['act']
wait = {{ minutes = 30 }}
[[steps]]
id = 'event'
wait = {{ event = 'ticket.created', when = "event.actor != ''" }}
[[steps]]
id = 'other'
workflow = {{ id = {called}, inputs = {{ n = 4 }} }}
[[steps]]
id = 'last'
run = 'last'
env = {{ GOT = '{{{{ steps.other.output.outputs.twice }}}}' }}
"#
    );
    let w = o.on(&text);
    o.ok("workflows.start", json!({ "workflow": w }));
    o.settle();
    let first = o.take("M");
    assert_eq!(names(&first), ["first"]);
    o.finish(&first[0], &json!({ "list": ["a", "b", "c"] }));
    let pair = o.take("M");
    assert_eq!(names(&pair), ["left", "right"]);
    pair.iter().for_each(|w| o.finish(w, &Value::Null));
    let many = o.take("M");
    assert_eq!(many.iter().map(|w| w["env"]["IT"].as_str().unwrap()).collect::<Vec<_>>(), ["a", "b", "c"]);
    assert!(o.site.0.lock().unwrap().is_empty(), "a step went ahead of the one it needs");
    many.iter().for_each(|w| o.finish(w, &Value::Null));
    assert_eq!(*o.site.0.lock().unwrap(), ["https://site.example/mood"]);
    let tickets = o.ok("tickets.list", json!({ "team": "core" }));
    assert_eq!(tickets["items"][0]["title"], "Made by step");
    let state = || {
        let run = o.ok("runs.get", json!({ "run": o.runs(&w)[0]["id"] }));
        let of = |s: &Value| (s["id"].as_str().unwrap().to_owned(), s["state"].as_str().unwrap().to_owned());
        run["steps"].as_array().unwrap().iter().map(of).collect::<std::collections::BTreeMap<_, _>>()
    };
    assert_eq!((&*state()["not"], &*state()["time"]), ("skipped", "waiting"));
    o.later(29);
    assert_eq!(state()["time"], "waiting");
    o.later(1);
    assert_eq!((&*state()["time"], &*state()["event"]), ("succeeded", "waiting"));
    o.ticket("What it waits for");
    let inner = o.take("M");
    assert_eq!(names(&inner), ["inner"]);
    o.finish(&inner[0], &json!({ "twice": 8 }));
    let last = o.take("M");
    assert_eq!((names(&last), &last[0]["env"]["GOT"]), (vec!["last"], &json!("8")));
    o.finish(&last[0], &Value::Null);
    assert_eq!(o.runs(&w)[0]["state"], "succeeded");
}

/// WF-2. That a signed request starts one is shown where requests come in.
#[test]
fn an_event_a_time_a_person_or_another_workflow_starts_a_run() {
    let o = Org::new();
    let start = |on: &str| {
        o.on(&format!("name = 'W'\non = [{on}]\ninputs = [{{ name = 'n', kind = 'number', default = 1 }}]\n[[steps]]\nid = 'a'\nrun = 'a'\n"))
    };
    let event = start("{ event = 'ticket.created', when = \"event.data.title != 'x'\" }");
    // Nine in the morning in Buenos Aires is noon in UTC.
    let time = start("{ schedule = '0 9 * * *', zone = 'America/Argentina/Buenos_Aires' }");
    let hand = start("{ by_hand = true }");
    o.settle();
    assert!([&event, &time, &hand].iter().all(|w| o.runs(w).is_empty()));
    o.ticket("Something new");
    assert_eq!(o.runs(&event)[0]["cause"]["by"], "event");
    o.later(12 * 60 - 1);
    assert!(o.runs(&time).is_empty());
    o.later(1);
    assert_eq!((o.runs(&time).len(), &o.runs(&time)[0]["cause"]["by"]), (1, &json!("schedule")));
    let wrong = o.try_to("workflows.start", json!({ "workflow": hand, "inputs": { "n": "many" } })).unwrap_err();
    assert!(wrong.contains('n'), "{wrong}");
    let run = o.ok("workflows.start", json!({ "workflow": hand, "inputs": { "n": 3 } }));
    assert_eq!(
        (&run["cause"]["by"], &run["cause"]["member"], &run["inputs"]["n"]),
        (&json!("hand"), &json!(o.owner), &json!(3))
    );
    assert!(
        o.try_to("workflows.start", json!({ "workflow": event })).unwrap_err().contains("cannot be started by hand")
    );
}

/// Every kind of event that the product has can start a workflow, and no other name can (WF-2).
#[test]
fn a_workflow_can_listen_to_every_event_there_is() {
    let o = Org::new();
    let kinds: Vec<String> = o.engine.registry().events.keys().map(|k| (*k).to_string()).collect();
    assert!(kinds.len() > 80);
    let check = |kind: &str| {
        let text = format!("name = 'W'\non = [{{ event = '{kind}' }}]\n[[steps]]\nid = 'a'\nrun = 'a'\n");
        o.ok("workflows.check", json!({ "place": "team:core", "text": text }))["problems"].as_array().unwrap().len()
    };
    assert!(kinds.iter().all(|k| check(k) == 0));
    assert_eq!(check("ticket.sneezed"), 1);
}

/// WF-10
#[test]
fn limits_hold_and_there_are_some_when_none_are_set() {
    let o = Org::new();
    let text = |limits: &str| {
        format!(
            "name = 'W'\non = [{{ by_hand = true }}]\nsubject = '{{{{ inputs.about }}}}'\ninputs = [{{ name = 'about' }}]\n{limits}\n[[steps]]\nid = 'a'\nrun = 'a'\n"
        )
    };
    let start = |w: &Value, n: usize| {
        let r = o.try_to("workflows.start", json!({ "workflow": w, "inputs": { "about": n.to_string() } }));
        o.settle();
        r
    };
    let usual = o.on(&text(""));
    for n in 0..120 {
        start(&usual, n).unwrap();
    }
    assert!(start(&usual, 120).unwrap_err().contains("120 times in the last hour"));
    let at_work = o.take("M");
    assert_eq!(at_work.len(), 20, "20 at once, and the others in line");
    // A quarter of an hour for a command, and an end to every run.
    assert_eq!(at_work[0]["until"].as_u64().unwrap() - o.now.get(), 15 * MINUTE);
    let run = o.ok("runs.get", json!({ "run": o.runs(&usual)[0]["id"] }));
    assert_eq!(run["money"]["limit"], 5_000_000);
    o.finish(&at_work[0], &Value::Null);
    assert_eq!(o.take("M").len(), 20, "the next in line took its place");
    o.now.set(o.now.get() + 61 * MINUTE);
    assert!(start(&usual, 121).is_ok());

    let own = o.on(&text("limits = { at_once = 1, per_hour = 3, dollars = 0.5 }"));
    (0..3).for_each(|n| drop(start(&own, n).unwrap()));
    assert!(start(&own, 3).unwrap_err().contains("3 times"));
    let states: Vec<Value> = o.runs(&own).iter().map(|r| r["state"].clone()).collect();
    assert_eq!(states.iter().filter(|s| **s == "queued").count(), 2, "{states:?}");
    let wrong =
        o.ok("workflows.check", json!({ "place": "team:core", "text": text("limits = { minutes = 0, at_once = 0 }") }));
    assert!(wrong["problems"].as_array().unwrap().len() >= 2);
}

/// WF-19, WF-20
#[test]
fn events_missed_while_paused_are_kept_and_started_only_if_someone_chooses() {
    let o = Org::new();
    let w = o.on("name = 'W'\non = [{ event = 'ticket.created', when = \"event.data.kind != 'x' && 'a' == 'a'\" }]\nwhen = \"event.actor != ''\"\n[[steps]]\nid = 'a'\nrun = 'a'\n");
    let which = json!({ "workflow": w });
    o.ticket("Before");
    assert_eq!(o.runs(&w).len(), 1);
    o.ok("workflows.pause", which.clone());
    (0..3).for_each(|n| o.ticket(&format!("Missed {n}")));
    assert_eq!((o.runs(&w).len(), &o.ok("workflows.get", which.clone())["workflow"]["missed"]), (1, &json!(3)));
    o.ok("workflows.turn_on", which.clone());
    o.settle();
    assert_eq!(o.runs(&w).len(), 1, "nothing starts by itself afterwards");
    let missed = o.ok("workflows.history", json!({ "workflow": w, "missed": true }))["items"].clone();
    assert_eq!(missed.as_array().unwrap().len(), 3);
    assert_eq!(missed[1]["outcome"]["not"]["reason"], "paused");
    let run = o.ok("workflows.replay", json!({ "considered": missed[1]["id"] }));
    assert_eq!(run["cause"]["event"]["subject"], missed[1]["event"]["subject"]);
    assert_eq!(
        o.ok("workflows.history", json!({ "workflow": w, "missed": true }))["items"].as_array().unwrap().len(),
        2
    );
}

/// CI-15
#[test]
fn a_machine_works_only_for_its_place_and_its_group_and_shows_whether_it_answers() {
    let o = Org::new();
    o.ok("access.create_team", json!({ "name": "Other", "handle": "other" }));
    let add = |place: &str, name: &str, group: &str| {
        o.ok("machines.add", json!({ "place": place, "name": name, "group": group, "hash": sha256_hex(b"key") }))
    };
    add("team:other", "Theirs", "");
    add("org", "Big", "big");
    let text = "name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'any'\n[[steps]]\nid = 'b'\nneeds = []\nmachines = 'big'\nrun = 'needs a big one'\n";
    let w = o.on(text);
    o.ok("workflows.start", json!({ "workflow": w }));
    o.settle();
    assert_eq!(names(&o.take("Theirs")), [""; 0]);
    assert_eq!(names(&o.take("M")), ["any"]);
    assert_eq!(names(&o.take("Big")), ["needs a big one"]);
    let seen = || {
        let all = o.ok("machines.list", json!({}))["items"].clone();
        all.as_array().unwrap().iter().map(|m| m["answering"].as_bool().unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(seen(), [true; 3]);
    o.now.set(o.now.get() + 10 * MINUTE);
    assert_eq!(seen(), [false; 3]);
}
