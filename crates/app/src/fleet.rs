//! What each area knows of an agent, for the list of all of them (FAC-36). An area where agents
//! work adds it here. See `fleet::Areas`.

use crate::home;
use ::access::model::Profile;
use ::chat::model::{Decision, Message, Outcome};
use ::chat::text::excerpt;
use ::fleet::{Areas, Known, Last, PERIOD, Record, Waits, Work};
use ::pulls::{Pull, State};
use agents::flags::{self, FlagsIn};
use agents::ops::Agent;
use agents::quality::{QualityIn, Results};
use agents::work::Session;
use kernel::access::Grant;
use kernel::*;
use std::collections::BTreeSet;
use tickets::model::{Category, Ticket};
use workflows::model::{Run, StepRun, StepState};

/// How many of each kind are looked at.
const MOST: usize = 200;
/// How many of the latest tasks of an agent are looked at for what goes on.
const TASKS: usize = 20;
/// How much of a question is shown.
const BEGINNING: usize = 200;

pub fn areas() -> Areas {
    Areas { known, waits }
}

fn known(v: &View, m: &Member, from: u64) -> Result<Known, Fault> {
    let agent = v.get::<Agent>(&m.id)?;
    let mut last: Vec<Last> = Vec::new();
    let mut work: Vec<Work> = home::doing(v, &m.id)?
        .into_iter()
        // A ticket that it holds goes on. Its pull request waits for someone, or for a change that
        // it would make as part of a ticket or a task.
        .map(|w| Work {
            goes_on: w.about.starts_with("ticket:") && !w.stuck,
            about: w.about,
            title: w.title,
            what: w.what,
            since: w.since,
        })
        .collect();
    work.extend(tasks(v, &m.id, &mut last)?);
    work.extend(questions(v, &m.id)?);

    let mut record = Record::default();
    for p in v.by::<Pull>("author", &(&m.id, true), None, MOST)?.items {
        let ended = p.landed.as_ref().map(|l| l.at).or(p.closed_at).unwrap_or(p.updated_at);
        last.push(Last { at: p.created_at, about: p.subject() });
        if ended < from {
            continue;
        }
        let taken_back = v.by::<Pull>("reverts", &(p.id,), None, MOST)?.items.iter().any(|r| r.landed.is_some());
        match p.state {
            State::Merged if taken_back => record.reverted += 1,
            State::Merged => record.merged += 1,
            _ => record.abandoned += 1,
        }
    }
    for t in v.by::<Ticket>("assignee", &(&m.id, true), None, MOST)?.items {
        record.tickets += u64::from(t.category == Category::Done && t.closed_at.is_some_and(|at| at >= from));
    }
    if let Some(m) = v.by::<Message>("by", &(&m.id,), None, 1)?.items.pop() {
        last.push(Last { at: m.at, about: format!("message:{}", m.id) });
    }
    let cost = match &agent {
        Some(a) => {
            let weeks = Some(PERIOD / (7 * 24 * 3_600_000));
            Some(Results::run(v, QualityIn { workflow: None, agent: Some(a.id.clone()), weeks })?.total.cost)
        }
        None => None,
    };
    let given = v.as_system("only used to tell whether two agents are for the same places", |v| {
        v.by::<Grant>("subject", &("member", &m.id), None, usize::MAX)
    })?;
    // One that works elsewhere has no definition, but whoever answers for it can say what it is for.
    let mut about = agent.as_ref().map(|a| a.definition.about.clone()).unwrap_or_default();
    if about.trim().is_empty() {
        about = v.get::<Profile>(&m.id)?.map(|p| p.about).unwrap_or_default();
    }
    Ok(Known {
        purpose: Some(about).filter(|a| !a.trim().is_empty()),
        places: given.items.into_iter().map(|g| g.scope.0).collect(),
        instructions: agent.map(|a| a.definition.instructions),
        work,
        last: last.into_iter().max_by_key(|l| l.at),
        cost,
        record,
    })
}

/// The tasks it works on, with what it is at for those who may see that.
fn tasks(v: &View, agent: &str, last: &mut Vec<Last>) -> Result<Vec<Work>, Fault> {
    let all = v.as_system("each is shown as far as they may see its run, below", |v| {
        v.by::<Session>("agent", &(agent,), None, TASKS)
    })?;
    let mut work = Vec::new();
    for s in all.items {
        let Some(r) = v.get::<Run>(&s.run)?.filter(|r| !r.rehearsal) else { continue };
        let about = format!("run:{}", r.id);
        last.push(Last { at: s.ended_at.unwrap_or(s.started_at), about: about.clone() });
        if r.state.is_final() {
            continue;
        }
        let Some(step) = v.get::<StepRun>(&(s.run, s.at, s.item))? else { continue };
        let what = match step.state {
            StepState::Running => "It is working on this task.",
            StepState::Waiting => "This task waits.",
            StepState::Unknown => "Nobody knows whether something this task did was done.",
            _ => continue,
        };
        let may_see = v.allow(Action::ViewTranscript, &r.place).is_ok() && v.may_know_run(&r.id)?;
        let at = s.plan.iter().find(|m| !m.done).map(|m| m.text.clone()).filter(|_| may_see);
        work.push(Work {
            about,
            title: Some(at.unwrap_or(r.name)),
            what: what.into(),
            goes_on: step.state == StepState::Running,
            since: s.started_at,
        });
    }
    Ok(work)
}

/// Questions it asked that nobody answered yet.
fn questions(v: &View, agent: &str) -> Result<Vec<Work>, Fault> {
    let open = v.by::<Decision>("state", &(false,), None, MOST)?.items;
    let mine =
        open.into_iter().map(|d| d.at(v.now())).filter(|d| d.state == Outcome::Open && d.asked_by.member == agent);
    Ok(mine
        .map(|d| Work {
            about: d.subject(),
            title: Some(excerpt(&d.question, BEGINNING)),
            what: "It asked this, and waits for an answer.".into(),
            goes_on: false,
            since: d.asked_at,
        })
        .collect())
}

fn waits(v: &View) -> Result<Vec<Waits>, Fault> {
    let mut all = Vec::new();
    for d in v.by::<Decision>("state", &(false,), None, MOST)?.items {
        let d = d.at(v.now());
        if d.state == Outcome::Open {
            all.push(Waits { about: d.subject(), agents: BTreeSet::from([d.asked_by.member]), since: d.asked_at });
        }
    }
    for f in flags::List::run(v, FlagsIn { run: None, decided: false })?.items {
        let agents = f.flag.agents.into_iter().collect();
        all.push(Waits { about: format!("flag:{}", f.flag.id), agents, since: f.flag.at });
    }
    Ok(all)
}
