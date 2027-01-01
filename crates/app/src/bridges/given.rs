//! Giving work to an agent by assigning a ticket to it, or by asking it to break a goal down, starts it
//! (ACC-4, TKT-20), as mentioning it does. A ticket that waits on something starts it once it is free.
//! Where a workflow says what happens then, that counts instead, and its run is the one that is shown.

use super::mentions::is_taken_care_of;
use agents::ops::Agent;
use agents::own::{self, Task};
use agents::work::How;
use chat::decisions;
use chat::model::{Decision, Outcome};
use kernel::access::Here;
use kernel::{Actor, Author, Event, Fault, Level, Member, Record, Scope, Subject, Tx, View};
use rules::plan::SILENT;
use serde_json::{Value, json};
use tickets::given::{self, Ended, Given};
use tickets::keeps_on;
use tickets::life;
use tickets::look_again;
use tickets::model::{Category, Ticket};
use tickets::outcome;
use tickets::projects::Project;
use tickets::proposals::{self, Proposal, ProposalState};
use workflows::engine::Start;
use workflows::in_code::Repositories;
use workflows::model::{Cause, Run, RunState, StartedBy, Workflow};
use workflows::triggers::seen;

/// Rings right after a ticket was given to an agent, or one that it was given is free.
pub const GIVEN: &str = "ticket.given_to_agent";
/// Rings on the day on which an agent looks up whether a goal is reached.
pub const TO_LOOK: &str = "project.look_up";
/// Rings right after an agent was asked to break a goal down.
pub const TO_PLAN: &str = "proposal.asked_of_agent";

/// Rings when an agent that works elsewhere may have been silent for too long about a ticket it was given.
pub const ELSEWHERE: &str = "ticket.given_elsewhere";
/// However much else it does, whoever gave it the ticket is told after this time.
const LONGEST: u64 = 24 * 3_600_000;

/// It works elsewhere, and no workflow says what happens with what it is given.
fn is_elsewhere(v: &View, e: &Event, agent: &str) -> Result<bool, Fault> {
    let is_agent = v.is_taken::<Member>(&agent.to_owned())?
        && v.as_system("only what kind of member it is", |v| v.get::<Member>(&agent.to_owned()))?
            .is_some_and(|m| m.is_agent());
    Ok(is_agent && !v.is_taken::<Agent>(&agent.to_owned())? && !is_taken_care_of(v, e, agent)?)
}
fn watch(tx: &mut Tx, scope: &Scope, g: &Given) -> Result<(), Fault> {
    let payload = json!({ "ticket": g.ticket, "given": g.at, "from": tx.now() });
    tx.at(ELSEWHERE, scope, payload, tx.now() + SILENT)?;
    Ok(())
}
fn elsewhere(tx: &Tx, ticket: &str) -> Result<Option<Given>, Fault> {
    let g = View::as_system(tx, "only whether an agent has it", |v| given::of(v, ticket))?;
    Ok(g.filter(|g| g.elsewhere && g.ended.is_none()))
}
/// Its hold ran out. It may only be slow, so it gets some hours.
pub fn lapsed(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let ticket = e.data["ticket"].as_str().unwrap_or_default();
    match elsewhere(tx, ticket)?.filter(|g| e.data["holder"] == g.agent.as_str()) {
        Some(g) => watch(tx, &e.scope, &g),
        None => Ok(()),
    }
}
/// It gave the ticket back by itself.
pub fn given_back(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let ticket = e.data["ticket"].as_str().unwrap_or_default();
    match elsewhere(tx, ticket)?.filter(|g| e.data["holder"] == g.agent.as_str() && tx.actor().member == g.agent) {
        Some(_) => given::stopped_elsewhere(tx, ticket, None),
        None => Ok(()),
    }
}
/// Nobody can see whether it still runs. If it did nothing here for hours, it is told as that.
pub fn is_silent(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let ticket = payload["ticket"].as_str().unwrap_or_default().to_owned();
    let Some(g) = elsewhere(tx, &ticket)?.filter(|g| payload["given"] == json!(g.at)) else { return Ok(()) };
    let Some(t) = tx.get::<Ticket>(&ticket)?.map(|t| t.at(tx.now())) else { return Ok(()) };
    if t.assignee.as_ref().is_some_and(|a| *a != g.agent) || t.category.is_closed() {
        return given::note(tx, &ticket, None);
    }
    // While it holds the ticket, its hold says how long. What waits rings again once it is free.
    if t.hold.is_some() || !t.is_ready(tx.now()) {
        return Ok(());
    }
    let here = tx.as_system("only when it was heard from", |tx| tx.get::<Here>(&g.agent))?.map(|h| h.at);
    let did = tx.as_system("only when it was heard from", |tx| crate::home::heard_from(tx, &g.agent))?;
    let heard = here.max(did);
    let from = payload["from"].as_u64().unwrap_or(g.at);
    let (quiet, longest) = (heard.unwrap_or_default().max(from) + SILENT, from + LONGEST);
    if tx.now() < quiet.min(longest) {
        tx.at(ELSEWHERE, &t.scope(), payload.clone(), quiet.min(longest))?;
        return Ok(());
    }
    let silent = heard.unwrap_or(g.at) + SILENT <= tx.now();
    given::stopped_elsewhere(tx, &ticket, silent.then(|| heard.unwrap_or(g.at)))
}

