//! What each area does when all agent work for something is paused, stopped or reprioritized
//! (FAC-34). An area where agents work adds it here. See `fleet::steer`.

use ::access::tokens::answers_for;
use ::agents::pause;
use ::fleet::steer::{self, Held, SteerKind, Steered, Steering, Told, Work};
use ::tickets::model::{Note, Pull, Ticket};
use ::tickets::ops::{Fields, UpdateIn};
use ::tickets::projects::{Initiative, Project};
use kernel::*;
use std::collections::BTreeSet;
use tickets::life;
use workflows::engine::{self, EDITED};
use workflows::model::{PauseCause, Run, Workflow};

pub fn areas() -> Steered {
    Steered { target, places, work, own, itself, hold, covers, steer, held, release, answered }
}
/// For the areas that ask before an agent begins or goes on with something.
pub fn ticket_paused(v: &View, t: &Ticket) -> Result<Option<String>, Fault> {
    // Whoever answers for the agent can pause its hold alone, where they do not manage the team.
    if let Some(p) = t.hold.as_ref().and_then(|h| h.paused.as_ref()).filter(|p| !p.waits()) {
        let s = v.as_system("a pause counts for all work, whoever can see it", |v| v.get::<Steering>(&p.by))?;
        return Ok(s.map(|s| steer::why_not(&s)));
    }
    let me = &v.actor().member;
    let who = match &t.assignee {
        Some(a) => Some(a),
        None => is_agent(v, me)?.then_some(me),
    };
    run_paused(v, &Scope::team(&t.team), &format!("ticket:{}", t.id), None, who.map(String::as_str))
}
pub fn run_paused(
    v: &View,
    place: &Scope,
    about: &str,
    run: Option<&Run>,
    agent: Option<&str>,
) -> Result<Option<String>, Fault> {
    if let Some((r, by)) = run.and_then(|r| Some((r, r.pause.as_ref()?.steering.as_ref()?)))
        && let Some(s) = steer::still(v, by, place, &format!("run:{}", r.id))?
    {
        return Ok(Some(steer::why_not(&s)));
    }
    Ok(steer::paused_by(v, place, about, agent)?.map(|s| steer::why_not(&s)))
}

fn target(v: &View, of: &str) -> Result<Option<Scope>, Fault> {
    let Some((kind, id)) = of.split_once(':') else { return Ok(None) };
    let id = id.to_owned();
    Ok(match kind {
        "initiative" => v.get::<Initiative>(&id)?.map(|i| i.scope()),
        "project" => v.get::<Project>(&id)?.map(|p| p.scope()),
        "team" | "repo" => {
            let place = Scope(of.to_owned());
            (v.level(&place)? >= Level::Read).then_some(place)
        }
        "agent" => v.get::<Member>(&id)?.filter(|m| m.active && m.is_agent()).map(|_| Scope::org()),
        _ => None,
    })
}
fn itself(v: &View, of: &str) -> Result<bool, Fault> {
    let Some(agent) = of.strip_prefix("agent:") else { return Ok(false) };
    v.get::<Member>(&agent.to_owned())?.map_or(Ok(false), |m| pause::may_pause(v, &m))
}
fn hold(tx: &mut Tx, s: &Steering, begins: bool) -> Result<(), Fault> {
    let Some(agent) = s.of.strip_prefix("agent:") else { return Ok(()) };
    let cause = s.subject();
    if begins { pause::hold(tx, agent, &cause, &s.why, s.until) } else { pause::let_go(tx, agent, &cause) }
}
fn projects(v: &View, of: &str) -> Result<Vec<Project>, Fault> {
    match of.split_once(':') {
        Some(("project", id)) => Ok(v.get::<Project>(&id.to_owned())?.into_iter().collect()),
        Some(("initiative", id)) => Ok(v.by::<Project>("initiative", &(id,), None, usize::MAX)?.items),
        _ => Ok(Vec::new()),
    }
}
fn places(v: &View, of: &str) -> Result<BTreeSet<Scope>, Fault> {
    if let Some(team) = of.strip_prefix("team:") {
        return Ok(v.teams_inside(team)?.iter().map(|t| Scope::team(t)).collect());
    }
    if of.starts_with("repo:") {
        return Ok(BTreeSet::from([Scope(of.to_owned())]));
    }
    Ok(projects(v, of)?.iter().flat_map(|p| p.teams.iter().map(|t| Scope::team(t))).collect())
}

