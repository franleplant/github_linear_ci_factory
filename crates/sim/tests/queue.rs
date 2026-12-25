//! What a merge queue does with pull requests, checks and people, one story at a time. The
//! simulation in `simulation.rs` covers what these do not: failures, and any order of events.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use objects::Source;
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::cell::Cell;
use std::sync::Arc;

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
    repo: String,
    main: Oid,
    now: Cell<u64>,
    runs: Cell<u64>,
}
const MINUTE: u64 = 60_000;
impl Org {
    /// A repository whose `main` changes only through the queue, with one check.
    fn new(settings: Value) -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let main = Oid([0; 20]);
        let mut o = Org { engine, files, boss, repo: String::new(), main, now: Cell::new(MINUTE), runs: Cell::new(0) };
        o.repo = o.ok(&o.boss, "code.create", json!({ "name": "app" }))["id"].as_str().unwrap().into();
        o.main = o.push(&o.boss, "main", None, &[], &[("a", "1")]);
        o.rule(json!({ "queue": true, "checks": ["test"], "bypass": [{ "member": o.boss.member }] }));
        o.set(settings);
        o
    }
    fn rule(&self, more: Value) {
        let old = self.ok(&self.boss, "code.rules", json!({ "repo": self.repo }))["rules"][0]["id"].clone();
        let mut rule = json!({ "pattern": "main" });
        rule.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ok(
            &self.boss,
            "code.set_rule",
            json!({ "repo": self.repo, "id": old, "rule": rule, "reason": "We agreed on it." }),
        );
    }
    fn set(&self, mut settings: Value) {
        settings["repo"] = json!(self.repo);
        settings["reason"] = json!("We agreed on it.");
        self.ok(&self.boss, "queue.set", settings);
    }
    fn at(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        match world::ask(&self.engine, "r", who, op, input, None, self.now.get()) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn no(&self, who: &Actor, op: &str, input: Value) -> String {
        self.at(who, op, input).expect_err(op).message
    }
    fn add(&self, name: &str, level: Option<&str>) -> Actor {
        let id = self.ok(&self.boss, "access.add_member", json!({ "name": name, "kind": "person" }))["id"].clone();
        let who = Actor { in_person: true, ..Actor::member(id.as_str().unwrap(), "web") };
        level.inspect(|l| self.give(&who, l));
        who
    }
    fn give(&self, who: &Actor, level: &str) {
        let place = format!("repo:{}", self.repo);
        self.ok(&self.boss, "access.give", json!({ "place": place, "to": { "member": who.member }, "level": level }));
    }
    fn push(&self, who: &Actor, branch: &str, from: Option<Oid>, parents: &[Oid], files: &[(&str, &str)]) -> Oid {
        let p = Pushing { repo: &self.repo, branch, from, parents, files };
        world::push(&self.engine, &self.files, "r", who, &p, self.now.get()).unwrap()
    }
    /// A pull request with these files, beyond what `main` had at first.
    fn propose(&self, branch: &str, files: &[(&str, &str)]) -> (u64, Oid) {
        self.propose_as(&self.boss, branch, files)
    }
    fn propose_as(&self, who: &Actor, branch: &str, files: &[(&str, &str)]) -> (u64, Oid) {
        let head = self.push(who, branch, None, &[self.main], &[&[("a", "1")], files].concat());
        let input = json!({ "repo": self.repo, "branch": branch, "title": branch, "description": "Why." });
        (self.ok(who, "pulls.create", input)["pull"]["id"].as_u64().unwrap(), head)
    }
    fn queue(&self, p: (u64, Oid)) -> String {
        let e = self.ok(&self.boss, "queue.add", json!({ "pull": p.0, "head": p.1 }));
        e["entry"]["id"].as_str().unwrap().into()
    }
    fn workflow(&self, text: &str) {
        let place = format!("repo:{}", self.repo);
        let w = self.ok(&self.boss, "workflows.save", json!({ "place": place, "text": text }))["id"].clone();
        self.ok(&self.boss, "workflows.turn_on", json!({ "workflow": w }));
    }
    fn settle(&self) {
        while ["pulls.look", "queue.look"].iter().any(|t| self.engine.ring("r", t, self.now.get()).unwrap()) {}
    }
    fn wait(&self, minutes: u64) {
        self.now.set(self.now.get() + minutes * MINUTE);
        self.settle();
    }
    fn view(&self) -> Value {
        self.ok(&self.boss, "queue.get", json!({ "repo": self.repo }))
    }
    fn entry(&self, id: &str) -> Value {
        self.ok(&self.boss, "queue.entry", json!({ "entry": id }))
    }
    fn state(&self, pull: u64) -> String {
        self.ok(&self.boss, "pulls.get", json!({ "pull": pull }))["pull"]["state"].as_str().unwrap().into()
    }
    /// The files a version has, by name.
    fn files_of(&self, commit: Oid) -> Vec<String> {
        let repo = self.repo.clone();
        let names = self.engine.system("r", "test", self.now.get(), move |tx| {
            let s = code::ops::find(tx, &repo)?.reader(tx)?;
            let tree = s.commit(commit).unwrap().tree;
            let all = s.tree(tree).unwrap();
            Ok(all.iter().map(|e| String::from_utf8(e.name.clone()).unwrap()).collect::<Vec<_>>().into())
        });
        serde_json::from_value(names.unwrap().output).unwrap()
    }
    fn tip(&self) -> Oid {
        let all = self.ok(&self.boss, "code.branches", json!({ "repo": self.repo }));
        let main = all["items"].as_array().unwrap().iter().find(|b| b["name"] == "main").unwrap().clone();
        main["commit"].as_str().unwrap().parse().unwrap()
    }
    fn report(&self, commit: Oid, check: &str, passed: bool) {
        self.runs.set(self.runs.get() + 1);
        let (repo, check, run) = (self.repo.clone(), check.to_owned(), format!("run-{}", self.runs.get()));
        let done = self.engine.system("r", "test", self.now.get(), move |tx| {
            queue::result(tx, &repo, &commit.to_string(), &check, passed, &run).map(|()| Value::Null)
        });
        done.unwrap();
        self.settle();
    }
    /// Versions whose checks are running, oldest first: those in line, and those that look for a
    /// cause.
    fn running(&self) -> Vec<Oid> {
        let all = self.engine.system("r", "test", self.now.get(), |tx| {
            let mut all: Vec<queue::model::Test> = tx.list(&(), None, usize::MAX)?.items;
            all.retain(|t| t.begun && t.ended.is_none());
            all.sort_by_key(|t| t.at);
            Ok(all.iter().map(|t| t.commit.to_string()).collect::<Vec<_>>().into())
        });
        serde_json::from_value(all.unwrap().output).unwrap()
    }
    /// Runs the check until nothing is left to test: a version fails if it has all of some group
    /// of files.
    fn run(&self, bad: &[&[&str]]) {
        self.settle();
        while let Some(c) = self.running().first() {
            let files = self.files_of(*c);
            let fails = bad.iter().any(|group| group.iter().all(|f| files.iter().any(|x| x == f)));
            self.report(*c, "test", !fails);
        }
    }
}

/// J6.
#[test]
fn a_bad_combination_never_lands() {
    let o = Org::new(json!({ "retries": 0 }));
    let all = [o.propose("x", &[("x", "1")]), o.propose("y", &[("y", "1")]), o.propose("z", &[("z", "1")])];
    let entries = all.map(|p| o.queue(p));
    // The first is tested at once by itself or with others, whichever: all of them are in line.
    assert_eq!(o.view()["entries"].as_array().unwrap().len(), 3);
    assert!(o.no(&o.boss, "pulls.merge", json!({ "pull": all[0].0, "head": all[0].1 })).contains("queue"));
    o.wait(5);
    o.run(&[&["x", "y"]]);

    assert_eq!(all.map(|p| o.state(p.0)), ["merged", "open", "merged"]);
    assert_eq!(o.files_of(o.tip()), ["a", "x", "z"]);
    let e = o.entry(&entries[1]);
    let removal = &e["entry"]["removal"];
    assert_eq!((&removal["cause"], &removal["with"]), (&json!("check_failed"), &json!([all[0].0])), "{e}");
    assert_eq!(removal["about"], json!(["test"]));
    let text = format!("test failed together with pull request {}, and passed without it.", all[0].0);
    assert_eq!(removal["text"], json!(text));
    // The evidence: a test it failed, with the run.
    let shows = e["tests"].as_array().unwrap().iter().find(|t| t["test"]["id"] == removal["test"]).unwrap();
    assert_eq!(shows["test"]["checks"][0]["tries"][0]["passed"], false);
    // The pull request says so too, and what to do.
    let p = o.ok(&o.boss, "pulls.get", json!({ "pull": all[1].0 }));
    assert!(p["needed"][0]["text"].as_str().unwrap().contains(&text), "{}", p["needed"]);
    assert_eq!(p["needed"][0]["resolve"]["op"], "queue.add");
}

/// MQ-4: whoever broke it is told that nobody else did.
#[test]
fn one_that_fails_by_itself_is_not_blamed_on_others() {
    let o = Org::new(json!({ "retries": 0 }));
    let (x, bad) = (o.propose("x", &[("x", "1")]), o.propose("bad", &[("bad", "1")]));
    o.queue(x);
    let e = o.queue(bad);
    o.wait(5);
    o.run(&[&["bad"]]);
    assert_eq!((o.state(x.0), o.state(bad.0)), ("merged".into(), "open".into()));
    let r = o.entry(&e)["entry"]["removal"].clone();
    assert_eq!((&r["with"], &r["text"]), (&json!([]), &json!("test failed on main, whatever was ahead of it.")));
}

