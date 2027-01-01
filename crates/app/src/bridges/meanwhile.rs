//! A person changes their mind while an agent works: they rewrite its ticket, cancel it, or give it to someone
//! else. The agent hears of it where it works, or stops, so that it does not go on for nothing (FAC-7, TKT-12).
//! One that works elsewhere finds it in its inbox, and hears of it with the next answer that it gets.

use agents::own;
use agents::work::Session;
use kernel::{Event, Fault, Member, Tx, View};
use serde_json::Value;
use tickets::model::{Hold, Ticket, subject};
use workflows::engine;
use workflows::model::Run;

/// The parts of a ticket that say what is asked for, and what they are called.
const ASKS: [(&str, &str); 3] =
    [("title", "its title"), ("description", "its description"), ("criteria", "its acceptance criteria")];
/// So many of its latest tasks are looked at.
const LOOK: usize = 50;

fn ticket_of(e: &Event) -> String {
    e.data["ticket"].as_str().unwrap_or_default().to_owned()
}
/// What of it was changed, if that changes what is asked for.
fn parts(e: &Event) -> Vec<&'static str> {
    let fields: Vec<&str> = e.data["fields"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    ASKS.iter().filter(|(f, _)| fields.contains(f)).map(|(_, name)| *name).collect()
}
/// The hold of an agent at work on a ticket that someone else changed just now.
fn hold(v: &View, e: &Event, by: &str) -> Result<Option<Hold>, Fault> {
    if parts(e).is_empty() {
        return Ok(None);
    }
    v.as_system("whoever works on it has to know, whoever can see it", |v| {
        let t = v.get::<Ticket>(&ticket_of(e))?.map(|t| t.at(v.now()));
        let Some(h) = t.and_then(|t| t.hold).filter(|h| h.holder != by) else { return Ok(None) };
        let is_agent = v.get::<Member>(&h.holder)?.is_some_and(|m| m.is_agent());
        Ok(is_agent.then_some(h))
    })
}
/// An agent with a program of its own that works on a ticket of which the text was changed.
pub fn works_elsewhere(v: &View, e: &Event, by: &str) -> Result<Option<String>, Fault> {
    Ok(hold(v, e, by)?.filter(|h| h.run.is_none()).map(|h| h.holder))
}

/// The ticket asks for something else now.
pub fn changed(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let by = tx.actor().member.clone();
    let Some(h) = hold(tx, e, &by)? else { return Ok(()) };
    let Some(run) = &h.run else { return Ok(()) };
    let text = format!(
        "{} was changed while you work on it: {}. Read it again with tickets.context, and go by what it says now. \
         Then write in a note what of your work so far no longer fits, and change that.",
        subject(&ticket_of(e)),
        parts(e).join(" and ")
    );
    tx.as_system("whoever works on it has to know, whoever can see it", |tx| own::news(tx, run, &h.holder, &text))
}

/// Nobody needs the work of this agent on the ticket any more. Its run ends if the ticket is all that it is for.
/// What it wrote down and pushed stays. In other work that took the ticket along, it is only told.
pub fn not_theirs(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let id = ticket_of(e);
    let by = tx.actor().member.clone();
    let themselves = tx.actor().run.is_none() && tx.actor().client.is_none();
    tx.as_system("whoever works on it would go on for nothing, whoever can see it", |tx| {
        let by_person = themselves && tx.get::<Member>(&by)?.is_some_and(|m| !m.is_agent());
        let (who, why) = match e.kind.as_str() {
            // If an agent closed it, or a program for a person, whoever answers for this one is asked what is to become of its work.
            "ticket.closed" if !by_person => return Ok(()),
            "ticket.closed" => match e.data["category"].as_str() {
                Some("cancelled") => (tx.get::<Ticket>(&id)?.and_then(|t| t.assignee), "the ticket was cancelled"),
                Some("duplicate") => {
                    (tx.get::<Ticket>(&id)?.and_then(|t| t.assignee), "the ticket was closed as a duplicate")
                }
                _ => return Ok(()),
            },
            _ => (e.data["from"].as_str().map(str::to_owned), "someone else has the ticket now"),
        };
        let Some(agent) = who.filter(|a| *a != by) else { return Ok(()) };
        let on_it = agents::flags::runs_on(tx, &subject(&id), [])?;
        let mut others = Vec::new();
        for s in tx.by::<Session>("agent", &(&agent,), None, LOOK)?.items {
            let Some(r) = tx.get::<Run>(&s.run)?.filter(|r| !r.state.is_final() && !r.rehearsal) else { continue };
            if r.cause.event["data"]["ticket"] == id.as_str() && r.cause.event["subject"] == subject(&id).as_str() {
                engine::stop(tx, &r.id, &format!("Stopped, because {why}."))?;
                return Ok(());
            }
            if on_it.contains(&r.id) {
                others.push(r.id);
            }
        }
        let text = format!(
            "{} is no longer yours to do: {why}. If you work on it, stop that, and do not push more for it. Go on with \
             the rest of your task.",
            subject(&id)
        );
        others.iter().try_for_each(|run| own::news(tx, run, &agent, &text))
    })
}
