//! What agents and workflows cost, for whoever answers for them: which goal it was for, and what came
//! of it when it is suddenly far more than usual (ADM-3).

use ::inbox::home::{Need, NeedKind};
use admin::usage::GoalSeen;
use agents::work::{How, Session};
use kernel::*;
use serde_json::json;
use tickets::model::{Category, Ticket};
use tickets::projects::Project;
use workflows::jumps::{self, Jumped};
use workflows::model::{Run, Workflow};

/// How many of the latest tasks of an agent are looked at.
const TASKS: usize = 200;
/// How many runs back it is looked for what the work is about.
const FAR: usize = 10;

/// The project of the ticket or pull request that a run is about, or that the runs that led to it were.
pub fn goal_of(v: &View, run: &Run) -> Result<Option<String>, Fault> {
    let mut r = run.clone();
    for _ in 0..FAR {
        let project = match r.about.split_once(':') {
            Some(("project", id)) => Some(id.to_owned()),
            Some(("ticket", id)) => of_ticket(v, id)?,
            Some(("pull", id)) => of_pull(v, id)?,
            _ => None,
        };
        if let Some(p) = project {
            return Ok(Some(format!("project:{p}")));
        }
        let Some(from) = r.cause.run.map(|id| v.get::<Run>(&id)).transpose()?.flatten() else { break };
        r = from;
    }
    Ok(None)
}
fn of_ticket(v: &View, id: &str) -> Result<Option<String>, Fault> {
    Ok(v.get::<Ticket>(&id.to_owned())?.and_then(|t| t.project))
}
fn of_pull(v: &View, id: &str) -> Result<Option<String>, Fault> {
    let Some(p) = v.get::<tickets::model::Pull>(&id.to_owned())? else { return Ok(None) };
    for t in &p.closes {
        if let Some(project) = of_ticket(v, t)? {
            return Ok(Some(project));
        }
    }
    Ok(None)
}
/// Its name, and how many of its tickets were done since a time.
pub fn goal(v: &View, goal: &str, since: u64) -> Result<Option<GoalSeen>, Fault> {
    let id = goal.strip_prefix("project:").unwrap_or_default().to_owned();
    let Some(p) = v.get::<Project>(&id)? else { return Ok(None) };
    let closed = v.by::<Ticket>("project", &(&id, true), None, usize::MAX)?.items;
    let done = closed.iter().filter(|t| t.category == Category::Done && t.closed_at.is_some_and(|at| at >= since));
    Ok(Some(GoalSeen { name: p.name, done: done.count() as u64 }))
}

/// Agents and workflows that they answer for and that cost far more than usual.
pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for j in jumps::open(v)? {
        if !jumps::answers(v, &j.of)? {
            continue;
        }
        let place = match j.of.strip_prefix("workflow:") {
            Some(w) => v.get::<Workflow>(&w.to_owned())?.map(|w| w.place),
            None => None,
        };
        all.push(Need {
            about: j.of.clone(),
            title: Some(format!("Costs far more than usual: {}", j.name)),
            place: place.unwrap_or_else(Scope::org),
            kind: NeedKind::Look,
            what: said(v, &j)?,
            said: None,
            said_by: None,
            part_of: vec![],
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: j.at,
            actions: vec![crate::home::action("usage.expected", json!({ "of": j.of }))],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}
/// How much, compared with what, and what came of it.
fn said(v: &View, j: &Jumped) -> Result<String, Fault> {
    let cost = format!("It cost {} in one day. Before, a day cost about {}.", dollars(j.most), dollars(j.usual));
    let Some(agent) = j.of.strip_prefix("agent:") else { return Ok(cost) };
    let (done, not) = v.as_system("only how many, for those who answer for it", |v| {
        let (mut done, mut not) = (0u64, 0u64);
        for s in v.by::<Session>("agent", &(agent,), None, TASKS)?.items {
            if s.started_at < j.since {
                break;
            }
            if s.ended_at.is_none() {
                continue;
            }
            match crate::fleet::said(v, &s)?.map(|o| o.outcome) {
                Some(How::Done | How::Partly) => done += 1,
                _ => not += 1,
            }
        }
        Ok((done, not))
    })?;
    Ok(match (done, not) {
        (0, 0) => cost,
        (_, 0) => format!("{cost} It says that it did what it was given since."),
        (0, 1) => format!("{cost} Its only task since was not done."),
        (0, n) => format!("{cost} None of its {n} tasks since was done."),
        (_, n) => format!("{cost} Of its {} tasks since, {n} were not done.", done + n),
    })
}
/// Cents say enough here.
pub(crate) fn dollars(millionths: u64) -> String {
    let cents = millionths.saturating_add(5_000) / 10_000;
    format!("${}.{:02}", cents / 100, cents % 100)
}