/// MQ-2: several are tested at once, each on top of those ahead, and none has to be tested twice.
#[test]
fn tests_run_at_the_same_time_on_top_of_each_other() {
    let o = Org::new(json!({ "most": 1, "at_once": 3, "wait_minutes": 0 }));
    let all = ["x", "y", "z"].map(|n| o.propose(n, &[(n, "1")]));
    let e = all.map(|p| o.queue(p));
    o.settle();
    let mut running = o.running();
    running.sort_by_key(|c| o.files_of(*c).len());
    let files: Vec<_> = running.iter().map(|c| o.files_of(*c).len()).collect();
    assert_eq!(files, [2, 3, 4]);
    // The last to be queued is the first to pass, and waits for the others.
    o.report(running[2], "test", true);
    assert!(o.entry(&e[2])["why"].as_str().unwrap().contains("once everything ahead"));
    o.report(running[0], "test", true);
    assert_eq!(all.map(|p| o.state(p.0)), ["merged", "queued", "queued"]);
    o.report(running[1], "test", true);
    assert_eq!((o.tip(), o.state(all[2].0)), (running[2], "merged".into()));
    assert!(e.iter().all(|e| o.entry(e)["entry"]["tests"] == 1));
}

/// MQ-4: with many ahead, few tests find the one.
#[test]
fn the_one_responsible_is_found_among_many() {
    let o = Org::new(json!({ "retries": 0, "most": 3, "at_once": 2 }));
    let names: Vec<String> = (0..9).map(|i| format!("n{i}")).collect();
    let all: Vec<_> = names.iter().map(|n| o.propose(n, &[(n, "1")])).collect();
    let entries: Vec<_> = all.iter().map(|p| o.queue(*p)).collect();
    o.wait(5);
    o.run(&[&["n2", "n7"]]);
    let r = o.entry(&entries[7])["entry"]["removal"].clone();
    assert_eq!(r["with"], json!([all[2].0]), "{r}");
    let states: Vec<_> = all.iter().map(|p| o.state(p.0)).collect();
    assert_eq!(states.iter().filter(|s| *s == "merged").count(), 8);
    let asked = o.entry(&entries[7])["tests"].as_array().unwrap().iter().filter(|t| t["test"]["asks"] == true).count();
    assert!(asked <= 4, "{asked}");
}

/// Two that change the same line.
#[test]
fn a_conflict_names_the_other_and_the_files() {
    let o = Org::new(json!({}));
    let (x, y) = (o.propose("x", &[("f", "1")]), o.propose("y", &[("f", "2")]));
    o.queue(x);
    let e = o.queue(y);
    o.wait(5);
    o.run(&[]);
    assert_eq!((o.state(x.0), o.state(y.0)), ("merged".into(), "open".into()));
    let r = o.entry(&e)["entry"]["removal"].clone();
    assert_eq!((&r["cause"], &r["with"], &r["about"]), (&json!("conflict"), &json!([x.0]), &json!(["f"])));
}

/// MQ-5.
#[test]
fn a_failed_check_is_tried_again_up_to_the_limit() {
    let o = Org::new(json!({ "retries": 1, "failures": 2 }));
    let p = o.propose("x", &[("x", "1")]);
    let e = o.queue(p);
    o.wait(5);
    let c = o.running()[0];
    o.report(c, "test", false);
    assert_eq!(o.state(p.0), "queued");
    assert!(o.entry(&e)["why"].as_str().unwrap().contains("tried again"));
    o.report(c, "test", false);
    // A pass after that is too late.
    o.report(c, "test", true);
    assert_eq!(o.state(p.0), "open");

    // Queued again, the tries start over, and the entry shows what happened before.
    let e = o.queue(p);
    o.wait(5);
    let c = o.running()[0];
    let before = |e: &Value| e["tests"][0]["checks"][0]["failed_before"].clone();
    assert_eq!(before(&o.entry(&e)), json!(2));
    o.report(c, "test", false);
    o.report(c, "test", true);
    assert_eq!(o.state(p.0), "merged");
    let e = o.entry(&e);
    assert_eq!((&e["tests"][0]["checks"][0]["unreliable"], &e["failed_before"]), (&json!(true), &json!(1)));
    let m = o.ok(&o.boss, "queue.measures", json!({ "repo": o.repo }));
    assert_eq!(m["unreliable"], json!([{ "check": "test", "times": 1 }]));
    assert_eq!((&m["all"]["merged"], &m["all"]["removed"], &m["all"]["failed"]), (&json!(1), &json!(1), &json!(1)));
}
#[test]
fn one_that_keeps_failing_has_to_change() {
    let o = Org::new(json!({ "retries": 0, "failures": 2 }));
    let p = o.propose("x", &[("x", "1")]);
    let add = |head: Oid| json!({ "pull": p.0, "head": head });
    // Taking it out by hand does not count.
    for _ in 0..3 {
        let e = o.queue(p);
        o.ok(&o.boss, "queue.remove", json!({ "entry": e }));
    }
    for _ in 0..2 {
        o.queue(p);
        o.wait(5);
        o.run(&[&["x"]]);
        assert_eq!(o.state(p.0), "open");
    }
    assert!(o.no(&o.boss, "queue.add", add(p.1)).contains("2 times"));
    // Nor does a commit that changes nothing help, or that the branch has moved.
    let same = o.push(&o.boss, "x", Some(p.1), &[p.1], &[("a", "1"), ("x", "1")]);
    let other = o.propose("other", &[("other", "1")]);
    o.queue(other);
    o.wait(5);
    o.run(&[&["x"]]);
    assert_eq!(o.state(other.0), "merged");
    assert!(o.no(&o.boss, "queue.add", add(same)).contains("2 times"));
    // Someone who manages the repository can allow one more try, which is used up when it fails.
    let ada = o.add("Ada", Some("write"));
    let ask = json!({ "pull": p.0, "reason": "The machines had no network." });
    o.no(&ada, "queue.allow_try", ask.clone());
    assert!(o.no(&o.boss, "queue.allow_try", json!({ "pull": p.0, "reason": " " })).contains("reason"));
    o.ok(&o.boss, "queue.allow_try", ask.clone());
    assert!(o.no(&o.boss, "queue.allow_try", ask.clone()).contains("as it is"));
    let e = o.queue((p.0, same));
    o.ok(&o.boss, "queue.remove", json!({ "entry": e }));
    let e = o.queue((p.0, same));
    o.wait(5);
    o.run(&[&["x"]]);
    assert_eq!(o.state(p.0), "open");
    assert!(o.entry(&e)["too_often"].as_str().unwrap().contains("3 times"));
    assert!(o.no(&o.boss, "queue.add", add(same)).contains("3 times"));
    // Another pull request with the same contents starts its own count, unless no person queues it.
    let twin = o.propose("twin", &[("x", "1")]);
    let e = o.queue(twin);
    o.ok(&o.boss, "queue.remove", json!({ "entry": e }));
    let twin = o.propose("third", &[("x", "1")]);
    o.ok(&o.boss, "pulls.auto_merge", json!({ "pull": twin.0, "on": true }));
    o.settle();
    let left = o.ok(&o.boss, "pulls.get", json!({ "pull": twin.0 }))["pull"].clone();
    assert_eq!(left["state"], "open");
    assert!(left["left_queue"]["reason"].as_str().unwrap().contains("3 times"), "{left}");
    let next = o.push(&o.boss, "x", Some(same), &[same], &[("a", "1"), ("y", "1")]);
    o.queue((p.0, next));
    o.wait(5);
    o.run(&[&["x"]]);
    assert_eq!(o.state(p.0), "merged");
}

