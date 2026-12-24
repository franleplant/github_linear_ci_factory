//! What the log says about merge queues, as steps of `spec/tla/MergeQueue.tla`.
//!
//! As with tickets, everything comes from events. An entry of a queue is a pull request of the model, also
//! when it is a stack of several. The branch before what is in line now is left out of the state, because
//! no step looks at it.

use crate::{Judged, Verdict};
use kernel::record::index;
use kernel::tx::Happened;
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};
use tla::{Allowed, Model, State, Trouble, Value};

pub const TEXT: &str = include_str!("../../../spec/tla/MergeQueue.tla");
static MODEL: LazyLock<Result<Model, String>> = LazyLock::new(|| Model::read(&[TEXT]));

/// More entries than this are not looked at together.
const TOGETHER: usize = 60;
const MOST: u64 = 3_000_000;
/// The limits in the model are there for TLC. Nothing is limited here.
const NO_LIMIT: i64 = 1 << 40;

/// An entry in line, with its pull requests.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InLine {
    pub entry: String,
    pub pulls: BTreeSet<u64>,
}
/// A test, and what came of it, for as long as it says something about what would land.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    /// What was tested on top of the branch, in order.
    pub entries: Vec<String>,
    pub commit: String,
    pub checks: BTreeSet<String>,
    /// Nothing while it is being tested.
    pub passed: Option<bool>,
}
/// What the events so far say about the queue of one branch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    pub repo: String,
    pub branch: String,
    /// The last commit of the branch, once an event said it.
    pub tip: Option<String>,
    pub line: Vec<InLine>,
    pub results: Vec<Outcome>,
    /// Others are in line that no event told of, or an older release did not say enough. Then nothing can be
    /// said until an entry joins and all before it are known.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blind: bool,
}
impl Record for Queue {
    const TABLE: &'static str = "conformance_queue";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.branch.clone())
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.line.iter().flat_map(|e| &e.pulls).map(|p| index("pull", (p,))).collect()
    }
}
/// A pull request that merged. It never does again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Landed {
    pub pull: u64,
}
impl Record for Landed {
    const TABLE: &'static str = "conformance_landed";
    type Key = u64;
    fn key(&self) -> u64 {
        self.pull
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// Where what is known is kept.
pub trait Kept {
    fn queue(&self, repo: &str, branch: &str) -> Result<Option<Queue>, Fault>;
    /// Every queue that this pull request is in.
    fn with(&self, pull: u64) -> Result<Vec<Queue>, Fault>;
    fn landed(&self, pull: u64) -> Result<bool, Fault>;
}
impl Kept for View<'_> {
    fn queue(&self, repo: &str, branch: &str) -> Result<Option<Queue>, Fault> {
        self.get(&(repo.to_owned(), branch.to_owned()))
    }
    fn with(&self, pull: u64) -> Result<Vec<Queue>, Fault> {
        Ok(self.by::<Queue>("pull", &(pull,), None, usize::MAX)?.items)
    }
    fn landed(&self, pull: u64) -> Result<bool, Fault> {
        Ok(self.get::<Landed>(&pull)?.is_some())
    }
}

/// What was kept, and what the events since then changed.
pub struct Queues<'a> {
    kept: &'a dyn Kept,
    pub changed: BTreeMap<(String, String), Queue>,
    pub landed: BTreeSet<u64>,
}

impl<'a> Queues<'a> {
    pub fn new(kept: &'a dyn Kept) -> Self {
        Queues { kept, changed: BTreeMap::new(), landed: BTreeSet::new() }
    }
    fn queue(&self, repo: &str, branch: &str) -> Result<Option<Queue>, Fault> {
        match self.changed.get(&(repo.to_owned(), branch.to_owned())) {
            Some(q) => Ok(Some(q.clone())),
            None => self.kept.queue(repo, branch),
        }
    }
    fn with(&self, pull: u64) -> Result<Vec<Queue>, Fault> {
        let mut all: BTreeMap<_, _> = self.kept.with(pull)?.into_iter().map(|q| (q.key(), q)).collect();
        all.extend(self.changed.clone());
        Ok(all.into_values().filter(|q| q.line.iter().any(|e| e.pulls.contains(&pull))).collect())
    }
    fn has_landed(&self, pull: u64) -> Result<bool, Fault> {
        Ok(self.landed.contains(&pull) || self.kept.landed(pull)?)
    }
    fn keep(&mut self, q: Queue) {
        self.changed.insert(q.key(), q);
    }

