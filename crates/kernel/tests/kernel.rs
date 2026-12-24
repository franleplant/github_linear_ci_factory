//! What the kernel promises every area, shown with a tiny area of its own.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use kernel::engine::Listener;
use kernel::store::{Decide, Heard, Look, MemStore, Store, StoreError, Whether};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

#[derive(Clone, Serialize, Deserialize)]
struct Note {
    id: String,
    text: String,
}
impl Record for Note {
    const TABLE: &'static str = "note";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // Such as `red 7`, where 7 is a position.
        let Some((color, n)) = self.id.split_once(' ') else { return Vec::new() };
        vec![record::index("color", (color, n.parse::<u64>().unwrap()))]
    }
}
#[derive(Serialize, JsonSchema)]
struct Written {}
impl EventType for Written {
    const KIND: &'static str = "note.written";
    const ABOUT: &'static str = "A note was written.";
}
#[derive(Serialize, Deserialize, JsonSchema)]
struct WriteIn {
    id: String,
    /// What to do after writing: `refuse`, `stop`, `send`, `later`, or nothing.
    then: String,
}
struct Write;
impl Operation for Write {
    const NAME: &'static str = "notes.write";
    const TITLE: &'static str = "Write";
    const ABOUT: &'static str = "Writes a note.";
    type In = WriteIn;
    type Out = Value;
}
impl Command for Write {
    fn run(tx: &mut Tx, i: WriteIn) -> Result<Value, Fault> {
        tx.put(&Note { id: i.id.clone(), text: String::new() })?;
        tx.emit(&Scope::org(), &format!("note:{}", i.id), &Written {})?;
        match i.then.as_str() {
            "refuse" => Err(Fault::conflict("Changed its mind.")),
            "stop" => panic!("a defect in an area"),
            "later" => Ok(tx.at("later", &Scope::org(), json!({ "note": i.id }), 100)?.into()),
            "send" => Ok(tx.effect("send", &Scope::org(), json!({ "note": i.id }), 0)?.into()),
            _ => Ok(Value::Null),
        }
    }
}
struct Notes;
#[derive(Serialize, Deserialize, JsonSchema)]
struct Nothing {}
impl Operation for Notes {
    const NAME: &'static str = "notes.list";
    const TITLE: &'static str = "Notes";
    const ABOUT: &'static str = "Lists notes.";
    type In = Nothing;
    type Out = Vec<String>;
}
impl Query for Notes {
    fn run(v: &View, _: Nothing) -> Result<Vec<String>, Fault> {
        Ok(v.list::<Note>(&(), None, 100)?.items.into_iter().map(|n| n.id + &n.text).collect())
    }
}
fn sent(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let id = payload["note"].as_str().unwrap().to_owned();
    let mut n = tx.get::<Note>(&id)?.unwrap();
    // Adding, so that taking the same result twice would show.
    n.text += result.as_str().unwrap();
    tx.put(&n)
}
fn later(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    if payload["note"] == "bad" {
        return Err(Fault::Broken("a defect in a timer".into()));
    }
    sent(tx, payload, &json!("!"))
}
fn refuse_cursed(_: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.subject == "note:cursed" { Err(Fault::conflict("Another area refused.")) } else { Ok(()) }
}
/// Writes down what it hears, in order. Has a defect with some notes until there is one called `mended`.
fn write_down(tx: &mut Tx, h: &tx::Happened) -> Result<(), Fault> {
    let id = h.event.subject.trim_start_matches("note:");
    if tx.get::<Note>(&"mended".to_owned())?.is_none() {
        match id {
            "bad" => return Err(Fault::Broken("a defect in a follower".into())),
            "worse" => panic!("a defect in a follower"),
            _ => {}
        }
    }
    let mut n = tx.get::<Note>(&"heard".to_owned())?.unwrap_or(Note { id: "heard".into(), text: String::new() });
    n.text += &format!(" {id}{}", h.seq);
    tx.put(&n)
}