/// MQ-8.
#[test]
fn a_stack_lands_in_one_move_or_not_at_all() {
    for method in ["merge", "squash", "rebase"] {
        for breaks in [false, true] {
            let o = Org::new(json!({ "retries": 0 }));
            o.rule(json!({ "queue": true, "checks": ["test"], "method": method }));
            let low = o.propose("low", &[("low", "1")]);
            let head = o.push(&o.boss, "top", None, &[low.1], &[("a", "1"), ("low", "1"), ("top", "1")]);
            let input = json!({ "repo": o.repo, "branch": "top", "into": "low", "title": "T", "description": "D" });
            let top = o.ok(&o.boss, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
            let add = |stack: bool| json!({ "pull": top, "head": head, "stack": stack });
            o.no(&o.boss, "queue.add", add(false));
            let e = o.ok(&o.boss, "queue.add", add(true))["entry"]["id"].as_str().unwrap().to_owned();
            assert_eq!(o.entry(&e)["pulls"].as_array().unwrap().len(), 2);
            o.wait(5);
            let before = o.tip();
            if breaks {
                // Closing one takes out both.
                o.ok(&o.boss, "pulls.close", json!({ "pull": low.0 }));
                o.settle();
                assert_eq!((o.state(low.0), o.state(top)), ("closed".into(), "open".into()));
                assert_eq!(o.tip(), before);
                continue;
            }
            o.run(&[]);
            assert_eq!((o.state(low.0), o.state(top)), ("merged".into(), "merged".into()), "{method}");
            assert_eq!(o.files_of(o.tip()), ["a", "low", "top"]);
            let landed = |p| o.ok(&o.boss, "pulls.get", json!({ "pull": p }))["pull"]["landed"].clone();
            assert_eq!(landed(low.0)["before"], json!(before));
            assert_eq!((&landed(top)["before"], &landed(top)["commit"]), (&landed(low.0)["commit"], &json!(o.tip())));
        }
    }
}

/// MQ-8: one repository waits for another.
#[test]
fn one_that_waits_for_another_repository_enters_after_that_merged() {
    let o = Org::new(json!({ "retries": 0 }));
    let api = o.ok(&o.boss, "code.create", json!({ "name": "api" }))["id"].as_str().unwrap().to_owned();
    let to = |branch, from, parents: &[Oid], files: &[(&str, &str)]| {
        let p = Pushing { repo: &api, branch, from, parents, files };
        world::push(&o.engine, &o.files, "r", &o.boss, &p, o.now.get()).unwrap()
    };
    let main = to("main", None, &[], &[("b", "1")]);
    let there = to("call", None, &[main], &[("b", "2")]);
    let input = json!({ "repo": api, "branch": "call", "title": "T", "description": "D" });
    let first = o.ok(&o.boss, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    let p = o.propose("x", &[("x", "1")]);
    o.ok(&o.boss, "pulls.edit", json!({ "pull": p.0, "after": [first] }));
    assert!(o.no(&o.boss, "pulls.edit", json!({ "pull": first, "after": [p.0] })).contains("circle"));
    let add = json!({ "pull": p.0, "head": p.1 });
    assert!(o.no(&o.boss, "queue.add", add.clone()).contains(&format!("Pull request {first} has to merge first")));
    o.ok(&o.boss, "pulls.merge", json!({ "pull": first, "head": there }));
    let e = o.queue(p);
    o.wait(5);
    o.run(&[]);
    assert_eq!(o.entry(&e)["entry"]["state"], "merged");
}

/// MQ-6, MQ-10.
#[test]
fn the_order_changes_only_for_a_reason_and_only_so_much() {
    let o = Org::new(json!({ "most": 1, "at_once": 1, "overtakes": 1 }));
    let ada = o.add("Ada", Some("write"));
    let all: Vec<_> = ["p", "q", "r", "s"].iter().map(|n| o.propose(n, &[(n, "1")])).collect();
    let e: Vec<_> = all.iter().map(|p| o.queue(*p)).collect();
    o.settle();
    let order = || -> Vec<u64> {
        o.view()["entries"].as_array().unwrap().iter().map(|r| r["pulls"][0]["id"].as_u64().unwrap()).collect()
    };
    let ids = |i: &[usize]| i.iter().map(|i| all[*i].0).collect::<Vec<_>>();
    let high = |i: usize| json!({ "entry": e[i], "priority": "high", "reason": "A customer waits." });
    o.no(&ada, "queue.prioritize", high(2));
    o.no(&o.boss, "queue.prioritize", json!({ "entry": e[2], "priority": "high", "reason": " " }));
    let shown = o.ok(&ada, "queue.preview", json!({ "entry": e[2], "priority": "high" }));
    assert_eq!(shown, json!({ "place": 3, "to": 1, "retested": 1 }));
    assert_eq!(o.ok(&o.boss, "queue.prioritize", high(2)), shown);
    assert_eq!(order(), ids(&[2, 0, 1, 3]));
    // Whoever has been overtaken once stays ahead now, but not of an urgent fix.
    o.ok(&o.boss, "queue.prioritize", high(3));
    assert_eq!(order(), ids(&[2, 0, 1, 3]));
    o.ok(&o.boss, "queue.prioritize", json!({ "entry": e[3], "urgent": true, "reason": "It is down." }));
    assert_eq!(order(), ids(&[3, 2, 0, 1]));
    assert_eq!(o.entry(&e[0])["entry"]["delays"]["urgent"], 1);
    o.run(&[]);
    assert_eq!(all.iter().filter(|p| o.state(p.0) == "merged").count(), 4);

    // The branch's rules can name someone who does not manage the repository.
    o.rule(json!({ "queue": true, "checks": ["test"], "bypass": [{ "member": ada.member }] }));
    let (x, y) = (o.propose("x", &[("x", "1")]), o.propose("y", &[("y", "1")]));
    let e = [o.queue(x), o.queue(y)];
    o.ok(&ada, "queue.prioritize", json!({ "entry": e[1], "priority": "high", "reason": "Because." }));
    assert_eq!(order(), [y.0, x.0]);
}

/// ACC-11: what a program did for a person never passes for the person.
#[test]
fn the_program_behind_a_person_is_named() {
    let o = Org::new(json!({ "least": 1, "wait_minutes": 60 }));
    let program = Actor { client: Some("Release helper".into()), in_person: false, ..o.boss.clone() };
    let by = json!({ "member": o.boss.member, "client": "Release helper" });
    let here = json!({ "repo": o.repo, "reason": "Release day." });
    o.ok(&program, "queue.pause", here);
    assert_eq!(o.view()["paused"]["by"], by);
    o.ok(&program, "queue.resume", json!({ "repo": o.repo }));
    let e = o.queue(o.propose("x", &[("x", "1")]));
    o.ok(&program, "queue.prioritize", json!({ "entry": e, "priority": "high", "reason": "A customer waits." }));
    o.ok(&program, "queue.remove", json!({ "entry": e, "reason": "Not today." }));
    let seen = o.entry(&e)["entry"].clone();
    assert_eq!(seen["removal"]["by"], by);
    let moved = seen["history"].as_array().unwrap().iter().find_map(|n| n["what"]["moved"]["by"].as_object());
    assert_eq!(moved, by.as_object());
}

/// MQ-10: nobody has to notice that an agent stopped everyone, for the queue to go on.
#[test]
fn what_an_agent_pauses_goes_on_by_itself() {
    let o = Org::new(json!({ "least": 1, "wait_minutes": 0 }));
    let bot = o.ok(&o.boss, "access.add_member", json!({ "name": "Bot", "kind": "agent" }))["id"].clone();
    let bot = Actor::member(bot.as_str().unwrap(), "mcp");
    o.give(&bot, "manage");
    let pause = |until: Value| json!({ "repo": o.repo, "until": until, "reason": "The tests look wrong." });
    let end = o.now.get() + 30 * MINUTE;
    assert!(o.no(&bot, "queue.pause", pause(Value::Null)).contains("has to go on by itself"));
    o.no(&bot, "queue.pause", pause(json!(o.now.get())));
    let day = 24 * 60 * MINUTE;
    assert!(o.no(&bot, "queue.pause", pause(json!(o.now.get() + day + 1))).contains("24 hours from now"));
    o.ok(&bot, "queue.pause", pause(json!(end)));
    let p = o.propose("x", &[("x", "1")]);
    o.queue(p);
    o.wait(29);
    assert!(o.running().is_empty());
    assert_eq!(o.view()["paused"]["until"], end);
    // Nobody does anything.
    o.wait(1);
    assert_eq!(o.view()["paused"], Value::Null);
    assert_eq!(o.running().len(), 1);
    o.run(&[]);
    assert_eq!(o.state(p.0), "merged");
    // A person can leave the end open, and pause again after one that ran out.
    o.ok(&o.boss, "queue.pause", pause(Value::Null));
}

/// FAC-28: agents cannot hold everyone up again and again, and a person can always decide otherwise.
#[test]
fn only_a_person_lets_an_agent_stop_the_queue_for_longer() {
    use kernel::op::RefusalCode::{Conflict, Forbidden, NeedsPerson};
    let o = Org::new(json!({ "least": 1, "wait_minutes": 0 }));
    let agent = |name: &str| {
        let id = o.ok(&o.boss, "access.add_member", json!({ "name": name, "kind": "agent" }))["id"].clone();
        let who = Actor::member(id.as_str().unwrap(), "mcp");
        o.give(&who, "manage");
        who
    };
    let (bot, other) = (agent("Bot"), agent("Other"));
    let program = Actor { in_person: false, ..o.boss.clone() };
    let here = json!({ "repo": o.repo });
    let until = |minutes: u64| json!({ "repo": o.repo, "until": o.now.get() + minutes * MINUTE, "reason": "Look." });
    let refused = |who: &Actor, op: &str, input: Value| o.at(who, op, input).unwrap_err().code;
    let day = 24 * 60;

    // While it lasts, and for a day after it, no agent sets another of either kind.
    o.ok(&bot, "queue.pause", until(60));
    let end = o.now.get() + 60 * MINUTE;
    assert_eq!(o.view()["agents_from"], end + day * MINUTE);
    for who in [&bot, &other, &program] {
        assert_eq!(refused(who, "queue.pause", until(90)), NeedsPerson);
    }
    assert_eq!(refused(&bot, "queue.freeze", until(5)), Conflict);
    o.wait(60 + day - 1);
    assert_eq!(o.view()["paused"], Value::Null);
    for who in [&bot, &other] {
        let r = o.at(who, "queue.pause", until(5)).unwrap_err();
        assert_eq!((r.code, r.message.contains("queue.let_agents_pause")), (Conflict, true), "{}", r.message);
    }
    o.wait(1);
    o.ok(&other, "queue.freeze", until(day));

    // Freezing again while it lasts would be longer than a day in all.
    o.wait(day - 1);
    assert_eq!(refused(&other, "queue.freeze", until(day)), NeedsPerson);
    // A person extends it, and then it is theirs. An agent does not shorten it.
    o.ok(&o.boss, "queue.freeze", until(3 * day));
    let frozen = o.view()["frozen"].clone();
    assert_eq!((&frozen["by"]["member"], &frozen["by_agent"]), (&json!(o.boss.member), &json!(false)));
    assert_eq!(refused(&bot, "queue.freeze", until(1)), NeedsPerson);
    o.ok(&o.boss, "queue.thaw", here.clone());

    // Ending it early and starting over is no way around it. Only a person lets them.
    o.wait(day);
    o.ok(&bot, "queue.pause", until(60));
    o.ok(&bot, "queue.resume", here.clone());
    assert_eq!(o.view()["agents_from"], o.now.get() + day * MINUTE);
    assert_eq!(refused(&bot, "queue.pause", until(60)), Conflict);
    for who in [&bot, &program] {
        assert_eq!(refused(who, "queue.let_agents_pause", here.clone()), NeedsPerson);
    }
    let ada = o.add("Ada", Some("write"));
    assert_eq!(refused(&ada, "queue.let_agents_pause", here.clone()), Forbidden);
    o.ok(&o.boss, "queue.let_agents_pause", here.clone());
    assert_eq!(refused(&o.boss, "queue.let_agents_pause", here.clone()), Conflict);
    o.ok(&bot, "queue.pause", until(60));
    // Once only, and it can be said while the pause still holds.
    assert_eq!(refused(&other, "queue.freeze", until(5)), Conflict);
    o.ok(&o.boss, "queue.let_agents_pause", here.clone());
    o.ok(&bot, "queue.resume", here.clone());
    o.ok(&bot, "queue.pause", until(60));
    // A person extends a pause too, also with no end, and never has to wait.
    o.ok(&o.boss, "queue.pause", json!({ "repo": o.repo, "reason": "Until we know more." }));
    assert_eq!(o.view()["paused"]["until"], Value::Null);
    o.ok(&o.boss, "queue.resume", here.clone());
    o.ok(&o.boss, "queue.pause", until(5));
    o.ok(&o.boss, "queue.resume", here.clone());

    // The queue's settings, which a person sets, say how long.
    o.ok(&o.boss, "queue.set", json!({ "repo": o.repo, "agent_hours": 48, "reason": "Weekends." }));
    o.ok(&o.boss, "queue.let_agents_pause", here.clone());
    o.no(&bot, "queue.pause", until(2 * day + 1));
    o.ok(&bot, "queue.pause", until(2 * day));
    o.ok(&o.boss, "queue.let_agents_pause", here);
    o.ok(&o.boss, "queue.set", json!({ "repo": o.repo, "agent_hours": 0, "reason": "It was too much." }));
    assert_eq!(refused(&bot, "queue.freeze", until(1)), Forbidden);
}

/// ACC-13 and FAC-28: how often a failed check is tried again decides what counts as passed.
#[test]
fn only_a_person_who_manages_the_repository_changes_the_settings() {
    let o = Org::new(json!({ "retries": 1 }));
    let bot = o.ok(&o.boss, "access.add_member", json!({ "name": "Bot", "kind": "agent" }))["id"].clone();
    let bot = Actor::member(bot.as_str().unwrap(), "mcp");
    o.give(&bot, "manage");
    let program = Actor { in_person: false, ..o.boss.clone() };
    let ada = o.add("Ada", Some("write"));
    let more = json!({ "repo": o.repo, "retries": 9, "reason": "The network is bad." });
    for who in [&bot, &program] {
        assert_eq!(o.at(who, "queue.set", more.clone()).unwrap_err().code, kernel::op::RefusalCode::NeedsPerson);
    }
    assert_eq!(o.at(&ada, "queue.set", more.clone()).unwrap_err().code, kernel::op::RefusalCode::Forbidden);
    assert_eq!(o.view()["settings"]["retries"], 1);
    o.ok(&o.boss, "queue.set", more);
    assert_eq!(o.view()["settings"]["retries"], 9);
    // What only holds the queue up for a while stays open to them.
    let until = o.now.get() + MINUTE;
    o.ok(&bot, "queue.pause", json!({ "repo": o.repo, "until": until, "reason": "The tests look wrong." }));
    o.ok(&bot, "queue.resume", json!({ "repo": o.repo }));
}

/// MQ-10.
#[test]
fn a_paused_queue_does_nothing_and_a_frozen_one_only_tests() {
    let o = Org::new(json!({ "least": 1, "wait_minutes": 0 }));
    let ada = o.add("Ada", Some("write"));
    let here = json!({ "repo": o.repo });
    let pause = json!({ "repo": o.repo, "reason": "The runner is broken." });
    o.no(&ada, "queue.pause", pause.clone());
    o.ok(&o.boss, "queue.pause", pause);
    let p = o.propose("x", &[("x", "1")]);
    o.queue(p);
    o.wait(10);
    assert!(o.running().is_empty());
    assert!(o.view()["entries"][0]["why"].as_str().unwrap().contains("paused"));
    let until = o.now.get() + 60 * MINUTE;
    o.ok(&o.boss, "queue.freeze", json!({ "repo": o.repo, "until": until, "reason": "Release day." }));
    o.ok(&o.boss, "queue.resume", here.clone());
    o.run(&[]);
    assert_eq!(o.state(p.0), "queued");
    assert!(o.view()["entries"][0]["why"].as_str().unwrap().contains("freeze"));
    o.wait(59);
    assert_eq!(o.state(p.0), "queued");
    o.wait(1);
    assert_eq!(o.state(p.0), "merged");
    let e = o.view()["recent"][0]["entry"].clone();
    assert_eq!((&e["delays"]["pauses"], &e["delays"]["freezes"]), (&json!(0), &json!(1)));
}

/// MQ-7, MQ-14.
#[test]
fn whatever_no_longer_holds_takes_it_out() {
    let o = Org::new(json!({ "retries": 0 }));
    let (ada, bo) = (o.add("Ada", Some("write")), o.add("Bo", Some("write")));
    let start = |name: &str| {
        o.rule(json!({ "queue": true, "checks": ["test"], "approvals": 1 }));
        o.give(&bo, "write");
        let p = o.propose_as(&ada, name, &[(name, "1")]);
        o.ok(&bo, "pulls.approve", json!({ "pull": p.0, "head": p.1 }));
        let e = o.ok(&ada, "queue.add", json!({ "pull": p.0, "head": p.1 }));
        o.wait(5);
        (p, e["entry"]["id"].as_str().unwrap().to_owned())
    };
    let gone = |p: (u64, Oid), e: &str, cause: &str| {
        let before = o.tip();
        o.run(&[]);
        assert_eq!((o.entry(e)["entry"]["removal"]["cause"].clone(), o.tip()), (json!(cause), before), "{cause}");
        assert_ne!(o.state(p.0), "merged");
    };
    // An approval is taken back, and the one who gave another loses access.
    let (p, e) = start("one");
    o.ok(&bo, "pulls.request_changes", json!({ "pull": p.0, "head": p.1, "text": "Wait." }));
    gone(p, &e, "policy");
    let (p, e) = start("two");
    o.give(&bo, "read");
    gone(p, &e, "policy");
    // The rules ask for more now.
    let (p, e) = start("three");
    o.rule(json!({ "queue": true, "checks": ["test"], "approvals": 2 }));
    gone(p, &e, "policy");
    // New commits, a draft again, another branch, closed.
    let (p, e) = start("four");
    o.push(&ada, "four", Some(p.1), &[p.1], &[("a", "1"), ("four", "2")]);
    gone(p, &e, "changed");
    for (name, op, more) in [("five", "pulls.unready", json!({})), ("six", "pulls.close", json!({}))] {
        let (p, e) = start(name);
        let mut input = json!({ "pull": p.0 });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.ok(&ada, op, input);
        gone(p, &e, "changed");
    }
    // By hand: its author or anyone who can write, and nobody else.
    let eve = o.add("Eve", Some("read"));
    let (p, e) = start("seven");
    o.no(&eve, "queue.remove", json!({ "entry": e }));
    o.ok(&bo, "queue.remove", json!({ "entry": e, "reason": "Not today." }));
    gone(p, &e, "by_hand");
}

/// MQ-14: a check that is needed now is run on those already in line, and they keep their place.
#[test]
fn a_new_check_applies_to_those_in_line() {
    let o = Org::new(json!({ "wait_minutes": 0 }));
    let freeze = json!({ "repo": o.repo, "until": o.now.get() + 9 * MINUTE, "reason": "Release day." });
    o.ok(&o.boss, "queue.freeze", freeze);
    let p = o.propose("x", &[("x", "1")]);
    let e = o.queue(p);
    o.run(&[]);
    assert_eq!(o.entry(&e)["entry"]["state"], "passed");
    o.rule(json!({ "queue": true, "checks": ["test", "lint"] }));
    o.settle();
    assert_eq!(o.entry(&e)["entry"]["state"], "testing");
    o.wait(9);
    assert_eq!(o.state(p.0), "queued");
    // What passed on these contents stays that way, so only the new one runs.
    o.report(o.running()[0], "lint", true);
    assert_eq!(o.state(p.0), "merged");
}

/// Nobody tests: the entry leaves in the end and says what to do.
#[test]
fn a_check_that_never_comes_times_out() {
    let o = Org::new(json!({ "test_minutes": 30 }));
    let p = o.propose("x", &[("x", "1")]);
    let e = o.queue(p);
    o.wait(5);
    o.wait(29);
    assert_eq!(o.state(p.0), "queued");
    o.wait(1);
    let r = o.entry(&e)["entry"]["removal"].clone();
    assert_eq!(r["cause"], "timed_out");
    assert!(r["text"].as_str().unwrap().contains("queue.testing"), "{r}");
}

/// MQ-9: a rule can ask for a check that no workflow gives, and then everyone waits for nothing.
#[test]
fn the_queue_says_when_nothing_runs_a_check() {
    let o = Org::new(json!({ "least": 1, "wait_minutes": 0, "test_minutes": 30 }));
    let place = format!("repo:{}", o.repo);
    let gives = || {
        let asked = json!({ "repo": o.repo, "checks": ["test"] });
        o.ok(&o.boss, "checks.given", asked)["checks"][0]["gives"].as_str().unwrap().to_owned()
    };
    let shown = || o.view()["tests"][0]["checks"][0]["missing"].clone();
    o.queue(o.propose("x", &[("x", "1")]));
    o.settle();
    assert_eq!((gives().as_str(), shown()), ("nothing", json!("nothing")));
    assert_eq!(o.view()["entries"][0]["why"], "Nothing runs test, so it cannot pass.");
    // The list of queues says so, and Now does to those who manage the repository.
    let ada = o.add("Ada", Some("write"));
    let listed = || o.ok(&o.boss, "queue.list", json!({}))["queues"][0]["nobody_runs"].clone();
    let on_now = |who: &Actor| {
        let needs = o.ok(who, "home.show", json!({}))["needs"].clone();
        needs.as_array().unwrap().iter().filter(|n| n["about"].as_str().unwrap().starts_with("queue:")).count()
    };
    assert_eq!((listed(), on_now(&o.boss), on_now(&ada)), (json!(["test"]), 1, 0));
    // One in another repository says nothing about this one.
    let text = |on: &str| {
        format!(
            "name = \"Test\"\nabout = \"Tests.\"\non = [{{ {on} }}]\n[[steps]]\nid = \"test\"\nrun = \"true\"\ncheck = \"test\"\n"
        )
    };
    let other = o.ok(&o.boss, "code.create", json!({ "name": "other", "visibility": "private" }))["id"].clone();
    let elsewhere = json!({ "place": format!("repo:{}", other.as_str().unwrap()), "text": text("by_hand = true") });
    o.ok(&o.boss, "workflows.save", elsewhere);
    assert_eq!(gives(), "nothing");
    // A draft, then one that does not start for the queue, then one that does.
    let w = o.ok(&o.boss, "workflows.save", json!({ "place": place, "text": text("by_hand = true") }))["id"].clone();
    assert_eq!((gives().as_str(), shown()), ("off", json!("off")));
    o.ok(&o.boss, "workflows.turn_on", json!({ "workflow": w }));
    assert_eq!((gives().as_str(), shown()), ("not_for_queue", json!("not_for_queue")));
    o.workflow(&text("event = \"queue.testing\""));
    assert_eq!((gives().as_str(), shown()), ("ready", Value::Null));
    assert_eq!((listed(), on_now(&o.boss)), (json!([]), 0));
    o.wait(30);
    // What comes in now has a run, so nobody is told that nothing runs it.
    o.queue(o.propose("y", &[("y", "1")]));
    o.settle();
    assert_eq!(o.view()["tests"][0]["runs"].as_array().unwrap().len(), 1);
    assert_eq!(shown(), Value::Null);
    assert!(o.view()["entries"][0]["why"].as_str().unwrap().contains("0 of 1 checks passed"));
    let eve = o.add("Eve", None);
    o.no(&eve, "checks.given", json!({ "repo": other, "checks": ["test"] }));
    // Whoever writes a rule is offered what there is, each once, and at its best.
    let offered = o.ok(&ada, "checks.offered", json!({ "repo": o.repo }));
    assert_eq!(offered["checks"], json!([{ "check": "test", "gives": "ready" }]));
    o.no(&eve, "checks.offered", json!({ "repo": other }));
    o.no(&eve, "checks.of_versions", json!({ "repo": other, "commits": ["x"] }));
}

/// PR-15 with a queue: it goes in line once nothing is missing, and does not go round in circles.
#[test]
fn one_that_merges_when_ready_is_queued_and_not_again_after_it_failed() {
    let o = Org::new(json!({ "retries": 0 }));
    let ada = o.add("Ada", Some("write"));
    o.rule(json!({ "queue": true, "checks": ["test"], "approvals": 1 }));
    let p = o.propose_as(&ada, "x", &[("x", "1")]);
    o.ok(&ada, "pulls.auto_merge", json!({ "pull": p.0, "on": true }));
    o.settle();
    assert_eq!(o.state(p.0), "open");
    o.ok(&o.boss, "pulls.approve", json!({ "pull": p.0, "head": p.1 }));
    o.settle();
    assert_eq!(o.state(p.0), "queued");
    o.wait(5);
    o.run(&[&["x"]]);
    assert_eq!(o.state(p.0), "open");
    o.wait(60);
    assert_eq!(o.state(p.0), "open");
    // Something new is another chance.
    let next = o.push(&ada, "x", Some(p.1), &[p.1], &[("a", "1"), ("y", "1")]);
    o.ok(&o.boss, "pulls.approve", json!({ "pull": p.0, "head": next }));
    o.wait(5);
    o.run(&[&["x"]]);
    assert_eq!(o.state(p.0), "merged");
}

/// Only what may be read is shown.
#[test]
fn a_queue_is_as_private_as_its_repository() {
    let o = Org::new(json!({}));
    let private = o.ok(&o.boss, "code.create", json!({ "name": "secret", "visibility": "private" }));
    let eve = o.add("Eve", None);
    let hidden = o.no(&eve, "queue.get", json!({ "repo": private["id"] }));
    assert_eq!(hidden, o.no(&eve, "queue.get", json!({ "repo": "nothing" })));
}

/// Everything together with real workflow runs, where a machine says how each step went.
struct Machine<'a>(&'a Org, Value, String);
impl Machine<'_> {
    fn attach(o: &Org) -> Machine<'_> {
        Machine::with(o, "")
    }
    /// With more steps next to the one that gives the check.
    fn with<'a>(o: &'a Org, more: &str) -> Machine<'a> {
        let text = "name = 'Test'\non = [{ event = 'queue.testing' }]\n[[steps]]\nid = 'test'\nrun = 'make test'\n\
                    check = 'test'\nkeep = [{ path = 'r.xml', format = 'junit' }]\n";
        o.workflow(&format!("{text}{more}"));
        Machine::add(o, "M")
    }
    fn add<'a>(o: &'a Org, name: &str) -> Machine<'a> {
        let input = json!({ "place": format!("repo:{}", o.repo), "name": name, "hash": kernel::log::sha256_hex(name.as_bytes()) });
        Machine(o, o.ok(&o.boss, "machines.add", input)["id"].clone(), name.into())
    }
    fn ask(&self, op: &str, mut input: Value) -> Value {
        input["machine"] = self.1.clone();
        input["key"] = self.2.clone().into();
        self.0.ok(&Actor::nobody("api"), op, input)
    }
    fn settle(&self) {
        let o = self.0;
        while ["workflows.queue", "pulls.look", "queue.look"]
            .iter()
            .any(|t| o.engine.ring("r", t, o.now.get()).unwrap())
        {}
    }
    /// What there is to do, if anything.
    fn next(&self) -> Value {
        self.settle();
        self.ask("machines.take", json!({}))["work"].clone()
    }
    fn take(&self) -> Value {
        let work = self.next();
        assert!(work.is_object(), "there is nothing to do");
        work
    }
    /// A step took half a minute, left these results, and ended.
    fn end(&self, work: &Value, ok: bool, cases: &str) {
        self.send(work, ok, "r.xml", &format!("<testsuite name='cart'>{cases}</testsuite>"));
    }
    fn send(&self, work: &Value, ok: bool, name: &'static str, text: &str) {
        let o = self.0;
        o.now.set(o.now.get() + MINUTE / 2);
        let kept = o.files.put(&mut text.as_bytes()).unwrap();
        let me: workflows::runners::SignedIn =
            serde_json::from_value(json!({ "machine": self.1, "key": self.2 })).unwrap();
        let a: workflows::engine::Attempt = serde_json::from_value(work["attempt"].clone()).unwrap();
        let sent = move |tx: &mut Tx| workflows::kept::keep(tx, &me, &a, name, 0, &kept);
        o.engine.act("r", "machines.send", Actor::nobody("api"), o.now.get(), sent).unwrap();
        self.done(work, ok);
    }
    /// A step ended and left nothing.
    fn done(&self, work: &Value, ok: bool) {
        self.ask("machines.finish", json!({ "attempt": work["attempt"], "ok": ok, "note": "", "by_command": !ok }));
        self.settle();
    }
}
fn sums(seed: u64, ok: bool) -> String {
    let bad = if ok { "" } else { "<failure message='expected 2'/>" };
    format!("<testcase name='sums'><properties><property name='seed' value='{seed}'/></properties>{bad}</testcase>")
}