pub(super) fn is_ours(v: &View, e: &Event, agent: &str) -> Result<bool, Fault> {
    Ok(v.is_taken::<Agent>(&agent.to_owned())? && !is_taken_care_of(v, e, agent)?)
}

pub fn assigned(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let ticket = e.data["ticket"].as_str().unwrap_or_default();
    let mut by = tx.actor().author();
    if let Some(agent) = e.data["member"].as_str().filter(|_| by.member.is_empty()) {
        by = keeps_on::in_name_of(tx, agent, ticket)?.unwrap_or(by);
    }
    let to = match e.data["member"].as_str() {
        // What an agent takes for itself it is at already.
        Some(agent) if agent != by.member && is_ours(tx, e, agent)? => Some((agent, by.clone())),
        _ => None,
    };
    if to.is_none() && e.data["member"].is_null() && given::of(tx, ticket)?.is_some_and(|g| g.ended.is_some()) {
        // Nobody took it since the agent stopped.
        return Ok(());
    }
    if let Some(agent) = e.data["member"].as_str().filter(|a| to.is_none() && *a != by.member)
        && is_elsewhere(tx, e, agent)?
    {
        given::note_elsewhere(tx, ticket, agent, by)?;
        return given::of(tx, ticket)?.map_or(Ok(()), |g| watch(tx, &e.scope, &g));
    }
    let is_given = to.is_some();
    given::note(tx, ticket, to)?;
    if is_given { ring(tx, e, ticket) } else { Ok(()) }
}
/// Something it waited on is over, or it was taken out of triage or the backlog.
pub fn freed(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let ticket = e.data["ticket"].as_str().unwrap_or_default();
    let waits = tx.as_system("only whether an agent waits for it", |tx| given::of(tx, ticket))?;
    match waits {
        Some(g) if g.is_pending() => ring(tx, e, ticket),
        Some(g) if g.elsewhere && g.ended.is_none() => watch(tx, &e.scope, &g),
        _ => Ok(()),
    }
}
/// In a commit of its own, so that assigning does not wait for it (QUAL-4).
fn ring(tx: &mut Tx, e: &Event, ticket: &str) -> Result<(), Fault> {
    tx.at(GIVEN, &e.scope, json!({ "ticket": ticket, "event": seen(tx, e) }), tx.now())?;
    Ok(())
}

