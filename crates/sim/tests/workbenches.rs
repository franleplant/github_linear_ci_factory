//! A place to work, from opening it to its last day, with the clock and the machine in hand (CI-20).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::{Minds, Turn};
use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::script::Script;
use sim::world::{self, Pushing};
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use workflows::engine::{Attempt, Doing};
use workflows::runners::SignedIn;
use workflows::vault::Vault;

const MINUTE: u64 = 60_000;
const DAY: u64 = 86_400_000;

struct Org {
    engine: Engine,
    script: Arc<Script>,
    files: Files,
    boss: Actor,
    repo: String,
    machine: String,
    now: Cell<u64>,
    /// What the machine says it is doing.
    doing: RefCell<Vec<Value>>,
}
impl Org {
    /// With a branch `main` and a branch `next`, both at the same commit.
    fn new() -> Self {
        let files = Files::memory();
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), files.clone()).with(Vault::new(vec![[1; 32]]).unwrap());
        let engine = engine.with(Minds::new(script.clone()));
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let (now, doing) = (Cell::new(10_000), RefCell::default());
        let mut o = Org { engine, script, files, boss, repo: String::new(), machine: String::new(), now, doing };
        o.repo = id(&o.ok("code.create", json!({ "name": "shop", "visibility": "private" })));
        o.machine = id(&o.ok("machines.add", json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") })));
        let first = o.push("main", &[]);
        o.push("next", &[first]);
        o
    }
    fn push(&self, branch: &str, parents: &[Oid]) -> Oid {
        let files = &[("requirements.txt", "flask\n"), ("branch", branch)];
        let p = Pushing { repo: &self.repo, branch, from: None, parents, files };
        world::push(&self.engine, &self.files, "r", &self.boss, &p, self.now.get()).unwrap()
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        world::ask(&self.engine, "r", who, op, input, None, self.now.get()).map(|r| r.output)
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.ask(&self.boss, op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn refused(&self, who: &Actor, op: &str, input: Value, why: &str) {
        let said = format!("{:?}", self.ask(who, op, input).expect_err(op));
        assert!(said.contains(why), "{op}: {said}, and not: {why}");
    }
    fn member(&self, name: &str, kind: &str, level: &str) -> Actor {
        let mut input = json!({ "name": name, "kind": kind });
        if kind == "agent" {
            input["sponsor"] = json!({ "member": self.boss.member });
        }
        let id = id(&self.ok("access.add_member", input));
        let grant = json!({ "place": self.place(), "to": { "member": id }, "level": level });
        self.ok("access.give", grant);
        Actor { in_person: true, ..Actor::member(&id, "web") }
    }
    fn place(&self) -> String {
        format!("repo:{}", self.repo)
    }
    fn settle(&self) {
        let (e, now) = (&self.engine, self.now.get());
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, now).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", now).unwrap())
        {}
    }
    fn machine(&self, op: &str, mut input: Value) -> Result<Value, Fault> {
        input["machine"] = self.machine.clone().into();
        input["key"] = "key".into();
        self.ask(&Actor::nobody("api"), op, input)
    }
    /// What the machine is given to do next, once nothing more happens by itself.
    fn take(&self) -> Value {
        self.settle();
        let doing = self.doing.borrow().clone();
        let work = self.machine("machines.take", json!({ "doing": doing })).unwrap()["work"].clone();
        if work.is_object() {
            self.doing.borrow_mut().push(work["attempt"].clone());
        }
        work
    }
    fn open(&self, branch: &str) -> Value {
        self.ok("workbenches.open", json!({ "repo": self.repo, "branch": branch }))
    }
    /// Opens one, and its machine says that it is ready.
    fn opened(&self, branch: &str) -> (String, Value) {
        let d = id(&self.open(branch));
        let work = self.take();
        assert_eq!(work["door"]["id"], d.as_str(), "{work}");
        self.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
        (d, work)
    }
    fn door(&self, d: &str) -> Value {
        self.ok("previews.get", json!({ "preview": d }))
    }
    /// Its machine answers as often as machines do. Says after how many minutes it has to stop.
    fn stops_after(&self, work: &Value, most: u64, used: impl Fn(u64) -> bool) -> Option<u64> {
        for minute in 1..=most {
            for _ in 0..2 {
                self.now.set(self.now.get() + MINUTE / 2);
                self.settle();
                let said = json!({ "attempt": work["attempt"], "used": used(minute) });
                let r = self.machine("machines.renew", said).unwrap();
                if r["go_on"] != true {
                    let d = self.ok("workbenches.list", json!({}));
                    panic!("{minute}: {r} {}", d["items"][0])
                }
                if r["close"] == true {
                    return Some(minute);
                }
            }
        }
        None
    }
    fn send(&self, work: &Value, what: &'static str) -> Result<(), Fault> {
        let kept = self.files.put(&mut what.as_bytes())?;
        let me = SignedIn { machine: self.machine.clone(), key: "key".into() };
        let a: Attempt = serde_json::from_value(work["attempt"].clone()).unwrap();
        let sent = move |tx: &mut Tx| workflows::kept::unpushed(tx, &me, &a, &kept);
        self.engine.system("r", "sent", self.now.get(), sent).map(|_| ())
    }
    /// What a machine gets when it asks for a file while it does this.
    fn fetch(&self, work: &Value, file: &Value) -> Result<String, Fault> {
        let me = SignedIn { machine: self.machine.clone(), key: "key".into() };
        let a: Attempt = serde_json::from_value(work["attempt"].clone()).unwrap();
        let file = file.as_str().unwrap().to_owned();
        let look = |v: &View| workflows::kept::fetch(v, &me, &a, &file).map(|f| f.hash.clone());
        let hash = self.engine.look("r", Actor::nobody("api"), self.now.get(), look)?.0;
        Ok(String::from_utf8(self.files.read(&hash)?).unwrap())
    }
    /// Whoever the workbench acts as.
    fn key(&self, work: &Value) -> Actor {
        let a: Attempt = serde_json::from_value(work["attempt"].clone()).unwrap();
        let look = move |tx: &mut Tx| Ok(serde_json::to_value(Doing::named(tx, &a)?.actor())?);
        serde_json::from_value(self.engine.system("r", "look", self.now.get(), look).unwrap().output).unwrap()
    }
    fn finish(&self, work: &Value) {
        self.machine("machines.finish", json!({ "attempt": work["attempt"], "ok": true })).unwrap();
        self.settle();
    }
}
fn id(of: &Value) -> String {
    of["id"].as_str().unwrap_or_else(|| panic!("{of}")).to_owned()
}

/// It starts ready, stops when nobody uses it, and has what was not pushed when it is opened again.
#[test]
fn a_workbench_stops_when_idle_and_goes_on_where_it_was() {
    let o = Org::new();
    let (d, work) = o.opened("next");
    assert_eq!(work["door"]["kind"], "workbench");
    assert_eq!(work["door"]["branch"], "next");
    assert_eq!(work["door"]["unpushed"], Value::Null);
    assert!(work["setup"].as_str().unwrap().contains("pip install -r requirements.txt"), "{work}");
    assert_eq!(work["env"]["GIT_AUTHOR_NAME"], "Owner");
    assert_eq!(o.door(&d)["state"], "open");
    // Asking again while it is there gives the same one.
    assert_eq!(id(&o.open("next")), d);
    assert_eq!(o.take(), Value::Null);

    // Used for 40 minutes, and then left. It stops half an hour after that.
    o.send(&work, "first").unwrap();
    assert_eq!(o.stops_after(&work, 200, |m| m <= 40), Some(70));
    assert_eq!(o.door(&d)["state"], "stopping");
    // It does not become open again because somebody types now.
    assert_eq!(o.stops_after(&work, 1, |_| true), Some(1));
    o.send(&work, "all of it").unwrap();
    o.finish(&work);
    let closed = o.door(&d);
    assert_eq!((&closed["state"], &closed["note"]), (&json!("closed"), &json!("Nobody used it for 30 minutes.")));
    assert_eq!(closed["workbench"]["kept_until"], o.now.get() + 14 * DAY);

    let (again, work) = o.opened("next");
    assert_eq!(again, d);
    let file = work["door"]["unpushed"].clone();
    assert_eq!(o.fetch(&work, &file).unwrap(), "all of it");
    // Not even while it is used all the time does it go on for longer than it may.
    assert_eq!(o.stops_after(&work, 1000, |_| true), Some(8 * 60));
}

/// What was not pushed is there until its last day, and then it is gone. Opening it starts that anew.
#[test]
fn what_was_not_pushed_is_kept_for_the_days_that_were_said() {
    let o = Org::new();
    let (d, work) = o.opened("next");
    o.send(&work, "work").unwrap();
    o.ok("previews.close", json!({ "preview": d }));
    o.finish(&work);
    let ends = o.now.get() + 14 * DAY;
    o.now.set(ends - DAY);
    let (_, work) = o.opened("next");
    o.ok("previews.close", json!({ "preview": d }));
    o.finish(&work);
    o.now.set(ends);
    o.settle();
    assert_eq!(o.door(&d)["state"], "closed", "the first closing no longer counts");
    o.now.set(ends + 13 * DAY);
    o.settle();
    o.refused(&o.boss, "previews.get", json!({ "preview": d }), "NotFound");
    let (new, work) = o.opened("next");
    assert!(new != d && work["door"]["unpushed"] == Value::Null);
    o.refused(&o.boss, "workbenches.remove", json!({ "workbench": new }), "still open");
    o.ok("previews.close", json!({ "preview": new }));
    o.finish(&work);
    o.ok("workbenches.remove", json!({ "workbench": new }));
    o.refused(&o.boss, "previews.get", json!({ "preview": new }), "NotFound");
}

/// A machine that is gone does not hold a workbench, and what it sent before is still there.
#[test]
fn a_machine_that_does_not_answer_loses_nothing_that_it_sent() {
    let o = Org::new();
    let (d, work) = o.opened("next");
    o.send(&work, "before").unwrap();
    o.ok("previews.close", json!({ "preview": d }));
    assert_eq!(o.door(&d)["state"], "stopping");
    o.now.set(o.now.get() + 10 * MINUTE);
    o.settle();
    assert_eq!(o.door(&d)["state"], "closed");
    let (_, work) = o.opened("next");
    assert_eq!(o.fetch(&work, &work["door"]["unpushed"]).unwrap(), "before");
}

/// G8. One needs to be able to change the code, and it is for whoever opened it and nobody else.
#[test]
fn a_workbench_is_for_one_person_who_may_change_the_code() {
    let o = Org::new();
    let (ada, eve) = (o.member("Ada", "person", "write"), o.member("Eve", "person", "read"));
    let bot = o.member("Bot", "agent", "write");
    let which = json!({ "repo": o.repo, "branch": "next" });
    o.refused(&eve, "workbenches.open", which.clone(), "takes write access");
    o.refused(&bot, "workbenches.open", which.clone(), "Only a person");
    o.refused(&ada, "workbenches.open", json!({ "repo": o.repo, "branch": "none" }), "branch");

    let hers = id(&o.ask(&ada, "workbenches.open", which).unwrap());
    let work = o.take();
    o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
    o.send(&work, "hers").unwrap();
    // Each has their own, also on the same branch.
    let mine = id(&o.open("next"));
    assert_ne!(mine, hers);
    let other = o.take();
    o.refused(&eve, "previews.enter", json!({ "preview": hers }), "Only whoever opened");
    // Not even who manages everything gets in. They can stop it.
    o.refused(&o.boss, "previews.enter", json!({ "preview": hers }), "Only whoever opened");
    o.ask(&ada, "previews.enter", json!({ "preview": hers })).unwrap();
    o.refused(&eve, "previews.close", json!({ "preview": hers }), "");
    // The work that was not pushed is given to its own machine, and to no other.
    let again = |d: &str, work: &Value, who: &Actor| {
        o.ask(who, "previews.close", json!({ "preview": d })).unwrap();
        o.finish(work);
        o.ask(who, "previews.start_again", json!({ "preview": d })).unwrap();
        o.take()
    };
    // She can take it out, and nobody else can.
    let taken = |who: &Actor| {
        let look = |v: &View| workflows::workbenches::take_out(v, &hers).map(|(name, f)| (name, f.hash));
        o.engine.look("r", who.clone(), o.now.get(), look).map(|r| r.0)
    };
    let (name, hash) = taken(&ada).unwrap();
    assert_eq!((name.as_str(), o.files.read(&hash).unwrap()), ("next.bundle", b"hers".to_vec()));
    assert!([&o.boss, &eve, &bot, &o.key(&work)].into_iter().all(|who| taken(who).is_err()));
    let work = again(&hers, &work, &ada);
    let file = work["door"]["unpushed"].clone();
    assert_eq!(o.fetch(&work, &file).unwrap(), "hers");
    assert!(o.fetch(&other, &file).is_err());

    let names = |who: &Actor, input: Value| {
        let page = o.ask(who, "workbenches.list", input).unwrap();
        page["items"].as_array().unwrap().iter().map(id).collect::<Vec<_>>()
    };
    assert_eq!(names(&ada, json!({ "mine": true })), std::slice::from_ref(&hers));
    assert_eq!(names(&o.boss, json!({ "place": o.place() })).len(), 2);
    assert_eq!(o.ok("previews.list", json!({ "place": o.place() }))["items"], json!([]));
    // Whoever loses the access loses the workbench, though they opened it.
    let gone = json!({ "place": o.place(), "to": { "member": ada.member }, "level": "none" });
    o.ok("access.give", gone);
    assert!(o.ask(&ada, "previews.enter", json!({ "preview": hers })).is_err());
}

/// The key of a workbench reads its own repository, pushes to it, and that is all.
#[test]
fn a_workbench_can_do_no_more_than_read_its_repository_and_push() {
    let o = Org::new();
    let other = id(&o.ok("code.create", json!({ "name": "other", "visibility": "private" })));
    let (_, work) = o.opened("next");
    let me = o.key(&work);
    assert_eq!(me.member, o.boss.member);
    o.ask(&me, "code.repository", json!({ "repo": o.repo })).unwrap();
    assert!(o.ask(&me, "code.repository", json!({ "repo": other })).is_err());
    let team = json!({ "name": "T", "handle": "t" });
    assert!(o.ask(&me, "access.create_team", team).is_err());
    let set = json!({ "place": o.place(), "name": "KEY", "value": "a long secret" });
    assert!(o.ask(&me, "secrets.set", set).is_err());
    assert!(o.ask(&me, "workbenches.open", json!({ "repo": o.repo, "branch": "main" })).is_err());
    // Not even to its repository can it do anything else that whoever opened it may do.
    o.refused(&me, "code.edit_repository", json!({ "repo": o.repo, "description": "Changed" }), "Forbidden");
    o.ok("code.edit_repository", json!({ "repo": o.repo, "description": "Changed" }));
}

/// G8, G14. It pushes to its own branch for whoever opened it, and to nothing else.
#[test]
fn a_workbench_pushes_to_its_own_branch_and_to_nothing_else() {
    let o = Org::new();
    let text = "name = 'Heard'\non = [{ event = 'branch.moved', when = \"event.by == 'person'\" }]\n[[steps]]\nid = 'a'\nrun = 'a'\n";
    let heard = id(&o.ok("workflows.save", json!({ "place": o.place(), "text": text, "on": true })));
    let runs = || o.ok("runs.list", json!({ "workflow": heard }))["items"].as_array().unwrap().clone();
    let ada = o.member("Ada", "person", "write");
    let tip = |branch: &str| {
        let b = o.ok("code.branches", json!({ "repo": o.repo }));
        let b = b["items"].as_array().unwrap().iter().find(|b| b["name"] == branch).unwrap_or_else(|| panic!("{b}"));
        b["commit"].as_str().unwrap().parse::<Oid>().unwrap()
    };
    let push = |who: &Actor, branch: &str, from: Option<Oid>, on: Oid| {
        let p = Pushing { repo: &o.repo, branch, from, parents: &[on], files: &[("a", branch)] };
        world::push(&o.engine, &o.files, "r", who, &p, o.now.get()).map_err(|e| format!("{e:?}"))
    };
    o.ask(&ada, "workbenches.open", json!({ "repo": o.repo, "branch": "next" })).unwrap();
    let work = o.take();
    o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
    let me = o.key(&work);
    let (main, next) = (tip("main"), tip("next"));

    let new = push(&me, "next", Some(next), next).unwrap();
    assert_eq!(tip("next"), new);
    // It counts as something that she did, and not as the work of a workflow.
    o.settle();
    assert_eq!(runs().len(), 1);
    assert_eq!((&runs()[0]["cause"]["event"]["actor"], &runs()[0]["cause"]["run"]), (&json!(ada.member), &Value::Null));
    for (branch, from) in [("main", Some(main)), ("fresh", None)] {
        let said = push(&me, branch, from, main).unwrap_err();
        assert!(said.contains("only to its own branch, next"), "{said}");
    }
    let moves = json!([{ "name": "refs/tags/next", "from": null, "to": new }]);
    o.refused(&me, "code.push", json!({ "repo": o.repo, "moves": moves }), "only to its own branch, next");
    // She can push there herself all the time, and it cannot once she may not.
    push(&ada, "fresh", None, main).unwrap();
    o.ok("access.give", json!({ "place": o.place(), "to": { "member": ada.member }, "level": "read" }));
    let said = push(&me, "next", Some(new), new).unwrap_err();
    assert!(said.contains("Forbidden"), "{said}");
}

/// G14. On a branch with something from outside that nobody accepted, it cannot push. Elsewhere it is not
/// offered such a branch.
#[test]
fn a_workbench_with_something_from_outside_cannot_push() {
    let o = Org::new();
    let outside = Actor { run: Some("1".into()), untrusted: true, ..o.boss.clone() };
    let evil = {
        let p = Pushing { repo: &o.repo, branch: "evil", from: None, parents: &[], files: &[("a", "evil")] };
        world::push(&o.engine, &o.files, "r", &outside, &p, o.now.get()).unwrap()
    };
    let clean = |me: &Actor| {
        let look = |v: &View| workflows::workbenches::stays_clean(v);
        o.engine.look("r", me.clone(), o.now.get(), look).unwrap().0
    };
    let (_, work) = o.opened("next");
    assert!(clean(&o.key(&work)));
    assert!(!clean(&o.boss));
    // Pushing to its own branch does not count as having read the other one.
    let next = o.push("later", &[]);
    let (_, later) = o.opened("later");
    let me = o.key(&later);
    let p = Pushing { repo: &o.repo, branch: "later", from: Some(next), parents: &[next], files: &[("a", "more")] };
    world::push(&o.engine, &o.files, "r", &me, &p, o.now.get()).unwrap();
    assert!(clean(&me));
    let (d, work) = o.opened("evil");
    let me = o.key(&work);
    assert!(me.untrusted && !clean(&me));
    let p = Pushing { repo: &o.repo, branch: "evil", from: Some(evil), parents: &[evil], files: &[("a", "more")] };
    let said = world::push(&o.engine, &o.files, "r", &me, &p, o.now.get()).unwrap_err();
    assert!(format!("{said:?}").contains("from outside that nobody accepted"), "{said:?}");
    // It stays like that when it is opened again.
    o.ok("previews.close", json!({ "preview": d }));
    o.finish(&work);
    assert_eq!(o.door(&d)["workbench"]["untrusted"], true);
}

/// Nothing starts a workbench but somebody who opens it, and the workflow that describes it says so.
#[test]
fn what_a_workbench_is_like_is_a_workflow_that_nothing_starts() {
    let o = Org::new();
    let (d, work) = o.opened("next");
    let w = o.door(&d)["workflow"].clone();
    o.refused(&o.boss, "workflows.start", json!({ "workflow": w }), "cannot be started by hand");
    o.ok("previews.close", json!({ "preview": d }));
    o.finish(&work);
    // The next one is as the workflow says by then.
    let text =
        "name = 'Workbenches'\n[[steps]]\nid = 'w'\nimage = 'alpine'\nworkbench = { idle = 5, keep = 1, hours = 1 }\n";
    o.ok("workflows.save", json!({ "workflow": w, "text": text, "on": true }));
    let (_, work) = o.opened("next");
    assert_eq!(work["image"], "alpine");
    assert_eq!(o.stops_after(&work, 60, |_| false), Some(5));
    let bad = "name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'w'\nworkbench = { idle = 1 }\n";
    let told = o.ok("workflows.check", json!({ "place": o.place(), "text": bad })).to_string();
    assert!(told.contains("nothing starts it") && told.contains("workbench.idle"), "{told}");
}

/// CI-14. A run may take an hour if its workflow does not say more. A preview is there for longer.
#[test]
fn a_preview_stays_open_for_as_long_as_it_says() {
    let o = Org::new();
    let text = "name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'p'\nrun = 'serve'\npreview = { port = 80, hours = 3 }\n";
    let w = id(&o.ok("workflows.save", json!({ "place": o.place(), "text": text, "on": true })));
    o.ok("workflows.start", json!({ "workflow": w }));
    let work = o.take();
    o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
    let state = || o.ok("previews.list", json!({ "place": o.place() }))["items"][0]["state"].clone();
    assert_eq!(o.stops_after(&work, 3 * 60 - 1, |_| false), None);
    assert_eq!(state(), "open");
    o.now.set(o.now.get() + MINUTE);
    o.settle();
    assert_eq!(state(), "closed");
}

/// G14, CI-20. A secret is for one person, once somebody who manages it said that they may read it.
#[test]
fn a_workbench_has_a_secret_only_if_it_was_allowed_for_that_person() {
    let o = Org::new();
    let (ada, eve) = (o.member("Ada", "person", "write"), o.member("Eve", "person", "manage"));
    let reader = o.member("Rob", "person", "read");
    let bot = o.member("Bot", "agent", "write");
    let set = |place: &str, name: &str, value: &str, branches: Value| {
        o.ok("secrets.set", json!({ "place": place, "name": name, "value": value, "branches": branches }))
    };
    set(&o.place(), "SHOP_KEY", "the value of it", json!([]));
    set("org", "SHARED_KEY", "a shared value", json!([]));
    set(&o.place(), "MAIN_KEY", "only for main", json!(["main"]));
    let allow =
        |who: &str, secret: &str| json!({ "repo": o.repo, "member": who, "secret": secret, "they_can_read_it": true });
    let hers = |secret: &str| allow(&ada.member, secret);
    o.refused(&o.boss, "workbenches.allow_secret", hers("SHOP_KEY"), "Open one first");
    // The names given to the machine, and the values it gets for them.
    let opens = |who: &Actor, branch: &str| {
        let d = o.ask(who, "workbenches.open", json!({ "repo": o.repo, "branch": branch })).unwrap();
        let work = o.take();
        let values = o.machine("machines.secrets", json!({ "attempt": work["attempt"] })).unwrap()["values"].clone();
        o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
        let shown = o.door(&id(&d))["workbench"]["secrets"].as_array().map_or(0, Vec::len);
        assert_eq!((shown, work["secrets"].as_array().unwrap().len()), (values.as_object().unwrap().len(), shown));
        o.ask(who, "previews.close", json!({ "preview": d["id"] })).unwrap();
        o.finish(&work);
        values
    };
    assert_eq!(opens(&ada, "main"), json!({}));

    // Who may allow it, and what they have to know.
    let blind = json!({ "repo": o.repo, "member": ada.member, "secret": "SHOP_KEY" });
    o.refused(&o.boss, "workbenches.allow_secret", blind, "can read its value and keep it");
    o.refused(&ada, "workbenches.allow_secret", hers("SHOP_KEY"), "");
    let program = Actor { in_person: false, ..eve.clone() };
    o.refused(&program, "workbenches.allow_secret", hers("SHOP_KEY"), "NeedsPerson");
    o.refused(&eve, "workbenches.allow_secret", hers("SHARED_KEY"), "");
    o.refused(&eve, "workbenches.allow_secret", allow(&reader.member, "SHOP_KEY"), "Only a person who can change");
    o.refused(&eve, "workbenches.allow_secret", allow(&bot.member, "SHOP_KEY"), "Only a person who can change");
    o.ask(&eve, "workbenches.allow_secret", hers("SHOP_KEY")).unwrap();
    o.ask(&eve, "workbenches.allow_secret", hers("MAIN_KEY")).unwrap();
    o.ok("workbenches.allow_secret", hers("SHARED_KEY"));

    // Only her, and only on the branches that a secret is for.
    let all = json!({ "SHOP_KEY": "the value of it", "SHARED_KEY": "a shared value", "MAIN_KEY": "only for main" });
    assert_eq!(opens(&ada, "main"), all);
    assert_eq!(opens(&ada, "next"), json!({ "SHOP_KEY": "the value of it", "SHARED_KEY": "a shared value" }));
    assert_eq!(opens(&eve, "main"), json!({}));

    // Someone changes what runs in it, so it has to be allowed again.
    let w = o.ok("workflows.list", json!({ "place": o.place() }))["items"][0].clone();
    let text = o.ok("workflows.get", json!({ "workflow": w["id"] }))["version"]["text"].as_str().unwrap().to_owned();
    let save = |who: &Actor, text: &str| {
        o.ask(who, "workflows.save", json!({ "workflow": w["id"], "text": text, "on": true })).unwrap()
    };
    save(&eve, &text.replacen("workbench = ", "env = { SAY = 'hello' }\nworkbench = ", 1));
    let holds = || {
        let all = o.ok("workbenches.secrets", json!({ "place": o.place() }))["items"].clone();
        assert!(!all.to_string().contains("value"), "{all}");
        all.as_array().unwrap().iter().filter(|e| e["holds"] == true).count()
    };
    assert_eq!((holds(), opens(&ada, "main")), (0, json!({})));
    o.ask(&eve, "workbenches.allow_secret", hers("SHOP_KEY")).unwrap();
    assert_eq!((holds(), opens(&ada, "main")), (1, json!({ "SHOP_KEY": "the value of it" })));

    // Taken away, or removed and made anew, it is not hers any more.
    let take = json!({ "repo": o.repo, "member": ada.member, "secret": "SHOP_KEY" });
    o.refused(&ada, "workbenches.take_secret", take.clone(), "");
    o.ask(&eve, "workbenches.take_secret", take).unwrap();
    assert_eq!(opens(&ada, "main"), json!({}));
    o.ask(&eve, "workbenches.allow_secret", hers("SHOP_KEY")).unwrap();
    o.ok("secrets.remove", json!({ "place": o.place(), "name": "SHOP_KEY" }));
    set(&o.place(), "SHOP_KEY", "another value", json!([]));
    assert_eq!(opens(&ada, "main"), json!({}));

    // Never with something from outside that nobody accepted.
    o.ask(&eve, "workbenches.allow_secret", hers("SHOP_KEY")).unwrap();
    assert_eq!(opens(&ada, "main"), json!({ "SHOP_KEY": "another value" }));
    let outside = Actor { run: Some("1".into()), untrusted: true, ..o.boss.clone() };
    let p = Pushing { repo: &o.repo, branch: "evil", from: None, parents: &[], files: &[("a", "evil")] };
    world::push(&o.engine, &o.files, "r", &outside, &p, o.now.get()).unwrap();
    assert_eq!(opens(&ada, "evil"), json!({}));
}

/// An agent that works in the repository, a workflow that starts it, and the description of workbenches there.
struct Agent {
    o: Org,
    member: String,
    workflow: String,
}
impl Agent {
    fn new() -> Self {
        let o = Org::new();
        let (d, work) = o.opened("main");
        o.ok("previews.close", json!({ "preview": d }));
        o.finish(&work);
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model], "uses": ["agents"] });
        o.ok("providers.connect", input);
        let text = format!(
            "name = 'Coder'\ninstructions = 'Code.'\nhands = ['run', 'change']\n\
             tools = ['workbenches.open', 'previews.close', 'code.*']\nmay = {{ write = ['{}'] }}\n",
            o.place()
        );
        let a = o.ok("agents.save", json!({ "text": text }));
        let member = id(&a["agent"]);
        let text = format!(
            "name = 'Do'\non = [{{ by_hand = true }}]\nmay = {{ write = ['{}'] }}\n[[steps]]\nid = 'do'\n\
             [steps.agent]\nagent = 'Coder'\ntask = 'Do it.'\n",
            o.place()
        );
        let w = o.ok("workflows.save", json!({ "place": o.place(), "text": text, "on": true }));
        Agent { workflow: id(&w), member, o }
    }
    /// Starts it, and lets it open a workbench on `next` and want a command done there.
    fn begins(&self) -> (String, String, Value) {
        let open = json!({ "operation": "workbenches.open", "input": { "repo": self.o.repo, "branch": "next" } });
        self.o.script.says(vec![vec![("use", open)], self.runs("make")]);
        let run = id(&self.o.ok("workflows.start", json!({ "workflow": self.workflow })));
        let work = self.o.take();
        let d = work["door"]["id"].as_str().unwrap_or_else(|| panic!("{work} {}", self.heard())).to_owned();
        (run, d, work)
    }
    fn runs(&self, command: &'static str) -> Vec<(&'static str, Value)> {
        vec![("run", json!({ "command": command }))]
    }
    /// The last thing that the agent was told.
    fn heard(&self) -> String {
        match self.o.script.heard.lock().unwrap().last().and_then(|a| a.turns.last().cloned()) {
            Some(Turn::Results(all)) => all.into_iter().map(|d| d.text).collect(),
            other => format!("{other:?}"),
        }
    }
    fn errand(&self, work: &Value) -> Value {
        self.o.machine("machines.errand", json!({ "attempt": work["attempt"] })).unwrap()["errand"].clone()
    }
    /// The machine did what is wanted, and the agent goes on with `next`.
    fn did(&self, work: &Value, text: &str, next: Vec<(&'static str, Value)>) {
        self.o.script.says(vec![next]);
        let number = self.errand(work)["number"].clone();
        let said = json!({ "attempt": work["attempt"], "number": number, "text": text });
        assert_eq!(self.o.machine("machines.errand_done", said).unwrap()["counted"], true);
        self.o.settle();
    }
    fn finishes(&self) -> Vec<(&'static str, Value)> {
        vec![("finish", json!({ "outcome": "done", "summary": "Done.", "produced": [] }))]
    }
    fn closes(&self, work: &Value) -> bool {
        self.o.machine("machines.renew", json!({ "attempt": work["attempt"] })).unwrap()["close"] == true
    }
}