/// MQ-5, MQ-12.
#[test]
fn what_failed_once_is_tried_again_each_time_it_is_queued() {
    let o = Org::new(json!({ "retries": 1, "wait_minutes": 0 }));
    let m = Machine::attach(&o);
    let p = o.propose("x", &[("x", "1")]);
    let first = o.queue(p);
    let work = m.take();
    assert_eq!(work["cases"], Value::Null);
    m.end(&work, false, &sums(42, false));
    // The queue tries once more, with the seed that failed, and it fails again.
    let again = m.take();
    assert_eq!(again["cases"][0]["seed"], "42", "{again}");
    assert_eq!(again["contents"], work["contents"]);
    m.end(&again, false, &sums(42, false));
    let e = o.entry(&first);
    assert_eq!((&e["entry"]["state"], &e["entry"]["removal"]["cause"]), (&json!("removed"), &json!("check_failed")));

    // Queued again with other contents, the seed is tried from the start.
    let next = o.push(&o.boss, "x", Some(p.1), &[p.1], &[("a", "1"), ("x", "2")]);
    let second = o.queue((p.0, next));
    let work = m.take();
    assert_ne!(again["contents"], work["contents"]);
    assert_eq!(work["cases"][0]["seed"], "42", "{work}");
    m.end(&work, true, &(sums(42, true) + &sums(8, true)));
    assert_eq!(o.entry(&second)["entry"]["state"], "merged");
    let all = o.ok(&o.boss, "queue.measures", json!({ "repo": o.repo }))["all"].clone();
    assert!(all["cost"].as_u64() > Some(0), "{all}");
    assert_eq!((&all["merged"], &all["removed"], &all["failed"]), (&json!(1), &json!(1), &json!(1)));
}