pub fn begin(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let ticket = payload["ticket"].as_str().unwrap_or_default().to_owned();
    let Some(g) = given::of(tx, &ticket)?.filter(Given::is_pending) else { return Ok(()) };
    let Some(t) = tx.get::<Ticket>(&ticket)?.map(|t| t.at(tx.now())) else { return Ok(()) };
    if t.assignee.as_ref() != Some(&g.agent) || t.hold.is_some() || t.category.is_closed() {
        // Someone else has it by now, or it is over.
        return given::note(tx, &ticket, None);
    }
    if !t.is_ready(tx.now()) {
        return Ok(());
    }
    let untrusted = !tx.is_trusted(&t.scope(), &t.origin)?;
    let task = Task {
        agent: g.agent.clone(),
        place: t.scope(),
        text: format!(
            "{} was assigned to you, and you hold it. Read it with tickets.context, and do what it asks. tickets.claim says \
             under which epoch you hold it, which a note, a release and finishing ask for. \
             If it can mean two things that lead to different work, or contradicts itself, ask before you begin: one \
             question, with what you would do for each answer. Whoever wrote it is asked, and you go on once they \
             answered. If it is only a detail that is easy to change later, take what most people would want, and name \
             it in `assumed` when you finish. \
             When you are done, leave a note that says what was done, what was not, and what a person should look at \
             first. If a pull request completes the ticket, that closes it once it merges. Otherwise close it yourself \
             with tickets.finish. Once you stop, you no longer hold a ticket that is not finished or in review.",
            t.subject()
        ),
        information: Vec::new(),
        start: Start {
            called: Some(t.title.clone()),
            ..started(tx, &g.by, payload, untrusted, contents(tx, &t, &g.agent)?)?
        },
    };
    let run = own::start(tx, task)?.map(|r| r.id);
    let (agent, began) = (g.agent.clone(), run.as_ref().ok().cloned());
    given::began(tx, g, run)?;
    began.map_or(Ok(()), |run| holds(tx, &ticket, &agent, &run))
}
/// Who wrote the ticket that this run was begun for, if they are a person who may still change it.
pub fn wrote(v: &View, r: &Run) -> Result<Option<String>, Fault> {
    let subject = r.cause.event["subject"].as_str().unwrap_or_default();
    let Some(ticket) = subject.strip_prefix("ticket:") else { return Ok(None) };
    v.as_system("whom to ask what a ticket means", |v| {
        let is_for_it = given::of(v, ticket)?.is_some_and(|g| g.run.as_ref() == Some(&r.id));
        v.get::<Ticket>(&ticket.to_owned())?.filter(|_| is_for_it).map_or(Ok(None), |t| writer(v, &t))
    })
}
fn writer(v: &View, t: &Ticket) -> Result<Option<String>, Fault> {
    let by = t.created_by.member.clone();
    let is_here = v.get::<Member>(&by)?.is_some_and(|m| m.is_active_person());
    let may = is_here && v.level_for(&Actor::member(&by, "system"), &t.scope())? >= Level::Write;
    Ok(may.then_some(by))
}
/// The same for an agent that works elsewhere, which has no run to tell what it works on. See
/// [`chat::objects::Objects::whom`].
pub fn whom(v: &View, agent: &str, about: &[String], means: bool) -> Result<(Vec<String>, Vec<String>), Fault> {
    let person = |m: &String| Ok::<_, Fault>(v.get::<Member>(m)?.is_some_and(|m| m.is_active_person()));
    let ticket = about.iter().find_map(|a| a.strip_prefix("ticket:"));
    let ticket = ticket.map(|id| v.get::<Ticket>(&id.to_owned())).transpose()?.flatten();
    let by = ticket.as_ref().map(|t| given::of(v, &t.id)).transpose()?.flatten();
    let by = by.filter(|g| g.agent == agent).map(|g| g.by.member);
    let rest = match by.filter(|m| person(m).unwrap_or(false)) {
        Some(m) => vec![m],
        None => match v.get::<Member>(&agent.to_owned())?.and_then(|m| m.sponsor) {
            Some(Subject::Member(m)) => vec![m],
            Some(Subject::Team(t)) => v.everyone_in(&t)?.into_iter().collect(),
            None => vec![],
        },
    };
    let wrote = ticket.filter(|_| means).map(|t| writer(v, &t)).transpose()?.flatten();
    Ok(match wrote {
        Some(w) => (vec![w.clone()], rest.into_iter().filter(|m| *m != w).collect()),
        None => (rest, vec![]),
    })
}
/// An agent that works elsewhere asked something about a ticket that it holds. It keeps that until it knows the
/// answer: people take longer than half an hour, and the next one would only ask the same (TKT-12).
pub fn asks(tx: &mut Tx, decision: &str) -> Result<(), Fault> {
    let Some((d, tickets)) = its(tx, decision)? else { return Ok(()) };
    if d.state != Outcome::Open {
        return Ok(());
    }
    for t in tickets {
        if !t.has_expired(tx.now()) {
            life::pause_hold(tx, &t.id, &d.subject())?;
        }
    }
    Ok(())
}
/// It has an answer, or there will be none, so its time runs again unless it waits for another one.
pub fn knows(tx: &mut Tx, decision: &str) -> Result<(), Fault> {
    let Some((d, tickets)) = its(tx, decision)? else { return Ok(()) };
    if tickets.is_empty() {
        return Ok(());
    }
    let mut open = decisions::asked_by(tx, &d.asked_by.member)?;
    open.retain(|o| o.id != d.id && o.run.is_none());
    for t in tickets {
        if t.hold.as_ref().and_then(|h| h.paused.as_ref()).is_some_and(|p| p.by == d.subject()) {
            let next = open.iter().find(|o| o.about.contains(&t.subject())).map(Decision::subject);
            life::resume_hold(tx, &t.id, next.as_deref())?;
        }
    }
    Ok(())
}
/// The question, if an agent asked it that works elsewhere, and the tickets that it is about and that agent holds.
fn its(tx: &Tx, decision: &str) -> Result<Option<(Decision, Vec<Ticket>)>, Fault> {
    let Some(d) = tx.get::<Decision>(&decision.to_owned())?.filter(|d| d.run.is_none()) else { return Ok(None) };
    if !tx.get::<Member>(&d.asked_by.member)?.is_some_and(|m| m.is_agent()) {
        return Ok(None);
    }
    let mut all = Vec::new();
    for id in d.about.iter().filter_map(|a| a.strip_prefix("ticket:")) {
        let t = tx.get::<Ticket>(&id.to_owned())?;
        all.extend(t.filter(|t| t.hold.as_ref().is_some_and(|h| h.holder == d.asked_by.member && h.run.is_none())));
    }
    Ok(Some((d.at(tx.now()), all)))
}

