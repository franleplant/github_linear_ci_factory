//! The runs and pull requests that a change of direction reaches (PLAN-16). What reads shows only
//! what the reader may see.

use ::pulls::Pull;
use agents::work::Session;
use kernel::*;
use rules::runs::End;
use std::collections::BTreeSet;
use tickets::direction::{RunAbout, Workers};
use tickets::model::{Cause, Moved, Ticket};
use workflows::engine;
use workflows::model::{Money, PauseCause, Run, RunState};
use workflows::ops;

const WHY: &str = "only which runs there are, before looking at those the reader may see";
const STOPPED: &str = "Stopped, because the direction of the work changed.";

pub fn workers() -> Workers {
    Workers {
        runs,
        pull,
        tell: |tx, run, text, untrusted| {
            let by = tx.actor().author();
            agents::own::tell_all(tx, run, &by, text, untrusted)
        },
        pause: |tx, run| {
            let by = Some(tx.actor().author());
            engine::pause(tx, run, PauseCause::Person, by)
        },
        resume,
        again,
    }
}

/// What a run has spent.
fn spent(v: &View, run: &str) -> Result<u64, Fault> {
    v.as_system("the cost of a run that the reader may see", |v| {
        Ok(v.get::<Money>(&format!("run:{run}"))?.map_or(0, |m| m.spent))
    })
}
/// A run, if the reader may see it and it was not only a test.
fn visible(v: &View, id: &str) -> Result<Option<Run>, Fault> {
    let run = v.get::<Run>(&id.to_owned())?.filter(|r| r.trial.is_none());
    Ok(if v.may_know_run(id)? { run } else { None })
}

/// Runs that were started for a ticket, and those of agents that took it.
fn runs(v: &View, ticket: &str) -> Result<Vec<RunAbout>, Fault> {
    let subject = tickets::model::subject(ticket);
    let (ids, agents) = v.as_system(WHY, |v| {
        let mut ids: BTreeSet<String> =
            v.by::<Run>("subject", &(&subject,), None, usize::MAX)?.items.into_iter().map(|r| r.id).collect();
        let moves = v.list::<Moved>(&(ticket,), None, usize::MAX)?.items;
        let mut held: BTreeSet<String> =
            moves.into_iter().filter(|m| m.cause == Some(Cause::Claimed)).map(|m| m.by).collect();
        held.extend(v.get::<Ticket>(&ticket.to_owned())?.and_then(|t| t.hold).map(|h| h.holder));
        let mut agents = std::collections::BTreeMap::new();
        for id in agents::flags::runs_on(v, &subject, ids.iter().cloned())? {
            let agent = v.list::<Session>(&(&id,), None, 1)?.items.pop().map(|s| s.agent);
            if agent.as_ref().is_some_and(|a| held.contains(a)) {
                ids.insert(id.clone());
            }
            agents.insert(id, agent);
        }
        Ok((ids, agents))
    })?;
    let mut all = Vec::new();
    for id in ids {
        if let Some(r) = visible(v, &id)? {
            all.push((
                r.created_seq,
                RunAbout {
                    may_stop: ops::may_control(v, &r).is_ok(),
                    agent: agents.get(&id).cloned().flatten(),
                    spent: spent(v, &id)?,
                    is_over: r.state.is_final() || r.state == RunState::Cancelling,
                    is_paused: r.state == RunState::Paused,
                    name: r.name,
                    id,
                },
            ));
        }
    }
    all.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    Ok(all.into_iter().map(|(_, r)| r).collect())
}

fn pull(v: &View, id: &str) -> Result<(String, u64), Fault> {
    let Some(p) = id.parse::<u64>().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else {
        return Ok((String::new(), 0));
    };
    let known = p.author.run.iter().chain(p.contributors.iter().filter_map(|c| c.run.as_ref())).cloned();
    let mut sum = 0;
    for r in agents::flags::runs_on(v, &p.subject(), known)? {
        if visible(v, &r)?.is_some() {
            sum += spent(v, &r)?;
        }
    }
    Ok((p.head.to_string(), sum))
}

fn resume(tx: &mut Tx, run: &str) -> Result<Result<(), String>, Fault> {
    if let Err(why) = engine::resume(tx, run, End::Wanted { person: true })? {
        return Ok(Err(why));
    }
    // Something else may keep it paused, and it goes on by itself after that.
    let held = tx.get::<Run>(&run.to_owned())?.and_then(|r| r.pause);
    Ok(held.map_or(Ok(()), |p| Err(p.cause.to_do().into())))
}
fn again(tx: &mut Tx, run: &str, more: &str) -> Result<Result<String, String>, Fault> {
    let Some(old) = tx.get::<Run>(&run.to_owned())? else { return Ok(Err("The run is gone.".into())) };
    engine::stop(tx, run, STOPPED)?;
    match ops::again(tx, &old, false, Some(more)) {
        Ok(new) => Ok(Ok(new.id)),
        Err(Fault::Refused(why)) => {
            Ok(Err(format!("The run was stopped, and another could not begin: {}", why.message)))
        }
        Err(other) => Err(other),
    }
}