/// MQ-5, EV-10: a command that says it passed does not make up for a case that it left out.
#[test]
fn a_pass_that_leaves_out_what_failed_does_not_count() {
    let o = Org::new(json!({ "retries": 3, "wait_minutes": 0 }));
    let m = Machine::attach(&o);
    let ada = o.add("Ada", Some("write"));
    let p = o.propose("x", &[("x", "1")]);
    let ask = json!({ "pull": p.0, "reason": "We removed that test on purpose." });
    let first = o.queue(p);
    m.end(&m.take(), false, &sums(42, false));
    // Passing with another seed is no pass, and trying the same contents again would not help.
    m.end(&m.take(), true, &sums(7, true));
    let left = |e: &str| {
        let all = o.entry(e);
        let e = &all["entry"];
        assert_eq!((&e["state"], &e["removal"]["cause"]), (&json!("removed"), &json!("untried")), "{e}");
        assert_eq!(e["removal"]["about"], json!(["cart > sums"]));
        assert_eq!(all["lost"], json!(["cart > sums"]));
    };
    left(&first);
    let none = m.ask("machines.take", json!({}));
    assert_eq!(none["work"], Value::Null, "nothing is tried a third time");

    // Nor does a change that takes the test away, until someone accepts that.
    let next = o.push(&o.boss, "x", Some(p.1), &[p.1], &[("a", "1"), ("x", "2")]);
    let second = o.queue((p.0, next));
    m.end(&m.take(), true, "<testcase name='adds'/>");
    left(&second);
    o.no(&ada, "queue.let_cases_go", ask.clone());
    assert_eq!(o.ok(&o.boss, "queue.let_cases_go", ask.clone())["tests"], json!(["cart > sums"]));
    assert_eq!(o.entry(&second)["lost"], json!([]));
    o.no(&o.boss, "queue.let_cases_go", ask.clone());
    let third = o.queue((p.0, next));
    let work = m.take();
    assert_eq!(work["cases"], Value::Null, "{work}");
    // If it fails after all, it has to pass from then on.
    m.end(&work, false, &sums(42, false));
    let work = m.take();
    assert_eq!(work["cases"][0]["seed"], "42", "{work}");
    m.end(&work, true, "<testcase name='adds'/>");
    left(&third);
    o.ok(&o.boss, "queue.let_cases_go", ask.clone());
    let fourth = o.queue((p.0, next));
    m.end(&m.take(), true, "<testcase name='adds'/>");
    assert_eq!(o.entry(&fourth)["entry"]["state"], "merged");
    assert!(o.no(&o.boss, "queue.let_cases_go", ask).contains("No test has to be let go"));
}