/// Holds the first commit after `closed` is set until told to go on, so that others line up.
struct Gate {
    inner: MemStore,
    closed: AtomicBool,
    open: std::sync::Mutex<mpsc::Receiver<()>>,
}
impl Store for Gate {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
        if self.closed.swap(false, Ordering::SeqCst) {
            self.open.lock().unwrap().recv().unwrap();
        }
        self.inner.transact(realm, decide)
    }
    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError> {
        self.inner.read(realm, look)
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

struct World {
    engine: Engine,
    gate: Arc<Gate>,
    open: mpsc::Sender<()>,
}
fn world() -> World {
    let registry = Registry::default()
        .command::<Write>()
        .query::<Notes>()
        .event::<Written>()
        .reaction(refuse_cursed)
        .effect("send", sent)
        .timer("later", later)
        .follower("writer", |_, e| Ok(e.kind == "note.written"), write_down);
    let (open, rx) = mpsc::channel();
    let gate = Arc::new(Gate { inner: MemStore::default(), closed: AtomicBool::new(false), open: rx.into() });
    let engine = Engine::new(registry, gate.clone());
    engine
        .system("r", "found", 1, |tx| {
            tx.put(&Member::new("me".into(), "Me".into(), MemberKind::Person, Role::Owner))?;
            Ok(Value::Null)
        })
        .unwrap();
    World { engine, gate, open }
}
impl World {
    fn write(&self, id: &str, then: &str) -> Result<Reply, Fault> {
        self.ask("notes.write", json!({ "id": id, "then": then }))
    }
    fn ask(&self, op: &str, input: Value) -> Result<Reply, Fault> {
        let actor = Actor::member("me", "api");
        self.engine.run("r", Request { actor, op: op.into(), input, key: None, expect: None, preview: false }, 1)
    }
    fn notes(&self) -> Value {
        self.ask("notes.list", json!({})).unwrap().output
    }
}

/// Commands that share a commit are still separate: one that is refused, or that hits a defect,
/// leaves nothing behind for the others to pick up.
#[test]
fn a_command_that_fails_leaves_nothing_in_a_shared_commit() {
    let w = world();
    w.gate.closed.store(true, Ordering::SeqCst);
    std::thread::scope(|s| {
        let mut asked = Vec::new();
        for (id, then) in [("first", ""), ("refused", "refuse"), ("broken", "stop"), ("cursed", ""), ("last", "")] {
            asked.push(s.spawn(|| w.write(id, then).is_ok()));
            // Long enough to be next in line.
            std::thread::sleep(Duration::from_millis(50));
        }
        w.open.send(()).unwrap();
        let went: Vec<bool> = asked.into_iter().map(|a| a.join().unwrap()).collect();
        assert_eq!(went, [true, false, false, false, true]);
    });
    assert_eq!(w.notes(), json!(["first", "last"]));
    let (log, _) = w.engine.look("r", Actor::member("me", "api"), 1, |v| v.log(0, 100)).unwrap();
    assert_eq!(log.len(), 3, "founding, first and last");
    assert_eq!(kernel::log::first_tampered(&log), None);
}

/// G11: a worker that dies is replaced, and the result counts once, whoever brings it.
#[test]
fn work_outside_the_log_has_its_effect_once() {
    let w = world();
    w.write("n", "send").unwrap();
    let take = |worker: &str, now| w.engine.take_effect("r", "send", worker, 100, now).unwrap();
    let first = take("a", 10).unwrap();
    assert_eq!(take("b", 50), None, "a is still working");
    // a goes quiet, so b gets the same work, under the same identifier.
    let second = take("b", 110).unwrap();
    assert_eq!(first.id, second.id);
    assert!(w.engine.finish_effect("r", &second, json!("!"), 120).unwrap());
    assert!(!w.engine.finish_effect("r", &first, json!("!"), 130).unwrap());
    assert_eq!(w.notes(), json!(["n!"]));
    assert_eq!(take("c", 1000), None);
}

/// A command and the bookkeeping around it happen together or not at all, and the command itself
/// has no more access than its actor.
#[test]
fn a_command_within_something_larger_shares_its_commit() {
    let w = world();
    let go = |member: &str, id: &str, then: &str, called_off: bool| {
        let actor = Actor::member(member, "run");
        let input = json!({ "id": id, "then": then });
        let r = Request { actor, op: "notes.write".into(), input, key: None, expect: None, preview: false };
        let note = |id: String| Note { id, text: String::new() };
        let (before, after) = (note(format!("{id}-before")), note(format!("{id}-after")));
        w.engine.run_within(
            "r",
            r,
            1,
            move |tx| if called_off { Err(Fault::conflict("The run was stopped.")) } else { tx.put(&before) },
            move |tx, _| tx.put(&after),
        )
    };
    let seq = go("me", "a", "", false).unwrap().seq;
    assert!(go("me", "b", "refuse", false).is_err());
    assert!(go("me", "c", "", true).is_err());
    assert!(go("stranger", "d", "", false).is_err(), "bookkeeping does not lend its access");
    assert_eq!(w.notes(), json!(["a", "a-after", "a-before"]));
    let (log, _) = w.engine.look("r", Actor::member("me", "api"), 1, |v| v.log(seq - 1, 9)).unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!((log[0].actor.member.as_str(), log[0].op.as_str()), ("me", "notes.write"));
}

/// A timer rings once, not early, and one that fails does not hold up the others.
#[test]
fn a_timer_rings_once_and_a_broken_one_is_put_off() {
    let w = world();
    w.write("bad", "later").unwrap();
    w.write("good", "later").unwrap();
    let ring = |now| w.engine.ring("r", "later", now);
    assert!(!ring(99).unwrap(), "too early");
    let went: Vec<_> = (0..4).map(|_| ring(100)).collect();
    assert_eq!(went.iter().filter(|r| r.is_err()).count(), 1, "{went:?}");
    assert_eq!(went.iter().filter(|r| **r == Ok(true)).count(), 1, "{went:?}");
    assert_eq!(w.notes(), json!(["bad", "good!"]));
    assert!(ring(100 + 60_000).is_err(), "the broken one is tried again later");
    assert_eq!(w.engine.realms().unwrap(), ["r"]);
}

#[test]
fn a_change_based_on_an_old_version_is_refused() {
    let w = world();
    let seq = w.write("n", "").unwrap().seq;
    let with = |expect: u64| {
        let r = Request {
            actor: Actor::member("me", "api"),
            op: "notes.write".into(),
            input: json!({ "id": "n", "then": "" }),
            key: None,
            expect: Some(("note:n".into(), expect)),
            preview: false,
        };
        w.engine.run("r", r, 1)
    };
    let stale = |expect| matches!(with(expect), Err(Fault::Refused(r)) if r.code == kernel::op::RefusalCode::Stale);
    assert!(with(seq).is_ok());
    assert!(stale(seq));
    // Reading it says the position of the log, which later changes to other objects do not make old.
    let read = w.write("other", "").unwrap().seq;
    w.write("other", "").unwrap();
    assert!(!stale(read), "it did not change since");
    assert!(stale(read), "now it did");
    assert!(stale(read + 100), "nobody can have read what has not happened");
}

/// An organization is there before anything happened to it.
#[test]
fn what_never_changed_can_be_changed_by_whoever_read_it() {
    let w = world();
    let read = w.write("other", "").unwrap().seq;
    let write = || {
        let r = Request {
            actor: Actor::member("me", "api"),
            op: "notes.write".into(),
            input: json!({ "id": "n", "then": "" }),
            key: None,
            expect: Some(("note:n".into(), read)),
            preview: false,
        };
        w.engine.run("r", r, 1)
    };
    assert!(write().is_ok());
    assert!(matches!(write(), Err(Fault::Refused(r)) if r.code == kernel::op::RefusalCode::Stale));
}

#[test]
fn the_history_of_one_object_is_newest_first_and_in_pages() {
    let w = world();
    let mut wrote = Vec::new();
    for _ in 0..5 {
        wrote.push(w.write("n", "").unwrap().seq);
        w.write("other", "").unwrap();
    }
    let page = |before| {
        let (seen, _) = w.engine.look("r", Actor::member("me", "api"), 1, |v| v.history("note:n", before, 2)).unwrap();
        seen.into_iter().map(|h| h.seq).collect::<Vec<_>>()
    };
    let (first, second) = (page(None), page(Some(wrote[3])));
    assert_eq!((first, second), (vec![wrote[4], wrote[3]], vec![wrote[2], wrote[1]]));
    assert_eq!(page(Some(wrote[0])), Vec::<u64>::new());
    let (hidden, _) = w.engine.look("r", Actor::nobody("api"), 1, |v| v.history("note:n", None, 9)).unwrap();
    assert!(hidden.is_empty());
}

/// Reading through the changes of the commands before it in the same commit gives what a plain
/// map would: nothing removed comes back, nothing is skipped, and the order holds.
#[test]
fn a_scan_sees_stored_and_changed_notes_in_order() {
    let w = world();
    for i in 0..300 {
        w.write(&format!("{i:03}"), "").unwrap();
    }
    let seen = w
        .engine
        .system("r", "scan", 1, |tx| {
            // Enough removals in front to use up more than one block of what is stored.
            for i in 0..200 {
                tx.remove(&Note { id: format!("{i:03}"), text: String::new() })?;
            }
            tx.put(&Note { id: "150".into(), text: String::new() })?;
            tx.put(&Note { id: "250x".into(), text: String::new() })?;
            let mut all = Vec::new();
            let mut after = None;
            loop {
                let page = tx.list::<Note>(&(), after.as_deref(), 7)?;
                all.extend(page.items.into_iter().map(|n| n.id));
                after = page.next;
                if after.is_none() {
                    return Ok(json!(all));
                }
            }
        })
        .unwrap()
        .output;
    let mut expected: Vec<String> = (200..300).map(|i| format!("{i:03}")).collect();
    expected.extend(["150".into(), "250x".into()]);
    expected.sort();
    assert_eq!(seen, json!(expected));
}

#[test]
fn an_index_can_be_read_from_a_place_in_the_middle() {
    let w = world();
    for id in ["red 1", "red 300", "red 7", "blue 7", "blue 9"] {
        w.write(id, "").unwrap();
    }
    let read = |color: &str, from: u64, limit: usize| {
        let read = |v: &View| v.by_from::<Note>("color", &(color,), &(color, from), limit);
        let page = w.engine.look("r", Actor::member("me", "api"), 1, read).unwrap().0;
        (page.items.into_iter().map(|n| n.id).collect::<Vec<_>>(), page.next.is_some())
    };
    assert_eq!(read("red", 0, 9), (vec!["red 1".into(), "red 7".into(), "red 300".into()], false));
    assert_eq!(read("red", 7, 9), (vec!["red 7".into(), "red 300".into()], false));
    assert_eq!(read("red", 2, 1), (vec!["red 7".into()], true));
    // It never goes on into the next color, nor back.
    assert_eq!(read("blue", 9, 9), (vec!["blue 9".into()], false));
    assert_eq!(read("blue", 10, 9), (vec![], false));
}

/// G13. A store may give the fields of an event back in another order than they were written in,
/// and nothing was altered then. (Which order a library keeps depends on what else is built.)
#[test]
fn the_order_of_fields_is_not_an_alteration() {
    let turned =
        |fields: &[(&str, Value)]| Value::Object(fields.iter().map(|(k, v)| ((*k).into(), v.clone())).collect());
    let record = |data: Value| kernel::log::LogRecord {
        realm: "r".into(),
        seq: 1,
        previous: String::new(),
        at: 1,
        actor: Actor::member("ana", "web"),
        op: "x.y".into(),
        events: vec![Event {
            kind: "x.done".into(),
            subject: "x:1".into(),
            scope: Scope::org(),
            data,
            untrusted: false,
            audited: true,
        }],
        hash: String::new(),
    };
    let (a, b) = (("a", turned(&[("d", json!(1)), ("c", json!(2))])), ("b", json!([3])));
    let (c, d) = (("a", turned(&[("c", json!(2)), ("d", json!(1))])), ("b", json!([3])));
    let first = record(turned(&[a, b])).compute_hash().unwrap();
    assert_eq!(first, record(turned(&[d, c])).compute_hash().unwrap());
    assert_ne!(first, record(turned(&[("a", json!(1))])).compute_hash().unwrap());
}

/// A follower that is broken stops no command, and only what is about the same object waits.
#[test]
fn a_broken_follower_holds_up_only_what_it_fails_at() {
    let w = world();
    let hear = || while w.engine.registry().workers["follow"](&w.engine, "r", 1).unwrap() {};
    let heard = || {
        w.notes().as_array().unwrap().iter().find_map(|n| n.as_str().unwrap().strip_prefix("heard").map(str::to_owned))
    };
    // The first entry of the log founds the organization, so these are 2 to 7.
    for id in ["a", "bad", "b", "worse", "bad", "a"] {
        w.write(id, "").unwrap();
    }
    hear();
    assert_eq!(heard().unwrap(), " a2 b4 a7");
    let behind = || {
        let all = w
            .engine
            .look("r", Actor::nobody("test"), 1, |v| v.as_system("a test", |v| follow::behind(v, 9)))
            .unwrap()
            .0;
        all.into_iter().map(|b| b.happened.seq).collect::<Vec<_>>()
    };
    assert_eq!(behind(), [3, 6, 5]);

    // Still broken a minute later, and nothing is heard twice.
    let again = |now| w.engine.ring("r", "follow.again", now);
    assert!(!again(60_000).unwrap());
    assert!(again(60_001).is_err() && again(60_001).is_err() && !again(60_001).unwrap());
    assert_eq!((heard().unwrap().as_str(), behind()), (" a2 b4 a7", vec![3, 6, 5]));

    // Once it works, it catches up. What is about one object is heard in order.
    w.write("mended", "").unwrap();
    w.write("bad", "").unwrap();
    hear();
    let last = behind()[2];
    assert_eq!(behind(), [3, 6, last, 5], "it could be heard now, but what came before it could not yet");
    while again(200_000).unwrap() {}
    let text = heard().unwrap();
    let at = |x: &str| text.split(' ').position(|t| t == x).unwrap();
    assert!(text.starts_with(" a2 b4 a7 mended") && at("bad3") < at("bad6"), "{text}");
    assert!(at("bad6") < at(&format!("bad{last}")) && at("worse5") > 0, "{text}");
    assert_eq!((text.split(' ').count(), behind()), (9, vec![]));
}

/// However many servers follow at once, each event is heard once.
#[test]
fn many_servers_hear_each_event_once() {
    let w = world();
    std::thread::scope(|s| {
        for t in 0..4 {
            let w = &w;
            s.spawn(move || {
                for n in 0..40 {
                    w.write(&format!("n{t}x{n}y"), "").unwrap();
                    w.engine.registry().workers["follow"](&w.engine, "r", 1).unwrap();
                }
            });
        }
    });
    while w.engine.registry().workers["follow"](&w.engine, "r", 1).unwrap() {}
    let notes = w.notes();
    let heard = notes.as_array().unwrap().iter().find_map(|n| n.as_str().unwrap().strip_prefix("heard")).unwrap();
    let heard: Vec<&str> = heard.split_whitespace().collect();
    let once: std::collections::BTreeSet<_> = heard.iter().collect();
    assert_eq!((heard.len(), once.len()), (160, 160));
}

/// A follower that comes new to a long history does not add a commit for what does not concern it.
#[test]
fn what_concerns_nobody_is_passed_over() {
    let w = world();
    let at = || w.engine.look("r", Actor::nobody("test"), 1, |v| v.position()).unwrap().0;
    let quiet = |n| {
        for _ in 0..n {
            w.engine.system("r", "nothing", 1, |_| Ok(Value::Null)).unwrap();
        }
    };
    let hear = || while w.engine.registry().workers["follow"](&w.engine, "r", 1).unwrap() {};
    quiet(1000);
    w.write("a", "").unwrap();
    quiet(1000);
    let before = at();
    hear();
    assert_eq!(at() - before, 2, "one for the note, and one for having come this far");
    assert!(w.notes().to_string().contains("heard a1002"), "{}", w.notes());
    quiet(20);
    hear();
    assert_eq!(at() - before, 22, "a little that does not concern it is not worth noting");
}

/// Whatever a run is told about counts as read by it, and whoever follows without one leaves no trace.
#[test]
fn what_a_run_is_told_counts_as_read() {
    let w = world();
    w.write("a", "").unwrap();
    let read = || w.engine.look("r", Actor::nobody("system"), 1, |v| v.read_by_run("run1")).unwrap();
    let person = Actor::member("me", "session");
    let run = Actor { run: Some("run1".into()), ..person.clone() };
    let listener = |who: &Actor| Listener { actor: who.clone(), after: 0, only_newest: false };
    let tell = |who: &Actor| w.engine.tell("r", &[listener(who)], 10, 1).unwrap().shown[0].len();
    assert!(tell(&person) > 0);
    let (before, at) = read();
    assert!(before.is_empty());
    assert_eq!(tell(&run), tell(&person));
    assert_eq!(read().0, [Scope::org()].into());
    let after = read().1;
    assert_eq!(after, at + 1);
    tell(&run);
    assert_eq!(read().1, after, "only the first time is noted");
}

/// A note as a later release has it, with one more index.
#[derive(Clone, Serialize, Deserialize)]
struct Indexed {
    id: String,
    text: String,
}
impl Record for Indexed {
    const TABLE: &'static str = "note";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![record::index("length", self.id.len() as u64)]
    }
}

