//! Whether a test would notice if the change were missing. A test that passes on the code as it was
//! before the change says nothing about what the change did, however strong it looks.
//!
//! Sometimes that is known already, because the same test passed on the version before. Otherwise the
//! step that ran it runs once more, on the code from before with the tests of the change.

use crate::change::FileChange;
use crate::claims::change;
use crate::format::{self, Ended, Exit, Format, Handed, Report};
use crate::intake::{check_name, damaged, links, load};
use crate::links::Change;
use crate::model::*;
use crate::page::diff;
use crate::source::{What, is_test_file};
use crate::standing::{self, Pool};
use crate::statement;
use crate::tests_of;
use files::store::{Files, Kept};
use kernel::record::index;
use kernel::*;
use objects::diff::Change as File;
use objects::edit::Edits;
use objects::{Oid, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What a check says about the code as it was before the change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WithoutTheChange")]
pub enum Without {
    /// It passes there too, so it does not show that the change did anything.
    Passes,
    /// It fails there, so it notices when the change is missing.
    Fails,
    /// It gives no result there, for example because it uses something that the change adds.
    CannotRun,
}

/// Tests of a change that were tried on the code from before it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TriedWithout")]
pub struct Tried {
    pub repo: String,
    /// The change, such as `pull:12`.
    pub on: String,
    /// The contents of the version whose tests were tried.
    pub tree: Oid,
    pub run: String,
    pub step: String,
    pub by: Author,
    pub at: u64,
    pub state: TryState,
    /// Some of its tests are in the same files as the code, and so were not there to try.
    pub mixed: bool,
    /// What the step said, in the file store.
    pub(crate) reports: Vec<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TryState")]
pub enum TryState {
    Going,
    Done,
    /// The run ended before the step did, so nothing is known.
    Stopped,
}
impl Record for Tried {
    const TABLE: &'static str = "evidence_without";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.on.clone(), self.run.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("run", (&self.run,))]
    }
}

/// What to put back so that only the tests of a change are left of it.
pub fn edits(files: &[File]) -> Edits {
    let code = files.iter().filter(|f| !is_test_file(&f.path));
    code.map(|f| (f.path.clone(), f.before)).collect()
}

/// What is known about the version before a change, for judging its claims.
#[derive(Default)]
pub(crate) struct Before {
    passed: Vec<(Oid, Report)>,
    tried: Vec<(bool, Vec<Report>)>,
    pub going: bool,
}
impl Before {
    pub fn load(v: &View, c: &Change, code: &dyn Source, tree: Oid) -> Result<Self, Fault> {
        let mut out = Before::default();
        let Some(base) = c.base.filter(|b| *b != c.head) else { return Ok(out) };
        let was = code.commit(base).map_err(damaged)?.tree;
        for b in v.by::<Batch>("tree", &(&c.repo, was.to_string()), None, usize::MAX)?.items {
            if b.ours() {
                out.passed.push((was, load(v, &b)?));
            }
        }
        for t in v.list::<Tried>(&(&c.repo, &c.subject), None, usize::MAX)?.items {
            out.going |= t.tree == tree && t.state == TryState::Going;
            if t.tree == tree && t.state == TryState::Done {
                let store = v.service::<Files>()?;
                let read = |h: &String| -> Result<Report, Fault> { Ok(serde_json::from_slice(&store.read(h)?)?) };
                out.tried.push((t.mixed, t.reports.iter().map(read).collect::<Result<_, _>>()?));
            }
        }
        Ok(out)
    }
    /// What a check says without the change, if that is known. `now` is its result with the change, and
    /// `tree` what that ran on.
    pub fn of(&self, code: &dyn Source, check: &str, now: &format::Item, tree: Oid) -> Result<Option<Without>, Fault> {
        let find = |r: &Report| r.items.iter().find(|i| check_name(r, &i.name) == check).cloned();
        for (mixed, reports) in &self.tried {
            let said: Vec<Ended> = reports.iter().filter_map(find).map(|i| i.ended).collect();
            return Ok(match said.as_slice() {
                // Perhaps it was only not there.
                [] if *mixed => continue,
                [] => Some(Without::CannotRun),
                s if s.contains(&Ended::Failed) => Some(Without::Fails),
                s if s.contains(&Ended::Passed) => Some(Without::Passes),
                _ => Some(Without::CannotRun),
            });
        }
        let was = self.passed.iter().filter_map(|(t, r)| Some((*t, find(r)?)));
        for (then, i) in was.filter(|(_, i)| i.ended == Ended::Passed) {
            // Only the same check says the same thing. If its text is not known, neither is that.
            let text = |t: Oid, i: &format::Item| statement::of(&code, t, i).map(|s| s.map(|s| s.text));
            let (a, b) = (text(then, &i).map_err(damaged)?, text(tree, now).map_err(damaged)?);
            if a.is_some() && a == b {
                return Ok(Some(Without::Passes));
            }
        }
        Ok(None)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TryWithoutIn")]
pub struct TryIn {
    /// The pull request, such as `pull:12`.
    pub on: String,
}
operation!(Try: TryIn => Tried, "evidence.try_without", "Try the tests without the change", "Runs the tests that a pull request brings along, and those that its claims rest on, once more, on the code as it was before. A test that passes there too does not show that the change did anything. The answer comes with `evidence.view`, as `without` beside each check.");
impl Command for Try {
    fn run(tx: &mut Tx, i: TryIn) -> Result<Tried, Fault> {
        let c = change(tx, &i.on)?;
        let scope = Scope::repo(&c.repo);
        tx.require(&scope, Level::Write)?;
        if !c.open || !c.subject.starts_with("pull:") {
            return Err(Fault::conflict("Only the tests of an open pull request can be tried without it."));
        }
        if c.base.is_none() {
            return Err(Fault::conflict(
                "There is no version before this change, so there is nothing to compare with.",
            ));
        }
        begin(tx, &c, false)
    }
}
/// Without anyone asking. Each step is tried once for each version, whatever came of it. False if there is
/// nothing to try.
pub fn by_itself(tx: &mut Tx, on: &str) -> Result<bool, Fault> {
    let c = change(tx, on)?;
    if !c.open || c.base.is_none() || !Policy::in_force(tx, &c.repo)?.settings.tries_without {
        return Ok(false);
    }
    match begin(tx, &c, true) {
        Ok(_) => Ok(true),
        // There is nothing to try, or the workflow is off by now. Whoever presses the button is told which.
        Err(Fault::Refused(_)) => Ok(false),
        Err(e) => Err(e),
    }
}
/// `once` leaves out the steps that were tried for this version already.
fn begin(tx: &mut Tx, c: &Change, once: bool) -> Result<Tried, Fault> {
    let scope = Scope::repo(&c.repo);
    let pool = Pool::open(tx, c)?;
    let claims = standing::of(tx, &pool, &standing::paths(&pool)?)?;
    if pool.before.going {
        return Err(Fault::conflict("They are being tried already. The answer comes in a moment."));
    }
    let tried = tx.list::<Tried>(&(&c.repo, &c.subject), None, usize::MAX)?.items;
    let tried: BTreeSet<String> = tried.into_iter().filter(|t| once && t.tree == pool.tree).map(|t| t.step).collect();
    // What always holds in the repository has to pass before as well, so there is nothing to find out.
    let of_change = claims.iter().filter(|c| !matches!(c.claim.from, Basis::Repository { .. }));
    let rests = of_change.flat_map(|c| &c.support).filter(|s| s.counts);
    let ran = rests.filter_map(|s| Some((s.without, s.result.as_ref()?)));
    let files = diff(&pool)?;
    let of_tests = tests_of::steps(&pool, &files)?;
    let of_tests = of_tests.iter().map(|(w, run, step)| (*w, run.as_str(), step.as_str()));
    let steps: BTreeSet<(bool, &str, &str)> = ran
        .filter(|(_, r)| r.item.recording.is_none())
        .filter_map(|(w, r)| match &r.source {
            Provenance::Run(m) => Some((w.is_some(), m.run.as_str(), m.step.as_str())),
            Provenance::Reported { .. } => None,
        })
        // Also the tests that it brings along, as nobody has to have linked them.
        .chain(of_tests)
        .filter(|(_, _, step)| !tried.contains(*step))
        .collect();
    // What is not known yet comes first.
    let (run, step) = match steps.first() {
        Some((false, run, step)) => ((*run).to_owned(), (*step).to_owned()),
        Some(_) => {
            return Err(Fault::conflict("It is known already what each of these tests says without the change."));
        }
        None => {
            return Err(Fault::conflict(
                "No test of this change ran in a workflow, and no claim rests on one, so there is nothing to try. Add a test, or link one to a claim.",
            ));
        }
    };
    let mixed = files.iter().any(is_mixed);
    let new = (links(tx)?.without)(tx, c, &run, &step)?;
    let t = Tried {
        repo: c.repo.clone(),
        on: c.subject.clone(),
        tree: pool.tree,
        run: new,
        step,
        by: tx.actor().author(),
        at: tx.now(),
        state: TryState::Going,
        mixed,
        reports: vec![],
    };
    tx.put(&t)?;
    tx.emit(&scope, &t.on, &WithoutTried { repo: t.repo.clone(), on: t.on.clone(), state: t.state })?;
    Ok(t)
}
/// Tests that the change touches stand between code, as is usual in Rust.
fn is_mixed(f: &FileChange) -> bool {
    !f.is_test() && f.symbols(true).iter().any(|s| s.what == What::Test)
}

fn by_run(v: &View, run: &str) -> Result<Option<Tried>, Fault> {
    let one = v.by::<Tried>("run", &(run,), None, 1)?.items.into_iter().next();
    Ok(one.filter(|t| t.state == TryState::Going))
}
/// What a step kept, with how to read it.
pub type Output = (Format, Vec<(String, Kept)>);
/// A step of a run ended. If the run tries tests without a change, this is the answer.
/// `printed` is what was read from its log, if it kept no results.
pub fn ended(tx: &mut Tx, run: &str, step: &str, exit: Exit, all: &[Output], printed: &[Report]) -> Result<(), Fault> {
    let Some(mut t) = by_run(tx, run)?.filter(|t| t.step == step) else { return Ok(()) };
    for (format, files) in all {
        let store = tx.service::<Files>()?;
        let mut bytes = Vec::new();
        for (n, (_, k)) in files.iter().enumerate() {
            let read = k.size <= format::LARGEST && (n == 0 || (k.size <= 1 << 20 && k.media.starts_with("text/")));
            bytes.push(if read { store.read(&k.hash)? } else { vec![] });
        }
        let handed: Vec<Handed> = files.iter().zip(&bytes).map(|((name, _), b)| Handed { name, bytes: b }).collect();
        let report = format::read(*format, &handed, exit);
        t.reports.push(store.put(&mut serde_json::to_vec(&report)?.as_slice())?.hash);
    }
    for report in printed {
        t.reports.push(tx.service::<Files>()?.put(&mut serde_json::to_vec(report)?.as_slice())?.hash);
    }
    settle(tx, t, TryState::Done)
}
/// A run ended. If it never got to the step, nothing is known.
pub fn over(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    match by_run(tx, run)? {
        Some(t) => settle(tx, t, TryState::Stopped),
        None => Ok(()),
    }
}
fn settle(tx: &mut Tx, mut t: Tried, state: TryState) -> Result<(), Fault> {
    t.state = state;
    tx.put(&t)?;
    tx.emit(&t.scope(), &t.on, &WithoutTried { repo: t.repo.clone(), on: t.on.clone(), state })?;
    let touched = links(tx)?.touched;
    touched(tx, &t.on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use objects::{Kind, Mode, Object};

    #[test]
    fn only_the_tests_of_a_change_are_left_of_it() {
        let blob = |n: u8| Some((Mode::File, Object::new(Kind::Blob, vec![n]).id()));
        let file = |path: &str, before, after| File { path: path.into(), before, after, moved_from: None };
        let all = [
            file("src/price.js", blob(1), blob(2)),
            file("src/tax.js", None, blob(3)),
            file("src/old.js", blob(4), None),
            file("test/price.test.js", blob(5), blob(6)),
            file("tests/tax.rs", None, blob(7)),
        ];
        let e = edits(&all);
        assert_eq!(e.keys().collect::<Vec<_>>(), ["src/old.js", "src/price.js", "src/tax.js"]);
        assert_eq!(e["src/price.js"], blob(1));
        assert_eq!(e["src/tax.js"], None, "what the change adds goes");
        assert_eq!(e["src/old.js"], blob(4), "what it removed comes back");
    }
}
