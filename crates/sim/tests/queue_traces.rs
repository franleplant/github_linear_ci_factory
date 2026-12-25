//! Repeats the merge queue histories that TLC made from `spec/tla/MergeQueue.tla` with the product, and
//! compares the two whenever the queue has done all it can. Those of tickets are in `traces.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::queue::model::{Entry, Test};
use ::queue::others::Others;
use conformance::Verdict;
use conformance::queue::{Kept, Queue, Queues};
use files::store::Files;
use kernel::store::MemStore;
use kernel::tx::Happened;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const REALM: &str = "r";
const MINUTE: u64 = 60_000;

struct Pr {
    id: u64,
    /// Every version so far. The first one is version 1, as in the model.
    heads: Vec<Oid>,
}
struct Product {
    engine: Engine,
    files: Files,
    repo: String,
    boss: Actor,
    ada: Actor,
    bo: Actor,
    rule: Value,
    now: u64,
    pulls: BTreeMap<String, Pr>,
    directs: u64,
    runs: usize,
    /// Tests that were given a result here.
    told: BTreeSet<String>,
}
impl Product {
    fn new(names: &[String]) -> Product {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone()).with(Others::default());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, REALM).owner, "web") };
        let mut p = Product {
            engine,
            files,
            repo: String::new(),
            ada: boss.clone(),
            bo: boss.clone(),
            boss,
            rule: Value::Null,
            now: MINUTE,
            pulls: BTreeMap::new(),
            directs: 0,
            runs: 0,
            told: BTreeSet::new(),
        };
        p.repo = p.ask(&p.boss, "code.create", json!({ "name": "app" })).unwrap()["id"].as_str().unwrap().into();
        let member = |name: &str| {
            let id =
                p.ask(&p.boss, "access.add_member", json!({ "name": name, "kind": "person" })).unwrap()["id"].clone();
            let input = json!({ "place": format!("repo:{}", p.repo), "to": { "member": id }, "level": "write" });
            p.ask(&p.boss, "access.give", input).unwrap();
            Actor { in_person: true, ..Actor::member(id.as_str().unwrap(), "web") }
        };
        (p.ada, p.bo) = (member("Ada"), member("Bo"));
        let main = p.push("main", None, None, "a", "1", &p.boss);
        p.require(1);
        let settings = json!({ "repo": p.repo, "reason": "We agreed on it.", "retries": 0, "most": 1, "at_once": 3,
            "wait_minutes": 0, "failures": Value::Null, "test_minutes": 1000 });
        p.ask(&p.boss, "queue.set", settings).unwrap();
        for name in names {
            let head = p.push(name, None, Some(main), name, "1", &p.ada);
            let input = json!({ "repo": p.repo, "branch": name, "title": "T", "description": "D" });
            let id = p.ask(&p.ada, "pulls.create", input).unwrap()["pull"]["id"].as_u64().unwrap();
            p.pulls.insert(name.clone(), Pr { id, heads: vec![head] });
        }
        p
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, String> {
        match world::ask(&self.engine, REALM, who, op, input, None, self.now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(e) => panic!("{op}: {e:?}"),
        }
    }
    fn all<R: Record + serde::Serialize + serde::de::DeserializeOwned>(&self) -> Vec<R> {
        let all = |v: &View| v.as_system("a test", |v| Ok(v.list::<R>(&(), None, usize::MAX)?.items));
        self.engine.look(REALM, Actor::nobody("test"), self.now, all).unwrap().0
    }
    /// Commits one file and moves a branch there.
    fn push(&self, branch: &str, from: Option<Oid>, on: Option<Oid>, file: &str, text: &str, who: &Actor) -> Oid {
        let parents: Vec<Oid> = on.into_iter().collect();
        let files = [("a", "1"), (file, text)];
        let files = if file == "a" { &files[..1] } else { &files[..] };
        let p = Pushing { repo: &self.repo, branch, from, parents: &parents, files };
        world::push(&self.engine, &self.files, REALM, who, &p, self.now).unwrap()
    }
    /// Version `n` of the policy has `n` required checks. Without any, everything is let through.
    fn require(&mut self, n: u64) {
        let checks: Vec<String> = (1..=n).map(|i| format!("check{i}")).collect();
        let rule = json!({ "pattern": "main", "queue": n > 0, "approvals": n.min(1), "checks": checks });
        let input = json!({ "repo": self.repo, "id": self.rule, "rule": rule, "reason": "We agreed on it." });
        self.rule = self.ask(&self.boss, "code.set_rule", input).unwrap()["id"].clone();
    }
    fn settle(&self) {
        while ["pulls.look", "queue.look"].iter().any(|t| self.engine.ring(REALM, t, self.now).unwrap()) {}
    }

    /// The groups being tested, in order, each with all the entries up to it.
    fn groups(&self) -> Vec<(Vec<String>, Test)> {
        let (line, tests): (Vec<::queue::model::Line>, Vec<Test>) = (self.all(), self.all());
        let ids = line.first().map(|l| l.groups.clone()).unwrap_or_default();
        let mut ahead: Vec<String> = Vec::new();
        ids.iter()
            .map(|id| {
                let t = tests.iter().find(|t| t.id == *id).unwrap().clone();
                ahead.extend(t.entries.clone());
                (ahead.clone(), t)
            })
            .collect()
    }
    /// Entries as the model names them: which pull request, at which version.
    fn named(&self, entries: &[String]) -> Value {
        let all: Vec<Entry> = self.all();
        let one = |id: &String| {
            let q = &all.iter().find(|e| e.id == *id).unwrap().pulls[0];
            let (name, pr) = self.pulls.iter().find(|(_, p)| p.id == q.pull).unwrap();
            json!({ "pr": name, "ver": 1 + pr.heads.iter().position(|h| *h == q.head).unwrap() })
        };
        entries.iter().map(one).collect()
    }
    fn line(&self) -> Value {
        let mut all: Vec<String> = Vec::new();
        for l in self.all::<::queue::model::Line>() {
            all.extend(self.groups().iter().flat_map(|(_, t)| t.entries.clone()));
            all.extend(l.waiting);
        }
        self.named(&all)
    }
    /// What is on the branch, from its files: each pull request has one of its own.
    fn on_main(&self) -> BTreeMap<String, u64> {
        let read = |name: &str| {
            let input = json!({ "repo": self.repo, "at": "main", "path": name });
            self.ask(&self.boss, "code.file", input).ok()?["text"].as_str()?.trim().parse().ok()
        };
        self.pulls.keys().filter_map(|n| Some((n.clone(), read(n)?))).collect()
    }

    /// Does what people and checks do in a step of the model.
    fn take(&mut self, action: &[Value], main: usize, checks: u64) {
        let name = |i: usize| action[i].as_str().unwrap().to_owned();
        match action[0].as_str().unwrap() {
            "push" => {
                let (branch, last) = (name(1), *self.pulls[&name(1)].heads.last().unwrap());
                let version = self.pulls[&branch].heads.len() + 1;
                let head = self.push(&branch, Some(last), Some(last), &branch, &version.to_string(), &self.ada);
                self.pulls.get_mut(&branch).unwrap().heads.push(head);
            }
            "approve" => {
                let p = &self.pulls[&name(1)];
                assert_eq!(action[2], p.heads.len());
                self.ask(&self.bo, "pulls.approve", json!({ "pull": p.id, "head": p.heads.last() })).unwrap();
            }
            "withdraw" => {
                let id = self.pulls[&name(1)].id;
                let p = self.ask(&self.boss, "pulls.get", json!({ "pull": id })).unwrap();
                let reviews = p["reviews"].as_array().unwrap();
                let last = reviews.iter().rfind(|r| r["set_aside"].is_null()).unwrap();
                let input = json!({ "pull": id, "review": last["id"], "reason": "No." });
                self.ask(&self.bo, "pulls.set_aside_review", input).unwrap();
            }
            "enqueue" => {
                let p = &self.pulls[&name(1)];
                self.ask(&self.ada, "queue.add", json!({ "pull": p.id, "head": p.heads.last() })).unwrap();
            }
            "change_policy" => self.require(action[1].as_u64().unwrap()),
            // By someone who lifts the rule for a moment, before the queue looks again.
            "direct_move" => {
                self.directs += 1;
                self.require(0);
                let moves = |v: &View| v.as_system("a test", |v| Ok(v.events(0, usize::MAX)?.0));
                let moves = self.engine.look(REALM, self.boss.clone(), self.now, moves).unwrap().0;
                let last = moves.iter().rfind(|h| h.event.kind == "branch.moved" && h.event.data["branch"] == "main");
                let tip: Option<Oid> = last.and_then(|h| h.event.data["to"].as_str()?.parse().ok());
                let mut files = vec![("a".to_owned(), "1".to_owned())];
                files.extend(self.on_main().into_iter().map(|(name, version)| (name, version.to_string())));
                files.extend((1..=self.directs).map(|n| (format!("direct{n}"), "1".to_owned())));
                let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                let parents: Vec<Oid> = tip.into_iter().collect();
                let p = Pushing { repo: &self.repo, branch: "main", from: tip, parents: &parents, files: &files };
                world::push(&self.engine, &self.files, REALM, &self.boss, &p, self.now).unwrap();
                self.require(checks);
            }
            "finish_test" => {
                let wanted = &action[1].as_array().unwrap()[main..];
                let passed = action[3] == true;
                let groups = self.groups();
                let Some((_, t)) = groups.iter().find(|(all, _)| self.named(all) == json!(wanted)) else {
                    // The queue does not go on behind something that failed. The model may, and forgets it.
                    assert!(groups.iter().any(|(_, t)| t.passed == Some(false)), "{wanted:?} is not tested");
                    return;
                };
                assert!(t.begun && t.ended.is_none(), "{wanted:?} is not being tested: {t:?}");
                let open: Vec<&String> =
                    t.checks.iter().filter(|c| c.before.is_none() && c.tries.is_empty()).map(|c| &c.name).collect();
                self.told.insert(t.id.clone());
                // One failure is enough, and it is the last of them.
                for (n, check) in open.iter().enumerate() {
                    self.runs += 1;
                    let ok = passed || n + 1 < open.len();
                    let (repo, commit, check) = (self.repo.clone(), t.commit.to_string(), (*check).clone());
                    let run = format!("run{}", self.runs);
                    let tell =
                        move |tx: &mut Tx| ::queue::result(tx, &repo, &commit, &check, ok, &run).map(|()| Value::Null);
                    self.engine.system(REALM, "test", self.now, tell).unwrap();
                }
            }
            other => panic!("{other} is not known"),
        }
    }
}

