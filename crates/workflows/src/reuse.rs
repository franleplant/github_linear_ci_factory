//! Using the result of an earlier step again when nothing it depends on has changed (CI-4).

use crate::definition::Kind;
use crate::engine::Doing;
use crate::in_code::Repositories;
use crate::kept::Artifact;
use crate::model::*;
use kernel::log::sha256_hex;
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How long a result can be used again. Images and what a step fetches change meanwhile.
const DAYS: u64 = 14;
const DAY: u64 = 86_400_000;

/// A result that can be used again.
#[derive(Clone, Serialize, Deserialize)]
struct Reusable {
    workflow: String,
    step: String,
    /// Made of everything that the step was given.
    key: String,
    /// Whether a run that worked with untrusted content made it. Trusted runs never use those.
    untrusted: bool,
    place: Scope,
    run: String,
    at: u64,
    item: u64,
    until: u64,
}
impl Record for Reusable {
    const TABLE: &'static str = "reusable_step";
    type Key = (String, String, String, bool);
    fn key(&self) -> Self::Key {
        (self.workflow.clone(), self.step.clone(), self.key.clone(), self.untrusted)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// What identifies everything that this step is given, if its result may be used again at all.
fn key(v: &View, doing: &Doing, i: usize) -> Result<Option<String>, Fault> {
    let d = doing.step(i)?;
    let (Some(contents), false) = (&doing.run.contents, d.reuse.is_empty() || d.kind() != Kind::Command) else {
        return Ok(None);
    };
    let Ok(code) = v.service::<Repositories>() else { return Ok(None) };
    let Some(files) = code.0.fingerprint(v, &contents.repo, &contents.commit, &d.reuse)? else { return Ok(None) };
    let Ok(work) = crate::runners::work(v, doing, i)? else { return Ok(None) };
    if !work.cases.is_empty() {
        return Ok(None);
    }
    let given: BTreeMap<String, String> = for_steps(v, &doing.run)?
        .into_iter()
        .filter(|a| work.take.values().any(|f| *f == a.file))
        .map(in_run)
        .collect();
    let mut all = json!({
        "files": files, "given": given, "command": work.command, "setup": work.setup, "env": work.env, "image": work.image,
        "size": work.size, "services": work.services, "keep": work.keep, "split": work.split,
        "secrets": work.secrets, "reach": work.reach, "each": doing.steps[i].each,
    });
    if !work.prove.is_empty() {
        all["prove"] = json!(work.prove);
    }
    Ok(Some(sha256_hex(all.to_string().as_bytes())))
}
fn in_run(a: Artifact) -> (String, String) {
    (format!("{}/{}/{}", a.step, a.item, a.name), a.hash)
}

/// The run and the output of the same step, if it did exactly this before.
pub(crate) fn find(v: &View, doing: &Doing, i: usize) -> Result<Option<(String, Value)>, Fault> {
    // Whoever repeats a run wants it done again.
    if doing.run.cause.repeats.is_some() || doing.run.trial.is_some() || doing.steps[i].failures > 0 {
        return Ok(None);
    }
    let Some(key) = key(v, doing, i)? else { return Ok(None) };
    let is_untrusted = doing.run.untrusted || v.is_untrusted_run(&doing.run.id)?;
    for untrusted in [false, true] {
        if untrusted && !is_untrusted {
            break;
        }
        let id = (doing.run.workflow.clone(), doing.steps[i].id.clone(), key.clone(), untrusted);
        let Some(r) = v.get::<Reusable>(&id)?.filter(|r| r.until > v.now()) else { continue };
        if let Some(s) = v.get::<StepRun>(&(r.run.clone(), r.at, r.item))?.filter(|s| s.state == StepState::Succeeded) {
            return Ok(Some((r.run, s.output)));
        }
    }
    Ok(None)
}

/// A step succeeded. Remembers that for others.
pub(crate) fn remember(tx: &mut Tx, doing: &Doing, i: usize) -> Result<(), Fault> {
    if doing.run.trial.is_some() {
        return Ok(());
    }
    let Some(key) = key(tx, doing, i)? else { return Ok(()) };
    let s = &doing.steps[i];
    let kept = tx.list::<Artifact>(&(&s.run, s.at, s.item), None, usize::MAX)?.items;
    let until = kept.iter().map(|a| a.until).min().unwrap_or(u64::MAX).min(tx.now() + DAYS * DAY);
    let r = Reusable {
        workflow: doing.run.workflow.clone(),
        step: s.id.clone(),
        key,
        untrusted: doing.run.untrusted || tx.is_untrusted_run(&s.run)?,
        place: doing.run.place.clone(),
        run: s.run.clone(),
        at: s.at,
        item: s.item,
        until,
    };
    tx.put(&r)
}

/// The files that the steps of a run can take: its own, or for a deployment those of the run that
/// asked for it.
pub(crate) fn for_steps(v: &View, run: &Run) -> Result<Vec<Artifact>, Fault> {
    match (&run.deploys, &run.behind) {
        (Some(p), _) => of_run(v, &crate::deploy::given(v, p)?.0),
        (None, Some(b)) => of_run(v, &crate::doors::load(v, &b.door)?.from),
        (None, None) => of_run(v, &run.id),
    }
}
/// The files of a run, with those of steps whose results it took from other runs.
pub(crate) fn of_run(v: &View, run: &str) -> Result<Vec<Artifact>, Fault> {
    let mut all = v.list::<Artifact>(&(run,), None, usize::MAX)?.items;
    let steps = v.list::<StepRun>(&(run,), None, usize::MAX)?.items;
    for s in &steps {
        let Some(from) = &s.reused_from else { continue };
        // By name, because in a test of another text the step can be in another position. One that
        // stands for its items here has their files.
        let alone = !steps.iter().any(|x| x.at == s.at && x.item > 0);
        let theirs = v.list::<Artifact>(&(from,), None, usize::MAX)?.items;
        all.extend(theirs.into_iter().filter(|a| a.step == s.id && (a.item == s.item || (s.item == 0 && alone))));
    }
    Ok(all)
}