/// CI-20. What an agent opens is a part of its run: its tools work there, within its limits and from its
/// budgets, and it closes with the run. The next run goes on where it was.
#[test]
fn an_agent_works_in_a_workbench_as_a_part_of_its_run() {
    let a = Agent::new();
    let o = &a.o;
    o.ok("budgets.set", json!({ "budget": format!("agent:{}", a.member), "dollars": 5 }));
    let (run, d, work) = a.begins();
    assert_eq!((&work["door"]["branch"], &work["door"]["agent"]), (&json!("next"), &json!(true)));
    assert_eq!(work["env"]["GIT_AUTHOR_NAME"], "Coder");
    let door = o.door(&d);
    assert_eq!((&door["opened_by"]["member"], &door["opened_by"]["run"]), (&json!(a.member), &json!(run)));
    let behind = o.ok("runs.get", json!({ "run": door["run"] }))["run"].clone();
    assert_eq!(behind["cause"]["run"], json!(run));
    let draws = behind["draws"].to_string();
    assert!(draws.contains(&format!("run:{run}")) && draws.contains(&format!("agent:{}", a.member)), "{draws}");
    // It can do there what the agent may do, and what any workbench can, whichever is less.
    let key = o.key(&work);
    assert_eq!(key.member, a.member);
    let other = id(&o.ok("code.create", json!({ "name": "other", "visibility": "private" })));
    o.refused(&key, "code.branches", json!({ "repo": other }), "NotFound");
    o.refused(&key, "workflows.start", json!({ "workflow": a.workflow }), "");
    // Nobody else gets in, and nobody can say that the agent did.
    o.refused(&o.boss, "previews.enter", json!({ "preview": d }), "Only whoever opened");
    o.refused(&Actor::member(&a.member, "mcp"), "previews.enter", json!({ "preview": d }), "Only whoever opened");
    let outside = Actor::member(&a.member, "mcp");
    let open = json!({ "repo": o.repo, "branch": "main" });
    o.refused(&outside, "workbenches.open", open, "an agent in a run in Plumbline");

    // It waits until the machine is ready, and hears what came of it.
    o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
    assert_eq!(a.errand(&work)["what"]["run"]["command"], "make");
    a.did(&work, "made", vec![("read", json!({ "path": "a.txt" }))]);
    assert_eq!(a.heard(), "made");
    assert_eq!(a.errand(&work)["what"]["read"]["path"], "a.txt");
    assert_eq!(o.take(), Value::Null, "the agent needs no other machine");
    assert!(!a.closes(&work));
    o.now.set(o.now.get() + MINUTE / 2);
    a.did(&work, "text", a.finishes());
    assert_eq!(o.ok("runs.get", json!({ "run": run }))["run"]["state"], "succeeded");
    assert!(a.closes(&work));
    o.send(&work, "its work").unwrap();
    o.finish(&work);
    let door = o.door(&d);
    assert_eq!((&door["state"], &door["note"]), (&json!("closed"), &json!("The run it was a part of ended.")));
    let spent = o.ok("budgets.get", json!({ "budget": format!("agent:{}", a.member) }));
    assert!(spent["budget"]["spent"].as_u64().unwrap() > 0, "{spent}");

    // Another run goes on with it, and then goes back to a machine of its own.
    let (_, again, work) = a.begins();
    assert_eq!(again, d);
    assert_eq!(o.fetch(&work, &work["door"]["unpushed"].clone()).unwrap(), "its work");
    o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
    o.script.says(vec![vec![("use", json!({ "operation": "previews.close", "input": { "preview": d } }))]]);
    a.did(&work, "made", a.runs("elsewhere"));
    assert!(a.closes(&work));
    o.finish(&work);
    let own = o.take();
    assert_eq!((&own["door"], &a.errand(&own)["what"]["run"]["command"]), (&Value::Null, &json!("elsewhere")));
}

