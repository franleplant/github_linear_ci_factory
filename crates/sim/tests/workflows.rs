//! Workflows from end to end, each about one promise: what starts them, what their steps do and in
//! which order, their limits, and what happens to events while they are off.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::log::LogRecord;
use kernel::log::sha256_hex;
use kernel::store::{Decide, Heard, Look, MemStore, Snapshot, Store, StoreError, Whether};
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use workflows::outside::{Answer, Ask, Network, Outside, Unanswered};
use workflows::vault::Vault;

const MINUTE: u64 = 60_000;

#[derive(Default)]
struct Site(Mutex<Vec<String>>);
impl Network for Site {
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered> {
        self.0.lock().unwrap().push(ask.url.clone());
        Ok(Answer {
            status: 200,
            headers: Default::default(),
            media: "application/json".into(),
            body: r#"{"mood":"good"}"#.into(),
        })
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
        Self::on_store(Arc::new(MemStore::default()))
    }
    fn on_store(store: Arc<dyn Store>) -> Self {
        let site = Arc::new(Site::default());
        let engine = app::engine(store, Files::memory());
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
may = {{ write = ['team:core'], reach = ['site.example'], when_untrusted = ['tickets.create'] }}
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
        (&run["cause"]["by"], &run["cause"]["author"]["member"], &run["inputs"]["n"]),
        (&json!("hand"), &json!(o.owner), &json!(3))
    );
    assert!(
        o.try_to("workflows.start", json!({ "workflow": event })).unwrap_err().contains("cannot be started by hand")
    );
}

