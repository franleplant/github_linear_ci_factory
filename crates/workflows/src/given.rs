//! Which workflow gives a check that a branch asks for, if any does. A rule can name a check before
//! a workflow has it, and then nothing merges until someone notices.

use crate::model::{Status, Workflow};
use crate::ops::operation;
use crate::{engine, triggers};
use kernel::*;
use rules::access::Level;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Given>()
}

/// What happens when the merge queue has something to test. Its area does not depend on this one, nor
/// this one on it.
const TESTING: &str = "queue.testing";
/// The most names that can be asked about at once.
const NAMES: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "CheckGiven")]
pub enum Gives {
    /// No workflow that can run for this repository has a step with this check.
    Nothing,
    /// One has, and it is a draft or paused.
    Off,
    /// One that is on has it, and does not start when the merge queue has something to test.
    NotForQueue,
    Ready,
}

/// How far a repository's workflows are with a check. Conditions are not looked at, because they
/// depend on a version that may not exist yet.
pub fn gives(v: &View, repo: &str, checks: &[String]) -> Result<Vec<Gives>, Fault> {
    let place = Scope::repo(repo);
    let mut out = vec![Gives::Nothing; checks.len()];
    for w in v.list::<Workflow>(&(), None, usize::MAX)?.items {
        // The workflow of a repository reports only about that repository.
        if w.status == Status::Removed || (w.place.0.starts_with("repo:") && w.place != place) {
            continue;
        }
        let d = engine::version(v, &w.id, w.version)?.definition;
        let tests = !triggers::hearing(v, &w, &d, TESTING, &place)?.is_empty();
        // One that another starts, or that follows another run, may run for the queue through that.
        let follows = |(kind, _): &(String, Scope)| kind.starts_with("run.") || kind.starts_with("workflow.");
        let how = match w.status {
            Status::On if w.shared || tests || w.listens.iter().any(follows) => Gives::Ready,
            Status::On => Gives::NotForQueue,
            _ => Gives::Off,
        };
        for (check, best) in checks.iter().zip(&mut out) {
            if d.steps.iter().any(|s| s.check.as_ref() == Some(check)) {
                *best = how.max(*best);
            }
        }
    }
    Ok(out)
}

operation!(Given: GivenIn => GivenOut, "checks.given", "Who gives a check", "Whether a workflow gives the checks that a branch's rules ask for, by name. If none does, nothing that needs the check can merge. Checks that another service reports are not looked at, because it says so only when it does.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChecksGivenIn")]
pub struct GivenIn {
    pub repo: String,
    /// The names, at most 100.
    pub checks: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChecksGiven")]
pub struct GivenOut {
    pub checks: Vec<OneGiven>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OneCheckGiven")]
pub struct OneGiven {
    pub check: String,
    pub gives: Gives,
}
impl Query for Given {
    fn run(v: &View, i: GivenIn) -> Result<GivenOut, Fault> {
        v.require(&Scope::repo(&i.repo), Level::Read)?;
        if i.checks.len() > NAMES {
            return Err(Fault::invalid(format!("Ask about at most {NAMES} checks at once.")));
        }
        let all = v.as_system("only whether a workflow gives it, and not which", |v| gives(v, &i.repo, &i.checks))?;
        let checks = i.checks.into_iter().zip(all).map(|(check, gives)| OneGiven { check, gives }).collect();
        Ok(GivenOut { checks })
    }
}