/// CI-20, ACC-14, FAC-17. The agent hears it if its workbench is gone, and whatever comes from outside
/// into one of the two is in the other as well.
#[test]
fn a_workbench_of_an_agent_shares_what_happens_to_its_run() {
    let a = Agent::new();
    let o = &a.o;
    let (run, d, work) = a.begins();
    o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
    // A person who manages the repository can close it.
    o.script.says(vec![a.runs("more")]);
    o.ok("previews.close", json!({ "preview": d }));
    assert!(a.closes(&work));
    o.script.says(vec![a.finishes()]);
    o.finish(&work);
    let heard: Vec<String> = o
        .script
        .heard
        .lock()
        .unwrap()
        .iter()
        .filter_map(|k| match k.turns.last() {
            Some(Turn::Results(all)) => Some(all.iter().map(|r| r.text.clone()).collect()),
            _ => None,
        })
        .collect();
    assert!(heard.iter().any(|t| t.contains("nobody knows how far it got. Closed by Owner.")), "{heard:?}");
    assert!(heard.last().unwrap().contains("Open it again to go on"), "{heard:?}");
    assert_eq!(o.ok("runs.get", json!({ "run": run }))["run"]["state"], "succeeded");

    // Something in it is connected to an address outside, so its run cannot be relied on either.
    let (run, _, work) = a.begins();
    o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
    o.machine("machines.renew", json!({ "attempt": work["attempt"], "reaches": "example.com" })).unwrap();
    let outside = |run: &str| o.engine.look("r", o.boss.clone(), 10, |v| v.is_untrusted_run(run)).unwrap().0;
    assert!(!outside(&run));
    a.did(&work, "read", a.runs("again"));
    assert!(outside(&run));

    // When the run is paused, the workbench is given time to send what is not pushed, but not in an emergency.
    o.ok("runs.pause", json!({ "run": run }));
    assert!(a.closes(&work));
    o.finish(&work);
    o.ok("runs.cancel", json!({ "run": run }));
    let (_, d, work) = a.begins();
    o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
    o.ok("agents.stop_all", json!({ "place": o.place() }));
    o.settle();
    assert_eq!(o.door(&d)["state"], "closed");
    assert_eq!(o.machine("machines.renew", json!({ "attempt": work["attempt"] })).unwrap()["go_on"], false);
}