/// What was stored before a type had an index is found in it once it was put again, whichever
/// server does that, and nothing is lost meanwhile.
#[test]
fn what_is_put_again_is_found_in_a_new_index() {
    let store = Arc::new(MemStore::default());
    let old = Engine::new(Registry::default(), store.clone());
    let all = |tx: &mut Tx| {
        (0..250).try_for_each(|n| tx.put(&Note { id: format!("n{n}"), text: "old".into() })).map(|()| Value::Null)
    };
    old.system("r", "old", 1, all).unwrap();
    let servers =
        [(); 2].map(|()| Engine::new(Registry::default().put_again::<Indexed>("notes by length", None), store.clone()));
    let found = || {
        let look = |v: &View| Ok(v.by::<Indexed>("length", &4_u64, None, 1000)?.items.len());
        servers[0].look("r", Actor::nobody("system"), 1, |v| v.as_system("a test", look)).unwrap().0
    };
    assert_eq!(found(), 0);
    let work = |n: usize| servers[n % 2].registry().workers["put_again"](&servers[n % 2], "r", 1).unwrap();
    // Someone changes one of them in the middle.
    assert!(work(0));
    let change = |tx: &mut Tx| tx.put(&Indexed { id: "n249".into(), text: "new".into() }).map(|()| Value::Null);
    servers[1].system("r", "change", 1, change).unwrap();
    assert_eq!((1..10).take_while(|n| work(*n)).count(), 2);
    assert_eq!(found(), 150, "n100 to n249");
    let look = |v: &View| v.as_system("a test", |v| v.get::<Indexed>(&"n249".to_owned()));
    assert_eq!(servers[0].look("r", Actor::nobody("system"), 1, look).unwrap().0.unwrap().text, "new");
}