/// What it was given is its own from the first moment, also if it never says that it takes it.
fn holds(tx: &mut Tx, ticket: &str, agent: &str, run: &str) -> Result<(), Fault> {
    tx.as_system("whoever gave it the ticket wants it to have it", |tx| life::begins(tx, ticket, agent, run))
}
/// The code to begin with: of the one repository that the ticket names, or that the agent may change.
fn contents(tx: &Tx, t: &Ticket, agent: &str) -> Result<Option<workflows::model::Contents>, Fault> {
    let mut all = t.repositories.clone();
    if all.is_empty() {
        let a = tx.get::<Agent>(&agent.to_owned())?;
        let may = a.map(|a| a.definition.may.write).unwrap_or_default();
        all = may.iter().filter_map(|p| p.0.strip_prefix("repo:").map(str::to_owned)).collect();
    }
    match all.as_slice() {
        [one] => Repositories::newest(tx, one),
        _ => Ok(None),
    }
}
fn started(
    tx: &Tx,
    by: &Author,
    payload: &Value,
    untrusted: bool,
    contents: Option<workflows::model::Contents>,
) -> Result<Start, Fault> {
    let cause = Cause {
        by: StartedBy::Event,
        event: payload["event"].clone(),
        author: Some(by.clone()),
        run: by.run.clone(),
        repeats: None,
        replays: None,
    };
    let parent = by.run.as_ref().map(|r| tx.get::<Run>(r)).transpose()?.flatten();
    Ok(Start { parent, contents, asked_by: Some(by.member.clone()), untrusted, ..Start::new(cause) })
}