/// Nothing is known from before.
struct Nothing;
impl Kept for Nothing {
    fn queue(&self, _: &str, _: &str) -> Result<Option<Queue>, Fault> {
        Ok(None)
    }
    fn with(&self, _: u64) -> Result<Vec<Queue>, Fault> {
        Ok(vec![])
    }
    fn landed(&self, _: u64) -> Result<bool, Fault> {
        Ok(false)
    }
}
/// The commands with a step that is not allowed, and its name.
fn refused(log: &[Happened]) -> Vec<(u64, String)> {
    let mut reader = Queues::new(&Nothing);
    let all = log.chunk_by(|a, b| a.seq == b.seq).flat_map(|did| reader.read(did).unwrap());
    all.filter(|j| j.verdict == Verdict::NotAllowed).map(|j| (j.seq, j.step)).collect()
}

/// The log of a server that breaks a rule is found out, at that place. A log that starts in the middle, or
/// that an older release wrote, says less, and nothing is held against it.
fn check_the_check(log: &[Happened], caught: &mut BTreeMap<&'static str, usize>) {
    let mut lie = |name: &'static str, all: Vec<Happened>, seq: u64, steps: &[&str]| {
        let found = refused(&all);
        let there = found.first().is_some_and(|(at, step)| *at == seq && steps.contains(&step.as_str()));
        assert!(there, "{name} at {seq}: {found:?}");
        *caught.entry(name).or_default() += 1;
    };
    // The same log with another event right before a command, which may be a copy of one in it.
    let with = |before: usize, mut h: Happened| {
        let mut all = log.to_vec();
        let at = all[..before].iter().rposition(|o| o.seq != log[before].seq).map_or(0, |n| n + 1);
        h.seq = all[at].seq;
        all[at..].iter_mut().for_each(|o| o.seq += 1);
        all.insert(at, h);
        all
    };
    for (n, h) in log.iter().enumerate() {
        let d = &h.event.data;
        if h.event.kind == "queue.merged" {
            let mut all = log.to_vec();
            for o in all.iter_mut().filter(|o| o.seq == h.seq && o.event.kind != "queue.tested") {
                for k in ["to", "commit"] {
                    if o.event.data[k] == d["commit"] {
                        o.event.data[k] = json!("another");
                    }
                }
            }
            lie("another commit lands", all, h.seq, &["Land"]);
            let mut all = log.to_vec();
            all[n].event.data["checks"].as_array_mut().unwrap().push(json!("new"));
            lie("a required check did not run", all, h.seq, &["Land"]);
            let mut all = log.to_vec();
            let test = |o: &&mut Happened| o.event.kind == "queue.tested" && o.event.data["commit"] == d["commit"];
            all.iter_mut().filter(test).for_each(|o| o.event.data["passed"] = json!(false));
            lie("it lands and its checks failed", all, h.seq, &["Land"]);
            let mut new = h.clone();
            new.event.kind = "pull.updated".into();
            new.event.data = json!({ "pull": d["pulls"][0], "repo": d["repo"], "version": 9, "head": "new" });
            lie("it lands without its new commits", with(n, new), h.seq + 1, &["FinishTest", "Land"]);
            if let Some(next) = log[n..].iter().position(|o| o.seq != h.seq) {
                let mut again = h.clone();
                again.event.kind = "queue.added".into();
                again.event.data["entry"] = json!("again");
                again.event.data["in_line"] = json!(1);
                lie("it is queued after it merged", with(n + next, again), log[n + next].seq, &["Enqueue"]);
            }
        }
        if h.event.kind == "queue.testing"
            && d["asks"] == false
            && let Some(next) = log[n..].iter().position(|o| o.seq != h.seq)
            && !log[n..n + next].iter().any(|o| o.event.data["entry"] == d["entries"][0])
        {
            let mut out = h.clone();
            out.event.kind = "queue.removed".into();
            out.event.data = json!({ "repo": d["repo"], "branch": d["branch"], "entry": d["entries"][0],
                "pulls": d["pulls"], "cause": "check_failed" });
            lie("it leaves for a failure that nobody saw", with(n + next, out), log[n + next].seq, &["Evict"]);
        }
    }
    for from in (0..log.len()).step_by(5).filter(|n| *n == 0 || log[n - 1].seq != log[*n].seq) {
        assert_eq!(refused(&log[from..]), [], "from {from}");
    }
    // Before 2026-12-24, less was said about tests.
    let mut old = log.to_vec();
    for h in old.iter_mut().filter(|h| h.event.kind.starts_with("queue.")) {
        let d = h.event.data.as_object_mut().unwrap();
        ["entries", "checks", "asks", "in_line", "tip"].iter().for_each(|k| drop(d.remove(*k)));
        if h.event.kind == "queue.tested" {
            d.remove("onto");
        }
    }
    assert_eq!(refused(&old), [], "an old log");
}

