//! Results for each test, from the JUnit files that most test programs can write (CI-7): what failed,
//! how each test did before, which are slow, and which cannot be relied on (CI-8).
//!
//! All results of one file are kept together in the file store, so that a run with ten thousand tests
//! adds a few records and not ten thousand.

use crate::engine::{Attempt, Doing};
use crate::in_code::Repositories;
use crate::kept::Artifact;
use crate::model::*;
use crate::ops::{operation, workflow};
use files::store::Files;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use rules::access::Level;
use rules::queue::Repeat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Results>()
        .query::<History>()
        .query::<Unreliable>()
        .command::<SetAside>()
        .command::<TakeBack>()
        .command::<Care>()
}

const DAY: u64 = 86_400_000;
/// The largest file that is read, and the most tests in one.
const LARGEST: usize = 32 << 20;
const TESTS: usize = 50_000;
/// What stands for all tests of a program that names none of them.
const ALL: &str = "all tests";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TestOutcome")]
pub enum TestOutcome {
    Failed,
    Passed,
    Skipped,
}
/// One test in one attempt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestCase")]
pub struct Case {
    /// Its class or file, and its name: `cart > adds a line`.
    pub test: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub outcome: TestOutcome,
    pub millis: u64,
    /// What makes it fail in the same way again, from a property called `seed` or `case`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    /// What it said when it failed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
}

/// Reads a JUnit file, in any of the ways that programs write them.
pub fn junit(bytes: &[u8]) -> Result<Vec<Case>, String> {
    let text = String::from_utf8_lossy(bytes);
    // Some programs write colours into it, which XML does not allow.
    let clean: String = text.chars().filter(|c| *c >= ' ' || matches!(c, '\n' | '\t' | '\r')).collect();
    let doc = roxmltree::Document::parse(clean.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let mut all = Vec::new();
    for c in doc.descendants().filter(|n| n.has_tag_name("testcase")).take(TESTS) {
        let of = |n: &str| c.attribute(n).map(str::trim).filter(|v| !v.is_empty());
        let suite = c.ancestors().find(|a| a.has_tag_name("testsuite"));
        let group = of("classname").or_else(|| suite.and_then(|s| s.attribute("name")));
        let name = of("name").unwrap_or("unnamed");
        let test = match group.filter(|g| *g != name && !name.starts_with(g)) {
            Some(g) => format!("{g} > {name}"),
            None => name.to_owned(),
        };
        let is_path = |s: &&str| s.contains('.') && !s.contains(' ') && (s.contains('/') || !s.contains("::"));
        let file = of("file").or_else(|| suite.and_then(|s| s.attribute("file")));
        let file = file.or_else(|| suite.and_then(|s| s.attribute("name")).filter(is_path));
        let bad = c.children().find(|n| n.has_tag_name("failure") || n.has_tag_name("error"));
        let seed = c.descendants().filter(|n| n.has_tag_name("property")).find_map(|p| {
            let named = p.attribute("name").is_some_and(|n| n == "seed" || n == "case");
            p.attribute("value").or_else(|| p.text()).filter(|v| named && !v.trim().is_empty())
        });
        let skipped = c.children().any(|n| n.has_tag_name("skipped"));
        let message = bad.map_or(String::new(), |b| {
            let (short, long) = (b.attribute("message").unwrap_or_default(), b.text().unwrap_or_default().trim());
            if long.starts_with(short) { long.to_owned() } else { format!("{short}\n{long}") }
        });
        all.push(Case {
            test: test.chars().take(500).collect(),
            file: file.map(|f| f.trim_start_matches("./").to_owned()),
            outcome: match (bad.is_some(), skipped) {
                (true, _) => TestOutcome::Failed,
                (_, true) => TestOutcome::Skipped,
                _ => TestOutcome::Passed,
            },
            millis: of("time").and_then(|t| t.replace(',', "").parse::<f64>().ok()).map_or(0, millis),
            seed: seed.map(|s| s.trim().replace(['\n', '\t'], " ").chars().take(1000).collect()),
            message: message.trim().chars().take(4000).collect(),
        });
    }
    Ok(all)
}
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn millis(seconds: f64) -> u64 {
    (seconds.clamp(0.0, 1e7) * 1000.0).round() as u64
}

/// The results in one file that a step kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestSuite")]
pub struct Suite {
    pub run: String,
    pub at: u64,
    pub item: u64,
    pub attempt: u64,
    /// The file it was read from.
    pub name: String,
    pub place: Scope,
    pub workflow: String,
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contents: Option<Contents>,
    pub hash: String,
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
    pub millis: u64,
    pub seq: u64,
    pub when: u64,
}
impl Record for Suite {
    const TABLE: &'static str = "test_suite";
    type Key = (String, u64, u64, u64, String);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.at, self.item, self.attempt, self.name.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("latest", (&self.workflow, &self.step, u64::MAX - self.seq, self.item))];
        if let Some(c) = &self.contents {
            all.push(index("contents", (&self.workflow, &self.step, &c.commit, u64::MAX - self.seq)));
        }
        all
    }
}
impl Suite {
    pub(crate) fn cases(&self, v: &View) -> Result<Vec<Case>, Fault> {
        Ok(serde_json::from_slice(&v.service::<Files>()?.read(&self.hash)?)?)
    }
}

