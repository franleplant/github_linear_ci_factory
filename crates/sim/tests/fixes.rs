//! The fix of a vulnerability (CODE-20): made in a private copy, tested in a queue of which others see
//! only that something is there, and public in the moment in which it merges.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use objects::{Oid, Source};
use packages::Ecosystem;
use serde_json::{Value, json};
use sim::inputs::{self, Seen};
use sim::rng::Rng;
use sim::world::{self, Pushing};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

const MINUTE: u64 = 60_000;
/// In everything that is written about the fix.
const WORD: &str = "zanzibar";

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
    /// Writes in the repository, and is told nothing.
    cleo: Actor,
    /// Is let in to help, and can only read the repository.
    dan: Actor,
    /// Reported it, and is no member.
    eve: Actor,
    repo: String,
    main: Oid,
    report: String,
    /// The private copy, by identifier.
    copy: String,
    now: Cell<u64>,
    runs: Cell<u64>,
}
impl Org {
    /// A public repository whose `main` changes only through the queue, and a report with its fix
    /// begun.
    fn new(rule: Value) -> Self {
        let mut o = Org::bare();
        o.main = o.push(&o.boss, &o.repo, "main", None, &[], &[("a", "1")]);
        o.rules(rule);
        o.begin();
        o
    }
    fn rules(&self, rule: Value) {
        let input = json!({ "repo": self.repo, "rule": rule, "reason": "We agreed on it." });
        self.ok(&self.boss, "code.set_rule", input);
        let input = json!({ "repo": self.repo, "retries": 0, "wait_minutes": 0, "reason": "Faster." });
        self.ok(&self.boss, "queue.set", input);
    }
    fn begin(&mut self) {
        let input = json!({ "repo": "till", "title": WORD, "description": format!("The {WORD} is open.") });
        self.report = text(&self.ok(&self.eve, "security.report", input)["id"]);
        self.ok(&self.boss, "security.let_in", json!({ "report": self.report, "member": self.dan.member }));
        self.copy = text(&self.ok(&self.dan, "security.start_fix", json!({ "report": self.report }))["fix"]);
    }
    /// An empty public repository, and the people.
    fn bare() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let nobody = Actor::nobody("web");
        let mut o = Org {
            engine,
            files,
            boss,
            cleo: nobody.clone(),
            dan: nobody.clone(),
            eve: nobody,
            repo: String::new(),
            main: Oid([0; 20]),
            report: String::new(),
            copy: String::new(),
            now: Cell::new(MINUTE),
            runs: Cell::new(0),
        };
        o.repo = text(&o.ok(&o.boss, "code.create", json!({ "name": "till", "visibility": "public" }))["id"]);
        o.cleo = o.add("Cleo", Role::Member);
        (o.dan, o.eve) = (o.add("Dan", Role::Member), o.add("Eve", Role::Outsider));
        let place = format!("repo:{}", o.repo);
        let to = json!({ "member": o.cleo.member });
        o.ok(&o.boss, "access.give", json!({ "place": place, "to": to, "level": "write" }));
        o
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
    fn add(&self, name: &str, role: Role) -> Actor {
        let m = Member::new(name.to_lowercase(), name.into(), MemberKind::Person, role);
        let id = m.id.clone();
        self.engine.system("r", "add", 10, move |tx| tx.put(&m).map(|()| Value::Null)).unwrap();
        Actor { in_person: true, ..Actor::member(&id, "web") }
    }
    fn pushes(
        &self,
        who: &Actor,
        repo: &str,
        branch: &str,
        from: Option<Oid>,
        parents: &[Oid],
        files: &[(&str, &str)],
    ) -> Result<Oid, Fault> {
        let p = Pushing { repo, branch, from, parents, files };
        world::push(&self.engine, &self.files, "r", who, &p, self.now.get())
    }
    fn push(
        &self,
        who: &Actor,
        repo: &str,
        branch: &str,
        from: Option<Oid>,
        parents: &[Oid],
        files: &[(&str, &str)],
    ) -> Oid {
        self.pushes(who, repo, branch, from, parents, files).unwrap()
    }
    fn propose(&self, who: &Actor, repo: &str, branch: &str, file: &str) -> (u64, Oid) {
        let head = self.push(who, repo, branch, None, &[self.main], &[("a", "1"), (file, "1")]);
        let input = json!({ "repo": repo, "branch": branch, "title": branch, "description": "Why." });
        (self.ok(who, "pulls.create", input)["pull"]["id"].as_u64().unwrap(), head)
    }
    fn queue(&self, who: &Actor, p: (u64, Oid)) -> String {
        text(&self.ok(who, "queue.add", json!({ "pull": p.0, "head": p.1 }))["entry"]["id"])
    }
    fn settle(&self) {
        let (e, now) = (&self.engine, self.now.get());
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, now).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", now).unwrap())
        {}
    }
    fn wait(&self, minutes: u64) {
        self.now.set(self.now.get() + minutes * MINUTE);
        self.settle();
    }
    fn state(&self, pull: u64) -> String {
        text(&self.ok(&self.boss, "pulls.get", json!({ "pull": pull }))["pull"]["state"])
    }
    fn line(&self, who: &Actor, repo: &str) -> Vec<Value> {
        self.ok(who, "queue.get", json!({ "repo": repo }))["entries"].as_array().unwrap().clone()
    }
    fn tip(&self, repo: &str) -> Oid {
        let all = self.ok(&self.boss, "code.branches", json!({ "repo": repo }));
        let main = all["items"].as_array().unwrap().iter().find(|b| b["name"] == "main").unwrap().clone();
        text(&main["commit"]).parse().unwrap()
    }
    /// Versions whose checks are running, with the repository and the files of each.
    fn running(&self) -> Vec<(String, Oid, Vec<String>)> {
        let all = self.engine.system("r", "test", self.now.get(), |tx| {
            let mut all: Vec<queue::model::Test> = tx.list(&(), None, usize::MAX)?.items;
            all.retain(|t| t.begun && t.ended.is_none());
            all.sort_by_key(|t| t.at);
            let shown = all.iter().map(|t| {
                let s = code::ops::find(tx, &t.repo)?.reader(tx)?;
                let files = s.tree(s.commit(t.commit).unwrap().tree).unwrap();
                let names = files.iter().map(|e| String::from_utf8(e.name.clone()).unwrap()).collect::<Vec<_>>();
                Ok(json!([t.repo, t.commit, names]))
            });
            shown.collect::<Result<Vec<_>, Fault>>().map(Value::from)
        });
        serde_json::from_value(all.unwrap().output).unwrap()
    }
    fn result(&self, repo: &str, commit: Oid, passed: bool) {
        self.runs.set(self.runs.get() + 1);
        let (repo, run) = (repo.to_owned(), format!("run-{}", self.runs.get()));
        let done = self.engine.system("r", "test", self.now.get(), move |tx| {
            queue::result(tx, &repo, &commit.to_string(), "test", passed, &run).map(|()| Value::Null)
        });
        done.unwrap();
        self.settle();
    }
    /// Asks every question there is, a few times, naming what exists, and looks at every event that
    /// they can read. Says which of these told them something of the fix.
    fn learns(&self, who: &Actor) -> Vec<String> {
        let mut told = Vec::new();
        let (mut rng, mut seen) = (Rng(7), Seen::first());
        let about = [&self.report, &self.copy];
        for id in about {
            for field in ["repo", "report", "id", "from"] {
                seen.add(field, id);
            }
        }
        for place in ["repo", "vulnerability"].iter().zip([&self.copy, &self.report]).map(|(k, id)| format!("{k}:{id}"))
        {
            ["place", "conversation", "about", "subject"].iter().for_each(|f| seen.add(f, &place));
        }
        for repo in [&self.repo, &self.copy] {
            seen.learn(&self.ok(&self.boss, "pulls.list", json!({ "repo": repo })));
            seen.learn(&self.ok(&self.boss, "queue.get", json!({ "repo": repo })));
        }
        seen.stay();
        for op in self.engine.registry().ops.values().filter(|o| o.is_query()) {
            let schema = Value::from(op.input.clone());
            for _ in 0..12 {
                let input = inputs::make(&mut rng, &seen, &schema, &schema, "");
                let Ok(r) = world::ask(&self.engine, "r", who, op.name, input.clone(), None, self.now.get()) else {
                    continue;
                };
                let (said, given) = (r.output.to_string(), input.to_string());
                let id = about.iter().any(|id| said.contains(*id) && !given.contains(*id));
                if said.contains(WORD) || said.contains(BREAD) || id {
                    told.push(format!("{} {given}: {said}", op.name));
                }
            }
        }
        let events = self.engine.look("r", who.clone(), self.now.get(), |v| {
            let all = v.as_system("a test looks at what happened", |v| v.log(0, 100_000))?;
            let mut read = Vec::new();
            for e in all.into_iter().flat_map(|r| r.events) {
                if v.level_for(who, &e.scope)? >= Level::Read {
                    read.push(json!([e.kind, e.scope, e.subject, e.data]).to_string());
                }
            }
            Ok(read)
        });
        told.extend(events.unwrap().0.into_iter().filter(|e| about.iter().any(|id| e.contains(*id))));
        told
    }
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("no text: {v}")).into()
}
fn queued() -> Value {
    json!({ "pattern": "main", "queue": true, "checks": ["test"] })
}