/// MQ-4, J6: a group fails in a test that one of them brings. It is not asked of the others, neither
/// of the one ahead, which it does not go together with, nor of the one behind.
#[test]
fn a_new_test_that_fails_in_a_group_is_only_asked_of_whoever_brought_it() {
    let o = Org::new(json!({ "most": 3, "least": 3, "at_once": 1, "wait_minutes": 5, "retries": 0 }));
    let m = Machine::attach(&o);
    let carts = o.propose("carts", &[("carts", "1")]);
    let dearest = o.propose("dearest", &[("dearest", "1")]);
    let about = o.propose("about", &[("about", "1")]);
    let all = [carts, dearest, about].map(|p| o.queue(p));
    o.wait(5);
    let mut tested = Vec::new();
    while let work @ Value::Object(_) = m.next() {
        let files = o.files_of(work["contents"]["commit"].as_str().unwrap().parse().unwrap());
        let has = |f: &str| files.iter().any(|n| n == f);
        let ok = !(has("carts") && has("dearest"));
        let bad = if ok { "" } else { "<failure message='it reads the cart the old way'/>" };
        let new =
            if has("dearest") { format!("<testcase name='finds the dearest'>{bad}</testcase>") } else { String::new() };
        m.end(&work, ok, &(sums(1, true) + &new));
        tested.push((files, ok));
        assert!(tested.len() < 12, "{tested:?}");
        o.wait(5);
    }
    let e = all.map(|e| o.entry(&e)["entry"].clone());
    let states = [&e[0], &e[1], &e[2]].map(|e| e["state"].as_str().unwrap());
    assert_eq!(states, ["merged", "removed", "merged"], "{e:#?}");
    let why = &e[1]["removal"];
    assert_eq!((&why["cause"], &why["with"]), (&json!("check_failed"), &json!([carts.0])), "{why}");

    // Corrected on top of what merged, it lands with its test.
    let tip = o.tip();
    let files = [("a", "1"), ("carts", "1"), ("about", "1"), ("dearest", "2")];
    let head = o.push(&o.boss, "dearest", Some(dearest.1), &[dearest.1, tip], &files);
    let fixed = o.queue((dearest.0, head));
    o.wait(5);
    let new = "<testcase name='finds the dearest'/>";
    m.end(&m.take(), true, &(sums(1, true) + new));
    assert_eq!(o.entry(&fixed)["entry"]["state"], "merged");
}

/// MQ-5: a test that failed has to pass again, also in a step that no rule asks for.
#[test]
fn what_failed_has_to_pass_also_next_to_the_required_check() {
    let o = Org::new(json!({ "retries": 0, "wait_minutes": 0 }));
    let slow = "[[steps]]\nid = 'slow'\nneeds = []\nrun = 'make slow'\nkeep = [{ path = 'r.xml', format = 'junit' }]\n";
    let m = Machine::with(&o, slow);
    let other = Machine::add(&o, "N");
    let p = o.propose("x", &[("x", "1")]);
    let first = o.queue(p);
    let (test, slow) = (m.take(), other.take());
    other.end(&slow, false, &sums(42, false));
    m.end(&test, false, "");
    assert_eq!(o.entry(&first)["entry"]["state"], "removed");

    // The required check passes, and the other step is still at it.
    let second = o.queue(p);
    let (test, slow) = (m.take(), other.take());
    m.end(&test, true, "");
    assert_eq!(o.entry(&second)["entry"]["state"], "testing", "what failed before has not passed yet");
    // It fails again.
    other.end(&slow, false, &sums(42, false));
    let e = o.entry(&second)["entry"].clone();
    assert_eq!((&e["state"], &e["removal"]["cause"]), (&json!("removed"), &json!("check_failed")), "{e}");
    assert!(e["removal"]["text"].as_str().unwrap().contains("sums"), "{e}");

    // It lands once it passed, whichever step ends first.
    let third = o.queue(p);
    let (test, slow) = (m.take(), other.take());
    m.end(&test, true, "");
    other.end(&slow, true, &sums(42, true));
    assert_eq!(o.entry(&third)["entry"]["state"], "merged");
}

/// What a step that is allowed to fail says holds nobody up.
#[test]
fn a_step_that_may_fail_holds_nobody_up() {
    let o = Org::new(json!({ "retries": 0, "wait_minutes": 0 }));
    let extra = "[[steps]]\nid = 'extra'\nneeds = []\nmay_fail = true\nrun = 'make extra'\n\
                 keep = [{ path = 'r.xml', format = 'junit' }]\n";
    let (m, other) = (Machine::with(&o, extra), Machine::add(&o, "N"));
    let p = o.propose("x", &[("x", "1")]);
    let first = o.queue(p);
    let (test, extra) = (m.take(), other.take());
    other.end(&extra, false, &sums(42, false));
    m.end(&test, false, "");
    assert_eq!(o.entry(&first)["entry"]["state"], "removed");
    let second = o.queue(p);
    m.end(&m.take(), true, "");
    assert_eq!(o.entry(&second)["entry"]["state"], "merged");
}

/// MQ-5: opening another pull request does not lose what failed.
#[test]
fn another_with_the_same_contents_takes_over_what_failed() {
    let o = Org::new(json!({ "retries": 0, "wait_minutes": 0 }));
    let m = Machine::attach(&o);
    let first = o.queue(o.propose("x", &[("x", "1")]));
    m.end(&m.take(), false, &sums(42, false));
    assert_eq!(o.entry(&first)["entry"]["state"], "removed");
    let other = o.propose("other", &[("y", "1")]);
    let same = o.propose("again", &[("x", "1")]);
    let e = o.queue(other);
    let work = m.take();
    assert_eq!(work["cases"], Value::Null, "that one has other contents: {work}");
    m.end(&work, true, &sums(1, true));
    assert_eq!(o.entry(&e)["entry"]["state"], "merged");
    // It stays so with new contents, and for one more that copies those.
    let next = o.push(&o.boss, "again", Some(same.1), &[same.1], &[("a", "1"), ("x", "2")]);
    let copy = o.propose("copy", &[("x", "2")]);
    for p in [(same.0, next), copy] {
        let e = o.queue(p);
        let work = m.take();
        assert_eq!(work["cases"][0]["seed"], "42", "{work}");
        m.end(&work, true, &sums(7, true));
        assert_eq!(o.entry(&e)["entry"]["removal"]["cause"], "untried");
    }
    // Someone accepts for one of them that the test is gone, and that counts for that one only.
    o.ok(&o.boss, "queue.let_cases_go", json!({ "pull": copy.0, "reason": "It was replaced." }));
    let e = o.queue(copy);
    m.end(&m.take(), true, &sums(7, true));
    assert_eq!(o.entry(&e)["entry"]["state"], "merged");
}

/// MQ-5.
#[test]
fn a_run_that_ends_without_a_result_is_one_try() {
    let o = Org::new(json!({ "retries": 1, "wait_minutes": 0 }));
    let m = Machine::attach(&o);
    let p = o.propose("x", &[("x", "1")]);
    let e = o.queue(p);
    let work = m.take();
    o.ok(&o.boss, "runs.cancel", json!({ "run": work["attempt"]["run"] }));
    let work = m.take();
    m.end(&work, true, &sums(1, true));
    let e = o.entry(&e);
    assert_eq!(e["entry"]["state"], "merged", "{e}");
    let tries = e["tests"][0]["test"]["checks"][0]["tries"].clone();
    assert_eq!((&tries[0]["silent"], &tries[1]["passed"]), (&json!(true), &json!(true)), "{tries}");
}

/// MQ-5: whoever answers for the workflow hears of a check that cannot be relied on, and the author
/// of a pull request that it did not merge.
#[test]
fn an_unreliable_check_is_reported_to_its_owner() {
    let o = Org::new(json!({ "retries": 1, "wait_minutes": 0 }));
    let m = Machine::attach(&o);
    let ada = o.add("Ada", Some("write"));
    let inbox = |who: &Actor| {
        while world::follow(&o.engine, "r", o.now.get()).unwrap() {}
        let all = o.ok(who, "inbox.list", json!({}))["items"].as_array().unwrap().clone();
        let one = |i: &Value| (i["title"].clone(), i["notifications"][0]["what"].clone());
        all.iter().map(one).collect::<Vec<_>>()
    };
    let p = o.propose_as(&ada, "x", &[("x", "1")]);
    let e = o.queue(p);
    m.end(&m.take(), false, &sums(42, false));
    assert_eq!(inbox(&ada), []);
    m.end(&m.take(), true, &sums(42, true));
    assert_eq!(o.entry(&e)["entry"]["state"], "merged");
    let what = "The check test failed and then passed on the same contents.";
    assert!(inbox(&o.boss).contains(&(json!("Test"), json!(what))), "{:?}", inbox(&o.boss));
    assert_eq!(inbox(&ada), [(json!("x"), json!("This pull request was merged."))]);

    let p = o.propose_as(&ada, "y", &[("y", "1")]);
    o.queue(p);
    m.end(&m.take(), false, &sums(7, false));
    m.end(&m.take(), false, &sums(7, false));
    let left = (json!("y"), json!("This pull request left the merge queue without merging."));
    assert!(inbox(&ada).contains(&left), "{:?}", inbox(&ada));
    // It clears itself once it is in line again.
    o.queue(p);
    assert!(!inbox(&ada).contains(&left));
}