    /// Reads everything that one command did.
    pub fn read(&mut self, did: &[Happened]) -> Result<Vec<Judged>, Fault> {
        let mut out = Vec::new();
        for h in did {
            let d = &h.event.data;
            let (repo, branch) = (word(d, "repo"), word(d, "branch"));
            let said = |step: &str, verdict| Judged {
                seq: h.seq,
                at: h.at,
                subject: h.event.subject.clone(),
                step: step.into(),
                verdict,
            };
            match h.event.kind.as_str() {
                // New commits take an entry out of line at once.
                "pull.updated" => {
                    let pull = d["pull"].as_u64().unwrap_or_default();
                    for mut q in self.with(pull)? {
                        let ids: Vec<String> =
                            q.line.iter().filter(|e| e.pulls.contains(&pull)).map(|e| e.entry.clone()).collect();
                        for id in ids {
                            out.push(said("Push", q.take(Step::Push(&id))?));
                        }
                        self.keep(q);
                    }
                }
                "pull.merged" => {
                    self.landed.extend(d["pull"].as_u64());
                }
                "queue.added" => {
                    let new = Queue { repo: repo.into(), branch: branch.into(), ..Queue::default() };
                    let mut q = self.queue(repo, branch)?.unwrap_or(new);
                    let pulls: BTreeSet<u64> =
                        d["pulls"].as_array().into_iter().flatten().filter_map(Json::as_u64).collect();
                    let mut before = false;
                    for p in &pulls {
                        before |= self.has_landed(*p)?;
                    }
                    let e = InLine { entry: word(d, "entry").into(), pulls };
                    match d["in_line"].as_u64() {
                        Some(n) => q.blind = n > 1 + q.line.len() as u64,
                        None => q.blind = true,
                    }
                    if q.tip.is_none() {
                        q.tip = d["tip"].as_str().map(Into::into);
                    }
                    out.push(said("Enqueue", q.take(Step::Enqueue(e, before))?));
                    self.keep(q);
                }
                // It finds out who is responsible, and nothing lands because of it.
                "queue.testing" if d["asks"] == true => {}
                kind @ ("queue.testing" | "queue.tested") => {
                    let name = if kind == "queue.testing" { "StartTest" } else { "FinishTest" };
                    let Some(mut q) = self.queue(repo, branch)? else {
                        out.push(said(name, Verdict::Unknown));
                        continue;
                    };
                    out.push(said(name, q.tested(d)?));
                    self.keep(q);
                }
                "queue.removed" => {
                    let Some(mut q) = self.queue(repo, branch)? else { continue };
                    let id = word(d, "entry");
                    // New commits took it out already.
                    if !q.line.iter().any(|e| e.entry == id) {
                        continue;
                    }
                    if matches!(word(d, "cause"), "check_failed" | "timed_out") {
                        out.push(said("Evict", q.take(Step::Evict(id))?));
                    } else {
                        // Why it could not merge any more is not in the log, so this says nothing about it.
                        q.take(Step::Remove(id))?;
                    }
                    self.keep(q);
                }
                "branch.deleted" => {
                    if let Some(mut q) = self.queue(repo, branch)? {
                        q.take(Step::Direct)?;
                        q.tip = None;
                        self.keep(q);
                    }
                }
                "branch.moved" => {
                    let Some(mut q) = self.queue(repo, branch)? else { continue };
                    let to = word(d, "to");
                    let of_queue = |o: &&Happened| {
                        let m = &o.event.data;
                        o.event.kind == "queue.merged"
                            && (word(m, "repo"), word(m, "branch"), word(m, "commit")) == (repo, branch, to)
                    };
                    let merged: Vec<&Json> = did.iter().filter(of_queue).map(|o| &o.event.data).collect();
                    // A private fix is tested in a queue of its own, out of sight, and lands from there.
                    let private = |m: &&&Json| m["pulls"].as_array().is_none_or(Vec::is_empty);
                    for m in merged.iter().filter(private) {
                        q.line.retain(|e| e.entry != word(m, "entry"));
                    }
                    let merged: Vec<&Json> = merged.into_iter().filter(|m| !private(&m)).collect();
                    if let Some(first) = merged.first() {
                        let from = d["from"].as_str();
                        let ids: Vec<String> = merged.iter().map(|m| word(m, "entry").to_owned()).collect();
                        out.push(said("Land", q.land(from, to, &ids, first.get("checks"))?));
                    } else {
                        q.take(Step::Direct)?;
                    }
                    q.tip = Some(to.into());
                    self.keep(q);
                }
                _ => {}
            }
        }
        Ok(out)
    }
}