pub fn to_plan(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let Some(agent) = e.data["writer"].as_str() else { return Ok(()) };
    if is_ours(tx, e, agent)? {
        tx.at(TO_PLAN, &e.scope, json!({ "proposal": e.data["proposal"], "event": seen(tx, e) }), tx.now())?;
    }
    Ok(())
}
pub fn plan(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["proposal"].as_str().unwrap_or_default().to_owned();
    // Someone wrote it already, or it was dropped.
    let Some(p) = tx.get::<Proposal>(&id)?.filter(|p| p.state == ProposalState::Asked) else { return Ok(()) };
    let Some(agent) = p.writer.clone() else { return Ok(()) };
    let place = Scope::team(&p.team);
    let task = Task {
        agent,
        place: place.clone(),
        text: format!(
            "Break a goal into tickets. Read what is asked with proposals.get, for {}, and look at what the team has \
             about it already, so that you do not propose what exists. Each ticket is one piece of work that can be \
             reviewed by itself, with criteria that can be checked. Link a ticket only to what it really has to wait \
             on. If tickets of the same goal are named below, propose only what is still missing. Then \
             write the proposal with proposals.write. People change it and decide.",
            p.subject()
        ),
        information: p.project.as_ref().map_or_else(|| Ok(vec![]), |x| outcome::open_ends(tx, x, &p.team))?,
        start: Start {
            called: Some(format!("tickets for {}", p.goal)),
            ..started(tx, &p.asked_by, payload, !tx.is_trusted(&place, &p.origin)?, None)?
        },
    };
    let run = own::start(tx, task)?.map(|r| r.id);
    proposals::began(tx, p, run)
}

/// The day has come to look again whether a goal is reached, and an agent was named that looks it up.
pub fn to_look(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let id = e.data["project"].as_str().unwrap_or_default();
    if look_again::of(tx, id)?.is_some_and(|l| l.agent.is_some()) {
        tx.at(TO_LOOK, &e.scope, json!({ "project": id, "event": seen(tx, e) }), tx.now())?;
    }
    Ok(())
}
pub fn look(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["project"].as_str().unwrap_or_default().to_owned();
    // Someone answered it already, or chose another day.
    let l = look_again::of(tx, &id)?.filter(|l| l.due && l.run.is_none() && l.not_started.is_none());
    let (Some(l), Some(p)) = (l, tx.get::<Project>(&id)?) else { return Ok(()) };
    let Some(agent) = l.agent.clone() else { return Ok(()) };
    let whose = Actor::member(&l.by.member, "system");
    let no = if tx.level_for(&whose, &p.scope())? < Level::Write {
        Some("Whoever asked for this can no longer change the project.")
    } else if !tx.is_taken::<Agent>(&agent)? {
        Some("It runs in a program of its own, which Plumbline cannot start.")
    } else {
        None
    };
    if let Some(no) = no {
        return look_again::began(tx, l, Err(no.into()));
    }
    let trusted = tx.is_trusted(&p.scope(), &l.origin)? && tx.is_trusted(&p.scope(), &p.origin)?;
    let task = Task {
        agent,
        place: p.scope(),
        text: "Look up whether a goal is reached by now. What it is and what should be true stands below. Find out with \
               what you can use here, and do not guess. You can change nothing here. At the end say first whether it is so, then how \
               you know, and what you could not find out. A person reads that and decides."
            .into(),
        information: [("The goal", &p.name), ("What was wanted", &p.goal), ("What should be true now", &l.what)]
            .into_iter()
            .filter(|(_, text)| !text.is_empty())
            .map(|(what, text)| format!("{what}: {text}"))
            .collect(),
        start: Start {
            called: Some(format!("look again at {}", p.name)),
            ..started(tx, &l.by, payload, !trusted, None)?
        },
    };
    // What should be true may be someone else's words, so it can only read.
    let run = own::start_reading(tx, task)?.map(|r| r.id);
    look_again::began(tx, l, run)
}