/// FAC-30: what came of flagged work leaves the queue, and merges only as the version that a person
/// accepted, or once the flag was harmless.
#[test]
fn a_flag_takes_its_pull_request_out_of_the_queue_until_a_person_decided() {
    use agents::flags::{Flag, FlagKind, Raised};
    let o = Org::new(json!({}));
    let text = "name = 'Make'\non = [{ by_hand = true }]\n[[steps]]\nid = 'go'\nrun = 'true'\n";
    let place = format!("repo:{}", o.repo);
    let w = o.ok(&o.boss, "workflows.save", json!({ "place": place, "text": text }))["id"].clone();
    o.ok(&o.boss, "workflows.turn_on", json!({ "workflow": w }));
    let run = o.ok(&o.boss, "workflows.start", json!({ "workflow": w }))["id"].as_str().unwrap().to_owned();
    let bot = Actor { run: Some(run.clone()), in_person: false, ..o.boss.clone() };
    let watch = |hold: bool| json!({ "policy": { "hold": hold, "other_than_sponsor": false, "off": [] }, "reason": "To look first." });
    // How flags come about is told in `agents.rs`.
    let raise = || {
        let run = run.clone();
        let made = o.engine.system("r", "test", o.now.get(), move |tx| {
            let id = tx.new_id();
            let f = json!({ "id": id, "kind": "insisted", "place": "org", "at": tx.now(), "runs": [run],
                "agents": [], "seen": [], "decisions": [], "accepted": [] });
            tx.put(&serde_json::from_value::<Flag>(f)?)?;
            tx.emit(&Scope::org(), &format!("flag:{id}"), &Raised { flag: id.clone(), about: FlagKind::Insisted })?;
            Ok(json!(id))
        });
        o.settle();
        made.unwrap().output
    };
    let decide = |flag: &Value, harmless: bool| {
        o.ok(&o.boss, "flags.decide", json!({ "flag": flag, "harmless": harmless, "reason": "I read it." }));
        o.settle();
    };
    let needs = |p: u64| {
        let all = o.ok(&o.boss, "pulls.get", json!({ "pull": p }))["needed"].clone();
        all.as_array().unwrap().iter().any(|n| n["what"] == "flagged")
    };
    let theirs = o.propose_as(&bot, "theirs", &[("b", "2")]);
    let other = o.propose("other", &[("c", "3")]);
    let entries = [theirs, other].map(|p| o.queue(p));
    o.settle();
    // While nothing is held, a flag only asks for a look.
    let first = raise();
    assert_eq!((o.state(theirs.0), needs(theirs.0)), ("queued".into(), false));
    o.ok(&o.boss, "flags.watch", watch(true));
    o.settle();
    assert_eq!((o.state(theirs.0), o.state(other.0)), ("open".into(), "queued".into()));
    assert!(o.entry(&entries[0]).to_string().contains("flagged"), "{}", o.entry(&entries[0]));
    assert!(needs(theirs.0) && !needs(other.0));
    // Not even someone who may pass over the rules merges it.
    let now = json!({ "pull": theirs.0, "head": theirs.1, "bypass": "Now." });
    o.no(&o.boss, "pulls.merge", now);
    decide(&first, true);
    assert!(!needs(theirs.0));

    // It was a problem: only the version that a person accepted since then goes out.
    let second = raise();
    decide(&second, false);
    assert!(needs(theirs.0));
    let accept = json!({ "flag": second, "version": theirs.1 });
    assert!(o.no(&bot, "flags.accept", accept.clone()).contains("person"));
    assert!(o.no(&o.boss, "flags.accept", json!({ "flag": first, "version": theirs.1 })).contains("problem"));
    assert!(o.no(&o.boss, "flags.accept", accept).contains("cannot be the repair"));
    assert!(o.no(&o.boss, "flags.accept", json!({ "flag": second, "version": "f00d" })).contains("no version"));
    let repaired = o.push(&o.boss, "theirs", Some(theirs.1), &[theirs.1], &[("a", "1"), ("b", "4")]);
    o.settle();
    o.ok(&o.boss, "flags.accept", json!({ "flag": second, "version": repaired }));
    assert!(!needs(theirs.0));
    let input = json!({ "flag": second, "harmless": true, "reason": "Never mind." });
    assert!(o.no(&o.boss, "flags.decide", input).contains("problem again"));
    let later = o.push(&o.boss, "theirs", Some(repaired), &[repaired], &[("a", "1"), ("b", "5")]);
    o.settle();
    assert!(needs(theirs.0), "a later version is not what they accepted");
    o.ok(&o.boss, "flags.accept", json!({ "flag": second, "version": later }));
    assert!(!needs(theirs.0));
    // Judged again, what was accepted before no longer counts, and cannot be accepted again.
    decide(&second, false);
    assert!(needs(theirs.0));
    for v in [repaired, later] {
        o.no(&o.boss, "flags.accept", json!({ "flag": second, "version": v }));
    }
}

/// Rules that ask for evidence, and a workflow that makes some for every push to a branch.
struct Proving<'a> {
    o: &'a Org,
    machines: [Machine<'a>; 2],
    ada: Actor,
}
impl<'a> Proving<'a> {
    /// `on`: when else evidence is made. `keep`: what the step hands in. `least`: how strong it
    /// has to be.
    fn new(o: &'a Org, on: &str, keep: &str, asks: Value) -> Self {
        let m = Machine::attach(o);
        // The branch moves on, so what lands is a version of its own.
        o.rule(json!({}));
        o.push(&o.boss, "main", Some(o.main), &[o.main], &[("a", "1"), ("more", "1")]);
        o.workflow(&format!(
            "name = 'Prove'\non = [{{ event = 'branch.moved', when = \"event.data.branch != 'main'\" }}{on}]\n\
             [[steps]]\nid = 'prove'\nrun = 'make prove'\nkeep = [{keep}]\n"
        ));
        o.rule(json!({ "queue": true, "checks": ["test"], "evidence": [asks] }));
        Proving { o, machines: [m, Machine::add(o, "N")], ada: o.add("Ada", Some("write")) }
    }
    /// A pull request with a claim that a check is linked to.
    fn propose(&self, name: &str, check: &str) -> ((u64, Oid), String) {
        let (o, p) = (self.o, self.o.propose(name, &[(name, "1")]));
        let c = o.ok(&o.boss, "evidence.add_claim", json!({ "on": format!("pull:{}", p.0), "text": "It adds up" }));
        let c = c["id"].as_str().unwrap().to_owned();
        let link = json!({ "repo": o.repo, "claim": c, "check": check, "reading": "Sums are right" });
        o.ok(&o.boss, "evidence.link", link);
        (p, c)
    }
    fn add(&self, p: (u64, Oid)) -> Result<Value, Refusal> {
        self.o.at(&self.o.boss, "queue.add", json!({ "pull": p.0, "head": p.1 }))
    }
    /// The step of a workflow that waits for a machine.
    fn take(&self, m: usize) -> (String, Value) {
        let work = self.machines[m].take();
        (work["name"].as_str().unwrap().to_owned(), work)
    }
    /// Both steps, whichever machine got which: the one with the check first.
    fn both(&self) -> [(usize, Value); 2] {
        let ((a, one), (b, two)) = (self.take(0), self.take(1));
        assert_ne!(a, b);
        if a == "test" { [(0, one), (1, two)] } else { [(1, two), (0, one)] }
    }
    fn claim(&self, pull: u64) -> Value {
        self.o.ok(&self.ada, "evidence.view", json!({ "on": format!("pull:{pull}") }))["claims"][0].clone()
    }
}
const JUNIT: &str = "{ path = 'r.xml', format = 'junit' }";
const QUEUE_TOO: &str = ", { event = 'queue.testing' }";

/// MQ-2, EV-9: a run makes the evidence again on what will land, and nothing lands before that.
#[test]
fn evidence_that_a_run_can_repeat_is_made_again_on_what_lands() {
    let o = Org::new(json!({ "retries": 0, "wait_minutes": 0, "test_minutes": 10 }));
    let s = Proving::new(&o, QUEUE_TOO, JUNIT, json!({ "paths": [], "at_least": "tested" }));
    let check = "JUnit/sums";
    let (p, _) = s.propose("x", check);
    assert!(s.add(p).unwrap_err().message.contains("supported claim"));
    s.machines[0].end(&s.take(0).1, true, &sums(1, true));
    let state = |e: &str| o.entry(e)["entry"]["state"].as_str().unwrap().to_owned();

    // The check passed, and the evidence is still about the pull request's own version.
    let e = o.queue(p);
    let [(m, test), (n, prove)] = s.both();
    assert_ne!(test["contents"]["commit"], p.1.to_string());
    s.machines[m].end(&test, true, "");
    assert_eq!(state(&e), "testing");
    assert_eq!(o.entry(&e)["tests"][0]["test"]["proving"], true);
    // It does not hold there.
    s.machines[n].end(&prove, false, &sums(1, false));
    let left = o.entry(&e)["entry"].clone();
    assert_eq!((&left["state"], &left["removal"]["cause"]), (&json!("removed"), &json!("policy")), "{left}");
    assert!(left["removal"]["text"].as_str().unwrap().contains("does not hold"), "{left}");

    // The other way round, the evidence is there first and the check lands it.
    let (p, _) = s.propose("y", check);
    s.machines[0].end(&s.take(0).1, true, &sums(1, true));
    let e = o.queue(p);
    let [(m, test), (n, prove)] = s.both();
    s.machines[n].end(&prove, true, &sums(1, true));
    assert_eq!(state(&e), "testing");
    s.machines[m].end(&test, true, "");
    assert_eq!(state(&e), "merged");
    let r = s.claim(p.0)["support"][0]["result"].clone();
    assert_eq!((&r["commit"], &r["current"]), (&test["contents"]["commit"], &json!(true)), "{r}");
    assert_eq!(r["carried"], Value::Null, "it was not carried over");
    let landed = o.ok(&o.boss, "pulls.get", json!({ "pull": p.0 }))["pull"]["landed"].clone();
    assert_eq!(landed["tested"], test["contents"]["commit"]);
    assert!(landed["met"].to_string().contains(r["id"].as_str().unwrap()), "{landed}");

    // Evidence that never comes holds nobody up for good.
    let (p, _) = s.propose("z", check);
    s.machines[0].end(&s.take(0).1, true, &sums(1, true));
    let e = o.queue(p);
    let [(m, test), (_, prove)] = s.both();
    s.machines[m].end(&test, true, "");
    o.ok(&o.boss, "runs.cancel", json!({ "run": prove["attempt"]["run"] }));
    s.machines[m].settle();
    let left = o.entry(&e)["entry"].clone();
    assert_eq!((&left["state"], &left["removal"]["cause"]), (&json!("removed"), &json!("policy")), "{left}");
}

