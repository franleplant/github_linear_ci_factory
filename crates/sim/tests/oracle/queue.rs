//! The merge queue and the proved rule for moving a branch are given the same requests. They have
//! to agree on every answer, on every move of the branch and what it moves to, and on who is in
//! line. Each pull request has a file of its own here, so what a version has in it is exactly the
//! list of changes that the rule speaks of.

use super::{Oracle, REALM};
use ::queue::model::{Cause, Entry, Failure, State, Step, Test};
use ::queue::others::Others;
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, Tx, View};
use objects::Oid;
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::world::{self, Pushing};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub type Seen = BTreeMap<&'static str, [usize; 2]>;
/// A pull request, and which of its versions.
type Change = (usize, u64);
const CHECKS: [&str; 2] = ["test", "lint"];
const MINUTE: u64 = 60_000;

/// Stands in for workflows. Each check is a workflow, and what failed in one is tried again in it.
/// A run is named after its check, its number, and the failures that it tried again.
fn covers(v: &View, run: &str, pull: u64) -> Result<Option<bool>, Fault> {
    let mut words = run.split(' ');
    let check = words.next().unwrap_or_default();
    let tried: Vec<&str> = words.skip(1).collect();
    let failed = v.list::<Failure>(&(pull, check), None, usize::MAX)?.items;
    Ok((!failed.is_empty()).then(|| failed.iter().all(|f| tried.contains(&f.run.as_str()))))
}