/// CODE-20. The fix waits in line with all else, is tested alone, and lands exactly as it was tested.
/// Until then, whoever is not let in sees one entry that says nothing.
#[test]
fn a_fix_lands_as_tested_and_nobody_else_learns_of_it_before() {
    let o = Org::new(queued());
    let first = o.propose(&o.cleo, &o.repo, "first", "x");
    o.queue(&o.cleo, first);
    o.settle();
    // Someone who only reads the repository writes the fix, and someone who writes there queues it.
    let fix = o.propose(&o.dan, &o.copy, WORD, "zanzibar-door");
    assert!(o.no(&o.dan, "queue.add", json!({ "pull": fix.0, "head": fix.1 })).len() > 10);
    o.queue(&o.boss, fix);
    let behind = o.propose(&o.cleo, &o.repo, "behind", "y");
    o.queue(&o.cleo, behind);
    o.settle();

    let line = o.line(&o.cleo, &o.repo);
    assert_eq!(line.len(), 3, "{line:?}");
    assert_eq!((&line[1]["entry"]["private"], &line[1]["pulls"]), (&json!(true), &json!([])), "{}", line[1]);
    // Not even who asked for it.
    assert_eq!(line[1]["entry"]["by"]["member"], "", "{}", line[1]);
    assert!(text(&line[1]["why"]).contains("private"), "{}", line[1]);
    assert_eq!(o.learns(&o.cleo), Vec::<String>::new());
    // It would be found if there was anything to find.
    for who in [&o.dan, &o.eve, &o.boss] {
        assert!(!o.learns(who).is_empty(), "{}", who.member);
    }

    // Nothing is tested on top of it, and it is not tested before it is first.
    let running = o.running();
    assert_eq!(running.len(), 1, "{running:?}");
    assert_eq!((&running[0].0, &running[0].2), (&o.repo, &vec!["a".to_owned(), "x".into()]));
    o.result(&o.repo, running[0].1, true);
    assert_eq!(o.state(first.0), "merged");
    let running = o.running();
    assert_eq!(running.len(), 1, "{running:?}");
    assert_eq!((&running[0].0, running[0].2.join(" ")), (&o.copy, "a x zanzibar-door".into()));
    assert_eq!(o.learns(&o.cleo), Vec::<String>::new());

    let before = o.tip(&o.repo);
    o.result(&o.copy, running[0].1, true);
    assert_eq!((o.tip(&o.repo), o.tip(&o.copy)), (running[0].1, running[0].1));
    assert_ne!(before, o.tip(&o.repo));
    assert_eq!(o.state(fix.0), "merged");
    let files = o.ok(&o.cleo, "code.files", json!({ "repo": o.repo }));
    assert!(files.to_string().contains("zanzibar-door"), "{files}");
    let r = o.ok(&o.eve, "security.get", json!({ "report": o.report }));
    assert_eq!((&r["fixed"][0]["branch"], &r["fixed"][0]["commit"]), (&json!("main"), &json!(running[0].1)));
    // The rest goes on, on top of it.
    let running = o.running();
    assert_eq!((&running[0].0, running[0].2.join(" ")), (&o.repo, "a x y zanzibar-door".into()));
    o.result(&o.repo, running[0].1, true);
    assert_eq!((o.state(behind.0), o.tip(&o.repo)), ("merged".into(), running[0].1));
    assert_eq!(o.tip(&o.copy), o.tip(&o.repo), "the copy follows");
    assert!(o.line(&o.cleo, &o.repo).is_empty());
}