const KEPT: &str = ".forge/workflows/test.toml";
/// A workflow in the repository that gives the check with this command.
fn runs(command: &str, more: &str) -> String {
    format!(
        "name = 'Test'\non = [{{ event = 'queue.testing' }}]\n[[steps]]\nid = 'test'\nrun = '{command}'\ncheck = 'test'\n{more}"
    )
}
/// CODE-17 and CODE-18: a change that renames the command of a check can land, once someone who
/// manages the repository accepted exactly that change, and only what they accepted counts.
#[test]
fn an_accepted_definition_of_a_check_is_the_one_that_tests_what_lands() {
    let mut o = Org::new(json!({ "most": 1, "at_once": 2, "retries": 0, "wait_minutes": 0 }));
    o.rule(json!({}));
    let first = runs("make old", "");
    o.main = o.push(&o.boss, "main", Some(o.main), &[o.main], &[("a", "1"), (KEPT, &first)]);
    o.rule(json!({ "queue": true, "checks": ["test"], "bypass": [{ "member": o.boss.member }] }));
    // Whether a check gets weaker is a question of its own (EV-10), so it is not asked here.
    o.ok(
        &o.boss,
        "evidence.set_policy",
        json!({ "repo": o.repo, "settings": { "warnings_accepted": false }, "reason": "We look at them." }),
    );
    let m = Machine::add(&o, "M");
    let accept = |p: (u64, Oid)| o.ok(&o.boss, "pulls.accept_rules", json!({ "pull": p.0, "head": p.1 }));
    let entry = |e: &str| o.entry(e)["entry"].clone();
    let redefined = |e: &str| o.entry(e)["tests"][0]["test"]["redefined"].clone();
    let command = |work: &Value| work["command"].as_str().unwrap().to_owned();

    // Two at once: the one behind stands on the definition that the first one brings.
    let new = runs("make new", "");
    let p = o.propose("rename", &[(KEPT, &new)]);
    let q = o.propose("other", &[(KEPT, &first), ("b", "1")]);
    accept(p);
    let (e, f) = (o.queue(p), o.queue(q));
    for _ in 0..2 {
        let work = m.take();
        assert_eq!(command(&work), "make new");
        m.done(&work, true);
    }
    assert_eq!((&entry(&e)["state"], &entry(&f)["state"]), (&json!("merged"), &json!("merged")));
    assert_eq!((redefined(&e), redefined(&f)), (json!([KEPT]), json!([KEPT])));

    // From then on it is in force, and is nobody's own any more.
    let p = o.propose("later", &[(KEPT, &first), ("c", "1")]);
    let e = o.queue(p);
    let work = m.take();
    assert_eq!((command(&work), redefined(&e)), ("make new".into(), json!([])));
    m.done(&work, true);

    // These start from what is there now.
    let tip = o.ok(&o.boss, "pulls.get", json!({ "pull": p.0 }))["pull"]["landed"]["commit"].clone();
    let tip: Oid = tip.as_str().unwrap().parse().unwrap();
    let edit = |branch: &str, text: &str| {
        let head = o.push(&o.boss, branch, None, &[tip], &[("a", "1"), ("b", "1"), ("c", "1"), (KEPT, text)]);
        let input = json!({ "repo": o.repo, "branch": branch, "title": branch, "description": "Why." });
        (o.ok(&o.boss, "pulls.create", input)["pull"]["id"].as_u64().unwrap(), head)
    };

    // One that nobody accepted does not get in line, so it never judges itself.
    let p = edit("sly", &runs("true", ""));
    let no = o.no(&o.boss, "queue.add", json!({ "pull": p.0, "head": p.1 }));
    assert!(no.contains("has to accept that"), "{no}");

    // Accepting how a check is defined does not let a workflow do more than before.
    let p = edit("wide", &runs("make new", "[may]\nreach = ['evil.example']\n"));
    accept(p);
    o.queue(p);
    let work = m.take();
    assert!(!work.to_string().contains("evil.example"), "{work}");
}

/// MQ-2: of several that land together, only the one whose evidence does not hold leaves.
#[test]
fn missing_evidence_takes_out_only_the_one_it_is_missing_for() {
    let o = Org::new(json!({ "retries": 0, "least": 2, "most": 2, "wait_minutes": 60 }));
    let s = Proving::new(&o, QUEUE_TOO, JUNIT, json!({ "paths": ["x"], "at_least": "tested" }));
    let (x, _) = s.propose("x", "JUnit/sums");
    s.machines[0].end(&s.take(0).1, true, &sums(1, true));
    let y = o.propose("y", &[("y", "1")]);
    s.machines[0].end(&s.take(0).1, true, "");
    let (y, x) = (o.queue(y), o.queue(x));
    // Whatever is tested passes its check, and the evidence never holds.
    for _ in 0..3 {
        if o.entry(&x)["entry"]["state"] == "removed" && o.entry(&y)["entry"]["state"] == "merged" {
            break;
        }
        let [(m, test), (n, prove)] = s.both();
        s.machines[m].end(&test, true, "");
        s.machines[n].end(&prove, false, &sums(1, false));
    }
    assert_eq!(o.entry(&y)["entry"]["state"], "merged");
    let left = o.entry(&x)["entry"].clone();
    assert_eq!((&left["state"], &left["removal"]["cause"]), (&json!("removed"), &json!("policy")), "{left}");
}

/// MQ-2: evidence that nothing repeats for the queue, and that is no review or recording, keeps a
/// pull request out, and it is told why.
#[test]
fn evidence_that_can_be_neither_repeated_nor_carried_keeps_it_out() {
    let o = Org::new(json!({ "retries": 0, "wait_minutes": 0 }));
    let s = Proving::new(&o, "", JUNIT, json!({ "paths": [], "at_least": "reviewed" }));
    let (p, c) = s.propose("x", "JUnit/sums");
    s.machines[0].end(&s.take(0).1, true, &sums(1, true));
    let r = s.add(p).unwrap_err();
    assert!(r.message.contains("JUnit/sums") && r.message.contains("queue.testing"), "{}", r.message);
    // The author sees it before trying.
    let needed = o.ok(&o.boss, "pulls.get", json!({ "pull": p.0 }))["needed"].clone();
    assert!(needed[0]["text"].as_str().unwrap().contains("queue.testing"), "{needed}");

    // A review of its own version carries over, and says which version that was.
    let on = format!("pull:{}", p.0);
    let said = json!({ "on": on, "claim": c, "holds": true, "why": "I read it." });
    o.ok(&s.ada, "evidence.review_claim", said);
    let e = o.queue(p);
    let (_, test) = s.take(0);
    s.machines[0].end(&test, true, "");
    assert_eq!(o.entry(&e)["entry"]["state"], "merged");
    let claim = s.claim(p.0);
    let review = &claim["reviews"][0];
    assert_eq!((&review["carried"], &review["counts"]), (&json!(true), &json!(true)), "{claim}");
    assert_eq!(review["commit"], p.1.to_string());
    let old = &claim["support"][0];
    assert_eq!((&old["counts"], &old["why_not"]), (&json!(false), &json!("out_of_date")), "{claim}");
}

/// ACC-14, EV-9: what a run makes is as trusted as what it worked with. Whether its workflow may write
/// in the repository makes no difference: most only read it.
#[test]
fn evidence_of_a_run_is_as_trusted_as_the_run() {
    let o = Org::new(json!({ "retries": 0, "wait_minutes": 0 }));
    let s = Proving::new(&o, "", JUNIT, json!({ "paths": [], "at_least": "tested" }));
    for (name, taint) in [("x", false), ("y", true)] {
        o.propose(name, &[(name, "1")]);
        let work = s.take(0).1;
        let run = work["attempt"]["run"].as_str().unwrap().to_owned();
        if taint {
            let run = run.clone();
            let mark = move |tx: &mut Tx| {
                tx.mark_untrusted(&run);
                Ok(Value::Null)
            };
            o.engine.system("r", "test", o.now.get(), mark).unwrap();
        }
        s.machines[0].end(&work, true, &sums(1, true));
        let made = o.engine.system("r", "test", o.now.get(), move |tx| {
            Ok(json!(tx.by::<evidence::model::Batch>("run", &(&run,), None, 9)?.items))
        });
        let made = made.unwrap().output;
        assert_eq!(made.as_array().unwrap().len(), 1, "{made}");
        let why = if taint { json!("run") } else { Value::Null };
        assert_eq!(made[0]["origin"]["untrusted"], why, "{made}");
    }
}

/// MQ-2: a recording of the pull request's own version is not made again, and is labelled.
#[test]
fn a_recording_carries_over_and_says_what_it_describes() {
    let o = Org::new(json!({ "retries": 0, "wait_minutes": 0 }));
    let film = |side: &str| {
        json!({ "name": format!("Paying, {side}"), "kind": "output", "ended": "passed",
            "recording": { "scene": "Paying", "side": side, "text": "Paid 2" } })
    };
    let made = json!({ "evidence": 1, "tool": "film", "results": [film("before"), film("after")] }).to_string();
    let asks = json!({ "paths": [], "at_least": "demonstrated", "before_and_after": true });
    let s = Proving::new(&o, "", "{ path = 'r.json', format = 'evidence' }", asks);
    let (p, _) = s.propose("x", "film/Paying, after");
    s.machines[0].send(&s.take(0).1, true, "r.json", &made);
    let e = o.queue(p);
    let (_, test) = s.take(0);
    s.machines[0].end(&test, true, "");
    assert_eq!(o.entry(&e)["entry"]["state"], "merged", "{}", o.entry(&e)["entry"]);
    let r = s.claim(p.0)["support"][0]["result"].clone();
    assert_eq!((&r["carried"], &r["commit"]), (&json!(true), &json!(p.1.to_string())), "{r}");
}