/// A workflow started because of it. If the agent works in that, this is the run that does what was given.
pub fn by_workflow(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    let Some(r) = tx.get::<Run>(&run.to_owned())? else { return Ok(()) };
    let event = &r.cause.event;
    if let (Some(before), Some(ticket)) = (&r.cause.repeats, event["data"]["ticket"].as_str())
        && let Some(g) = given::of(tx, ticket)?.filter(|g| g.run.as_ref() == Some(before))
    {
        // Someone had it run again, which takes the place of the one before.
        let agent = g.agent.clone();
        given::began(tx, Given { ended: None, tells: None, done: false, ..g }, Ok(run.to_owned()))?;
        let of_agent = tx.get::<Workflow>(&r.workflow)?.is_some_and(|w| w.of_agent.is_some());
        return if of_agent { holds(tx, ticket, &agent, run) } else { Ok(()) };
    }
    let text = |name: &str| event["data"][name].as_str().unwrap_or_default().to_owned();
    match event["kind"].as_str() {
        Some("ticket.assigned") => {
            let (ticket, agent) = (text("ticket"), text("member"));
            let Some(t) = tx.get::<Ticket>(&ticket)? else { return Ok(()) };
            let known = given::of(tx, &ticket)?.is_some_and(|g| g.run.as_deref() == Some(run));
            if known || r.state.is_final() || t.assignee.as_ref() != Some(&agent) || !works_in(tx, &r, &agent)? {
                return Ok(());
            }
            let by = event["actor"].as_str().unwrap_or_default().to_owned();
            given::note(tx, &ticket, Some((&agent, Author { member: by, client: None, run: r.cause.run.clone() })))?;
            given::of(tx, &ticket)?.map_or(Ok(()), |g| given::began(tx, g, Ok(run.to_owned())))
        }
        Some("proposal.asked") => {
            let p = tx.get::<Proposal>(&text("proposal"))?;
            let p = p.filter(|p| p.state == ProposalState::Asked && p.run.is_none() && p.not_started.is_none());
            p.map_or(Ok(()), |p| proposals::began(tx, p, Ok(run.to_owned())))
        }
        _ => Ok(()),
    }
}
fn works_in(v: &View, r: &Run, agent: &str) -> Result<bool, Fault> {
    let d = workflows::engine::version(v, &r.workflow, r.version)?.definition;
    Ok(d.steps.iter().any(|s| s.agent.as_ref().is_some_and(|a| a.agent == agent)))
}

/// A run is over. If it was for a ticket that was given to an agent, the agent does nothing more for it.
pub fn ended(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    let Some(r) = tx.get::<Run>(&run.to_owned())? else { return Ok(()) };
    match r.cause.event["data"]["ticket"].as_str() {
        Some(ticket) => {
            let how = match r.state {
                RunState::Cancelled if r.note != workflows::engine::PAUSED_TOO_LONG => Ended::OnPurpose,
                _ => match says(tx, run)? {
                    How::Done if r.state == RunState::Succeeded => Ended::Done,
                    How::Failed => Ended::GaveUp,
                    _ => Ended::Before,
                },
            };
            given::ended(tx, ticket, run, how)?;
            goes_on(tx, ticket)
        }
        None => Ok(()),
    }
}

