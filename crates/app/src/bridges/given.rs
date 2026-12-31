//! Giving work to an agent by assigning a ticket to it, or by asking it to break a goal down, starts it
//! (ACC-4, TKT-20), as mentioning it does. A ticket that waits on something starts it once it is free.
//! Where a workflow says what happens then, that counts instead, and its run is the one that is shown.

use super::mentions::is_taken_care_of;
use agents::ops::Agent;
use agents::own::{self, Task};
use agents::work::How;
use kernel::access::Here;
use kernel::{Actor, Author, Event, Fault, Level, Member, Record, Scope, Tx, View};
use rules::plan::SILENT;
use serde_json::{Value, json};
use tickets::given::{self, Ended, Given};
use tickets::keeps_on;
use tickets::life;
use tickets::model::{Category, Ticket};
use tickets::proposals::{self, Proposal, ProposalState};
use workflows::engine::Start;
use workflows::in_code::Repositories;
use workflows::model::{Cause, Run, RunState, StartedBy, Workflow};
use workflows::triggers::seen;

/// Rings right after a ticket was given to an agent, or one that it was given is free.
pub const GIVEN: &str = "ticket.given_to_agent";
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

fn is_ours(v: &View, e: &Event, agent: &str) -> Result<bool, Fault> {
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
        let Some(t) = v.get::<Ticket>(&ticket.to_owned())?.filter(|_| is_for_it) else { return Ok(None) };
        let by = t.created_by.member.clone();
        let is_here = v.get::<Member>(&by)?.is_some_and(|m| m.is_active_person());
        let may = is_here && v.level_for(&Actor::member(&by, "system"), &t.scope())? >= Level::Write;
        Ok(may.then_some(by))
    })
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
             on. Then write the proposal with proposals.write. People change it and decide.",
            p.subject()
        ),
        information: Vec::new(),
        start: Start {
            called: Some(format!("tickets for {}", p.goal)),
            ..started(tx, &p.asked_by, payload, !tx.is_trusted(&place, &p.origin)?, None)?
        },
    };
    let run = own::start(tx, task)?.map(|r| r.id);
    proposals::began(tx, p, run)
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
