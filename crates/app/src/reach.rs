//! Whether what was merged has reached the people who depend on it: a merged change is only there for
//! them once what runs in production has it (CI-13, PLAN-17).

use ::pulls::Pull;
use code::brought::Merge;
use code::ops::releases::ReleasedPlace;
use code::releases::Release;
use kernel::*;
use std::collections::BTreeSet;
use tickets::model::Ticket;
use workflows::deploy::{self, Deployment};
use workflows::model::DeploymentState;
use workflows::reach::{Landed, Merged, reach};

/// How many pull requests of one ticket are looked at.
const MOST: usize = 20;

/// The merged pull requests that closed a ticket.
fn closing(v: &View, t: &Ticket) -> Result<Vec<Pull>, Fault> {
    let mut all = Vec::new();
    for p in v.by::<tickets::model::Pull>("closes", &(&t.id,), None, MOST)?.items {
        let id = p.id.parse::<u64>().ok();
        let Some(own) = id.map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else { continue };
        if p.counts && own.landed.is_some() {
            all.push(own);
        }
    }
    Ok(all)
}
fn landed(p: &Pull) -> Option<Landed> {
    p.landed.as_ref().map(|l| Landed { repo: p.repo.clone(), commit: l.commit.to_string(), at: l.at })
}
/// What merged of a pull request, or for a ticket.
fn of(v: &View, about: &str) -> Result<Vec<Landed>, Fault> {
    let pulls = match about.split_once(':') {
        Some(("pull", id)) => {
            let p = id.parse::<u64>().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten();
            vec![p.ok_or_else(|| Fault::not_found("such pull request"))?]
        }
        Some(("ticket", id)) => {
            let t = v.get::<Ticket>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such ticket"))?;
            closing(v, &t)?
        }
        _ => return Err(Fault::invalid("Name a pull request or a ticket, such as pull:12 or ticket:k3f9.")),
    };
    Ok(pulls.iter().filter_map(landed).collect())
}
pub fn merged() -> Merged {
    Merged(of)
}

/// The same, for the versions that are released.
pub fn commits(v: &View, about: &str) -> Result<Vec<Merge>, Fault> {
    Ok(of(v, about)?.into_iter().map(|l| Merge { repo: l.repo, commit: l.commit }).collect())
}

/// Whether everything that closed this ticket runs wherever its repository is in production. What was
/// done without code, or in a repository that Plumbline deploys nowhere, counts as there.
pub fn shipped(v: &View, t: &Ticket) -> Result<bool, Fault> {
    let mut is_deployed = false;
    for l in closing(v, t)?.iter().filter_map(landed) {
        let places = reach(v, &l)?;
        if places.iter().any(|r| !r.is_there) {
            return Ok(false);
        }
        is_deployed |= !places.is_empty();
    }
    // What runs in production decides. Where nothing does, people get it with the next version.
    let is_out = |p: &ReleasedPlace| p.release.as_ref().is_some_and(|r| !r.early);
    Ok(is_deployed || code::releases::with(v, &t.subject())?.iter().all(is_out))
}

/// A version was published. Customers who waited for what is in it can be told now.
pub fn on_release(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != "release.published" {
        return Ok(());
    }
    let text = |name: &str| e.data[name].as_str().unwrap_or_default().to_owned();
    tx.as_system("whoever is in touch with a customer hears that it is there, whoever published it", |tx| {
        let Some(r) = tx.get::<Release>(&(text("repo"), text("release")))? else { return Ok(()) };
        let all: BTreeSet<String> = r.pulls.into_iter().flat_map(|p| p.tickets).collect();
        for t in all {
            tickets::customers::shipped(tx, t.trim_start_matches("ticket:"))?;
        }
        Ok(())
    })
}

/// A version reached production, or was taken back. Customers who waited for what it has can be told
/// now, or not after all.
pub fn on_deployment(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != "deployment.moved" {
        return Ok(());
    }
    let ends = [DeploymentState::Live, DeploymentState::RolledBack, DeploymentState::Failed];
    if !ends.iter().any(|s| serde_json::to_value(s).is_ok_and(|s| s == e.data["state"])) {
        return Ok(());
    }
    let id = e.data["deployment"].as_str().unwrap_or_default().to_owned();
    tx.as_system("whoever is in touch with a customer hears that it is there, whoever deployed it", |tx| {
        let Some(d) = tx.get::<Deployment>(&id)? else { return Ok(()) };
        let brings = deploy::detail(tx, d)?.brings;
        let all: BTreeSet<String> = brings.into_iter().flat_map(|b| b.tickets).collect();
        for t in all {
            tickets::customers::shipped(tx, t.trim_start_matches("ticket:"))?;
        }
        Ok(())
    })
}