/// CI-20, ADM-2. Someone who can only read needs a policy that says so, and then nothing gets out of their
/// workbench but what they take out themselves.
#[test]
fn readers_open_a_workbench_where_policy_says_so() {
    let o = Org::new();
    let rob = o.member("Rob", "person", "read");
    let open = json!({ "repo": o.repo, "branch": "next" });
    let says = |place: &str, may: Value| {
        let allows = json!({ "readers_open_workbenches": may });
        o.ok("policy.set", json!({ "place": place, "allows": allows, "reason": "To try things" }));
        let seen = o.ask(&rob, "policy.get", json!({ "place": o.place() })).unwrap();
        seen["readers_open_workbenches"] == true
    };
    o.refused(&rob, "workbenches.open", open.clone(), "or a policy that lets people who can read it");
    assert!(says(&o.place(), json!(true)));
    // Whoever makes the workflow that describes them has to be able to change the code.
    o.refused(&rob, "workbenches.open", open.clone(), "has to open one first");
    let (d, work) = o.opened("main");
    o.ok("previews.close", json!({ "preview": d }));
    o.finish(&work);
    assert!(!says("org", json!(false)));
    o.refused(&rob, "workbenches.open", open.clone(), "takes write access");
    assert!(says("org", json!(true)) && says(&o.place(), Value::Null));
    assert!(!says(&o.place(), json!(false)));
    o.refused(&rob, "workbenches.open", open.clone(), "takes write access");
    assert!(says(&o.place(), Value::Null));

    let d = o.ask(&rob, "workbenches.open", open.clone()).unwrap();
    let work = o.take();
    o.machine("machines.ready", json!({ "attempt": work["attempt"] })).unwrap();
    assert_eq!((&d["workbench"]["reads_only"], &d["workbench"]["untrusted"]), (&json!(true), &json!(true)));
    let me = o.key(&work);
    assert_eq!(me.member, rob.member);
    let tip = d["contents"]["commit"].as_str().unwrap().parse::<Oid>().unwrap();
    let push = || {
        let p = Pushing { repo: &o.repo, branch: "next", from: Some(tip), parents: &[tip], files: &[("a", "b")] };
        format!("{:?}", world::push(&o.engine, &o.files, "r", &me, &p, o.now.get()).unwrap_err())
    };
    assert!(push().contains("from outside that nobody accepted"), "{}", push());
    o.send(&work, "mine").unwrap();
    o.ask(&rob, "previews.close", json!({ "preview": d["id"] })).unwrap();
    o.finish(&work);

    // What a reader made does not become trusted when they may change the code later.
    o.ok("access.give", json!({ "place": o.place(), "to": { "member": rob.member }, "level": "write" }));
    let d = o.ask(&rob, "workbenches.open", open).unwrap();
    assert_eq!((&d["workbench"]["reads_only"], &d["workbench"]["untrusted"]), (&Value::Null, &json!(true)));
}