struct Pull {
    id: u64,
    head: Oid,
    version: u64,
    /// What its file says.
    text: u64,
    review: Option<u64>,
    waived: bool,
    /// What failed for it, and in which check.
    cases: BTreeSet<(&'static str, String)>,
}
struct Sut {
    engine: Engine,
    files: Files,
    repo: String,
    boss: Actor,
    ada: Actor,
    bo: Actor,
    now: u64,
    pulls: Vec<Pull>,
    /// What each commit of the branch, or of a test, has in it.
    contents: BTreeMap<Oid, Vec<Change>>,
    /// Entries, in the order in which they came to be.
    entries: Vec<String>,
    events: u64,
    runs: usize,
    /// What passed, on which files.
    passed: BTreeSet<(Oid, String)>,
}
impl Sut {
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, String> {
        match world::ask(&self.engine, REALM, who, op, input, None, self.now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(e) => panic!("{op}: {e:?}"),
        }
    }
    fn system(&self, f: impl FnOnce(&mut Tx) -> Result<Value, Fault> + Send + 'static) -> Value {
        let f = std::sync::Mutex::new(Some(f));
        let once = move |tx: &mut Tx| f.lock().unwrap().take().unwrap()(tx);
        self.engine.system(REALM, "test", self.now, once).unwrap().output
    }
    fn all<R: kernel::Record + serde::Serialize + serde::de::DeserializeOwned>(&self) -> Vec<R> {
        let all = self.system(|tx| Ok(serde_json::to_value(tx.list::<R>(&(), None, usize::MAX)?.items)?));
        serde_json::from_value(all).unwrap()
    }
    fn push(&self, i: usize, from: Option<Oid>, on: Oid, text: u64) -> Oid {
        let (name, text) = (format!("f{i}"), text.to_string());
        let p = Pushing {
            repo: &self.repo,
            branch: &format!("b{i}"),
            from,
            parents: &[on],
            files: &[("a", "1"), (&name, &text)],
        };
        world::push(&self.engine, &self.files, REALM, &self.ada, &p, self.now).unwrap()
    }
    fn settle(&self) {
        while ["pulls.look", "queue.look"].iter().any(|t| self.engine.ring(REALM, t, self.now).unwrap()) {}
    }
    fn number(&mut self, entry: &str) -> usize {
        match self.entries.iter().position(|e| e == entry) {
            Some(i) => i,
            None => {
                self.entries.push(entry.into());
                self.entries.len() - 1
            }
        }
    }
    /// What is in the version that a test is about.
    fn learn(&mut self, tests: &[Test]) {
        let mut open: Vec<&Test> = tests.iter().filter(|t| !self.contents.contains_key(&t.commit)).collect();
        while !open.is_empty() {
            let before = open.len();
            open.retain(|t| {
                let Some(mut now) = self.contents.get(&t.onto).cloned() else { return true };
                let heads: Vec<Entry> = self.all();
                for p in &t.parts {
                    let i = self.pulls.iter().position(|x| x.id == p.pull).unwrap();
                    let e = heads.iter().find(|e| e.id == p.entry).unwrap();
                    now.push((i, self.versions(i, e.pulls[0].head)));
                    self.contents.insert(p.commit, now.clone());
                }
                false
            });
            // Whatever is left could not be put together at all.
            if open.len() == before {
                break;
            }
        }
    }
    fn versions(&self, i: usize, head: Oid) -> u64 {
        let id = self.pulls[i].id;
        let v = self.system(move |tx| {
            let all = tx.list::<pulls::model::Version>(&(id,), None, usize::MAX)?.items;
            Ok(json!(all.iter().find(|v| v.head == head).map(|v| v.number)))
        });
        v.as_u64().unwrap()
    }
}
fn listed(of: &[Change]) -> Value {
    json!(of.iter().map(|(p, v)| json!({ "pr": format!("p{p}"), "version": v })).collect::<Vec<_>>())
}

pub fn compare(seed: u64, oracle: &mut Oracle, seen: &mut Seen) {
    let mut rng = Rng(seed);
    let retries = rng.below(3);
    let files = Files::memory();
    let engine = app::engine(Arc::new(MemStore::default()), files.clone()).with(Others { covers, ..Others::default() });
    let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, REALM).owner, "web") };
    let ada = boss.clone();
    let mut s = Sut {
        engine,
        files,
        repo: String::new(),
        bo: boss.clone(),
        boss,
        ada,
        now: MINUTE,
        pulls: vec![],
        contents: BTreeMap::new(),
        entries: vec![],
        events: 0,
        runs: 0,
        passed: BTreeSet::new(),
    };
    s.repo = s.ask(&s.boss, "code.create", json!({ "name": "app" })).unwrap()["id"].as_str().unwrap().into();
    let member = |name: &str| {
        let id = s.ask(&s.boss, "access.add_member", json!({ "name": name, "kind": "person" })).unwrap()["id"].clone();
        let input = json!({ "place": format!("repo:{}", s.repo), "to": { "member": id }, "level": "write" });
        s.ask(&s.boss, "access.give", input).unwrap();
        Actor { in_person: true, ..Actor::member(id.as_str().unwrap(), "web") }
    };
    (s.ada, s.bo) = (member("Ada"), member("Bo"));
    let main = Pushing { repo: &s.repo, branch: "main", from: None, parents: &[], files: &[("a", "1")] };
    let main = world::push(&s.engine, &s.files, REALM, &s.boss, &main, s.now).unwrap();
    s.contents.insert(main, vec![]);
    let method = ["merge", "squash", "rebase"][rng.below(3)];
    let mut rule_id = Value::Null;
    let mut checks = BTreeSet::from(["test"]);
    let set_rule = |s: &Sut, id: &Value, checks: &BTreeSet<&str>| {
        let rule = json!({ "pattern": "main", "queue": true, "approvals": 1, "checks": checks, "method": method,
            "bypass": [{ "member": s.boss.member }] });
        s.ask(&s.boss, "code.set_rule", json!({ "repo": s.repo, "id": id, "rule": rule, "reason": "We agreed on it." }))
            .unwrap()["id"]
            .clone()
    };
    rule_id = set_rule(&s, &rule_id, &checks);
    // In some histories everyone is approved and queued at once, so that groups form.
    let busy = rng.one_in(2);
    let settings = json!({ "repo": s.repo, "reason": "We agreed on it.", "retries": retries, "most": 1 + rng.below(4), "at_once": 1 + rng.below(3),
        "wait_minutes": if busy { 1 } else { rng.below(2) } });
    // In others nearly everything fails, so that the limit on trying again is reached.
    let hopeless = rng.one_in(3);
    s.ask(&s.boss, "queue.set", settings).unwrap();
    for i in 0..4 {
        let head = s.push(i, None, main, 1);
        let input = json!({ "repo": s.repo, "branch": format!("b{i}"), "title": "T", "description": "D" });
        let id = s.ask(&s.ada, "pulls.create", input).unwrap()["pull"]["id"].as_u64().unwrap();
        s.pulls.push(Pull { id, head, version: 1, text: 1, review: None, waived: false, cases: BTreeSet::new() });
    }
    oracle.ask("reset", "s", 0, &json!({ "retries": retries }));
    oracle.ask("merge.require", "s", 0, &json!({ "checks": checks }));
    s.follow(oracle, seen, None);

    for step in 0..110 {
        s.now += 1000 * (1 + rng.below(20) as u64);
        let at = format!("seed {seed}, step {step}");
        let (i, turn) = if busy && step < 8 { (step / 2, 2 + 4 * (step % 2)) } else { (rng.below(4), rng.below(20)) };
        let name = format!("p{i}");
        let mut tell = |what: &'static str, product: bool, op: &str, input: Value| {
            let (accepted, reply) = oracle.ask(op, "s", 0, &input);
            seen.entry(what).or_default()[usize::from(!accepted)] += 1;
            assert_eq!(product, accepted, "{at}: {op} {input}: {reply}");
            for why in ["queued_too_often", "not_approved"] {
                seen.entry(why).or_default()[1] += usize::from(reply["refused"] == why);
            }
        };
        let mut pushed = None;
        match turn {
            0 => {
                let c = CHECKS[rng.below(2)];
                if !checks.remove(c) {
                    checks.insert(c);
                }
                set_rule(&s, &rule_id, &checks);
                tell("merge.require", true, "merge.require", json!({ "checks": checks }));
                // What failed in a check that is not required any more is not tried again, which
                // the rule can only be told as cases that nobody needs. See `limits` in the claim.
                for (i, p) in s.pulls.iter().enumerate() {
                    for (_, case) in p.cases.iter().filter(|(of, _)| *of == c) {
                        let op = if checks.contains(c) { "merge.record_case" } else { "merge.retire_case" };
                        oracle.ask(op, "s", 0, &json!({ "pr": format!("p{i}"), "case": case }));
                    }
                }
            }
            // New commits, or one that changes nothing.
            1 => {
                let text = if rng.one_in(2) { s.pulls[i].text } else { 1 + rng.below(3) as u64 };
                let state = s.ask(&s.boss, "pulls.get", json!({ "pull": s.pulls[i].id })).unwrap();
                let merged = state["pull"]["state"] == "merged";
                if !merged {
                    let head = s.push(i, Some(s.pulls[i].head), s.pulls[i].head, text);
                    let p = &mut s.pulls[i];
                    (p.head, p.version, p.text, p.review, p.waived) = (head, p.version + 1, text, None, false);
                    pushed = Some(i);
                }
                // `first` is what the rule calls the files that a pull request starts with.
                let files = if text == 1 { "first".into() } else { format!("{i} {text}") };
                tell("merge.push", !merged, "merge.push", json!({ "pr": name, "files": files }));
            }
            2..=4 => {
                let p = &s.pulls[i];
                let r = s.ask(&s.bo, "pulls.approve", json!({ "pull": p.id, "head": p.head }));
                let review = r.as_ref().ok().map(|r| r["reviews"].as_array().unwrap().last().unwrap()["id"].clone());
                tell("merge.approve", r.is_ok(), "merge.approve", json!({ "pr": name, "version": p.version }));
                s.pulls[i].review = review.map(|r| r.as_u64().unwrap()).or(s.pulls[i].review);
            }
            5 => {
                if let Some(review) = s.pulls[i].review {
                    // Every approval it has, so that none is left.
                    let input = json!({ "pull": s.pulls[i].id, "review": review, "reason": "No." });
                    let r = s.ask(&s.bo, "pulls.set_aside_review", input);
                    tell("merge.withdraw", r.is_ok(), "merge.withdraw", json!({ "pr": name }));
                    if r.is_ok() {
                        s.pulls[i].review = None;
                    }
                }
            }
            6..=9 => {
                let p = &s.pulls[i];
                let state = s.ask(&s.boss, "pulls.get", json!({ "pull": p.id })).unwrap()["pull"]["state"].clone();
                let waive = p.waived || (state == "open" && rng.one_in(6));
                if waive && !p.waived {
                    tell("merge.waive_approval", true, "merge.waive_approval", json!({ "pr": name }));
                }
                let input = json!({ "pull": p.id, "head": p.head, "bypass": waive.then_some("It cannot wait.") });
                let r = s.ask(&s.boss, "queue.add", input);
                tell("merge.enqueue", r.is_ok(), "merge.enqueue", json!({ "pr": name }));
                s.pulls[i].waived = waive;
            }
            10 => {
                let e = s.ask(&s.boss, "queue.entry", json!({ "pull": s.pulls[i].id }));
                if let Ok(e) = e {
                    let r = s.ask(&s.ada, "queue.remove", json!({ "entry": e["entry"]["id"] }));
                    if r.is_err() {
                        tell("merge.remove", false, "merge.remove", json!({ "pr": name }));
                    }
                }
            }
            16 => {
                let r = s.ask(&s.boss, "queue.allow_try", json!({ "pull": s.pulls[i].id, "reason": "The machines." }));
                tell("merge.allow_try", r.is_ok(), "merge.allow_try", json!({ "pr": name }));
                seen.entry("one more try").or_default()[0] += usize::from(r.is_ok());
            }
            // Some run finds a case that fails.
            11 if rng.one_in(3) => {
                let state = s.ask(&s.boss, "pulls.get", json!({ "pull": s.pulls[i].id })).unwrap();
                if state["pull"]["state"] != "merged" && !checks.is_empty() {
                    let of = *checks.iter().nth(rng.below(checks.len())).unwrap();
                    let case = format!("case{step}");
                    let f = Failure {
                        pull: s.pulls[i].id,
                        repo: s.repo.clone(),
                        workflow: of.into(),
                        run: case.clone(),
                        at: s.now,
                    };
                    s.system(move |tx| tx.put(&f).map(|()| Value::Null));
                    s.pulls[i].cases.insert((of, case.clone()));
                    tell("merge.record_case", true, "merge.record_case", json!({ "pr": name, "case": case }));
                }
            }
            _ => {
                let mut open: Vec<Test> = s.all();
                open.retain(|t| t.begun && t.ended.is_none());
                if !open.is_empty() {
                    let t = open.swap_remove(rng.below(open.len()));
                    let check = t.checks[rng.below(t.checks.len())].name.clone();
                    s.result(oracle, &t, &check, if hopeless { rng.one_in(8) } else { !rng.one_in(6) }, rng.one_in(4));
                }
            }
        }
        s.settle();
        s.follow(oracle, seen, pushed);
        s.same(oracle, &at);
    }
}
impl Sut {
    /// A run gives a result, to both.
    fn result(&mut self, oracle: &mut Oracle, t: &Test, check: &str, passed: bool, forgets: bool) {
        let entries: Vec<Entry> = self.all();
        let mut cases = BTreeSet::new();
        for e in entries.iter().filter(|e| t.entries.contains(&e.id)) {
            let p = self.pulls.iter().find(|p| p.id == e.pulls[0].pull).unwrap();
            cases.extend(p.cases.iter().filter(|(of, _)| *of == check).map(|(_, case)| case.clone()));
        }
        let forgets = forgets && !cases.is_empty();
        self.runs += 1;
        let tried = if forgets { vec![] } else { cases.iter().cloned().collect::<Vec<_>>() };
        let run = format!("{check} run{} {}", self.runs, tried.join(" "));
        let (repo, commit, name) = (self.repo.clone(), t.commit.to_string(), check.to_owned());
        self.system(move |tx| ::queue::result(tx, &repo, &commit, &name, passed, run.trim()).map(|()| Value::Null));
        let entry = self.number(t.entries.last().unwrap()) * 2 + usize::from(t.asks);
        let contents = listed(&self.contents[&t.commit]);
        for c in std::iter::once(&check.to_owned()).chain(&tried) {
            let input = json!({ "contents": contents, "check": c, "pass": passed, "entry": entry });
            assert!(oracle.ask("merge.result", "s", 0, &input).0);
        }
        if passed {
            self.passed.insert((t.tree, check.into()));
        }
    }
    /// Tells the rule what the queue did by itself, in the order in which it did.
    fn follow(&mut self, oracle: &mut Oracle, seen: &mut Seen, pushed: Option<usize>) {
        let (tests, entries): (Vec<Test>, Vec<Entry>) = (self.all(), self.all());
        self.learn(&tests);
        let after = self.events;
        let v = self.system(move |tx| {
            let (all, to) = tx.events(after, usize::MAX)?;
            let all: Vec<Value> = all.iter().map(|h| json!([h.event.kind, h.event.data])).collect();
            Ok(json!([all, to]))
        });
        self.events = v[1].as_u64().unwrap();
        for e in v[0].as_array().unwrap() {
            let data = &e[1];
            match e[0].as_str().unwrap() {
                "queue.removed" => {
                    let i = self.pulls.iter().position(|p| data["pulls"][0] == p.id).unwrap();
                    let cause: Cause = serde_json::from_value(data["cause"].clone()).unwrap();
                    if cause == Cause::Changed {
                        assert_eq!(pushed, Some(i));
                        continue;
                    }
                    let failed = cause.is_failure();
                    let (ok, _) =
                        oracle.ask("merge.remove", "s", 0, &json!({ "pr": format!("p{i}"), "failed": failed }));
                    assert!(ok);
                    seen.entry(if failed { "removed for a failure" } else { "merge.remove" }).or_default()[0] += 1;
                }
                "branch.moved" if data["branch"] == "main" && !data["from"].is_null() => {
                    let to: Oid = data["to"].as_str().unwrap().parse().unwrap();
                    let n = entries.iter().filter(|e| e.commit == Some(to)).count();
                    let t = tests.iter().find(|t| t.commit == to && t.passed == Some(true) && !t.asks).unwrap();
                    // The same files can be reached by different commits. What passed on them did.
                    for c in t.checks.iter().filter(|c| c.before.is_some()) {
                        assert!(self.passed.contains(&(t.tree, c.name.clone())), "{} never passed", c.name);
                        let entry = 1_000_000 + self.runs;
                        let run = c.before.clone().unwrap();
                        for c in std::iter::once(c.name.as_str()).chain(run.split(' ').skip(2)) {
                            let input = json!({ "contents": listed(&self.contents[&to]), "check": c, "pass": true, "entry": entry });
                            oracle.ask("merge.result", "s", 0, &input);
                        }
                    }
                    let (ok, reply) = oracle.ask("merge.land", "s", 0, &json!({ "count": n }));
                    assert!(ok, "{n} landed, and the rule refuses: {reply} {t:?}");
                    assert_eq!(reply["state"]["branch"], listed(&self.contents[&to]), "{reply}");
                    seen.entry("landed").or_default()[0] += 1;
                    seen.entry("landed together").or_default()[0] += usize::from(n > 1);
                }
                _ => {}
            }
        }
    }
    /// Both have the same line, every entry moved only as LIFE-2 allows, and the queue does not
    /// hold back what the rule would let through.
    fn same(&self, oracle: &mut Oracle, at: &str) {
        let v = self.ask(&self.boss, "queue.get", json!({ "repo": self.repo })).unwrap();
        let mine: Vec<Change> = v["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let i = self.pulls.iter().position(|p| r["pulls"][0]["id"] == p.id).unwrap();
                (i, self.pulls[i].version)
            })
            .collect();
        for e in self.all::<Entry>() {
            let mut now = "waiting";
            for n in &e.history {
                let to = match n.what {
                    Step::Added | Step::SentBack { .. } => "waiting",
                    Step::Testing { .. } => "testing",
                    Step::Passed { .. } => "passed",
                    Step::Merged { .. } => "merged",
                    Step::Removed => "removed",
                    Step::Retried { .. } | Step::Moved { .. } | Step::Overtaken { .. } => continue,
                };
                if !matches!(n.what, Step::Added) {
                    let input = json!({ "table": "queue_entry", "from": now, "to": to });
                    let (_, reply) = oracle.ask("life.move", "s", 0, &input);
                    assert_eq!(reply["result"], true, "{at}: {now} to {to}: {reply}");
                }
                now = to;
            }
            let is = match e.state {
                State::Waiting => "waiting",
                State::Testing => "testing",
                State::Passed => "passed",
                State::Merged => "merged",
                State::Removed => "removed",
            };
            assert_eq!(is, now, "{at}");
        }
        if let Some(first) = v["tests"].as_array().unwrap().first() {
            let n = first["test"]["entries"].as_array().unwrap().len();
            let (ok, reply) = oracle.ask("merge.land", "s", 0, &json!({ "count": n }));
            assert!(!ok, "{at}: the rule lets {n} land, and the queue does not: {first}");
            assert_eq!(reply["state"]["queue"], listed(&mine), "{at}: {reply}");
        } else {
            let (_, reply) = oracle.ask("merge.land", "s", 0, &json!({ "count": 0 }));
            assert_eq!(reply["state"]["queue"], listed(&mine), "{at}: {reply}");
        }
    }
}