/// Counting reads one record, sees the changes of the same command, and is not for showing.
#[test]
fn the_nth_record_of_an_index_says_how_many_there_are() {
    let engine = Engine::new(Registry::default(), Arc::new(MemStore::default()));
    let four = &4_u64;
    let run = |tx: &mut Tx| {
        for n in 0..150 {
            tx.put(&Indexed { id: format!("n{:03}", n * 2), text: String::new() })?;
        }
        Ok(Value::Null)
    };
    engine.system("r", "fill", 1, run).unwrap();
    let look = |tx: &mut Tx| {
        let id = |tx: &Tx, n| Ok::<_, Fault>(tx.nth_by::<Indexed>("length", four, n)?.map(|r| r.id));
        assert_eq!(id(tx, 0)?.as_deref(), Some("n000"));
        assert_eq!(id(tx, 149)?.as_deref(), Some("n298"));
        assert_eq!(id(tx, 150)?, None);
        tx.put(&Indexed { id: "n001".into(), text: String::new() })?;
        assert_eq!(id(tx, 1)?.as_deref(), Some("n001"));
        assert_eq!(id(tx, 150)?.as_deref(), Some("n298"));
        Ok(Value::Null)
    };
    engine.system("r", "look", 1, look).unwrap();
    let anyone = |v: &View| v.nth_by::<Indexed>("length", four, 0).map(|_| ());
    assert!(matches!(engine.look("r", Actor::nobody("web"), 1, anyone), Err(Fault::Broken(_))));
}