/// CODE-20. What fails, or is taken out, leaves both queues, and nothing of it is public.
#[test]
fn a_fix_that_fails_or_is_taken_out_stays_private() {
    for by_hand in [false, true] {
        let o = Org::new(queued());
        let fix = o.propose(&o.dan, &o.copy, WORD, "zanzibar-door");
        o.queue(&o.boss, fix);
        let behind = o.propose(&o.cleo, &o.repo, "behind", "y");
        o.queue(&o.cleo, behind);
        o.settle();
        let place = text(&o.line(&o.cleo, &o.repo)[0]["entry"]["id"]);
        if by_hand {
            assert!(o.no(&o.cleo, "queue.remove", json!({ "entry": place })).len() > 10);
            o.ok(&o.boss, "queue.remove", json!({ "entry": place }));
            o.settle();
        } else {
            let running = o.running();
            assert_eq!(running[0].0, o.copy);
            o.result(&o.copy, running[0].1, false);
        }
        assert_eq!((o.state(fix.0), o.tip(&o.repo)), ("open".into(), o.main));
        assert!(o.line(&o.boss, &o.copy).is_empty());
        let running = o.running();
        assert_eq!((running.len(), &running[0].0), (1, &o.repo), "{running:?}");
        o.result(&o.repo, running[0].1, true);
        assert_eq!(o.state(behind.0), "merged");
        assert_eq!(o.learns(&o.cleo), Vec::<String>::new());
        // It can be tried again, on what is there now.
        o.queue(&o.boss, fix);
        o.wait(5);
        let running = o.running();
        assert_eq!((&running[0].0, running[0].2.join(" ")), (&o.copy, "a y zanzibar-door".into()));
        o.result(&o.copy, running[0].1, true);
        assert_eq!((o.state(fix.0), o.tip(&o.repo)), ("merged".into(), running[0].1));
    }
}