/// G1, G2.
#[test]
fn the_product_goes_through_every_history_of_the_queue_model() {
    let text = std::fs::read_to_string("../../spec/traces/MergeQueueAtOnce.jsonl").unwrap();
    let mut taken = BTreeMap::<String, usize>::new();
    let (mut compared, mut cut, mut caught) = (0, 0, BTreeMap::new());
    for (number, line) in text.lines().enumerate() {
        let line: Value = serde_json::from_str(line).unwrap();
        let steps = line["steps"].as_array().unwrap();
        let names: Vec<String> = steps[0]["state"]["head"].as_object().unwrap().keys().cloned().collect();
        let mut p = Product::new(&names);
        // What the queue does by itself. The product has done it already when the model gets there.
        let own = |s: &Value| ["start_test", "evict", "remove", "land"].iter().any(|a| s["action"][0] == *a);
        for n in 1..steps.len() {
            let (action, state) = (steps[n]["action"].as_array().unwrap(), &steps[n]["state"]);
            let at = format!("history {}, step {n}, {}", number + 1, steps[n]["action"]);
            p.now += 1000;
            if !own(&steps[n]) {
                let before = &steps[n - 1]["state"];
                p.take(action, before["main"].as_array().unwrap().len(), before["policy"].as_u64().unwrap());
                p.settle();
            }
            *taken.entry(action[0].as_str().unwrap().into()).or_default() += 1;
            if steps.get(n + 1).is_none_or(own) {
                continue;
            }
            let groups = p.groups();
            // The same files passed before in another order, so the product does not test them again. The
            // model does, and can have another result. From there on they are two histories.
            if p.all::<Test>().iter().any(|t| t.passed == Some(true) && !t.asks && !p.told.contains(&t.id)) {
                cut += 1;
                break;
            }
            assert_eq!(p.line(), state["queue"], "{at}: in line");
            let mut main = BTreeMap::new();
            for e in state["main"].as_array().unwrap().iter().filter(|e| e["pr"] != "direct") {
                main.insert(e["pr"].as_str().unwrap().to_owned(), e["ver"].as_u64().unwrap());
            }
            assert_eq!(p.on_main(), main, "{at}: on the branch");
            for (all, t) in &groups {
                let candidate =
                    [state["main"].as_array().unwrap().clone(), p.named(all).as_array().unwrap().clone()].concat();
                let v = json!([candidate, state["policy"]]);
                let is = |of: &str| state[of].as_array().unwrap().contains(&v);
                assert_eq!(
                    (is("passed"), is("failed")),
                    (t.passed == Some(true), t.passed == Some(false)),
                    "{at}: {t:?}"
                );
            }
            compared += 1;
        }
        let [_, judged, _] = world::conforms(&p.engine, REALM, p.now);
        assert_eq!((judged.unknown, judged.too_large), (0, 0));
        let all = |v: &View| v.as_system("a test", |v| Ok(v.events(0, usize::MAX)?.0));
        let log = p.engine.look(REALM, Actor::nobody("test"), p.now, all).unwrap().0;
        check_the_check(&log, &mut caught);
    }
    println!("{taken:?}, compared {compared} times, {cut} not to the end");
    println!("caught: {caught:?}");
    assert!(caught.len() == 6 && caught.values().all(|n| *n > 30), "{caught:?}");
    assert!(taken.len() == 11 && taken.values().all(|n| *n > 20) && compared > 700 && cut < 10);
}