/// Writes a note that says how often something slow was done for it before.
struct Slowly;
/// By note, because tests run side by side.
static DONE_BEFORE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
impl Operation for Slowly {
    const NAME: &'static str = "notes.slowly";
    const TITLE: &'static str = "Write slowly";
    const ABOUT: &'static str = "Writes a note after doing something slow.";
    type In = WriteIn;
    type Out = String;
}
impl Command for Slowly {
    const PREPARES: bool = true;
    fn prepare(v: &View, i: WriteIn) -> Result<Later, Fault> {
        v.require(&Scope::org(), Level::Write)?;
        Ok(Box::new(move || {
            if i.id == "broken" {
                return Err(Fault::conflict("It did not work."));
            }
            DONE_BEFORE.lock().unwrap().push(i.id.clone());
            Ok(json!(format!("for {}", i.id)))
        }))
    }
    fn run(tx: &mut Tx, i: WriteIn) -> Result<String, Fault> {
        let text = tx.prepared().as_str().unwrap_or("without").to_owned();
        tx.put(&Note { id: i.id, text: text.clone() })?;
        Ok(text)
    }
}

/// What is slow is done before the command, never for a preview or someone who may not, and the
/// command decides for itself if that did not work.
#[test]
fn slow_work_is_done_before_a_command_waits_for_its_turn() {
    let engine = Engine::new(Registry::default().command::<Slowly>(), Arc::new(MemStore::default()));
    let me = |tx: &mut Tx| {
        tx.put(&Member::new("me".into(), "Me".into(), MemberKind::Person, Role::Owner)).map(|()| Value::Null)
    };
    engine.system("r", "found", 1, me).unwrap();
    let ask = |who: &str, id: &str, preview| {
        let (actor, input) = (Actor::member(who, "api"), json!({ "id": id, "then": "" }));
        let r = Request { actor, op: "notes.slowly".into(), input, key: None, expect: None, preview };
        engine.run("r", r, 1).map(|r| r.output)
    };
    assert_eq!(ask("me", "one", false).unwrap(), "for one");
    assert_eq!(ask("me", "seen", true).unwrap(), "without");
    assert_eq!(ask("me", "broken", false).unwrap(), "without");
    assert!(ask("stranger", "two", false).is_err());
    assert_eq!(*DONE_BEFORE.lock().unwrap(), ["one"]);
}