/// A test that passed and failed on the same contents (CI-8).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnreliableTest")]
pub struct Unsteady {
    pub workflow: String,
    pub step: String,
    pub test: String,
    pub place: Scope,
    pub first_at: u64,
    pub last_at: u64,
    /// On how many versions it did both.
    pub times: u64,
    /// The latest of them, with a run in which it failed and one in which it passed.
    pub contents: Contents,
    pub failed_in: String,
    pub passed_in: String,
    /// Who looks after it.
    pub owner: String,
    /// The ticket about it, once there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aside: Option<Aside>,
}
/// A test whose failures do not count for a while.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestSetAside")]
pub struct Aside {
    pub reason: String,
    pub until: u64,
    pub by: Author,
    pub at: u64,
}
impl Record for Unsteady {
    const TABLE: &'static str = "unreliable_test";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.workflow.clone(), self.step.clone(), self.test.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("place", (&self.place.0, u64::MAX - self.last_at))]
    }
}

/// How long the files of a split step took, as it was when the step started, so that all its parts
/// divide them the same way.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Took {
    pub run: String,
    pub at: u64,
    pub place: Scope,
    pub files: BTreeMap<String, u64>,
}
impl Record for Took {
    const TABLE: &'static str = "split_step";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.at)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}
/// The files and their times in the latest run that finished this step with results.
pub(crate) fn took(v: &View, workflow: &str, step: &str) -> Result<BTreeMap<String, u64>, Fault> {
    let mut files = BTreeMap::new();
    let all = v.by::<Suite>("latest", &(workflow, step), None, 100)?.items;
    let Some(run) = all.first().map(|s| s.run.clone()) else { return Ok(files) };
    for s in all.iter().filter(|s| s.run == run) {
        for c in s.cases(v)? {
            if let Some(f) = c.file {
                *files.entry(f).or_default() += c.millis;
            }
        }
    }
    Ok(files)
}
/// Divides files over `into` machines so that each has about as much to do, longest first. The same
/// input always gives the same division. Files without a time count as an average one.
pub fn divide(mut files: Vec<String>, took: &BTreeMap<String, u64>, into: usize) -> Vec<Vec<String>> {
    files.sort();
    files.dedup();
    let known: Vec<u64> = files.iter().filter_map(|f| took.get(f).copied()).collect();
    let average = if known.is_empty() { 1 } else { (known.iter().sum::<u64>() / known.len() as u64).max(1) };
    let time = |f: &String| took.get(f).copied().unwrap_or(average).max(1);
    files.sort_by_key(|f| std::cmp::Reverse(time(f)));
    let mut parts = vec![(0u64, Vec::new()); into.max(1)];
    for f in files {
        if let Some(least) = parts.iter_mut().min_by_key(|(t, _)| *t) {
            least.0 += time(&f);
            least.1.push(f);
        }
    }
    parts.into_iter().map(|(_, all)| all).collect()
}

/// A step kept a file of results. What cannot be read is told in the step's log by whoever asks.
pub(crate) fn kept(tx: &mut Tx, doing: &Doing, a: &Attempt, step: &str, name: &str, hash: &str) -> Result<(), Fault> {
    let files = tx.service::<Files>()?.clone();
    if files.open(hash)?.size() > LARGEST as u64 {
        return Ok(());
    }
    let Ok(cases) = junit(&files.read(hash)?) else { return Ok(()) };
    add(tx, doing, a, step, name, &cases)
}

/// Finds what test programs said in the log of a step. `crates/app` fills it in, as evidence knows
/// the programs.
pub struct Reads(pub fn(&str) -> Vec<Case>);
/// Formats in which a step keeps what its tests did.
const REPORTS: [&str; 4] = ["junit", "cargo_test", "go_test", "evidence"];
/// What a command printed, if it kept no report of its tests, so that this is all there is to know
/// about them.
pub fn unreported(v: &View, doing: &Doing, i: usize) -> Result<Option<String>, Fault> {
    let s = &doing.steps[i];
    if doing.step(i)?.run.is_none() {
        return Ok(None);
    }
    let kept = v.list::<Artifact>(&(&s.run, s.at, s.item), None, usize::MAX)?.items;
    let is_report = |a: &Artifact| a.format.as_deref().is_some_and(|f| REPORTS.contains(&f));
    if kept.iter().any(|a| a.attempt == s.attempt && is_report(a)) {
        return Ok(None);
    }
    crate::logs::whole(v, &Attempt { run: s.run.clone(), at: s.at, item: s.item, attempt: s.attempt })
}
/// A command ended. If it kept no report, what it printed says what its tests did.
pub(crate) fn printed(tx: &mut Tx, doing: &Doing, a: &Attempt, i: usize) -> Result<(), Fault> {
    let Some(text) = unreported(tx, doing, i)? else { return Ok(()) };
    let cases = (tx.service::<Reads>()?.0)(&text);
    if cases.is_empty() {
        return Ok(());
    }
    add(tx, doing, a, &doing.steps[i].id, "log", &cases)
}
fn add(tx: &mut Tx, doing: &Doing, a: &Attempt, step: &str, name: &str, cases: &[Case]) -> Result<(), Fault> {
    let files = tx.service::<Files>()?.clone();
    let count = |o| cases.iter().filter(|c| c.outcome == o).count() as u64;
    let run = &doing.run;
    let suite = Suite {
        run: a.run.clone(),
        at: a.at,
        item: a.item,
        attempt: a.attempt,
        name: name.to_owned(),
        place: run.place.clone(),
        workflow: run.workflow.clone(),
        step: step.to_owned(),
        contents: run.contents.clone(),
        hash: files.put(&mut serde_json::to_vec(cases)?.as_slice())?.hash,
        passed: count(TestOutcome::Passed),
        failed: count(TestOutcome::Failed),
        skipped: count(TestOutcome::Skipped),
        millis: cases.iter().map(|c| c.millis).sum(),
        seq: tx.seq(),
        when: tx.now(),
    };
    tx.put(&suite)?;
    // A test may try a text that nobody uses, so it says nothing about how reliable they are.
    if let Some(c) = run.contents.as_ref().filter(|_| run.trial.is_none()) {
        compare(tx, doing, &suite, cases, c)?;
    }
    Ok(())
}
/// Finds the tests that now did the opposite of what they did before on the same contents.
fn compare(tx: &mut Tx, doing: &Doing, new: &Suite, cases: &[Case], c: &Contents) -> Result<(), Fault> {
    let before = tx.by::<Suite>("contents", &(&new.workflow, &new.step, &c.commit), None, 20)?.items;
    let split = |all: &[Case], o| -> BTreeSet<String> {
        all.iter().filter(|c| c.outcome == o).map(|c| c.test.clone()).collect()
    };
    let (passed, failed) = (split(cases, TestOutcome::Passed), split(cases, TestOutcome::Failed));
    let mut found: BTreeMap<String, (String, String)> = BTreeMap::new();
    // With a matrix, the same test runs under other settings, which is no sign of trouble.
    for old in before.iter().filter(|s| s.key() != new.key() && s.item == new.item) {
        let all = old.cases(tx)?;
        for t in split(&all, TestOutcome::Passed).intersection(&failed) {
            found.entry(t.clone()).or_insert_with(|| (new.run.clone(), old.run.clone()));
        }
        for t in split(&all, TestOutcome::Failed).intersection(&passed) {
            found.entry(t.clone()).or_insert_with(|| (old.run.clone(), new.run.clone()));
        }
    }
    for (test, (failed_in, passed_in)) in found {
        let key = (new.workflow.clone(), new.step.clone(), test.clone());
        let old = tx.get::<Unsteady>(&key)?;
        let known = old.is_some();
        let u = match old {
            Some(o) => Unsteady {
                last_at: tx.now(),
                times: o.times + u64::from(o.contents != *c),
                contents: c.clone(),
                failed_in,
                passed_in,
                ..o
            },
            None => Unsteady {
                workflow: key.0,
                step: key.1,
                test,
                place: new.place.clone(),
                first_at: tx.now(),
                last_at: tx.now(),
                times: 1,
                contents: c.clone(),
                failed_in,
                passed_in,
                owner: doing.workflow.owner.clone(),
                ticket: None,
                aside: None,
            },
        };
        tx.put(&u)?;
        if !known {
            let e = TestUnreliable { workflow: u.workflow.clone(), step: u.step.clone(), run: new.run.clone() };
            tx.emit(&u.place, &subject(&u.workflow), &e)?;
        }
    }
    Ok(())
}

/// What failed in a run, for a later run to try again (MQ-5). In no attempt does it matter that the
/// test passed later.
pub fn failed(v: &View, run: &str) -> Result<Vec<FailedCase>, Fault> {
    let mut all = BTreeSet::new();
    for s in v.list::<Suite>(&(run,), None, usize::MAX)?.items.iter().filter(|s| s.failed > 0) {
        all.extend(cases_of(v, s)?);
    }
    Ok(all.into_iter().collect())
}
fn cases_of(v: &View, s: &Suite) -> Result<Vec<FailedCase>, Fault> {
    let all = s.cases(v)?.into_iter().filter(|c| c.outcome == TestOutcome::Failed);
    Ok(all.map(|c| FailedCase { step: s.step.clone(), test: c.test, seed: c.seed }).collect())
}
/// What this attempt has to try again: what the run was told, and what its own earlier attempts found.
pub(crate) fn to_repeat(v: &View, run: &Run, s: &StepRun) -> Result<Vec<FailedCase>, Fault> {
    let mut all: BTreeSet<FailedCase> = run.cases.iter().filter(|c| c.step == s.id).cloned().collect();
    if s.attempt > 1 {
        let suites = v.list::<Suite>(&(&s.run, s.at, s.item), None, usize::MAX)?.items;
        for old in suites.iter().filter(|o| o.attempt < s.attempt && o.failed > 0) {
            all.extend(cases_of(v, old)?);
        }
    }
    Ok(all.into_iter().collect())
}
pub(crate) enum Repeated {
    /// There was nothing to try again, or all of it passed.
    Fine,
    Failed(usize),
    /// Neither passed nor failed: the results do not mention them.
    Missing(usize),
}
/// How the cases went that this attempt had to try again.
pub(crate) fn repeated(v: &View, run: &Run, s: &StepRun) -> Result<Repeated, Fault> {
    let asked = to_repeat(v, run, s)?;
    if asked.is_empty() {
        return Ok(Repeated::Fine);
    }
    // Parts of a split step share the work, so what one does not mention may be in another.
    let whole = s.each.as_ref().is_none_or(|e| e["part"].is_null());
    let mut done: BTreeMap<String, Vec<(Option<String>, TestOutcome)>> = BTreeMap::new();
    for suite in v.list::<Suite>(&(&s.run, s.at, s.item, s.attempt), None, usize::MAX)?.items {
        for c in suite.cases(v)? {
            done.entry(c.test).or_default().push((c.seed, c.outcome));
        }
    }
    let (mut failed, mut missing) = (0, 0);
    // What a program printed can name only the file of a test that passes.
    let file_passed = |test: &str| {
        let above = test.match_indices(" > ").map(|(n, _)| &test[..n]);
        above.chain([ALL]).any(|f| done.get(f).is_some_and(|r| r.iter().all(|(_, o)| *o == TestOutcome::Passed)))
    };
    for c in &asked {
        // Without a seed any result of the test counts.
        let mut of = done.get(&c.test).into_iter().flatten().filter(|(s, _)| c.seed.is_none() || *s == c.seed);
        match of
            .clone()
            .find(|(_, o)| *o == TestOutcome::Failed)
            .or_else(|| of.find(|(_, o)| *o == TestOutcome::Passed))
        {
            Some((_, TestOutcome::Failed)) => failed += 1,
            Some(_) => {}
            None if c.seed.is_none() && file_passed(&c.test) => {}
            None => missing += 1,
        }
    }
    Ok(match (failed, missing) {
        (0, 0) => Repeated::Fine,
        (0, _) if !whole => Repeated::Fine,
        (0, n) => Repeated::Missing(n),
        (n, _) => Repeated::Failed(n),
    })
}

/// What a run did with each of these tests. `check` is one that the run just gave, so the step that
/// gives it has ended as well. Those marked `true` failed in an earlier run and have to pass. The
/// others failed in this run, and it is enough that the step that gives the check tried them again.
/// A test that someone set aside may fail, and so may one in a step that is allowed to. One in a
/// step that the workflow no longer has was left out.
pub fn became(v: &View, run: &Run, check: &str, cases: &BTreeMap<FailedCase, bool>) -> Result<Vec<Repeat>, Fault> {
    if cases.is_empty() {
        return Ok(vec![]);
    }
    let d = crate::engine::version(v, &run.workflow, run.version)?.definition;
    let steps = v.list::<StepRun>(&(&run.id,), None, usize::MAX)?.items;
    let mut found: BTreeMap<&String, Vec<Case>> = BTreeMap::new();
    for c in cases.keys() {
        if found.contains_key(&c.step) {
            continue;
        }
        let mut all = said(v, steps.iter().filter(|s| s.id == c.step))?;
        all.retain(|c| c.outcome != TestOutcome::Skipped);
        found.insert(&c.step, all);
    }
    let mut out = Vec::new();
    for (c, must_pass) in cases {
        let step = d.steps.iter().find(|s| s.id == c.step);
        let gives = step.is_some_and(|s| s.check.as_deref() == Some(check));
        let of: Vec<_> = steps.iter().filter(|s| s.id == c.step).map(|s| rules::runs::Step::from(s.state)).collect();
        let ended =
            gives || run.state.is_final() || step.is_none() || (!of.is_empty() && of.iter().all(|s| s.has_ended()));
        let same = |o: &&Case| o.test == c.test && (c.seed.is_none() || o.seed == c.seed);
        let mut tries = found.get(&c.step).into_iter().flatten().filter(same).map(|o| o.outcome).peekable();
        out.push(if step.is_some_and(|s| s.may_fail) {
            Repeat::Passed
        } else if !ended {
            if *must_pass { Repeat::Awaited } else { Repeat::Passed }
        } else if tries.peek().is_none() {
            // Without an end of its own, nobody knows whether the step would have tried it.
            let broken = of.iter().any(|s| matches!(s, rules::runs::Step::Failed | rules::runs::Step::Cancelled));
            if broken { Repeat::FailedAgain } else { Repeat::LeftOut }
        } else if *must_pass && tries.any(|o| o == TestOutcome::Failed) && !is_aside(v, &run.workflow, c)? {
            Repeat::FailedAgain
        } else {
            Repeat::Passed
        });
    }
    Ok(out)
}
/// What the last attempts of these steps say about each test.
fn said<'a>(v: &View, steps: impl Iterator<Item = &'a StepRun>) -> Result<Vec<Case>, Fault> {
    let mut all = Vec::new();
    for s in steps {
        let from = s.reused_from.as_ref().unwrap_or(&s.run);
        for suite in v.list::<Suite>(&(from, s.at, s.item, s.attempt), None, usize::MAX)?.items {
            all.extend(suite.cases(v)?);
        }
    }
    Ok(all)
}
/// The tests that a step has on a version, as far as runs of the workflow tell, and whether those
/// are all: one that did not get to its end may have left some out.
pub fn tests_of(v: &View, c: &Contents, workflow: &str, step: &str) -> Result<(BTreeSet<String>, bool), Fault> {
    let (mut all, mut complete) = (BTreeSet::new(), false);
    for r in v.by::<Run>("contents", &(&c.repo, &c.commit), None, usize::MAX)?.items {
        if r.workflow != workflow || r.trial.is_some() {
            continue;
        }
        let steps = v.list::<StepRun>(&(&r.id,), None, usize::MAX)?.items;
        let of: Vec<_> = steps.iter().filter(|s| s.id == step).collect();
        all.extend(said(v, of.iter().copied())?.into_iter().map(|c| c.test));
        complete |= !of.is_empty() && of.iter().all(|s| s.state == StepState::Succeeded);
    }
    Ok((all, complete))
}
fn is_aside(v: &View, workflow: &str, c: &FailedCase) -> Result<bool, Fault> {
    let u = v.get::<Unsteady>(&(workflow.to_owned(), c.step.clone(), c.test.clone()))?;
    Ok(u.and_then(|u| u.aside).is_some_and(|x| x.until > v.now()))
}