/// How the agent says that it went. Something is left if it names that, or says nothing.
fn says(tx: &Tx, run: &str) -> Result<How, Fault> {
    let last = View::as_system(tx, "only whether it is done", |v| crate::last_words::report(v, &run.to_owned(), None))?;
    Ok(match last {
        Some(o) if o.outcome != How::Done || o.not_done.iter().all(|n| n.trim().is_empty()) => o.outcome,
        _ => How::Partly,
    })
}

/// It went to another team, and so does what is known about who was given it.
pub fn moved_team(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let ticket = e.data["ticket"].as_str().unwrap_or_default().to_owned();
    tx.as_system("what goes along with a ticket", |tx| {
        let (Some(g), Some(t)) = (given::of(tx, &ticket)?, tx.get::<Ticket>(&ticket)?) else { return Ok(()) };
        if g.team == t.team { Ok(()) } else { tx.put(&Given { team: t.team, ..g }) }
    })
}
/// Rings when an agent that goes on by itself may be free.
pub const NEXT: &str = "ticket.next_for_agent";
/// How often it is looked whether an agent is free, besides when its work ends or a ticket is ready.
const EVERY: u64 = 10 * 60_000;

/// A person let these agents go on by themselves.
pub fn keep_on(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    for agent in e.data["agents"].as_array().into_iter().flatten() {
        tx.at(NEXT, &e.scope, json!({ "agent": agent, "from": tx.now() }), tx.now())?;
    }
    Ok(())
}
/// A ticket of the team is ready. If agents go on there, one that is free takes it.
pub fn one_more(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let Some(team) = e.scope.0.strip_prefix("team:") else { return Ok(()) };
    let goes_on = View::as_system(tx, "only whether agents go on there", |v| keeps_on::in_team(v, team, 1))?;
    if !goes_on.is_empty() {
        tx.at(NEXT, &e.scope, json!({ "team": team }), tx.now())?;
    }
    Ok(())
}
/// Its work for a ticket is over.
fn goes_on(tx: &mut Tx, ticket: &str) -> Result<(), Fault> {
    let k = View::as_system(tx, "only whether its agent goes on", |v| {
        Ok(match given::of(v, ticket)? {
            Some(g) => keeps_on::of(v, &g.agent)?,
            None => None,
        })
    })?;
    if let Some(k) = k {
        tx.at(NEXT, &k.scope(), json!({ "agent": k.agent }), tx.now())?;
    }
    Ok(())
}
/// Those that are free take their next ticket.
pub fn next(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    if let Some(team) = payload["team"].as_str() {
        for k in keeps_on::in_team(tx, team, usize::MAX)? {
            if can_take(tx, &k.agent)? && !keeps_on::take(tx, k)? {
                break;
            }
        }
        return Ok(());
    }
    let Some(k) = keeps_on::of(tx, payload["agent"].as_str().unwrap_or_default())? else { return Ok(()) };
    let (scope, agent, until, at) = (k.scope(), k.agent.clone(), k.until, k.at);
    if tx.now() >= until || can_take(tx, &agent)? {
        keeps_on::take(tx, k)?;
    }
    // One that was set anew has a clock of its own.
    if payload["from"] == json!(at) && keeps_on::of(tx, &agent)?.is_some() {
        tx.at(NEXT, &scope, payload.clone(), (tx.now() + EVERY).min(until))?;
    }
    Ok(())
}
fn can_take(tx: &Tx, agent: &str) -> Result<bool, Fault> {
    let m = tx.get::<Member>(&agent.to_owned())?;
    let Some(m) = m.filter(|m| m.active) else { return Ok(false) };
    if tx.is_paused(&m)? {
        return Ok(false);
    }
    // What it was given a moment ago begins in a commit of its own.
    if tickets::free::has_one(tx, agent)? {
        return Ok(false);
    }
    View::as_system(tx, "only whether it is free", |v| crate::home::takes_more(v, agent))
}

pub fn is_free(e: &Event) -> bool {
    e.kind == "ticket.ready" || e.data["to"] == json!(Category::NotStarted)
}