/// Only what an older index has is stored again if that is all the new one can have.
#[test]
fn putting_again_can_be_limited_to_one_index() {
    #[derive(Clone, Serialize, Deserialize)]
    struct Before(Indexed);
    impl Record for Before {
        const TABLE: &'static str = "note";
        type Key = String;
        fn key(&self) -> String {
            self.0.id.clone()
        }
        fn scope(&self) -> Scope {
            Scope::org()
        }
        fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
            if self.0.text == "open" { vec![record::index("open", ())] } else { vec![] }
        }
    }
    let store = Arc::new(MemStore::default());
    let all = |tx: &mut Tx| {
        for n in 0..150 {
            let text = if n % 50 == 0 { "open" } else { "done" };
            tx.put(&Before(Indexed { id: format!("n{:03}", n), text: text.into() }))?;
        }
        Ok(Value::Null)
    };
    Engine::new(Registry::default(), store.clone()).system("r", "old", 1, all).unwrap();
    let engine = Engine::new(Registry::default().put_again::<Indexed>("open notes by length", Some("open")), store);
    while engine.registry().workers["put_again"](&engine, "r", 1).unwrap() {}
    let look = |v: &View| Ok(v.by::<Indexed>("length", &4_u64, None, 1000)?.items.len());
    assert_eq!(engine.look("r", Actor::nobody("system"), 1, |v| v.as_system("a test", look)).unwrap().0, 3);
}

