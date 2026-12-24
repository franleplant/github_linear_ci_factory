//! The merge queue and workflows, connected. The queue makes versions and counts tries, and
//! workflows run the checks.

use ::pulls::model::Version;
use ::queue::model::{Case, Failure, LetGo, Test, Testing};
use ::queue::others::{Ended, Gives, Others, Repeat};
use ::queue::same::with_earlier;
use kernel::*;
use std::collections::{BTreeMap, BTreeSet};
use workflows::engine::{self, Start};
use workflows::model::{Cause, Check, Contents, FailedCase, Money, Run, RunEnded, StartedBy, Status, Workflow};
use workflows::results;

pub fn others() -> Others {
    Others { ended, again, stop, cost, covers, repeated, runs, busy, gives }
}
pub fn connect(r: Registry) -> Registry {
    r.reaction(remember)
}

fn ended(v: &View, run: &str) -> Result<Option<Ended>, Fault> {
    let Some(run) = v.get::<Run>(&run.to_owned())?.filter(|r| r.state.is_final() && !r.edited) else {
        return Ok(None);
    };
    let Some(c) = run.contents else { return Ok(None) };
    let d = engine::version(v, &run.workflow, run.version)?.definition;
    let mut silent = Vec::new();
    for name in d.steps.into_iter().filter_map(|s| s.check) {
        let known = v.get::<Check>(&(c.repo.clone(), c.commit.clone(), name.clone()))?;
        let said = |c: Check| c.results.iter().any(|r| r.run.as_ref() == Some(&run.id));
        if !known.is_some_and(said) {
            silent.push(name);
        }
    }
    Ok(Some(Ended { repo: c.repo, commit: c.commit, silent }))
}

/// A workflow that only a change in the queue has is a draft until that lands.
fn can_run(w: &Workflow, old: &Run) -> bool {
    w.status == Status::On || (w.status == Status::Draft && old.version != w.version)
}
fn again(tx: &mut Tx, run: &str) -> Result<Result<String, String>, Fault> {
    let gone = || Ok(Err("Its workflow is not on any more.".into()));
    let Some(old) = tx.get::<Run>(&run.to_owned())? else { return gone() };
    let Some(w) = tx.get::<Workflow>(&old.workflow)?.filter(|w| can_run(w, &old)) else { return gone() };
    let mut cases = results::failed(tx, &old.id)?;
    cases.extend(old.cases.iter().cloned());
    let known = cases.clone();
    let cause = Cause { by: StartedBy::Plumbline, repeats: Some(old.id.clone()), ..old.cause.clone() };
    let s = Start {
        cases,
        inputs: old.inputs.clone(),
        contents: old.contents.clone(),
        asked_by: old.asked_by.clone(),
        untrusted: old.untrusted || tx.is_untrusted_run(&old.id)?,
        ..Start::new(cause)
    };
    Ok(match engine::start(tx, &w, old.version, s)? {
        Ok(new) => {
            // What passed did so without the cases that are new, so then all of it is done again.
            if new.cases.iter().all(|c| known.contains(c)) {
                engine::keep_successes(tx, &old, &new)?;
            }
            Ok(new.id)
        }
        Err((_, why)) => Err(why),
    })
}

/// The runs that the queue caused on a version. Someone may also have started one by hand.
fn ours(v: &View, repo: &str, commit: &str) -> Result<Vec<Run>, Fault> {
    let mut all = v.by::<Run>("contents", &(repo, commit), None, usize::MAX)?.items;
    all.retain(|r| r.cause.event["kind"] == Testing::KIND);
    Ok(all)
}
fn stop(tx: &mut Tx, repo: &str, commit: &str) -> Result<(), Fault> {
    for r in ours(tx, repo, commit)?.into_iter().filter(|r| !r.state.is_final()) {
        engine::stop(tx, &r.id, "The merge queue does not need this version any more.")?;
    }
    Ok(())
}
fn cost(v: &View, repo: &str, commit: &str) -> Result<u64, Fault> {
    let mut all = 0_u64;
    for r in ours(v, repo, commit)? {
        all = all.saturating_add(v.get::<Money>(&format!("run:{}", r.id))?.map_or(0, |m| m.spent));
    }
    Ok(all)
}
fn runs(v: &View, repo: &str, commit: &str) -> Result<Vec<String>, Fault> {
    Ok(ours(v, repo, commit)?.into_iter().map(|r| r.id).collect())
}
fn busy(v: &View, repo: &str, commit: &str) -> Result<bool, Fault> {
    Ok(ours(v, repo, commit)?.iter().any(|r| !r.state.is_final()))
}
fn gives(v: &View, repo: &str, commit: &str, check: &str) -> Result<Gives, Fault> {
    use workflows::given;
    // One that has begun goes on, even if its workflow was turned off since.
    for r in ours(v, repo, commit)? {
        let d = engine::version(v, &r.workflow, r.version)?.definition;
        if d.steps.iter().any(|s| s.check.as_deref() == Some(check)) {
            return Ok(Gives::Ready);
        }
    }
    Ok(match given::gives(v, repo, &[check.to_owned()])?[..] {
        [given::Gives::Off] => Gives::Off,
        [given::Gives::NotForQueue] => Gives::NotForQueue,
        [given::Gives::Ready] => Gives::Ready,
        _ => Gives::Nothing,
    })
}