/// CODE-20 and G1. Being let in gives nobody a way around the rules of the repository, and a branch
/// that both have moves in the copy only by what merges.
#[test]
fn the_copy_is_no_way_around_the_rules() {
    let rule = json!({ "pattern": "main", "queue": true, "checks": ["test"], "approvals": 1 });
    let o = Org::new(rule);
    for who in [&o.dan, &o.boss] {
        let files = [("a", "2")];
        assert!(o.pushes(who, &o.copy, "main", Some(o.main), &[o.main], &files).is_err(), "{}", who.member);
    }
    let fix = o.propose(&o.dan, &o.copy, WORD, "zanzibar-door");
    let add = json!({ "pull": fix.0, "head": fix.1 });
    assert!(o.no(&o.boss, "queue.add", add.clone()).contains("approv"));
    // Someone else who was let in, and cannot write in the repository.
    let finn = o.add("Finn", Role::Member);
    o.ok(&o.boss, "security.let_in", json!({ "report": o.report, "member": finn.member }));
    let approve = json!({ "pull": fix.0, "head": fix.1 });
    o.ok(&finn, "pulls.approve", approve.clone());
    assert!(o.no(&o.boss, "queue.add", add.clone()).contains("approv"));
    o.ok(&o.boss, "pulls.approve", approve);
    o.queue(&o.boss, fix);
    for (op, more) in [("code.set_visibility", json!({ "visibility": "public" })), ("code.fork", json!({}))] {
        let mut input = json!({ "repo": o.copy, "name": "mine", "confirm": "till" });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        assert!(o.at(&o.boss, op, input).is_err(), "{op}");
    }
    // Whoever is taken out sees nothing of it any more.
    assert!(o.at(&finn, "code.repository", json!({ "repo": o.copy })).is_ok());
    o.ok(&o.boss, "security.let_in", json!({ "report": o.report, "member": finn.member, "remove": true }));
    assert!(o.at(&finn, "code.repository", json!({ "repo": o.copy })).is_err());
    assert_eq!(o.learns(&finn), Vec::<String>::new());
}