fn word<'a>(d: &'a Json, k: &str) -> &'a str {
    d[k].as_str().unwrap_or_default()
}
fn words<C: FromIterator<String>>(d: &Json) -> C {
    d.as_array().into_iter().flatten().filter_map(|w| Some(w.as_str()?.to_owned())).collect()
}

/// What happened to a queue, in the words of the model.
enum Step<'a> {
    Push(&'a str),
    /// With whether one of its pull requests had merged before.
    Enqueue(InLine, bool),
    Evict(&'a str),
    Remove(&'a str),
    Direct,
    /// So many entries, on what was tested as this commit with at least these checks.
    Land(usize, &'a str, &'a BTreeSet<String>),
    /// The first so many entries are tested, or a result is there.
    Test(Outcome),
}

impl Queue {
    /// A group is tested on top of what is ahead of it, or a result came in.
    fn tested(&mut self, d: &Json) -> Result<Verdict, Fault> {
        let (Some(onto), Some(_)) = (d["onto"].as_str(), d["entries"].as_array()) else {
            self.blind = true;
            return Ok(Verdict::Unknown);
        };
        let own: Vec<String> = words(&d["entries"]);
        // Whatever is not known to be the branch or a tested commit was never seen before.
        let ahead = match self.results.iter().find(|r| r.commit == onto) {
            _ if self.tip.as_deref() == Some(onto) => vec![],
            Some(r) => r.entries.clone(),
            None if self.blind || self.tip.is_none() => return Ok(Verdict::Unknown),
            None => return Ok(Verdict::NotAllowed),
        };
        let entries = [ahead, own].concat();
        let place = |id: &String| entries.iter().position(|e| e == id).unwrap_or(usize::MAX);
        // Those with a higher priority went ahead. The log does not say of whom, only what was tested.
        self.line.sort_by_key(|e| place(&e.entry));
        let r = Outcome {
            entries,
            commit: word(d, "commit").into(),
            checks: words(&d["checks"]),
            passed: d["passed"].as_bool(),
        };
        // What the checks ran on is what was announced.
        let running = self.results.iter().any(|o| o.passed.is_none() && o.entries == r.entries && o.commit == r.commit);

        // Tested once more, because of new rules or of what failed elsewhere. The last result counts.
        self.results.retain(|o| o.entries != r.entries);
        if running {
            self.results.push(Outcome { passed: None, checks: BTreeSet::new(), ..r.clone() });
        }
        self.take(Step::Test(r))
    }

    /// Entries reached the branch as one commit.
    fn land(&mut self, from: Option<&str>, to: &str, ids: &[String], checks: Option<&Json>) -> Result<Verdict, Fault> {
        let checks = checks.map(words::<BTreeSet<String>>);
        let known = ids.iter().all(|id| self.line.iter().any(|e| e.entry == *id));
        let place = |id: &String| ids.iter().position(|e| e == id).unwrap_or(usize::MAX);
        let was: Vec<String> = self.line.iter().take(ids.len()).map(|e| e.entry.clone()).collect();
        let next = was == ids;
        // Whoever landed did, so what follows is judged from there.
        self.line.sort_by_key(|e| place(&e.entry));
        let verdict = match &checks {
            None => Verdict::Unknown,
            _ if self.blind || self.tip.is_none() => Verdict::Unknown,
            Some(_) if !known || !next || self.tip.as_deref() != from => Verdict::NotAllowed,
            Some(checks) => return self.take(Step::Land(ids.len(), to, checks)),
        };
        self.line.retain(|e| !ids.contains(&e.entry));
        self.results.clear();
        Ok(verdict)
    }

    /// Asks the model whether it could do this too, and takes over what it then has. If not, it happened all
    /// the same, so what follows is judged from there.
    fn take(&mut self, step: Step) -> Result<Verdict, Fault> {
        if self.blind {
            self.adopt(step);
            return Ok(Verdict::Unknown);
        }
        let model = match &*MODEL {
            Ok(m) => m,
            Err(e) => return Err(Fault::Broken(format!("MergeQueue.tla: {e}"))),
        };
        if self.line.len() >= TOGETHER {
            self.adopt(step);
            return Ok(Verdict::TooLarge);
        }
        let at = |id: &str| 1 + self.line.iter().take_while(|e| e.entry != id).count();
        let count = |n: usize| Value::Int(i64::try_from(n).unwrap_or(i64::MAX));
        // Whether a landing counts depends on the checks that are required now, and on the very commit.
        let counts = |r: &Outcome| match &step {
            Step::Land(n, commit, checks) => {
                r.entries.len() != *n || (r.commit == *commit && r.checks.is_superset(checks))
            }
            _ => true,
        };
        let results: Vec<Outcome> = self.results.iter().filter(|r| counts(r)).cloned().collect();
        let mut merged = None;
        let (names, steps): (Vec<String>, Vec<(&str, Vec<Value>)>) = match &step {
            Step::Push(id) => (vec![], vec![("Push", vec![Value::text(id)])]),
            Step::Enqueue(e, before) => {
                // Two entries with one pull request are one that is queued twice.
                let twice = self.line.iter().find(|o| !o.pulls.is_disjoint(&e.pulls)).map(|o| o.entry.clone());
                let name = twice.unwrap_or_else(|| e.entry.clone());
                merged = before.then(|| name.clone());
                (vec![name.clone()], vec![("Enqueue", vec![Value::text(&name)])])
            }
            Step::Evict(id) => (vec![], vec![("Evict", vec![count(at(id))])]),
            Step::Remove(id) => (vec![], vec![("Withdraw", vec![Value::text(id)]), ("Remove", vec![count(at(id))])]),
            Step::Direct => (vec![], vec![("DirectMove", vec![])]),
            Step::Land(n, ..) => (vec![], vec![("Land", vec![count(*n)])]),
            Step::Test(r) => {
                let n = r.entries.len();
                let same = self.line.iter().map(|e| &e.entry).take(n).eq(&r.entries);
                if !same {
                    self.adopt(step);
                    return Ok(Verdict::NotAllowed);
                }
                let start = ("StartTest", vec![count(n)]);
                let finish = ("FinishTest", vec![tested(r.entries.iter())]);
                let running = self.results.iter().any(|o| o.entries == r.entries);
                let steps = match (running, r.passed) {
                    (true, _) => vec![finish],
                    (false, None) => vec![start],
                    // Everything had passed before on the same files, so nothing had to run.
                    (false, Some(_)) => vec![start, finish],
                };
                (vec![], steps)
            }
        };
        let all: BTreeSet<&String> = self.line.iter().map(|e| &e.entry).chain(&names).collect();
        let limit = |n: &str| (n.into(), Value::Int(NO_LIMIT));
        let constants: BTreeMap<Arc<str>, Value> = BTreeMap::from([
            ("PRs".into(), Value::set(all.iter().map(|n| Value::text(n)))),
            ("Bug".into(), "none".into()),
            limit("MaxVer"),
            limit("Window"),
            limit("MaxDirect"),
            limit("MaxCrash"),
            limit("MaxPolicy"),
            limit("MaxOvertake"),
        ]);
        let allowed = Allowed { model, constants, most: MOST };
        let mut now = self.state(&all, &results, merged.as_ref());
        for (name, args) in &steps {
            let next = match allowed.next(&now, name, args) {
                Ok(next) => next,
                Err(Trouble::TooLong) => {
                    self.adopt(step);
                    return Ok(Verdict::TooLarge);
                }
                Err(Trouble::Unclear(e)) => return Err(Fault::Broken(format!("MergeQueue.tla, {name}: {e}"))),
            };
            // A test ends in one of two ways, and the log says in which.
            let wanted = |s: &State| match (&step, *name) {
                (Step::Test(r), "FinishTest") => s[if r.passed == Some(true) { "passed" } else { "failed" }]
                    .members()
                    .contains(&&tested(r.entries.iter())),
                _ => true,
            };
            match next.into_iter().find(wanted) {
                Some(s) => now = s,
                None => {
                    self.adopt(step);
                    return Ok(Verdict::NotAllowed);
                }
            }
        }
        // The line and what still applies are now as the model has them.
        let left: Vec<String> = sequence(&now["queue"]).iter().map(|c| name_of(c.at("pr"))).collect();
        let main: Vec<String> = sequence(&now["main"]).iter().map(|c| name_of(c.at("pr"))).collect();
        let still: BTreeSet<Vec<String>> = ["running", "passed", "failed"]
            .iter()
            .flat_map(|n| now[*n].members())
            .filter_map(|v| Some(sequence(v.of(&Value::Int(1))?).iter().map(|c| name_of(c.at("pr"))).collect()))
            .collect();
        match step {
            Step::Enqueue(e, _) => self.line.push(e),
            Step::Test(r) => {
                self.results.retain(|o| o.entries != r.entries);
                self.results.push(r);
            }
            _ => {}
        }
        self.line.retain(|e| left.contains(&e.entry));
        self.results.retain(|r| still.contains(&r.entries));
        for r in &mut self.results {
            r.entries.drain(..main.len());
        }
        self.results.retain(|r| !r.entries.is_empty());
        Ok(Verdict::Allowed)
    }

    fn adopt(&mut self, step: Step) {
        match step {
            Step::Push(id) | Step::Evict(id) | Step::Remove(id) => self.line.retain(|e| e.entry != id),
            Step::Enqueue(e, _) => {
                self.line.retain(|o| o.pulls.is_disjoint(&e.pulls));
                self.line.push(e);
            }
            Step::Direct => self.results.clear(),
            Step::Land(n, ..) => {
                self.line.drain(..n.min(self.line.len()));
                self.results.clear();
            }
            Step::Test(r) => {
                self.results.retain(|o| o.entries != r.entries);
                self.results.push(r);
            }
        }
        let line: Vec<String> = self.line.iter().map(|e| e.entry.clone()).collect();
        self.results.retain(|r| line.starts_with(&r.entries));
    }

    fn state(&self, all: &BTreeSet<&String>, results: &[Outcome], merged: Option<&String>) -> State {
        let each = |n: i64| Value::fun(all.iter().map(|p| (Value::text(p), Value::Int(n))));
        let of = |passed: Option<bool>| {
            Value::set(results.iter().filter(|r| r.passed == passed).map(|r| tested(r.entries.iter())))
        };
        let nothing = || Value::seq([]);
        BTreeMap::from([
            ("main".into(), nothing()),
            ("head".into(), each(1)),
            // Who approved is not in the log in a way that could be judged. See `docs/PROOF.md`.
            ("approved".into(), each(1)),
            ("policy".into(), Value::Int(1)),
            ("queue".into(), Value::seq(self.line.iter().map(|e| pinned(&e.entry)))),
            ("overtaken".into(), each(0)),
            ("merged".into(), Value::set(merged.map(|m| Value::text(m)))),
            ("running".into(), of(None)),
            ("passed".into(), of(Some(true))),
            ("failed".into(), of(Some(false))),
            ("decided".into(), nothing()),
            ("crashes".into(), Value::Int(0)),
        ])
    }
}

/// An entry at the version that was queued.
fn pinned(entry: &str) -> Value {
    Value::fun([("pr".into(), Value::text(entry)), ("ver".into(), Value::Int(1))])
}
/// These entries on top of the branch, under the policy of now.
fn tested<'a>(entries: impl Iterator<Item = &'a String>) -> Value {
    Value::seq([Value::seq(entries.map(|e| pinned(e))), Value::Int(1)])
}
fn sequence(v: &Value) -> Vec<&Value> {
    (1..).map_while(|n| v.of(&Value::Int(n))).collect()
}
fn name_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::Text(s)) => s.to_string(),
        _ => String::new(),
    }
}