/// A workflow above others hears what happens in them if it says so, as far as whoever can read the
/// workflow can read there, and its runs read that place and no other (WF-2, WF-9).
#[test]
fn a_workflow_that_listens_everywhere_hears_every_place_that_its_readers_can_read() {
    let o = Org::new();
    let team = |handle: &str, visibility: &str| {
        o.ok("access.create_team", json!({ "name": handle, "handle": handle, "visibility": visibility }))
    };
    let text = |on: &str, act: &str| {
        format!("name = 'W'\non = [{{ event = 'ticket.created'{on} }}]\n[[steps]]\nid = 'a'\nact = {act}\n")
    };
    let look = "{ op = 'tickets.get', input = { ticket = '{{ event.data.ticket }}' } }";
    let save = |place: &str, text: &str| {
        o.ok("workflows.save", json!({ "place": place, "text": text, "on": true }))["id"].clone()
    };
    let ticket = |team: &str| {
        o.ok("tickets.create", json!({ "team": team, "title": "T" }));
        o.settle();
    };
    team("beta", "organization");
    team("hush", "private");
    let own = save("org", &text("", look));
    let all = save("org", &text(", everywhere = true", look));
    let around = save("team:core", &text(", everywhere = true", look));
    let named = save("team:core", &text(", place = 'org', everywhere = true", look));
    let elsewhere = "{ op = 'tickets.create', input = { team = 'beta', title = 'No' } }";
    let writes = save("org", &text(", everywhere = true, when = \"event.place == 'team:beta'\"", elsewhere));
    // A team that is newer than the workflow is heard too.
    team("late", "organization");
    let seen = |w: &Value| -> Vec<(String, String)> {
        let of =
            |r: &Value| (r["cause"]["event"]["place"].as_str().unwrap().into(), r["state"].as_str().unwrap().into());
        let mut all: Vec<_> = o.runs(w).iter().map(of).collect();
        all.sort();
        all
    };
    ["core", "beta", "hush", "late"].into_iter().for_each(ticket);
    let done = |at: &[&str]| at.iter().map(|p| ((*p).to_owned(), "succeeded".to_owned())).collect::<Vec<_>>();
    assert_eq!(seen(&own), []);
    assert_eq!(seen(&all), done(&["team:beta", "team:core", "team:late"]));
    assert_eq!(seen(&around), done(&["team:core"]));
    assert_eq!(seen(&named), seen(&all));
    assert_eq!(seen(&writes), [("team:beta".to_owned(), "failed".to_owned())], "it can read there and no more");
    // Its history does not tell that something happened where not everyone can look.
    let history = o.ok("workflows.history", json!({ "workflow": all }));
    assert_eq!(history["items"].as_array().unwrap().len(), 3);
    assert!(!history.to_string().contains("hush"));
    let past = o.ok("workflows.past", json!({ "workflow": all }));
    assert!(past["items"].as_array().unwrap().len() >= 3 && !past.to_string().contains("hush"), "{past}");

    // A team hears those inside it from when they are, and no longer once not all can read them.
    o.ok("access.place_team", json!({ "team": "beta", "inside": "core" }));
    ticket("beta");
    assert_eq!(seen(&around), done(&["team:beta", "team:core"]));
    o.ok("access.change_team", json!({ "team": "beta", "visibility": "private" }));
    ticket("beta");
    assert_eq!(seen(&all), done(&["team:beta", "team:beta", "team:core", "team:late"]));

    // Whoever leaves it out is told, where it would make a difference.
    let notes = |place: &str, on: &str| {
        let c = o.ok("workflows.check", json!({ "place": place, "text": text(on, look) }));
        assert_eq!(c["problems"], json!([]));
        (c["notes"].as_array().unwrap().len(), c["abilities"].to_string().contains("in every"))
    };
    assert_eq!([notes("org", ""), notes("org", ", everywhere = true")], [(1, false), (0, true)]);
    assert_eq!([notes("team:core", ""), notes("team:late", "")], [(1, false), (0, false)]);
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
    let w = o.on("name = 'W'\non = [{ event = 'ticket.created', when = \"event.about.type != 'x'\" }]\nwhen = \"event.actor != ''\"\n[[steps]]\nid = 'a'\nrun = 'a'\n");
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

/// CI-22
#[test]
fn a_step_gets_the_kind_of_machine_it_asks_for_or_is_told_at_once_that_there_is_none() {
    let o = Org::new();
    let is = |system: &str, processor: &str, processors: u64, gigabytes: u64| json!({ "is": { "system": system, "processor": processor, "processors": processors, "memory": gigabytes * 1000 } });
    let add = |name: &str, group: &str, what: Value| {
        o.ok("machines.add", json!({ "place": "org", "name": name, "group": group, "hash": sha256_hex(b"key") }));
        o.machine(name, "machines.report", what);
    };
    // A run with a step for each, that asks for a machine as it says.
    let start = |asks: &[&str]| {
        let step = |(i, a): (usize, &&str)| {
            format!("[[steps]]\nid = 's{i}'\nneeds = []\nretries = 3\nrun = 'step {i}'\n{a}\n")
        };
        let steps: String = asks.iter().enumerate().map(step).collect();
        let w = o.on(&format!("name = 'W'\non = [{{ by_hand = true }}]\n{steps}"));
        let run = o.ok("workflows.start", json!({ "workflow": w }))["id"].clone();
        o.settle();
        run
    };
    let steps = |run: &Value| -> Vec<(String, String)> {
        let r = o.ok("runs.get", json!({ "run": run }));
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        r["steps"].as_array().unwrap().iter().map(|s| (text(&s["state"]), text(&s["note"]))).collect()
    };
    let refused = |run: &Value, why: &str| {
        for (state, note) in steps(run) {
            assert!(state == "failed" && note.contains(why), "{state}: {note}, and not: {why}");
        }
    };
    let does = |name: &str| -> Vec<String> {
        let all = o.take(name);
        for work in &all {
            o.machine(name, "machines.finish", json!({ "attempt": work["attempt"], "ok": true }));
        }
        o.settle();
        names(&all).into_iter().map(Into::into).collect()
    };
    let remove = |name: &str| {
        let all = o.ok("machines.list", json!({}))["items"].clone();
        let m = all.as_array().unwrap().iter().find(|m| m["machine"]["name"] == name).unwrap()["machine"]["id"].clone();
        o.ok("machines.remove", json!({ "machine": m }));
        o.settle();
    };

    // Nobody said what M is, so it gets what names nothing, of any size.
    refused(&start(&["machines = 'linux-arm64'"]), "No machine here is linux-arm64. Attach one");
    start(&["size = 'large'"]);
    assert_eq!(does("M"), ["step 0"]);
    remove("M");

    // The first machine is waited for, but a Mac is not the usual machine.
    let first = start(&[""]);
    assert!(steps(&first)[0].1.contains("none is attached here yet"), "{:?}", steps(&first));
    add("Mac", "", is("macos", "arm64", 8, 16));
    assert_eq!(does("Mac"), [""; 0]);
    refused(&start(&[""]), "No machine here runs Linux. There is macos-arm64.");
    add("Arm", "", is("linux", "arm64", 4, 8));
    assert_eq!(does("Arm"), ["step 0"]);

    // Each gets what names it. What names nothing gets the same processor every time.
    add("Usual", "gpu", is("linux", "x86_64", 8, 16));
    start(&[
        "machines = 'linux-arm64'",
        "machines = 'macos-arm64'",
        "machines = 'gpu'",
        "",
        "machines = 'linux-x86_64'",
    ]);
    assert_eq!(does("Mac"), ["step 1"]);
    assert_eq!(does("Arm"), ["step 0"]);
    assert_eq!(does("Usual"), ["step 2", "step 3", "step 4"]);
    let kinds = "There is gpu, linux-arm64, linux-x86_64, macos-arm64.";
    refused(&start(&["machines = 'windows-x86_64'"]), kinds);

    // What is too large for a machine goes to a larger one, or is told so.
    start(&["size = 'large'", "size = 'medium'\nmachines = 'linux-arm64'"]);
    assert_eq!(does("Arm"), ["step 1"]);
    assert_eq!(does("Usual"), ["step 0"]);
    let too_large = "needs 8 processors and 16 GB. The largest has 4 processors and 8 GB.";
    refused(&start(&["size = 'large'\nmachines = 'linux-arm64'"]), too_large);

    // What waits is told when the last that could do it goes, and waits on if another can.
    let (large, small) = (start(&["size = 'large'"]), start(&[""]));
    remove("Usual");
    refused(&large, too_large);
    assert_eq!(does("Arm"), ["step 0"]);
    let last = start(&["machines = 'linux-arm64'", ""]);
    assert!(steps(&last).iter().all(|s| s.1 == "Waiting for a machine."), "{:?}", steps(&last));
    remove("Arm");
    refused(&last, "No machine here");
    assert_eq!(steps(&small)[0].0, "succeeded");
}

/// WF-1: conditions read what the event is about, and only if the workflow's owner can.
#[test]
fn a_condition_reads_what_the_event_is_about() {
    let o = Org::new();
    let w = o.on("name = 'W'\non = [{ event = 'ticket.created', when = \"event.about.type == 'bug' && 'crane' in event.about.labels\" }]\n[[steps]]\nid = 'a'\nrun = 'a'\n");
    let add = |kind: &str, labels: Value| {
        o.ok("tickets.create", json!({ "team": "core", "title": "Secret words", "type": kind, "labels": labels }));
        o.settle();
        o.runs(&w).len()
    };
    assert_eq!((add("task", json!(["crane"])), add("bug", json!([])), add("bug", json!(["crane"]))), (0, 0, 1));
    let history = o.ok("workflows.history", json!({ "workflow": w }));
    assert!(history["items"][2]["outcome"]["not"]["why"].as_str().unwrap().contains("task"), "{history}");
    assert!(!history.to_string().contains("Secret words"));
}

/// WF-1, WF-3: a label starts a workflow when it is put on, also with a new ticket, and not at every
/// edit after it.
#[test]
fn a_label_starts_a_workflow_once() {
    let o = Org::new();
    let w = o.on("name = 'W'\non = [{ event = 'ticket.labelled', when = \"'crane' in event.about.new_labels\" }]\n[[steps]]\nid = 'a'\nrun = 'a'\n");
    let runs = |op: &str, input: Value| {
        let made = o.ok(op, input);
        o.settle();
        (made["id"].clone(), o.runs(&w).len())
    };
    let (_, with_a_new_one) =
        runs("tickets.create", json!({ "team": "core", "title": "One", "labels": ["quay", "crane"] }));
    assert_eq!(with_a_new_one, 1);
    let (id, none) = runs("tickets.create", json!({ "team": "core", "title": "Two" }));
    let update = |labels: Value| runs("tickets.update", json!({ "ticket": id, "labels": labels })).1;
    let title = |to: &str| runs("tickets.update", json!({ "ticket": id, "title": to })).1;
    assert_eq!((none, update(json!(["quay"])), update(json!(["quay", "crane"]))), (1, 1, 2));
    assert_eq!((title("Three"), update(json!(["crane", "quay", "dock"])), update(json!([]))), (2, 2, 2));
    assert_eq!(update(json!(["crane"])), 3, "put on again");
}

/// WF-9, WF-15: what it may not do is said before it runs, and with the true reason when it runs. Once
/// that is repaired, the same run goes on with the change and does not repeat what was done.
#[test]
fn what_a_workflow_lacks_is_said_and_a_repaired_one_goes_on() {
    let o = Org::new();
    let channel = o.ok("chat.create_channel", json!({ "name": "harbour" }))["id"].as_str().unwrap().to_owned();
    let text = |may: &str, said: &str| {
        format!(
            "name = 'W'\non = [{{ by_hand = true }}]\nmay = {{ write = ['team:core'{may}] }}\n\
             [[steps]]\nid = 'make'\nact = {{ op = 'tickets.create', input = {{ team = 'core', title = 'New' }} }}\n\
             [[steps]]\nid = 'tell'\nact = {{ op = 'chat.post', input = {{ conversation = 'channel:{channel}', text = '{said}' }} }}\n"
        )
    };
    let lacks = |text: &str| o.ok("workflows.check", json!({ "place": "team:core", "text": text }))["lacks"].clone();
    let place = format!("channel:{channel}");
    assert_eq!(lacks(&text("", "Look")), json!([{ "step": 1, "place": place, "level": "write" }]));
    let repaired = text(&format!(", '{place}'"), "Look");
    assert_eq!(lacks(&repaired), json!([]));

    let empty = o.ok("workflows.check", json!({ "place": "team:core", "text": text("", "") }));
    assert_eq!(empty["problems"][0]["message"], "Say what goes into it: text.");

    let w = o.on(&text("", "Look"));
    let first = o.ok("workflows.start", json!({ "workflow": w }))["id"].clone();
    o.settle();
    let steps = |run: &Value| o.ok("runs.get", json!({ "run": run }))["steps"].clone();
    let failed = steps(&first);
    assert_eq!((&failed[0]["state"], &failed[1]["state"]), (&json!("succeeded"), &json!("failed")), "{failed:#}");
    let why = failed[1]["note"].as_str().unwrap();
    assert!(why.contains("This workflow may not change things in channel:"), "{why}");

    let fails = || {
        let now = o.ok("home.show", json!({}));
        let needs = now["needs"].as_array().unwrap().clone();
        needs.into_iter().filter(|n| n["title"] == "The workflow “W” fails").collect::<Vec<_>>()
    };
    let told = fails();
    assert_eq!((told.len(), &told[0]["said"]), (1, &json!(why)), "{told:#?}");

    let again = |more: Value| {
        let mut input = json!({ "run": first, "from_failed": true });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let run = o.ok("runs.rerun", input);
        o.settle();
        (run["version"].clone(), steps(&run["id"]))
    };
    o.ok("workflows.save", json!({ "workflow": w, "text": repaired, "on": true }));
    assert!(fails().is_empty(), "someone changed it since");
    let (version, as_it_was) = again(json!({}));
    assert_eq!((version, &as_it_was[1]["state"]), (json!(1), &json!("failed")));
    let (version, with_change) = again(json!({ "changed": true }));
    assert_eq!((version, &with_change[1]["state"]), (json!(2), &json!("succeeded")), "{with_change:#}");
    assert_eq!(with_change[0]["reused_from"], first);
    let tickets = o.ok("tickets.list", json!({ "team": "core" }))["items"].as_array().unwrap().len();
    assert_eq!(tickets, 1, "the ticket was not made again");

    // What comes after a step that was written anew is done again too.
    o.ok("workflows.save", json!({ "workflow": w, "text": repaired.replace("'New'", "'Other'"), "on": true }));
    let (_, anew) = again(json!({ "changed": true }));
    assert_eq!(anew[0]["reused_from"], Value::Null);
}

/// WF-9: it says in words what it may do, starts with reading its own place, and can do no more.
#[test]
fn a_workflow_can_read_its_own_place_and_what_it_asks_for_is_said_in_words() {
    let o = Org::new();
    o.ok("access.create_team", json!({ "name": "Other", "handle": "other" }));
    let text = |may: &str, act: &str| {
        format!("name = 'W'\non = [{{ by_hand = true }}]\n{may}\n[[steps]]\nid = 'a'\nact = {act}\n")
    };
    let make = |team: &str| format!("{{ op = 'tickets.create', input = {{ team = '{team}', title = 'New' }} }}");
    let look = |team: &str| format!("{{ op = 'tickets.list', input = {{ team = '{team}' }} }}");
    let can = |may: &str| {
        let all = json!({ "place": "team:core", "text": text(may, &look("core")) });
        o.ok("workflows.check", all)["abilities"].clone()
    };
    assert_eq!(
        can(""),
        json!([
            "Read team:core",
            "Reach nothing on the network",
            "Spend up to $5.00 in a run, and start up to 120 times an hour"
        ])
    );
    let more = can("may = { write = ['team:other'], reach = ['a.example'], secrets = ['KEY'], deploy = ['shop'] }")
        .to_string();
    for said in ["Change things in team:other", "Reach a.example", "Use the secret KEY", "Deploy to shop"] {
        assert!(more.contains(said), "{said}: {more}");
    }
    // The owner may do all of this. The workflow may not, unless it says so.
    let ends = |may: &str, act: &str| {
        let w = o.on(&text(may, act));
        o.ok("workflows.start", json!({ "workflow": w }));
        o.settle();
        let run = o.ok("runs.get", json!({ "run": o.runs(&w)[0]["id"] }));
        match run["steps"][0]["output"]["items"].as_array() {
            Some(found) => json!(found.len()),
            None => run["run"]["state"].clone(),
        }
    };
    for team in ["core", "other"] {
        o.ok("tickets.create", json!({ "team": team, "title": "Here" }));
    }
    assert_eq!(ends("", &look("core")), 1);
    assert_eq!(ends("", &make("core")), "failed");
    assert_eq!(ends("", &look("other")), "failed");
    assert_eq!(ends("may = { read = ['team:other'] }", &look("other")), 1);
    assert_eq!(ends("may = { write = ['team:other'] }", &make("other")), "succeeded");
    assert_eq!(ends("may = { read = ['team:other'] }", &make("other")), "failed");
}

/// WF-9, J10: nobody can name a channel that does not exist yet. The run that opens one can use it,
/// and no other run can, whatever else both may do.
#[test]
fn a_run_can_use_the_channel_that_it_opened_and_no_other_run_can() {
    let o = Org::new();
    let ends = |may: &str, steps: &str| {
        let w = o.on(&format!("name = 'W'\non = [{{ by_hand = true }}]\nmay = {{ {may} }}\n{steps}"));
        o.ok("workflows.start", json!({ "workflow": w }));
        o.settle();
        let run = o.ok("runs.get", json!({ "run": o.runs(&w)[0]["id"] }));
        (run["run"]["state"].clone(), run["steps"].clone())
    };
    let open = |name: &str| {
        format!("[[steps]]\nid = 'open'\nact = {{ op = 'chat.create_channel', input = {{ name = '{name}' }} }}\n")
    };
    let say = |channel: &str| {
        format!(
            "[[steps]]\nid = 'say'\nact = {{ op = 'chat.post', input = {{ conversation = 'channel:{channel}', text = 'Look here' }} }}\n"
        )
    };
    let (state, steps) = ends("read = ['org']", &(open("incident-7") + &say("{{ steps.open.output.id }}")));
    assert_eq!(state, "succeeded", "{steps:#}");
    let channel = steps[0]["output"]["id"].as_str().unwrap();
    assert_eq!(ends("read = ['org']", &say(channel)).0, "failed", "another run");
    assert_eq!(ends("", &open("incident-8")).0, "failed", "it did not ask for the organization");
}

/// WF-12
#[test]
fn a_failed_step_is_tried_later_and_later_let_go_or_cleaned_up_after() {
    let o = Org::new();
    let fail = |work: &Value| {
        let end = json!({ "attempt": work["attempt"], "ok": false, "by_command": true, "note": "It ended with 1." });
        o.machine("M", "machines.finish", end);
        o.settle();
    };
    let w = o.on("name = 'W'\non = [{ by_hand = true }]\n\
         [[steps]]\nid = 'a'\nrun = 'a'\nretries = 3\nretry_seconds = 60\nmay_fail = true\n\
         [[steps]]\nid = 'b'\nrun = 'b'\n[[steps]]\nid = 'c'\nrun = 'c'\n\
         [[steps]]\nid = 'told'\nafter = 'failure'\nrun = 'told'\n\
         [[steps]]\nid = 'tidy'\ncleanup = true\nrun = 'tidy'\n");
    o.ok("workflows.start", json!({ "workflow": w }));
    o.settle();
    for wait in [1, 2, 4] {
        let first = o.take("M");
        assert_eq!(names(&first), ["a"]);
        fail(&first[0]);
        o.now.set(o.now.get() + wait * MINUTE - 1);
        o.settle();
        assert!(o.take("M").is_empty(), "tried before {wait} minutes");
        o.now.set(o.now.get() + 1);
        o.settle();
    }
    fail(&o.take("M")[0]);
    let next = o.take("M");
    assert_eq!(names(&next), ["b"], "the run goes on although a failed");
    fail(&next[0]);
    // c needs b, so it is skipped. What waits for a failure is not, and cleanup comes last.
    let mut rest = Vec::new();
    loop {
        let now = o.take("M");
        let Some(work) = now.first() else { break };
        rest.push(work["command"].as_str().unwrap().to_owned());
        o.finish(work, &Value::Null);
    }
    let run = o.ok("runs.get", json!({ "run": o.runs(&w)[0]["id"] }));
    assert_eq!((rest, &run["run"]["state"]), (vec!["told".to_owned(), "tidy".to_owned()], &json!("failed")), "{run:#}");
}

/// CI-18: what was used is counted from the times things really took.
#[test]
fn usage_adds_up_by_workflow_place_and_day_and_suggests_what_would_help() {
    let o = Org::new();
    let w = o.on("name = 'Slow'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'a'\n");
    for n in 0..5 {
        o.ok("workflows.start", json!({ "workflow": w }));
        o.settle();
        o.later(4);
        let work = o.take("M");
        for _ in 0..4 {
            o.now.set(o.now.get() + MINUTE / 2);
            o.settle();
            o.machine("M", "machines.renew", json!({ "attempt": work[0]["attempt"] }));
        }
        let end = json!({ "attempt": work[0]["attempt"], "ok": n > 0, "by_command": true });
        o.machine("M", "machines.finish", end);
        o.settle();
    }
    let used = o.ok("usage.get", json!({ "place": "team:core" }));
    let (all, minutes) = (&used["all"], |v: &Value| v.as_u64().unwrap() / MINUTE);
    assert_eq!((&all["runs"], &all["succeeded"], &all["failed"]), (&json!(5), &json!(4), &json!(1)));
    assert_eq!((minutes(&all["waited"]), minutes(&all["worked"])), (20, 10));
    // Two minutes on a small machine, five times.
    assert_eq!(all["cost"], 5 * 2 * 6_000);
    assert_eq!((&used["by_workflow"][0]["name"], &used["by_workflow"][0]["sum"]), (&json!("Slow"), all));
    assert_eq!((&used["by_place"][0]["id"], &used["by_day"][0]["sum"]), (&json!("team:core"), all));
    assert_eq!(used["suggestions"][0]["name"], "Slow", "{used:#}");
}

/// What a run made is told apart from what it changed. Once it worked in a closed place, only those who can
/// read that place are told.
#[test]
fn a_run_lists_what_it_made_and_changed_for_those_who_can_see_it() {
    let o = Org::new();
    let old = o.ok("tickets.create", json!({ "team": "core", "title": "Old" }))["id"].as_str().unwrap().to_owned();
    o.ok("access.create_team", json!({ "name": "Closed", "handle": "closed", "visibility": "private" }));
    let make = |team: &str| format!("{{ op = 'tickets.create', input = {{ team = '{team}', title = 'New' }} }}");
    let w = o.on(&format!(
        "name = 'All'\non = [{{ by_hand = true }}]\nmay = {{ write = ['team:core', 'team:closed'] }}\n\
         [[steps]]\nid = 'open'\nact = {}\n\
         [[steps]]\nid = 'old'\nact = {{ op = 'tickets.update', input = {{ ticket = '{old}', title = 'Older' }} }}\n\
         [[steps]]\nid = 'closed'\nneeds = ['open', 'old']\nact = {}",
        make("core"),
        make("closed"),
    ));
    let run = o.ok("workflows.start", json!({ "workflow": w }))["id"].clone();
    o.settle();
    let made = o.ok("runs.made", json!({ "run": run }))["items"].clone();
    let of = |team: &str, new: bool| {
        let here = |m: &&Value| m["place"] == format!("team:{team}") && m["new"] == new;
        made.as_array().unwrap().iter().filter(here).count()
    };
    assert_eq!((of("core", true), of("closed", true), of("core", false)), (1, 1, 1), "{made}");
    // Someone who can read the place of the run, and not the closed team that it worked in.
    let ana = json!({ "name": "Ana", "kind": "person", "role": "member" });
    let ana = o.ok("access.add_member", ana)["id"].as_str().unwrap().to_owned();
    o.ok("access.give", json!({ "place": "team:core", "to": { "member": ana }, "level": "read" }));
    let seen = o.ask(&Actor::member(&ana, "web"), "runs.made", json!({ "run": run })).unwrap_err();
    assert!(seen.contains("only for those who can read all of it"), "{seen}");
}

/// Counts how often it is asked for who made a workflow what it is.
#[derive(Default)]
struct Asked {
    inner: MemStore,
    times: AtomicUsize,
}
struct Seen<'a>(&'a dyn Snapshot, &'a AtomicUsize);
impl Seen<'_> {
    fn note(&self, key: &[u8]) {
        let table = b"workflow_authors";
        if key.windows(table.len()).any(|w| w == table) {
            self.1.fetch_add(1, Ordering::SeqCst);
        }
    }
}
impl Snapshot for Seen<'_> {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
        self.note(key);
        self.0.get(key)
    }
    fn scan(&self, prefix: &[u8], after: Option<&[u8]>, limit: usize) -> Result<store::Pairs, StoreError> {
        self.note(prefix);
        self.0.scan(prefix, after, limit)
    }
    fn log(&self, after: u64, limit: usize) -> Result<Vec<LogRecord>, StoreError> {
        self.0.log(after, limit)
    }
    fn version(&self) -> u64 {
        self.0.version()
    }
    fn written(&self, since: u64) -> Result<Option<Vec<Vec<u8>>>, StoreError> {
        self.0.written(since)
    }
}
impl Store for Asked {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
        self.inner.transact(realm, &mut |s| decide(&Seen(s, &self.times)))
    }
    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError> {
        self.inner.read(realm, &mut |s| look(&Seen(s, &self.times)))
    }
    fn erase(&self, realm: &str, whether: &mut Whether) -> Result<bool, StoreError> {
        self.inner.erase(realm, whether)
    }
    fn realms(&self) -> Result<Vec<String>, StoreError> {
        self.inner.realms()
    }
    fn listen(&self, heard: Heard) {
        self.inner.listen(heard);
    }
}

/// QUAL-2: hundreds of steps write something each second, one after the other. Where there are
/// thousands of places, what each author of a workflow could do in them takes long to read.
#[test]
fn what_a_step_writes_is_kept_without_looking_up_who_made_its_workflow() {
    let store = Arc::new(Asked::default());
    let o = Org::on_store(store.clone());
    let w = o.on("name = 'A'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'a'\n");
    o.ok("workflows.start", json!({ "workflow": w }));
    o.settle();
    let times = || store.times.swap(0, Ordering::SeqCst);
    times();
    let work = o.take("M").remove(0);
    assert!(times() > 0, "taking a step does not depend on who made it, or this does not count");
    for part in 0..3 {
        o.machine("M", "machines.say", json!({ "attempt": work["attempt"], "part": part, "text": "a line\n" }));
    }
    assert_eq!(times(), 0);
}