/// QUAL-1: a request notes that its token was used, and does not wait for the commands before it.
#[test]
fn a_question_does_not_wait_for_a_commit() {
    let w = world();
    let hash = kernel::log::sha256_hex(b"secret");
    let token: kernel::access::Token =
        serde_json::from_value(json!({ "hash": hash, "member": "me", "name": "T", "caps": [], "expires": null }))
            .unwrap();
    w.engine.system("r", "setup", 1, move |tx| tx.put(&token).map(|()| Value::Null)).unwrap();
    let used = || {
        let look = |v: &View| v.as_system("a test", |v| v.get::<kernel::access::Token>(&hash));
        w.engine.look("r", Actor::nobody("test"), 1, look).unwrap().0.unwrap().last_used
    };
    w.gate.closed.store(true, Ordering::SeqCst);
    std::thread::scope(|s| {
        let slow = s.spawn(|| w.write("slow", "").is_ok());
        std::thread::sleep(Duration::from_millis(50));
        let (tell, told) = mpsc::channel();
        let w = &w;
        s.spawn(move || {
            for _ in 0..3 {
                assert_eq!(w.engine.sign_in("r", "secret", "api", 1).unwrap().member, "me");
            }
            tell.send(()).unwrap();
        });
        let in_time = told.recv_timeout(Duration::from_secs(5)).is_ok();
        let before = used();
        w.open.send(()).unwrap();
        assert!(slow.join().unwrap() && in_time && before.is_none());
    });
    // Whoever comes next is served, and what was left was done.
    w.write("next", "").unwrap();
    assert_eq!((used(), w.notes()), (Some(1), json!(["next", "slow"])));
}