/// If every test that failed in this attempt is set aside, how many there are.
pub(crate) fn only_set_aside(tx: &Tx, doing: &Doing, a: &Attempt, step: &str) -> Result<Option<usize>, Fault> {
    let suites = tx.list::<Suite>(&(&a.run, a.at, a.item, a.attempt), None, usize::MAX)?.items;
    let mut count = 0;
    for s in suites.iter().filter(|s| s.failed > 0) {
        for c in s.cases(tx)?.into_iter().filter(|c| c.outcome == TestOutcome::Failed) {
            let u = tx.get::<Unsteady>(&(doing.run.workflow.clone(), step.to_owned(), c.test))?;
            if u.and_then(|u| u.aside).is_none_or(|x| x.until <= tx.now()) {
                return Ok(None);
            }
            count += 1;
        }
    }
    Ok((count > 0).then_some(count))
}

operation!(Results: ResultsIn => ResultsOut, "tests.results", "Test results", "What each test of a run did, failures first, and what changed since an earlier version.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestResultsIn")]
pub struct ResultsIn {
    pub run: String,
    /// The step's position, from `runs.get`. All steps if left out.
    #[serde(default)]
    pub at: Option<u64>,
    /// The commit to compare with, such as where the branch began. If left out, or if that commit has
    /// no results: the latest run before this one for the default branch, or else the one before.
    #[serde(default)]
    pub base: Option<String>,
    /// Only tests with this in their name.
    #[serde(default)]
    pub search: Option<String>,
    /// The slowest first, instead of the failures.
    #[serde(default)]
    pub slowest: bool,
    /// At most this many. 200 if left out.
    #[serde(default)]
    pub limit: Option<usize>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestLine")]
pub struct Line {
    #[serde(flatten)]
    pub case: Case,
    pub step: String,
    pub at: u64,
    pub item: u64,
    pub change: Change,
    /// It passed and failed on the same contents before.
    pub unreliable: bool,
    /// Its failures do not count until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_aside_until: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TestChange")]
pub enum Change {
    /// There is nothing to compare with.
    Unknown,
    Same,
    New,
    Broken,
    Fixed,
    Skipped,
    Unskipped,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestBase")]
pub struct Base {
    pub run: String,
    /// The version it was about, if it was about code.
    pub commit: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestResults")]
pub struct ResultsOut {
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
    pub millis: u64,
    /// Tests that the base had and this run does not.
    pub gone: Vec<String>,
    /// The run it was compared with.
    pub compared_with: Option<Base>,
    pub tests: Vec<Line>,
    /// How many match, of which `tests` shows the first.
    pub matching: usize,
}
fn change(old: Option<TestOutcome>, new: TestOutcome) -> Change {
    use TestOutcome::{Failed, Passed, Skipped};
    match (old, new) {
        (None, _) => Change::New,
        (Some(a), b) if a == b => Change::Same,
        (Some(Skipped), Failed) | (Some(Passed), Failed) => Change::Broken,
        (Some(Failed), Passed) => Change::Fixed,
        (Some(_), Skipped) => Change::Skipped,
        (Some(_), _) => Change::Unskipped,
    }
}
impl Query for Results {
    fn run(v: &View, i: ResultsIn) -> Result<ResultsOut, Fault> {
        let run = v.get::<Run>(&i.run)?.ok_or_else(|| Fault::not_found("such run"))?;
        let mut suites = v.list::<Suite>(&(&run.id,), None, usize::MAX)?.items;
        suites.retain(|s| i.at.is_none_or(|at| at == s.at));
        // Only what the last attempt found.
        let mut last: BTreeMap<(u64, u64), u64> = BTreeMap::new();
        for s in &suites {
            let n = last.entry((s.at, s.item)).or_default();
            *n = (*n).max(s.attempt);
        }
        suites.retain(|s| last.get(&(s.at, s.item)) == Some(&s.attempt));
        let mut out = ResultsOut {
            passed: suites.iter().map(|s| s.passed).sum(),
            failed: suites.iter().map(|s| s.failed).sum(),
            skipped: suites.iter().map(|s| s.skipped).sum(),
            millis: suites.iter().map(|s| s.millis).sum(),
            gone: Vec::new(),
            compared_with: None,
            tests: Vec::new(),
            matching: 0,
        };
        let steps: BTreeSet<String> = suites.iter().map(|s| s.step.clone()).collect();
        let mut old: BTreeMap<(String, u64, String), TestOutcome> = BTreeMap::new();
        for step in &steps {
            let base = base(v, &run, step, i.base.as_deref())?;
            for s in &base {
                let commit = s.contents.as_ref().map(|c| c.commit.clone());
                out.compared_with = Some(Base { run: s.run.clone(), commit });
                for c in s.cases(v)? {
                    old.insert((step.clone(), s.item, c.test), c.outcome);
                }
            }
        }
        for s in &suites {
            for case in s.cases(v)? {
                let before = old.remove(&(s.step.clone(), s.item, case.test.clone()));
                let known = v.get::<Unsteady>(&(run.workflow.clone(), s.step.clone(), case.test.clone()));
                // Asked only for what is shown anyway, or this would read a record for each test.
                let known = if case.outcome == TestOutcome::Failed { known? } else { None };
                let change = if out.compared_with.is_none() { Change::Unknown } else { change(before, case.outcome) };
                out.tests.push(Line {
                    step: s.step.clone(),
                    at: s.at,
                    item: s.item,
                    change,
                    unreliable: known.is_some(),
                    set_aside_until: known.and_then(|u| u.aside).map(|a| a.until).filter(|u| *u > v.now()),
                    case,
                });
            }
        }
        out.gone = old.into_keys().map(|(_, _, t)| t).collect();
        out.gone.sort();
        out.gone.dedup();
        out.gone.truncate(200);
        if let Some(s) = i.search.as_ref().map(|s| s.to_lowercase()) {
            out.tests.retain(|t| t.case.test.to_lowercase().contains(&s));
        }
        let calm = |c: Change| matches!(c, Change::Same | Change::Unknown);
        if i.slowest {
            out.tests.sort_by_key(|t| std::cmp::Reverse(t.case.millis));
        } else {
            // What this version broke comes before what was broken already.
            out.tests.sort_by_key(|t| (t.case.outcome != TestOutcome::Failed, calm(t.change)));
        }
        out.matching = out.tests.len();
        out.tests.truncate(i.limit.unwrap_or(200).min(2000));
        Ok(out)
    }
}
/// The first version among the latest few that is on the default branch.
fn on_default(v: &View, all: &[Suite]) -> Result<Option<String>, Fault> {
    let mut seen = BTreeSet::new();
    for c in all.iter().filter_map(|s| s.contents.as_ref()) {
        if seen.len() == 20 || !seen.insert(&c.commit) {
            continue;
        }
        let (Some(newest), Ok(code)) = (Repositories::newest(v, &c.repo)?, v.service::<Repositories>()) else {
            continue;
        };
        if code.0.between(v, &c.repo, Some(&newest.commit), &c.commit)?.is_empty() {
            return Ok(Some(c.commit.clone()));
        }
    }
    Ok(None)
}
/// The results to compare with: of the latest run on `commit`, or of the latest one before `run` that
/// was about the default branch, because other branches have changes that this one does not.
pub(crate) fn base(v: &View, run: &Run, step: &str, commit: Option<&str>) -> Result<Vec<Suite>, Fault> {
    let mut all = Vec::new();
    if let Some(c) = commit {
        all = v.by::<Suite>("contents", &(&run.workflow, step, c), None, 200)?.items;
    }
    if all.is_empty() {
        all = v.by::<Suite>("latest", &(&run.workflow, step), None, 400)?.items;
        let first = all.iter().filter(|s| s.run == run.id).map(|s| s.seq).min().unwrap_or(u64::MAX);
        all.retain(|s| s.seq < first);
        if let Some(on) = on_default(v, &all)? {
            all.retain(|s| s.contents.as_ref().is_some_and(|c| c.commit == on));
        }
    }
    all.retain(|s| s.run != run.id);
    let Some(latest) = all.first().map(|s| s.run.clone()) else { return Ok(Vec::new()) };
    all.retain(|s| s.run == latest);
    let last = all.iter().fold(BTreeMap::new(), |mut m: BTreeMap<u64, u64>, s| {
        let n = m.entry(s.item).or_default();
        *n = (*n).max(s.attempt);
        m
    });
    all.retain(|s| last.get(&s.item) == Some(&s.attempt));
    Ok(all)
}

operation!(History: HistoryIn => HistoryOut, "tests.history", "History of a test", "How one test did in the latest runs of its step, newest first.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestHistoryIn")]
pub struct HistoryIn {
    pub workflow: String,
    pub step: String,
    pub test: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestHistory")]
pub struct HistoryOut {
    pub results: Vec<Past>,
    pub unreliable: Option<Unsteady>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestPastResult")]
pub struct Past {
    pub run: String,
    pub item: u64,
    pub attempt: u64,
    pub commit: Option<String>,
    pub when: u64,
    pub outcome: TestOutcome,
    pub millis: u64,
    pub message: String,
}
impl Query for History {
    fn run(v: &View, i: HistoryIn) -> Result<HistoryOut, Fault> {
        let w = workflow(v, &i.workflow)?;
        let mut results = Vec::new();
        for s in v.by::<Suite>("latest", &(&w.id, &i.step), None, 60)?.items {
            for c in s.cases(v)?.into_iter().filter(|c| c.test == i.test) {
                results.push(Past {
                    run: s.run.clone(),
                    item: s.item,
                    attempt: s.attempt,
                    commit: s.contents.as_ref().map(|c| c.commit.clone()),
                    when: s.when,
                    outcome: c.outcome,
                    millis: c.millis,
                    message: c.message,
                });
            }
        }
        Ok(HistoryOut { results, unreliable: v.get::<Unsteady>(&(w.id, i.step, i.test))? })
    }
}

operation!(Unreliable: UnreliableIn => Page<Unsteady>, "tests.unreliable", "Unreliable tests", "Tests that passed and failed on the same contents, with who looks after each and whether it is set aside. Of every place you can see, if you name none.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnreliableTestsIn")]
pub struct UnreliableIn {
    #[serde(default)]
    pub place: Option<Scope>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for Unreliable {
    fn run(v: &View, i: UnreliableIn) -> Result<Page<Unsteady>, Fault> {
        crate::ops::in_places(v, i.place.as_ref(), i.after.as_deref())
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichTest {
    pub workflow: String,
    pub step: String,
    pub test: String,
}
fn unsteady(tx: &Tx, w: WhichTest) -> Result<Unsteady, Fault> {
    let why = "This test has not passed and failed on the same contents. A test that always fails has to be fixed.";
    tx.get::<Unsteady>(&(w.workflow, w.step, w.test))?.ok_or_else(|| Fault::conflict(why))
}

operation!(SetAside: AsideIn => Unsteady, "tests.set_aside", "Set test aside", "Lets a step pass although this unreliable test fails, until a date and for a reason. It is shown as a weakened check.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestSetAsideIn")]
pub struct AsideIn {
    #[serde(flatten)]
    pub which: WhichTest,
    pub reason: String,
    /// Milliseconds since 1970, at most 90 days from now.
    pub until: u64,
}
impl Command for SetAside {
    fn run(tx: &mut Tx, i: AsideIn) -> Result<Unsteady, Fault> {
        let mut u = unsteady(tx, i.which)?;
        tx.require(&u.place, Level::Manage)?;
        if i.reason.trim().is_empty() {
            return Err(Fault::invalid("Say why it is set aside."));
        }
        if i.until <= tx.now() || i.until > tx.now() + 90 * DAY {
            return Err(Fault::invalid("Choose a date within the next 90 days."));
        }
        let by = tx.actor().author();
        u.aside = Some(Aside { reason: i.reason.trim().to_owned(), until: i.until, by, at: tx.now() });
        tx.put(&u)?;
        tx.emit(&u.place, &subject(&u.workflow), &TestAside { workflow: u.workflow.clone(), step: u.step.clone() })?;
        Ok(u)
    }
}
operation!(TakeBack: WhichTest => Unsteady, "tests.take_back", "Count test again", "Ends the time in which a test's failures do not count.");
impl Command for TakeBack {
    fn run(tx: &mut Tx, i: WhichTest) -> Result<Unsteady, Fault> {
        let mut u = unsteady(tx, i)?;
        tx.require(&u.place, Level::Write)?;
        u.aside = None;
        tx.put(&u)?;
        tx.emit(&u.place, &subject(&u.workflow), &TestBack { workflow: u.workflow.clone(), step: u.step.clone() })?;
        Ok(u)
    }
}
operation!(Care: CareIn => Unsteady, "tests.assign", "Assign test", "Says who looks after an unreliable test, and which ticket is about it.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestAssignIn")]
pub struct CareIn {
    #[serde(flatten)]
    pub which: WhichTest,
    /// A member's identifier.
    #[serde(default)]
    pub owner: Option<String>,
    #[serde(default)]
    pub ticket: Option<String>,
}
impl Command for Care {
    fn run(tx: &mut Tx, i: CareIn) -> Result<Unsteady, Fault> {
        let mut u = unsteady(tx, i.which)?;
        tx.require(&u.place, Level::Write)?;
        if let Some(o) = i.owner {
            if tx.get::<access::Member>(&o)?.is_none_or(|m| !m.active) {
                return Err(Fault::not_found("such member"));
            }
            u.owner = o;
        }
        u.ticket = i.ticket.or(u.ticket);
        tx.put(&u)?;
        Ok(u)
    }
}

/// For whoever weighs evidence: the tests whose failures do not count now (EV-10).
pub fn set_aside(v: &View, workflow: &str) -> Result<Vec<Unsteady>, Fault> {
    let all = v.list::<Unsteady>(&(workflow,), None, usize::MAX)?.items;
    Ok(all.into_iter().filter(|u| u.aside.as_ref().is_some_and(|a| a.until > v.now())).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn results_are_read_as_common_programs_write_them() {
        let jest = r#"<?xml version="1.0"?><testsuites><testsuite name="cart" file="src/cart.test.ts"><testcase classname="cart" name="cart adds" time="0.5"/>
            <testcase classname="cart" name="removes" time="1,200.25"><failure>Expected 1
            at src/cart.ts:3</failure></testcase></testsuite></testsuites>"#;
        let all = junit(jest.as_bytes()).unwrap();
        assert_eq!((all[0].test.as_str(), all[0].millis, all[0].outcome), ("cart adds", 500, TestOutcome::Passed));
        assert_eq!((all[1].test.as_str(), all[1].millis), ("cart > removes", 1_200_250));
        assert!(all[1].message.starts_with("Expected 1") && all[1].file.as_deref() == Some("src/cart.test.ts"));
        let vitest = "<testsuites><testsuite name=\"./web/a.test.ts\"><testcase name=\"x\"><skipped/></testcase>\
                      <testcase name=\"y\"><error message=\"bad \u{1b}[31mred\"/></testcase></testsuite></testsuites>";
        let all = junit(vitest.as_bytes()).unwrap();
        assert_eq!((all[0].outcome, all[0].file.as_deref()), (TestOutcome::Skipped, Some("web/a.test.ts")));
        assert_eq!((all[1].outcome, all[1].message.as_str()), (TestOutcome::Failed, "bad [31mred"));
        assert!(junit(b"not xml").is_err());
    }

    proptest! {
        /// CI-3: whatever is known about their times, each file is run once, and no machine has more
        /// to do than the average and one more file.
        #[test]
        fn each_file_is_in_exactly_one_part(
            files in proptest::collection::vec("[a-f]{1,3}", 0..40),
            times in proptest::collection::btree_map("[a-f]{1,3}", 0u64..10_000, 0..40),
            into in 1usize..8,
        ) {
            let parts = divide(files.clone(), &times, into);
            prop_assert_eq!(parts.len(), into);
            let mut all: Vec<String> = parts.concat();
            all.sort();
            let mut once = files.clone();
            once.sort();
            once.dedup();
            prop_assert_eq!(&all, &once);
            // In any order they are found, because machines look for themselves.
            let mut other = files;
            other.reverse();
            prop_assert_eq!(&parts, &divide(other, &times, into));
            if once.iter().all(|f| times.contains_key(f)) {
                let time = |f: &String| times[f].max(1);
                let total: u64 = once.iter().map(time).sum();
                let longest = once.iter().map(time).max().unwrap_or(0);
                for p in &parts {
                    prop_assert!(p.iter().map(time).sum::<u64>() <= total / into as u64 + longest);
                }
            }
        }
    }
}