/// The pull requests that a run was about.
fn about(v: &View, run: &Run, c: &Contents) -> Result<BTreeSet<u64>, Fault> {
    let mut all = BTreeSet::new();
    for t in v.by::<Test>("commit", &(&c.repo, &c.commit), None, usize::MAX)?.items {
        for e in &t.entries {
            all.extend(::queue::line::entry(v, e)?.ids());
        }
    }
    for p in v.by::<Version>("head", &(&c.repo, &c.commit), None, usize::MAX)?.items {
        all.insert(p.pull);
    }
    let data = &run.cause.event["data"];
    if run.cause.event["kind"].as_str().is_some_and(|k| k.starts_with("pull.")) && data["repo"] == c.repo.as_str() {
        all.extend(data["pull"].as_u64());
    }
    Ok(all)
}
/// The same, for a run that may have no contents.
pub fn pulls_of(v: &View, run: &Run) -> Result<BTreeSet<u64>, Fault> {
    run.contents.as_ref().map_or(Ok(BTreeSet::new()), |c| about(v, run, c))
}
/// Whether a run was about what a pull request has in it now, and not about earlier commits or a
/// combination that the queue tried.
pub fn is_current(v: &View, run: &Run, p: &::pulls::Pull) -> Result<bool, Fault> {
    let Some(c) = &run.contents else { return Ok(false) };
    let own = p.head.to_string() == c.commit;
    let tried = p.trial.as_ref().and_then(|t| t.commit).is_some_and(|t| t.to_string() == c.commit);
    Ok((own || tried) && !::queue::line::is_ours(v, &c.repo, &c.commit)?)
}