/// However those who wait and those who do not come together, all of it is done, and nobody is
/// forgotten.
#[test]
fn work_that_is_left_is_done_and_the_line_goes_on() {
    let w = world();
    std::thread::scope(|s| {
        for t in 0..8 {
            let w = &w;
            s.spawn(move || {
                for n in 0..200 {
                    let note = Note { id: format!("left {}", t * 1000 + n), text: String::new() };
                    if (n * 7 + t) % 3 == 0 {
                        w.write(&format!("asked {}", t * 1000 + n), "").unwrap();
                    } else {
                        w.engine.leave("r", "left", 1, move |tx| tx.put(&note).map(|()| Value::Null));
                    }
                }
            });
        }
    });
    w.write("last", "").unwrap();
    let all = |v: &View| v.as_system("a test", |v| v.list::<Note>(&(), None, usize::MAX));
    assert_eq!(w.engine.look("r", Actor::nobody("test"), 1, all).unwrap().0.items.len(), 1601);
}

fn note(id: &str, text: &str) -> Note {
    Note { id: id.into(), text: text.into() }
}
/// QUAL-1: what is known to be new is not looked for in the database, and that changes no answer.
#[test]
fn what_is_new_is_found_once_it_is_saved() {
    let e = Engine::new(Registry::default(), Arc::new(MemStore::default()));
    e.system("r", "make", 1, |tx| {
        let id = tx.new_id();
        assert!(tx.get::<Note>(&id)?.is_none());
        tx.put(&note(&id, "first"))?;
        assert_eq!(tx.get::<Note>(&id)?.unwrap().text, "first");
        tx.is_free::<Note>(&"red 1".to_owned());
        tx.put(&note("red 1", "red"))?;
        // Saved again in the same command, its old place in the index goes.
        tx.put(&note("red 1", "still red"))?;
        assert_eq!(tx.by::<Note>("color", &("red",), None, 10)?.items.len(), 1);
        // Said too late, it changes nothing.
        tx.is_new("red 1");
        assert_eq!(tx.get::<Note>(&"red 1".to_owned())?.unwrap().text, "still red");
        Ok(json!(id))
    })
    .map(|r| {
        let id = r.output.as_str().unwrap().to_owned();
        let found =
            e.look("r", Actor::nobody("test"), 2, |v| v.as_system("to see it", |v| v.get::<Note>(&id))).unwrap().0;
        assert_eq!(found.unwrap().text, "first");
    })
    .unwrap();
}
/// Whoever says wrongly that something is new is caught wherever tests run it.
#[test]
fn what_is_wrongly_called_new_is_noticed() {
    let e = Engine::new(Registry::default(), Arc::new(MemStore::default()));
    e.system("r", "make", 1, |tx| tx.put(&note("a", "")).map(|()| Value::Null)).unwrap();
    let free = e.system("r", "wrong", 2, |tx| {
        tx.is_free::<Note>(&"a".to_owned());
        Ok(Value::Null)
    });
    assert!(matches!(free, Err(Fault::Broken(_))), "{free:?}");
    let new = e.system("r", "wrong", 3, |tx| {
        tx.is_new("a");
        tx.get::<Note>(&"a".to_owned()).map(|_| Value::Null)
    });
    assert!(matches!(new, Err(Fault::Broken(_))), "{new:?}");
}