/// The tickets that something is about: itself, or those that a pull request closes.
fn tickets_of(v: &View, about: &str) -> Result<Vec<Ticket>, Fault> {
    let about = about.strip_suffix(EDITED).unwrap_or(about);
    let ids = match about.split_once(':') {
        Some(("ticket", id)) => vec![id.to_owned()],
        Some(("pull", id)) => v.get::<Pull>(&id.to_owned())?.map(|p| p.closes).unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut all = Vec::new();
    for id in ids {
        all.extend(v.get::<Ticket>(&id)?);
    }
    Ok(all)
}
fn covers(v: &View, of: &str, place: &Scope, about: &str, who: Option<&str>) -> Result<bool, Fault> {
    if let Some(agent) = of.strip_prefix("agent:") {
        return Ok(who == Some(agent));
    }
    if place.0 == of || about == of {
        return Ok(true);
    }
    let Some((kind, id)) = of.split_once(':').filter(|(kind, _)| *kind != "repo") else { return Ok(false) };
    // A team is steered with all that are inside it.
    let is_in = |team: &str| Ok::<_, Fault>(v.teams_around(team)?.iter().any(|t| t == id));
    if kind == "team"
        && let Some(team) = place.0.strip_prefix("team:")
        && is_in(team)?
    {
        return Ok(true);
    }
    if kind == "initiative" && about.starts_with("project:") {
        return serves(v, &about["project:".len()..], id);
    }
    for t in tickets_of(v, about)? {
        let fits = match (kind, &t.project) {
            ("team", _) => is_in(&t.team)?,
            ("project", Some(p)) => p == id,
            ("initiative", Some(p)) => serves(v, p, id)?,
            _ => false,
        };
        if fits {
            return Ok(true);
        }
    }
    Ok(false)
}
fn serves(v: &View, project: &str, goal: &str) -> Result<bool, Fault> {
    Ok(v.get::<Project>(&project.to_owned())?.is_some_and(|p| p.initiative.as_deref() == Some(goal)))
}

fn is_agent(v: &View, id: &str) -> Result<bool, Fault> {
    v.as_system("only what kind of member it is", |v| {
        Ok(v.get::<Member>(&id.to_owned())?.is_some_and(|m| m.is_agent()))
    })
}
fn work(v: &View, of: &str) -> Result<Vec<Work>, Fault> {
    let mut all = Vec::new();
    let mut open = Vec::new();
    if let Some(team) = of.strip_prefix("team:") {
        for team in v.teams_inside(team)? {
            for kind in ["listed", "temporary"] {
                open.extend(v.by::<Ticket>(kind, &(&team, false), None, usize::MAX)?.items);
            }
        }
    }
    for p in projects(v, of)? {
        open.extend(v.by::<Ticket>("project", &(&p.id, false), None, usize::MAX)?.items);
    }
    if let Some(agent) = of.strip_prefix("agent:") {
        open.extend(tickets::life::open_for(v, agent)?);
        for r in crate::fleet::at_work(v, agent)? {
            let (about, member) = (format!("run:{}", r.id), Some(agent.to_owned()));
            all.push(Work { about, title: r.name, place: r.place, member, now: true });
        }
    }
    for t in open {
        let t = t.at(v.now());
        if let Some(a) = &t.assignee
            && !is_agent(v, a)?
        {
            continue;
        }
        all.push(Work {
            about: format!("ticket:{}", t.id),
            place: Scope::team(&t.team),
            member: t.hold.map(|h| h.holder),
            title: t.title,
            now: t.assignee.is_some(),
        });
    }
    for r in v.by::<Run>("going", &(), None, usize::MAX)?.items {
        if r.has_agent && !r.rehearsal && !of.starts_with("agent:") && covers(v, of, &r.place, &r.about, None)? {
            let of = v.get::<Workflow>(&r.workflow)?.and_then(|w| w.of_agent);
            let place = r.place;
            all.push(Work { about: format!("run:{}", r.id), title: r.name, place, member: of, now: true });
        }
    }
    Ok(all)
}

/// Whoever started a task or answers for its agent may pause and stop it (FAC-7), and so also what
/// an agent they answer for holds.
fn own(v: &View, w: &Work) -> Result<bool, Fault> {
    if v.level(&w.place)? < Level::Read {
        return Ok(false);
    }
    if let Some(agent) = &w.member
        && answers_for(v, agent)?
    {
        return Ok(true);
    }
    let Some(run) = w.about.strip_prefix("run:") else { return Ok(false) };
    let started = v.get::<Run>(&run.to_owned())?.and_then(|r| r.cause.author);
    Ok(started.is_some_and(|a| a.member == v.actor().member) && v.level(&w.place)? >= Level::Write)
}

fn steer(tx: &mut Tx, s: &Steering, w: &Work) -> Result<bool, Fault> {
    if let Some(run) = w.about.strip_prefix("run:") {
        return match s.kind {
            SteerKind::Pause => engine::pause_with(tx, run, &s.id, s.by.clone()),
            SteerKind::Stop => engine::stop(tx, run, "Stopped together with all agent work here."),
            SteerKind::Priority => Ok(false),
        };
    }
    let Some(id) = w.about.strip_prefix("ticket:") else { return Ok(false) };
    match s.kind {
        SteerKind::Pause => life::pause_hold(tx, id, &s.id),
        SteerKind::Stop => {
            let t = life::load(tx, id)?;
            let held = t.hold.is_some();
            if held {
                life::pass_on(tx, t, None)?;
            }
            Ok(held)
        }
        SteerKind::Priority => {
            let before = life::load(tx, id)?.priority;
            let set = Fields { priority: s.priority, ..Fields::default() };
            let i = UpdateIn { ticket: id.into(), title: None, set, clear: Vec::new() };
            Ok(::tickets::ops::update(tx, i)?.priority != before)
        }
    }
}
fn held(v: &View, about: &str) -> Result<Option<Held>, Fault> {
    if let Some(run) = about.strip_prefix("run:") {
        let r = v.get::<Run>(&run.to_owned())?;
        let Some(r) = r else { return Ok(None) };
        let member = v.get::<Workflow>(&r.workflow)?.and_then(|w| w.of_agent);
        let by = r.pause.filter(|p| p.has(PauseCause::Steered)).and_then(|p| p.steering);
        return Ok(Some(Held { by, place: r.place, about: r.about, member }));
    }
    let t = v.get::<Ticket>(&about.strip_prefix("ticket:").unwrap_or_default().to_owned())?;
    Ok(t.map(|t| Held {
        member: t.assignee,
        by: t.hold.and_then(|h| h.paused).filter(|p| !p.waits()).map(|p| p.by),
        place: Scope::team(&t.team),
        about: about.into(),
    }))
}
fn release(tx: &mut Tx, about: &str, next: Option<&Steering>) -> Result<(), Fault> {
    if let Some(run) = about.strip_prefix("run:") {
        return match next {
            Some(s) => engine::passes_to(tx, run, &s.id).map(drop),
            // Whatever else holds it goes on doing so.
            None => match tx.get::<Run>(&run.to_owned())? {
                Some(r) => engine::over(tx, &r, PauseCause::Steered),
                None => Ok(()),
            },
        };
    }
    let id = about.strip_prefix("ticket:").unwrap_or_default();
    life::resume_hold(tx, id, next.map(|s| s.id.as_str()))
}
fn answered(v: &View, t: &Told, at: u64) -> Result<bool, Fault> {
    let has = v.get::<Ticket>(&t.ticket)?.map(|t| t.at(v.now())).and_then(|t| t.hold);
    if has.is_none_or(|h| h.holder != t.member) {
        return Ok(true);
    }
    let notes = v.list::<Note>(&(&t.ticket,), None, 1)?.items;
    Ok(notes.first().is_some_and(|n| n.author.member == t.member && n.at > at))
}
