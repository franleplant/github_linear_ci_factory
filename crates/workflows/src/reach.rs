//! Whether what was merged has reached the people who depend on it: a merged change is only there for
//! them once what runs in production has it (CI-13).

use crate::deploy::{self, Deployment, LOOK_BACK, Target};
use crate::in_code::Repositories;
use crate::model::DeploymentState;
use crate::ops::operation;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Reached>()
}

/// A commit with which a pull request merged.
pub struct Landed {
    pub repo: String,
    pub commit: String,
    pub at: u64,
}
/// What merged of a pull request or for a ticket, which other areas know. Filled in by `crates/app`.
#[derive(Clone, Copy)]
pub struct Merged(pub fn(&View, &str) -> Result<Vec<Landed>, Fault>);

/// Whether people who depend on this code have one version of it, at one target that counts as production.
pub struct Reach {
    pub target: Target,
    /// What runs there has it.
    pub is_there: bool,
    /// The first deployment that brought it there. If it is not there, the one on its way that has it.
    pub deployment: Option<Deployment>,
}
/// For each production target that this repository was deployed to, whether what runs there has this
/// commit.
pub fn reach(v: &View, l: &Landed) -> Result<Vec<Reach>, Fault> {
    let (repo, commit) = (l.repo.as_str(), l.commit.as_str());
    let Ok(code) = v.service::<Repositories>() else { return Ok(Vec::new()) };
    if v.level(&Scope::repo(repo))? < Level::Read {
        return Ok(Vec::new());
    }
    let has = |d: &Deployment| -> Result<bool, Fault> {
        Ok(d.contents.repo == repo && code.0.between(v, repo, Some(&d.contents.commit), commit)?.is_empty())
    };
    let mut all = Vec::new();
    for target in v.list::<Target>(&(), None, usize::MAX)?.items {
        let of = |id: &Option<String>| id.as_ref().map(|d| v.get::<Deployment>(d)).transpose().map(Option::flatten);
        let (live, busy) = (of(&target.live)?, of(&target.busy)?);
        if !target.is_production() || !live.iter().chain(&busy).any(|d| d.contents.repo == repo) {
            continue;
        }
        let is_there = live.as_ref().map(&has).transpose()?.unwrap_or(false);
        let mut deployment = if is_there { live } else { None };
        if is_there {
            // From the newest back, to the one that it came with.
            for d in v.by::<Deployment>("target", &(&target.place.0, &target.name), None, LOOK_BACK)?.items {
                if d.created_at < l.at {
                    break;
                }
                if matches!(d.state, DeploymentState::Live | DeploymentState::Replaced) && has(&d)? {
                    deployment = Some(d);
                }
            }
        } else if let Some(b) = busy
            && has(&b)?
        {
            deployment = Some(b);
        }
        all.push(Reach { target, is_there, deployment });
    }
    Ok(all)
}
/// A version that began to reach people in production.
pub struct Out {
    pub detail: deploy::Detail,
    /// The reader may take it back, and there is something to go back to.
    pub can_go_back: bool,
    pub went_back: bool,
}
/// What began to go out in production before this time, the newest of each target first.
pub fn went_out(v: &View, before: u64, most: usize) -> Result<Vec<Out>, Fault> {
    let mut all = Vec::new();
    for t in v.list::<Target>(&(), None, usize::MAX)?.items.into_iter().filter(Target::is_production) {
        let mut found = 0;
        for d in v.by::<Deployment>("target", &(&t.place.0, &t.name), None, LOOK_BACK)?.items {
            if d.began_at.is_none_or(|at| at > before) {
                continue;
            }
            let can_go_back = deploy::can_go_back(v, &t, &d)?;
            let went_back = matches!(d.state, DeploymentState::RolledBack);
            all.push(Out { detail: deploy::detail(v, d)?, can_go_back, went_back });
            found += 1;
            if found == most {
                break;
            }
        }
    }
    Ok(all)
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ReachIn")]
pub struct ReachIn {
    /// A pull request or a ticket, such as `pull:12` or `ticket:k3f9`.
    pub about: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ReachOut")]
pub struct ReachOut {
    /// Where people depend on the code that it changed. Empty if it is not merged, or if that code is
    /// deployed nowhere that counts as production.
    pub places: Vec<ReachPlace>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReachState {
    /// It is merged, and no deployment has it yet.
    NotYet,
    /// A deployment that has it waits, or goes out in parts.
    OnItsWay,
    Live,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReachPlace {
    pub place: Scope,
    pub target: String,
    pub state: ReachState,
    /// The deployment that brought it, or that is to.
    pub deployment: Option<String>,
    /// Since when it is live there.
    pub at: Option<u64>,
}
operation!(Reached: ReachIn => ReachOut, "deployments.reach", "Where it is live", "Whether a merged pull request, or what closed a ticket, runs in production yet, and which deployment brought it there.");
impl Query for Reached {
    fn run(v: &View, i: ReachIn) -> Result<ReachOut, Fault> {
        let landed = match v.service::<Merged>() {
            Ok(m) => (m.0)(v, &i.about)?,
            Err(_) => vec![],
        };
        let mut places: Vec<ReachPlace> = Vec::new();
        for r in landed.iter().map(|l| reach(v, l)).collect::<Result<Vec<_>, _>>()?.into_iter().flatten() {
            let state = match (&r.deployment, r.is_there) {
                (_, true) => ReachState::Live,
                (Some(_), false) => ReachState::OnItsWay,
                (None, false) => ReachState::NotYet,
            };
            let new = ReachPlace {
                place: r.target.place,
                target: r.target.name,
                state,
                at: r.deployment.as_ref().filter(|_| r.is_there).and_then(|d| d.live_at),
                deployment: r.deployment.map(|d| d.id),
            };
            // Of several pull requests, the one that is furthest behind says how far it is, and of those
            // that are live the last one says since when.
            match places.iter_mut().find(|p| p.place == new.place && p.target == new.target) {
                Some(old)
                    if (new.state, new.at.map(std::cmp::Reverse)) < (old.state, old.at.map(std::cmp::Reverse)) =>
                {
                    *old = new;
                }
                Some(_) => {}
                None => places.push(new),
            }
        }
        Ok(ReachOut { places })
    }
}
