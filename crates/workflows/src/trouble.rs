//! What is wrong with a workflow now, so that its owner hears of each problem once and not of each run
//! (WF-12). A problem is one step that fails, wherever the workflow is about branches on one branch. It
//! begins with the first run in which that step fails, and ends with the first in which it succeeds.

use crate::deploy::Deployment;
use crate::model::*;
use crate::ops::{operation, workflow};
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Troubles>()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FailingStep")]
pub struct Trouble {
    pub workflow: String,
    /// The step that fails. Empty if the run as a whole does, such as for taking too long.
    pub step: String,
    /// The branch it fails on, as `REPOSITORY/BRANCH`. Empty if the workflow is not about branches.
    pub on: String,
    pub place: Scope,
    pub first_at: u64,
    pub first_run: String,
    pub last_at: u64,
    pub last_run: String,
    /// In how many runs.
    pub times: u64,
}
impl Record for Trouble {
    const TABLE: &'static str = "workflow_problem";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.workflow.clone(), self.on.clone(), self.step.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("place", (&self.place.0, u64::MAX - self.last_at))];
        if !self.on.is_empty() {
            all.push(index("branch", (&self.on,)));
        }
        all
    }
}

/// Where a run belongs, if it is about a branch.
fn on(run: &Run) -> String {
    let d = &run.cause.event["data"];
    match (d["repo"].as_str(), d["branch"].as_str()) {
        (Some(r), Some(b)) if run.cause.by == StartedBy::Event => format!("{r}/{b}"),
        _ => String::new(),
    }
}

/// A run has ended, with these steps. `fatal` says which of them may not fail.
pub(crate) fn run_ended(tx: &mut Tx, run: &Run, steps: &[StepRun], fatal: impl Fn(u64) -> bool) -> Result<(), Fault> {
    // Whoever tests it is looking at it, and a part of another run is that run's problem.
    if run.trial.is_some() || run.cause.run.is_some() && run.cause.by != StartedBy::Event || run.only().is_some() {
        return Ok(());
    }
    // None of a run that was stopped by someone says that the workflow is broken.
    if run.state == RunState::Cancelled {
        return Ok(());
    }
    let on = on(run);
    let (mut found, mut decided) = (BTreeMap::<&str, bool>::new(), false);
    // The one that stands for several fails if one of them does.
    for s in steps.iter().filter(|s| s.item == 0 && fatal(s.at)) {
        // What someone decided about a deployment does not say that the workflow is broken.
        if let Some(d) = &s.deployment
            && tx.get::<Deployment>(d)?.is_some_and(|d| d.was_decided())
        {
            decided = true;
            continue;
        }
        match s.state {
            StepState::Failed => found.insert(&s.id, false),
            StepState::Succeeded => found.insert(&s.id, true),
            _ => None,
        };
    }
    let failed = run.state == RunState::Failed;
    // Neither step nor reason: it took too long, or cost too much.
    found.insert("", !failed || decided || found.values().any(|good| !good));
    for (step, good) in found {
        let key = (run.workflow.clone(), on.clone(), step.to_owned());
        let old = tx.get::<Trouble>(&key)?;
        let (workflow, step) = (run.workflow.clone(), step.to_owned());
        let about = subject(&run.workflow);
        if good {
            // An earlier run that took longer says nothing about what came after it.
            if let Some(t) = old.filter(|t| run.created_at >= t.first_at) {
                tx.remove(&t)?;
                tx.emit(&run.place, &about, &WorksAgain { workflow, step, run: run.id.clone() })?;
            }
            continue;
        }
        let now = tx.now();
        let new = old.is_none();
        let t = match old {
            Some(t) => Trouble { last_at: now, last_run: run.id.clone(), times: t.times + 1, ..t },
            None => Trouble {
                workflow: workflow.clone(),
                step: step.clone(),
                on: on.clone(),
                place: run.place.clone(),
                first_at: now,
                first_run: run.id.clone(),
                last_at: now,
                last_run: run.id.clone(),
                times: 1,
            },
        };
        tx.put(&t)?;
        if new {
            let owner = tx.get::<Workflow>(&workflow)?.map(|w| w.owner).unwrap_or_default();
            tx.emit(&run.place, &about, &Broke { workflow, step, run: run.id.clone(), owner })?;
        }
    }
    Ok(())
}

/// Nobody has to repair what a branch that is gone broke.
pub fn branch_gone(tx: &mut Tx, repo: &str, branch: &str) -> Result<(), Fault> {
    for t in tx.by::<Trouble>("branch", &(format!("{repo}/{branch}"),), None, usize::MAX)?.items {
        tx.remove(&t)?;
    }
    Ok(())
}

operation!(Troubles: TroublesIn => Page<Trouble>, "workflows.problems", "What fails now", "Steps of workflows that failed when they last ran, each with since when and in how many runs. Whoever is accountable for a workflow is told once when a problem begins, and not again for each run.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowsProblemsIn")]
pub struct TroublesIn {
    #[serde(default)]
    pub workflow: Option<String>,
    /// Of every place you can see, if you name neither this nor a workflow.
    #[serde(default)]
    pub place: Option<Scope>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for Troubles {
    fn run(v: &View, i: TroublesIn) -> Result<Page<Trouble>, Fault> {
        let after = i.after.as_deref();
        if let Some(w) = &i.workflow {
            let w = workflow(v, w)?;
            return v.list(&(&w.id,), after, 50);
        }
        crate::ops::in_places(v, i.place.as_ref(), after)
    }
}