/// Keeps in mind which runs had tests that failed for a pull request (MQ-5).
fn remember(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != RunEnded::KIND {
        return Ok(());
    }
    let id = e.data["run"].as_str().unwrap_or_default().to_owned();
    let Some(run) = tx.get::<Run>(&id)? else { return Ok(()) };
    let Some(c) = run.contents.clone() else { return Ok(()) };
    if results::failed(tx, &run.id)?.is_empty() {
        return Ok(());
    }
    for pull in about(tx, &run, &c)? {
        let f =
            Failure { pull, repo: c.repo.clone(), workflow: run.workflow.clone(), run: run.id.clone(), at: tx.now() };
        tx.put(&f)?;
    }
    Ok(())
}
/// Which pull requests brought which tests, found out from what the queue tested. A group fails for
/// everyone in it, and a test that one of them brings cannot be asked of the others (MQ-4).
#[derive(Default)]
struct Origins {
    /// The versions that each failed run stood on, the first one without a pull request.
    lines: BTreeMap<String, Vec<(Option<u64>, String)>>,
    /// The tests of a step on a version, and whether those are all.
    tests: BTreeMap<(String, String), (BTreeSet<String>, bool)>,
}
impl Origins {
    /// Whether one of these failures shows that this test came with someone else, who has not
    /// merged. Once they have, it is there for everyone.
    fn is_of_another(&mut self, v: &View, one: &Failure, all: &[Failure], c: &FailedCase) -> Result<bool, Fault> {
        for f in all.iter().filter(|f| f.pull == one.pull) {
            let line = match self.lines.get(&f.run) {
                Some(l) => l.clone(),
                None => {
                    let l = line_of(v, f)?;
                    self.lines.insert(f.run.clone(), l.clone());
                    l
                }
            };
            let mut had = Vec::new();
            for (_, commit) in &line {
                let at = (commit.clone(), c.step.clone());
                if !self.tests.contains_key(&at) {
                    let on = Contents { repo: f.repo.clone(), commit: commit.clone() };
                    self.tests.insert(at.clone(), results::tests_of(v, &on, &f.workflow, &c.step)?);
                }
                let (tests, complete) = &self.tests[&at];
                had.push(if tests.contains(&c.test) { Some(true) } else { complete.then_some(false) });
            }
            let Some(range) = rules::queue::brought(&had) else { continue };
            let by: Vec<u64> = line[range].iter().filter_map(|(p, _)| *p).collect();
            let mut open = !by.contains(&f.pull);
            for p in by {
                open &= v.get::<::pulls::Pull>(&p)?.is_some_and(|p| p.state != ::pulls::State::Merged);
            }
            if open {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
/// What a run that failed in the queue was about: each version it stood on, and whose it was.
/// Nothing if it was about something else.
fn line_of(v: &View, f: &Failure) -> Result<Vec<(Option<u64>, String)>, Fault> {
    let Some(c) = v.get::<Run>(&f.run)?.and_then(|r| r.contents) else { return Ok(vec![]) };
    let on = |commit: &str| -> Result<Option<Test>, Fault> {
        Ok(v.by::<Test>("commit", &(&f.repo, commit), None, usize::MAX)?.items.into_iter().next_back())
    };
    let (mut line, mut at) = (Vec::new(), c.commit);
    // Those ahead of it in the queue were tested as groups of their own.
    while let Some(t) = on(&at)?.filter(|t| !t.parts.is_empty() && line.len() < LONGEST) {
        line.extend(t.parts.iter().rev().map(|p| (Some(p.pull), p.commit.to_string())));
        at = t.onto.to_string();
    }
    if !line.is_empty() {
        line.push((None, at));
        line.reverse();
    }
    Ok(line)
}
/// How many versions are looked at to find who brought a test.
const LONGEST: usize = 200;
/// Everything that failed in a workflow for a pull request, or for an earlier one with the same
/// contents, in runs other than one, unless someone
/// has accepted since that it can no longer be tried.
fn failed(v: &View, pull: u64, workflow: &str, but: &str) -> Result<Vec<FailedCase>, Fault> {
    let mut all = Vec::new();
    let mut found = Vec::new();
    for p in with_earlier(v, pull)? {
        found.extend(v.list::<Failure>(&(p, workflow), None, usize::MAX)?.items);
    }
    let mut origins = Origins::default();
    for f in found.iter().filter(|f| f.run != but) {
        for c in results::failed(v, &f.run)? {
            if origins.is_of_another(v, f, &found, &c)? {
                continue;
            }
            if v.get::<LetGo>(&(pull, named(workflow, &c).key()))?.is_none_or(|l| l.at < f.at) {
                all.push(c);
            }
        }
    }
    Ok(all)
}
/// What failed for a pull request, or in an earlier try within this run, and what the run did
/// with it.
fn repeated(v: &View, run: &str, check: &str, pull: u64) -> Result<Vec<(Case, Repeat)>, Fault> {
    let Some(r) = v.get::<Run>(&run.to_owned())? else { return Ok(vec![]) };
    let mut cases = BTreeMap::new();
    let ended = v.get::<Failure>(&(pull, r.workflow.clone(), r.id.clone()))?;
    for c in results::failed(v, &r.id)? {
        let gone = v.get::<LetGo>(&(pull, named(&r.workflow, &c).key()))?;
        if !gone.zip(ended.as_ref()).is_some_and(|(l, f)| l.at >= f.at) {
            cases.insert(c, false);
        }
    }
    cases.extend(failed(v, pull, &r.workflow, &r.id)?.into_iter().map(|c| (c, true)));
    let done = results::became(v, &r, check, &cases)?;
    Ok(cases.keys().map(|c| named(&r.workflow, c)).zip(done).collect())
}
fn named(workflow: &str, c: &FailedCase) -> Case {
    Case { workflow: workflow.into(), step: c.step.clone(), test: c.test.clone(), seed: c.seed.clone() }
}
/// What has to pass again in a run on a version that the queue tests.
pub fn cases(v: &View, workflow: &str, c: &Contents) -> Result<Vec<FailedCase>, Fault> {
    let mut all = BTreeSet::new();
    for t in v.by::<Test>("commit", &(&c.repo, &c.commit), None, usize::MAX)?.items {
        for e in &t.entries {
            for pull in ::queue::line::entry(v, e)?.ids() {
                all.extend(failed(v, pull, workflow, "")?);
            }
        }
    }
    Ok(all.into_iter().collect())
}
/// Whether a run tried again everything that failed for a pull request in its workflow. It tries
/// its own failures again by itself. Gives nothing if nothing ever failed.
fn covers(v: &View, run: &str, pull: u64) -> Result<Option<bool>, Fault> {
    let Some(r) = v.get::<Run>(&run.to_owned())? else {
        for p in with_earlier(v, pull)? {
            if !v.list::<Failure>(&(p,), None, 1)?.items.is_empty() {
                return Ok(Some(false));
            }
        }
        return Ok(None);
    };
    let mut any = false;
    for p in with_earlier(v, pull)? {
        any |= !v.list::<Failure>(&(p, &r.workflow), None, 1)?.items.is_empty();
    }
    if !any {
        return Ok(None);
    }
    Ok(Some(failed(v, pull, &r.workflow, &r.id)?.iter().all(|c| r.cases.contains(c))))
}
