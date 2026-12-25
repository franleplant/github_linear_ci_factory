//! Which workflow gives a check that a branch asks for, if any does. A rule can name a check before
//! a workflow has it, and then nothing merges until someone notices.

use crate::model::{CheckState, Status, Workflow};
use crate::ops::operation;
use crate::{engine, triggers};
use kernel::*;
use rules::access::Level;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Given>().query::<Offered>().query::<OfVersions>()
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
    each(v, &place, |name, how| {
        for (_, best) in checks.iter().zip(&mut out).filter(|(c, _)| *c == name) {
            *best = how.max(*best);
        }
    })?;
    Ok(out)
}
/// Every check that a step has, of a workflow that can run for a repository.
fn each(v: &View, place: &Scope, mut has: impl FnMut(&str, Gives)) -> Result<(), Fault> {
    for w in v.list::<Workflow>(&(), None, usize::MAX)?.items {
        // The workflow of a repository reports only about that repository.
        if w.status == Status::Removed || (w.place.0.starts_with("repo:") && w.place != *place) {
            continue;
        }
        let d = engine::version(v, &w.id, w.version)?.definition;
        let tests = !triggers::hearing(v, &w, &d, TESTING, place)?.is_empty();
        // One that another starts, or that follows another run, may run for the queue through that.
        let follows = |(kind, _): &(String, Scope)| kind.starts_with("run.") || kind.starts_with("workflow.");
        let how = match w.status {
            Status::On if w.shared || tests || w.listens.iter().any(follows) => Gives::Ready,
            Status::On => Gives::NotForQueue,
            _ => Gives::Off,
        };
        d.steps.iter().filter_map(|s| s.check.as_deref()).for_each(|c| has(c, how));
    }
    Ok(())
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

operation!(Offered: OfferedIn => GivenOut, "checks.offered", "Checks to ask for", "The checks that the workflows of a repository give, by name, for choosing which of them a branch asks for.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChecksOfferedIn")]
pub struct OfferedIn {
    pub repo: String,
}
impl Query for Offered {
    fn run(v: &View, i: OfferedIn) -> Result<GivenOut, Fault> {
        let place = Scope::repo(&i.repo);
        // Whoever writes here chooses. Others see the names once a rule has them.
        v.require(&place, Level::Write)?;
        let mut all = BTreeMap::<String, Gives>::new();
        v.as_system("only the names of checks, and not what gives them", |v| {
            each(v, &place, |name, how| {
                let best = all.entry(name.to_owned()).or_insert(how);
                *best = how.max(*best);
            })
        })?;
        Ok(GivenOut { checks: all.into_iter().map(|(check, gives)| OneGiven { check, gives }).collect() })
    }
}

operation!(OfVersions: OfVersionsIn => OfVersionsOut, "checks.of_versions", "Checks of several versions", "How the checks went on each of several versions of a repository, in one word each, for lists of commits and branches. `checks.list` has all of one version.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChecksOfVersionsIn")]
pub struct OfVersionsIn {
    pub repo: String,
    /// At most 100.
    pub commits: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChecksOfVersions")]
pub struct OfVersionsOut {
    /// In the order they were asked for.
    pub versions: Vec<OneVersion>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CheckedVersion")]
pub struct OneVersion {
    pub commit: String,
    /// `failed` if any failed, `running` if any has not ended, and `passed` if all did. `none` if
    /// nothing checked it.
    pub state: CheckState,
    /// Those that failed.
    pub failed: Vec<String>,
}
impl Query for OfVersions {
    fn run(v: &View, i: OfVersionsIn) -> Result<OfVersionsOut, Fault> {
        v.require(&Scope::repo(&i.repo), Level::Read)?;
        if i.commits.len() > NAMES {
            return Err(Fault::invalid(format!("Ask about at most {NAMES} versions at once.")));
        }
        let mut versions = Vec::with_capacity(i.commits.len());
        for commit in i.commits {
            let all = crate::checks(v, &i.repo, &commit)?;
            let any = |s| all.iter().any(|c| c.state == s);
            let state = [CheckState::Failed, CheckState::Running, CheckState::Passed].into_iter().find(|s| any(*s));
            let failed = all.iter().filter(|c| c.state == CheckState::Failed).map(|c| c.name.clone()).collect();
            versions.push(OneVersion { commit, state: state.unwrap_or(CheckState::None), failed });
        }
        Ok(OfVersionsOut { versions })
    }
}