/// CODE-20. The checks are the repository's own: the same workflows run in the copy, on the machines
/// that the repository has, and nothing that happened in the repository runs a second time.
#[test]
fn the_same_checks_run_in_the_copy_on_the_same_machines() {
    let mut o = Org::bare();
    let checks =
        "name = 'Test'\non = [{ event = 'queue.testing' }]\n[[steps]]\nid = 'test'\nrun = 'make test'\ncheck = 'test'";
    let tell = "name = 'Tell'\non = [{ event = 'branch.moved' }]\nmay = { reach = ['example.com'] }\n[[steps]]\nid = 'say'\nrun = 'say'";
    let files = [("a", "1"), (".forge/workflows/test.toml", checks), (".forge/workflows/tell.toml", tell)];
    // The first push may set everything up.
    o.main = o.push(&o.boss, &o.repo, "main", None, &[], &files);
    o.rules(queued());
    let place = format!("repo:{}", o.repo);
    let hash = kernel::log::sha256_hex(b"key");
    let m = text(&o.ok(&o.boss, "machines.add", json!({ "place": place, "name": "M", "hash": hash }))["id"]);
    let take = |o: &Org| {
        let i = json!({ "machine": m, "key": "key", "doing": [] });
        o.ok(&Actor::nobody("api"), "machines.take", i)["work"].clone()
    };
    let done = |o: &Org, work: &Value| {
        let i = json!({ "machine": m, "key": "key", "attempt": work["attempt"], "ok": true, "by_command": true });
        o.ok(&Actor::nobody("api"), "machines.finish", i);
        o.settle();
    };
    let kept = o.ok(&o.boss, "workflows.list", json!({ "place": place }));
    assert_eq!(kept["items"].as_array().unwrap().len(), 2, "{kept}");
    for w in kept["items"].as_array().unwrap().iter().filter(|w| w["status"] == "draft") {
        o.ok(&o.boss, "workflows.accept", json!({ "workflow": w["id"], "version": w["latest"] }));
    }
    // It runs in the repository, or that it does not in the copy would say nothing.
    let next = [&files[..], &[("b", "1")]].concat();
    let p = Pushing { repo: &o.repo, branch: "other", from: None, parents: &[o.main], files: &next };
    world::push(&o.engine, &o.files, "r", &o.boss, &p, o.now.get()).unwrap();
    o.settle();
    assert_ne!(take(&o), Value::Null);
    while let work @ Value::Object(_) = take(&o) {
        done(&o, &work);
    }
    o.begin();
    o.settle();
    assert_eq!(take(&o), Value::Null, "nothing runs because there is a copy now");
    let head = o.push(&o.dan, &o.copy, WORD, None, &[o.main], &[&files[..], &[("zanzibar-door", "1")]].concat());
    let input = json!({ "repo": o.copy, "branch": WORD, "title": WORD, "description": "Why." });
    let pull = o.ok(&o.dan, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    o.queue(&o.boss, (pull, head));
    o.settle();
    let work = take(&o);
    assert_eq!(o.learns(&o.cleo), Vec::<String>::new());
    done(&o, &work);
    assert_eq!(o.state(pull), "merged", "{work}");
    assert_eq!(o.tip(&o.repo), o.tip(&o.copy));
    // Now that it is public, the repository says so, once.
    let told = take(&o);
    done(&o, &told);
    assert_eq!(take(&o), Value::Null);
    let ran = |repo: &str| {
        let all = o.ok(&o.boss, "runs.list", json!({ "place": format!("repo:{repo}") }));
        all["items"].as_array().unwrap().iter().map(|r| text(&r["name"])).collect::<Vec<_>>()
    };
    assert_eq!((ran(&o.copy), ran(&o.repo)[0].as_str()), (vec!["Test".to_owned()], "Tell"));
}

/// CODE-20 and G1. Without any rule in the repository the fix goes through a queue all the same, and
/// when the branch moves meanwhile, it is tested again on top of what is there now.
#[test]
fn a_repository_without_a_queue_gets_the_fix_as_well() {
    let mut o = Org::bare();
    o.main = o.push(&o.boss, &o.repo, "main", None, &[], &[("a", "1")]);
    o.begin();
    let fix = o.propose(&o.dan, &o.copy, WORD, "zanzibar-door");
    let merge = json!({ "pull": fix.0, "head": fix.1 });
    assert!(o.no(&o.boss, "pulls.merge", merge).contains("queue"));
    // Someone pushes in the same moment, before the queue has looked.
    o.ok(&o.boss, "queue.pause", json!({ "repo": o.repo, "reason": "A moment." }));
    o.queue(&o.boss, fix);
    o.settle();
    assert_eq!((o.state(fix.0), o.line(&o.cleo, &o.repo).len()), ("queued".into(), 1));
    assert_eq!(o.learns(&o.cleo), Vec::<String>::new());
    let next = o.push(&o.cleo, &o.repo, "main", Some(o.main), &[o.main], &[("a", "1"), ("b", "1")]);
    assert_eq!(o.tip(&o.copy), next);
    o.ok(&o.boss, "queue.resume", json!({ "repo": o.repo }));
    o.wait(10);
    assert_eq!(o.state(fix.0), "merged");
    let files = o.ok(&o.cleo, "code.files", json!({ "repo": o.repo }))["paths"].clone();
    assert_eq!(files, json!(["a", "b", "zanzibar-door"]));
    assert_eq!(o.tip(&o.repo), o.tip(&o.copy));
}

/// Nothing is published anywhere else, or that is not known yet.
struct Elsewhere(bool);
impl code::parts::Published for Elsewhere {
    fn stamp(&self) -> u64 {
        1
    }
    fn stands(&self, of: &BTreeSet<Ecosystem>) -> Vec<code::parts::Stand> {
        of.iter().map(|&ecosystem| code::parts::Stand { ecosystem, at: self.0.then_some(1), problem: None }).collect()
    }
    fn about(&self, _: Ecosystem, _: &str) -> Result<Vec<packages::advisory::Advisory>, Fault> {
        Ok(vec![])
    }
}
const BREAD: &str = "advisory-word";

/// CODE-20 and CODE-14. What a person agreed to is public in the moment in which the fix merges, not
/// before, and exactly as they read it. Every repository that uses the package is told, and those
/// who cannot read the advisory are told only what to change.
#[test]
fn an_advisory_is_public_with_the_fix_and_reaches_those_who_use_the_package() {
    for elsewhere in [Elsewhere(true), Elsewhere(false)] {
        let o = Org::new(json!({ "pattern": "main", "queue": true, "checks": ["test"] }));
        // Two others use it: one the vulnerable version, and one a later one.
        let lock = |v: &str| {
            format!(
                "version = 3\n\n[[package]]\nname = \"till\"\nversion = \"{v}\"\nsource = \"registry+https://crates.example/index\"\n"
            )
        };
        for (name, v) in [("shop", "1.2.0"), ("stall", "1.4.0")] {
            let id = text(&o.ok(&o.boss, "code.create", json!({ "name": name, "visibility": "private" }))["id"]);
            o.push(&o.boss, &id, "main", None, &[], &[("Cargo.lock", &lock(v))]);
            let to = json!({ "member": o.cleo.member });
            o.ok(&o.boss, "access.give", json!({ "place": format!("repo:{id}"), "to": to, "level": "write" }));
        }
        let mut done = code::parts::Compared::default();
        let mut compare = || {
            while code::parts::read(&o.engine, "r", o.now.get()).unwrap()
                || code::parts::check(&o.engine, "r", o.now.get(), &elsewhere, &mut done).unwrap()
            {}
        };
        let known = |repo: &str| {
            let all = o.ok(&o.cleo, "code.vulnerabilities", json!({ "repo": repo }));
            all["items"].as_array().unwrap().clone()
        };
        let public = |who: &Actor| {
            let all = o.ok(who, "security.advisories", json!({ "repo": o.repo }));
            all["items"].as_array().unwrap().clone()
        };
        compare();
        assert!(known("shop").is_empty());

        let write = |title: &str| {
            let affected = json!([{ "ecosystem": "crates.io", "name": "till", "from": "1.1.0", "fixed": "1.3.0" }]);
            let i = json!({ "report": o.report, "title": title, "details": BREAD, "severity": "high", "affected": affected });
            o.ok(&o.dan, "security.write_advisory", i)["draft"]["version"].clone()
        };
        let first = write("Prices");
        let publish =
            |version: &Value, with_fix: bool| json!({ "report": o.report, "version": version, "with_fix": with_fix });
        // Whoever helps writes it, and only a person who manages the repository publishes it.
        for who in [&o.dan, &o.eve, &o.cleo, &Actor { in_person: false, ..o.boss.clone() }] {
            assert!(o.at(who, "security.publish_advisory", publish(&first, false)).is_err(), "{}", who.member);
        }
        o.ok(&o.boss, "security.publish_advisory", publish(&first, true));
        // A change after they agreed needs them again, and they cannot agree to what they did not read.
        o.now.set(o.now.get() + MINUTE);
        let second = write("Prices can be negative");
        let now = o.ok(&o.boss, "security.get", json!({ "report": o.report }));
        assert_eq!(now["draft"]["agreed"], Value::Null);
        assert!(o.no(&o.boss, "security.publish_advisory", publish(&first, true)).contains("changed"));
        o.ok(&o.boss, "security.publish_advisory", publish(&second, true));
        o.ok(&o.eve, "security.set_credit", json!({ "report": o.report, "name": "Eve of Example" }));

        let fix = o.propose(&o.dan, &o.copy, WORD, "zanzibar-door");
        o.queue(&o.boss, fix);
        o.settle();
        compare();
        assert!(public(&o.cleo).is_empty() && known("shop").is_empty());
        assert_eq!(o.learns(&o.cleo), Vec::<String>::new());
        let running = o.running();
        o.result(&o.copy, running[0].1, true);
        assert_eq!(o.state(fix.0), "merged");

        let all = public(&o.cleo);
        assert_eq!((all.len(), &all[0]["title"]), (1, &json!("Prices can be negative")));
        let said = (&all[0]["credit"], &all[0]["commits"], &all[0]["by"]["member"], &all[0]["report"]);
        assert_eq!(said, (&json!("Eve of Example"), &json!([running[0].1]), &json!(o.boss.member), &Value::Null));
        // It is one move: nobody could ever see the fix without the advisory.
        let moves = o.engine.look("r", o.boss.clone(), o.now.get(), |v| {
            let log = v.as_system("a test looks at what happened", |v| v.log(0, 100_000))?;
            let mut moves = Vec::new();
            for r in log {
                moves.push(r.events.into_iter().map(|e| (e.kind, e.scope.0)).collect::<Vec<_>>());
            }
            Ok(moves)
        });
        let place = format!("repo:{}", o.repo);
        let has = |r: &[(String, String)], kind: &str| r.iter().any(|(k, s)| k == kind && *s == place);
        let one = moves.unwrap().0.into_iter().find(|r| has(r, "security.advisory_published")).unwrap();
        assert!(has(&one, "branch.moved"), "{one:?}");

        compare();
        let told = known("shop");
        assert_eq!((told.len(), known("stall").len()), (1, 0), "{told:?}");
        let found = told[0]["found_at"].clone();
        assert_eq!((&told[0]["uses"][0]["fixed_in"], &told[0]["severity"]), (&json!("1.3.0"), &json!("high")));
        assert_eq!(told[0]["summary"], "Prices can be negative");
        // Comparing again changes nothing.
        o.wait(1);
        done = code::parts::Compared::default();
        while code::parts::check(&o.engine, "r", o.now.get(), &elsewhere, &mut done).unwrap() {}
        assert_eq!(known("shop")[0]["found_at"], found);

        // Those who can no longer read it are told what to change, and not what it says.
        let hide = json!({ "repo": "till", "visibility": "private", "confirm": "till" });
        o.ok(&o.boss, "code.set_visibility", hide);
        let to = json!({ "member": o.cleo.member });
        o.ok(&o.boss, "access.give", json!({ "place": place, "to": to, "level": "none" }));
        let told = known("shop");
        assert_eq!((&told[0]["uses"][0]["fixed_in"], &told[0]["advisory"]), (&json!("1.3.0"), &Value::Null));
        assert!(!told[0].to_string().contains("Prices"), "{told:?}");

        let a = json!({ "advisory": all[0]["id"], "reason": "It was never negative." });
        assert!(o.at(&o.dan, "security.withdraw_advisory", a.clone()).is_err());
        o.ok(&o.boss, "security.withdraw_advisory", a);
        while code::parts::check(&o.engine, "r", o.now.get(), &elsewhere, &mut done).unwrap() {}
        assert_ne!(known("shop")[0]["gone_at"], Value::Null);
    }
}
