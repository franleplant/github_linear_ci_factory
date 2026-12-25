//! Tickets given to agents that Plumbline runs (TKT-1, ACC-4). Assigning a ticket to one starts it, at
//! once or as soon as nothing holds the ticket up. Which run that is, or why there is none, is kept here.
//! Tickets do not know what an agent is, so `app` begins the work.

use crate::life::load;
use crate::model::{Ticket, said, subject};
use crate::ops::{Detail, Get, GetIn};
use crate::{operation, ops};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// That a ticket was given to an agent, and what came of it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TicketGiven")]
pub struct Given {
    pub ticket: String,
    pub team: String,
    pub agent: String,
    pub by: Author,
    pub at: u64,
    /// The run that works on it. Absent while something holds the ticket up.
    pub run: Option<String>,
    /// Why the agent could not start.
    pub not_started: Option<String>,
}
impl Given {
    /// It begins once nothing holds the ticket up.
    pub fn is_pending(&self) -> bool {
        self.run.is_none() && self.not_started.is_none()
    }
}
impl Record for Given {
    const TABLE: &'static str = "ticket_given";
    type Key = String;
    fn key(&self) -> String {
        self.ticket.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
}

pub fn of(v: &View, ticket: &str) -> Result<Option<Given>, Fault> {
    v.get::<Given>(&ticket.to_owned())
}
/// Remembers to whom a ticket was given just now, or that no agent has it.
pub fn note(tx: &mut Tx, ticket: &str, to: Option<(&str, Author)>) -> Result<(), Fault> {
    let old = of(tx, ticket)?;
    let Some(t) = tx.get::<Ticket>(&ticket.to_owned())? else { return Ok(()) };
    tx.as_system("whoever assigned the ticket gave it", |tx| match (to, old) {
        (Some((agent, by)), _) => tx.put(&Given {
            ticket: t.id,
            team: t.team,
            agent: agent.to_owned(),
            by,
            at: tx.now(),
            run: None,
            not_started: None,
        }),
        (None, Some(old)) => tx.remove(&old),
        (None, None) => Ok(()),
    })
}
/// The agent began, or could not.
pub fn began(tx: &mut Tx, mut g: Given, run: Result<String, String>) -> Result<(), Fault> {
    match run {
        Ok(run) => g.run = Some(run),
        Err(why) => g.not_started = Some(why),
    }
    tx.as_system("what came of giving it", |tx| tx.put(&g))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GiveIn {
    pub ticket: String,
    /// The agent that should do it.
    pub agent: String,
}
operation!(Give: GiveIn => Detail, "tickets.give", "Give to an agent", "Assigns a ticket to an agent, which starts on it by itself: at once, or as soon as nothing holds the ticket up. An agent that runs elsewhere is told that it has the ticket. Give it again to have the agent start once more.");
impl Command for Give {
    fn run(tx: &mut Tx, i: GiveIn) -> Result<Detail, Fault> {
        let mut t = load(tx, &i.ticket)?;
        tx.require(&t.scope(), Level::Write)?;
        if t.category.is_closed() {
            return Err(Fault::conflict("This ticket is closed. Reopen it first if there is more to do."));
        }
        if t.hold.is_some() {
            return Err(Fault::conflict(
                "Someone holds this ticket. They have to give it back, or someone who manages the team takes it over.",
            ));
        }
        ops::check_member(tx, &i.agent, &t.team)?;
        let agent = tx.as_system("only what kind of member it is", |tx| tx.get::<Member>(&i.agent))?;
        if !agent.is_some_and(|m| m.is_agent()) {
            return Err(Fault::invalid("Only agents start by themselves. Assign the ticket to a person instead."));
        }
        t.assignee = Some(i.agent);
        t.updated_at = tx.now();
        tx.put(&t)?;
        tx.emit(&t.scope(), &subject(&t.id), &said::Assigned { ticket: t.id.clone(), member: t.assignee.clone() })?;
        Get::run(tx, GetIn { ticket: t.id, full: false })
    }
}
