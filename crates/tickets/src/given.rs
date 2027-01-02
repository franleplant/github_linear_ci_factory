//! Tickets given to agents that Plumbline runs (TKT-1, ACC-4). Assigning a ticket to one starts it, at
//! once or as soon as nothing holds the ticket up. Which run that is, or why there is none, is kept here.
//! Tickets do not know what an agent is, so `app` begins the work.
//!
//! An agent that works elsewhere takes the ticket by itself. Plumbline cannot see whether it runs, only when it
//! was heard from, so whoever gave the ticket is told when it fell silent or gave the ticket back.

use crate::life::{self, load};
use crate::model::{Category, Ticket, said, subject};
use crate::ops::{Detail, Get, GetIn};
use crate::suits::Came;
use crate::{operation, ops};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    /// When that run ended without finishing the ticket.
    pub ended: Option<u64>,
    /// The person who has to know that it goes no further: whoever gave it, or who answers for them.
    pub tells: Option<String>,
    /// The agent works elsewhere, so no run is begun for it. It takes the ticket by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub elsewhere: bool,
    /// When it was last heard from, if it ended because nothing was heard for hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silent: Option<u64>,
    /// The agent says that it is done, and the ticket is in review until a person has looked: they finish it, give
    /// it again, or take it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
}
impl Given {
    /// It begins once nothing holds the ticket up.
    pub fn is_pending(&self) -> bool {
        !self.elsewhere && self.run.is_none() && self.not_started.is_none()
    }
    /// The agent said that it is done, and nobody has looked yet.
    pub fn is_handed_in(&self, t: &Ticket) -> bool {
        self.done && t.category == Category::InReview && t.hold.as_ref().is_some_and(|h| h.holder == self.agent)
    }
    /// It stopped on this ticket, or says that it is done, and nobody went on with it since.
    pub fn still_waits(&self, t: &Ticket) -> bool {
        if self.done {
            return self.is_handed_in(t);
        }
        let stopped = self.ended.is_some() || self.not_started.is_some();
        stopped && t.hold.is_none() && !t.category.is_closed() && t.assignee.as_ref().is_none_or(|a| *a == self.agent)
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
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let at = self.ended.or(self.not_started.as_ref().map(|_| self.at));
        let told = at.zip(self.tells.as_ref());
        // The latest first.
        told.map(|(at, who)| record::index("stopped", (who, u64::MAX - at))).into_iter().collect()
    }
}

pub fn of(v: &View, ticket: &str) -> Result<Option<Given>, Fault> {
    v.get::<Given>(&ticket.to_owned())
}
/// An agent was given it, stopped without a word that it is done, and nobody went on with it since.
pub(crate) fn was_left(v: &View, t: &Ticket) -> Result<bool, Fault> {
    Ok(of(v, &t.id)?.is_some_and(|g| !g.done && g.still_waits(t)))
}
/// Which agent was given it and could not begin, if nobody went on with it since.
pub(crate) fn could_not_begin(v: &View, t: &Ticket) -> Result<Option<String>, Fault> {
    Ok(of(v, &t.id)?.filter(|g| g.not_started.is_some() && g.still_waits(t)).map(|g| g.agent))
}
/// Remembers to whom a ticket was given just now, or that no agent has it.
pub fn note(tx: &mut Tx, ticket: &str, to: Option<(&str, Author)>) -> Result<(), Fault> {
    keep(tx, ticket, to, false)
}
/// The same for an agent that works elsewhere.
pub fn note_elsewhere(tx: &mut Tx, ticket: &str, agent: &str, by: Author) -> Result<(), Fault> {
    keep(tx, ticket, Some((agent, by)), true)
}
fn keep(tx: &mut Tx, ticket: &str, to: Option<(&str, Author)>, elsewhere: bool) -> Result<(), Fault> {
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
            ended: None,
            tells: None,
            elsewhere,
            silent: None,
            done: false,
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
    tx.as_system("what came of giving it", |tx| {
        if g.not_started.is_some() {
            g.tells = who_knows(tx, &g)?;
        }
        tx.put(&g)
    })
}
pub(crate) fn who_knows(v: &View, g: &Given) -> Result<Option<String>, Fault> {
    let is_agent = v.get::<Member>(&g.by.member)?.is_some_and(|m| m.is_agent());
    if is_agent { kernel::access::person_behind(v, &g.by.member) } else { Ok(Some(g.by.member.clone())) }
}
/// How the run of an agent that was given a ticket ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It says that all of it is done.
    Done,
    /// It says that it could not do it.
    GaveUp,
    /// Before it was finished, for another reason, such as that its model was gone.
    Before,
    /// Someone stopped it, who knows then.
    OnPurpose,
}
/// Whether an agent says that this is done, and nobody has looked yet.
pub fn is_handed_in(v: &View, t: &Ticket) -> Result<bool, Fault> {
    if t.category != Category::InReview {
        return Ok(false);
    }
    let given = v.as_system("only whether its agent is done", |v| of(v, &t.id))?;
    Ok(given.is_some_and(|g| g.is_handed_in(t)))
}
/// A person who gives it again or takes it has looked at what the agent handed in, so that no longer holds it. So
/// has an agent that gave it out.
pub(crate) fn looked_at(tx: &mut Tx, mut t: Ticket) -> Result<Ticket, Fault> {
    let me = tx.actor().member.clone();
    let gave = tx.as_system("only whether it gave it out", |tx| of(tx, &t.id))?;
    let gave = gave.is_some_and(|g| g.by.member == me && g.agent != me);
    if is_handed_in(tx, &t)? && (gave || !crate::work::is_agent(tx)?) {
        life::give_back(tx, &mut t)?;
        t.assignee = None;
        // What was missing before has been answered. What is missing now is said anew.
        t.reopened_why = None;
        tx.put(&t)?;
    }
    Ok(t)
}
/// The run ended. If the ticket is still open and not in review, the agent does nothing more for it, so
/// it no longer holds it, and anyone can take it, unless it waits for something again. If it says that all is
/// `done`, the ticket is in review instead, or the next one in line would do it once more.
pub fn ended(tx: &mut Tx, ticket: &str, run: &str, how: Ended) -> Result<(), Fault> {
    tx.as_system("an agent whose run is over works on nothing", |tx| {
        let Some(g) = of(tx, ticket)?.filter(|g| g.run.as_deref() == Some(run)) else { return Ok(()) };
        let Some(t) = tx.get::<Ticket>(&g.ticket)?.map(|t| t.at(tx.now())) else { return Ok(()) };
        let its = t.hold.as_ref().is_none_or(|h| h.holder == g.agent);
        if !its || !matches!(t.category, Category::NotStarted | Category::InProgress) {
            return Ok(());
        }
        if t.waiting && how != Ended::OnPurpose {
            return crate::shaken::waits_again(tx, g, t);
        }
        let tells = if how == Ended::OnPurpose { None } else { who_knows(tx, &g)? };
        let done = how == Ended::Done && t.hold.is_some() && crate::links::closers(tx, &t.id)?.is_empty();
        if matches!(how, Ended::Done | Ended::GaveUp) {
            let came = if how == Ended::Done { Came::SaysDone } else { Came::GaveUp };
            crate::suits::note(tx, &g.agent, &t, came)?;
        }
        tx.put(&Given { ended: Some(tx.now()), tells, done, ..g })?;
        if done {
            return life::hand_in(tx, t);
        }
        life::pass_on(tx, t, None)
    })
}
/// An agent that works elsewhere gave a ticket back that it was given, or does not go on with it. `silent`
/// says when it was last heard from, if nothing was for hours. A ticket that waits stays with it.
pub fn stopped_elsewhere(tx: &mut Tx, ticket: &str, silent: Option<u64>) -> Result<(), Fault> {
    tx.as_system("whoever gave a ticket has to know that nobody goes on with it", |tx| {
        let Some(g) = of(tx, ticket)?.filter(|g| g.elsewhere && g.ended.is_none()) else { return Ok(()) };
        let Some(mut t) = tx.get::<Ticket>(&g.ticket)?.map(|t| t.at(tx.now())) else { return Ok(()) };
        if t.hold.is_some() || t.category != Category::NotStarted {
            return Ok(());
        }
        if t.waiting {
            t.assignee = Some(g.agent);
            return tx.put(&t);
        }
        let tells = who_knows(tx, &g)?;
        let (holder, is_silent) = (g.agent.clone(), silent.is_some());
        let done = Given { ended: Some(tx.now()), tells, silent, ..g };
        tx.put(&done)?;
        tx.emit(
            &t.scope(),
            &t.subject(),
            &said::LeftUndone { ticket: t.id.clone(), holder: Some(holder), silent: Some(is_silent) },
        )
    })
}
fn is_held_by(v: &View, g: &Given) -> Result<bool, Fault> {
    Ok(v.get::<Ticket>(&g.ticket)?.and_then(|t| t.hold).is_some_and(|h| h.holder == g.agent))
}
/// Someone went on with it, or it is over, so that an agent stopped no longer matters.
pub fn went_on(tx: &mut Tx, ticket: &str) -> Result<(), Fault> {
    match of(tx, ticket)? {
        // It is back, and may fall silent once more.
        Some(g) if g.elsewhere && g.ended.is_some() && is_held_by(tx, &g)? => tx
            .as_system("whoever gave the ticket is told again", |tx| {
                tx.put(&Given { ended: None, tells: None, silent: None, ..g })
            }),
        // It is in review because its agent is done.
        Some(g) if g.done && tx.get::<Ticket>(&g.ticket)?.is_some_and(|t| g.is_handed_in(&t)) => Ok(()),
        Some(g) if g.ended.is_some() || g.not_started.is_some() => note(tx, ticket, None),
        _ => Ok(()),
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GiveIn {
    pub ticket: String,
    /// The agent that should do it.
    pub agent: String,
    /// Other tickets to give to it along with this one. Those that someone holds by now, or that are
    /// closed, are left as they are.
    #[serde(default)]
    pub more: Vec<String>,
    /// What is wrong or missing, if it comes back. Whoever goes on with it reads this first. At most 2000
    /// characters. Only for work that an agent said is done or stopped, or to take the ticket from whoever holds
    /// it: then it says why, and is needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}
operation!(Give: GiveIn => Detail, "tickets.give", "Give to an agent", "Assigns a ticket to an agent, which starts on it by itself: at once, or as soon as nothing holds the ticket up. An agent that runs elsewhere is told that it has the ticket. Give it again to have the agent start once more, and say in `why` what was missing. If you gave it out, or manage the team, you can also give it to another agent than the one that holds it: that one stops, and what it wrote down and pushed stays.");
impl Command for Give {
    fn run(tx: &mut Tx, i: GiveIn) -> Result<Detail, Fault> {
        let t = load(tx, &i.ticket)?;
        tx.require(&t.scope(), Level::Write)?;
        if t.category.is_closed() {
            return Err(Fault::conflict("This ticket is closed. Reopen it first if there is more to do."));
        }
        let why = i.why.as_deref().filter(|w| !w.trim().is_empty()).map(crate::work::reason).transpose()?;
        ops::check_member(tx, &i.agent, &t.team)?;
        let t = match t.hold.is_some() && !is_handed_in(tx, &t)? {
            true => taken_from(tx, t, &i.agent, why.as_deref())?,
            false => comes_back(tx, t, why.as_deref())?,
        };
        if t.hold.is_some() {
            return Err(held());
        }
        let agent = tx.as_system("only what kind of member it is", |tx| tx.get::<Member>(&i.agent))?;
        if !agent.is_some_and(|m| m.is_agent()) {
            return Err(Fault::invalid("Only agents start by themselves. Assign the ticket to a person instead."));
        }
        let id = t.id.clone();
        give(tx, t, &i.agent)?;
        for other in i.more.iter().filter(|other| **other != id) {
            let t = load(tx, other)?;
            tx.require(&t.scope(), Level::Write)?;
            let t = comes_back(tx, t, why.as_deref())?;
            if t.hold.is_none() && !t.category.is_closed() {
                ops::check_member(tx, &i.agent, &t.team)?;
                give(tx, t, &i.agent)?;
            }
        }
        Get::run(tx, GetIn { ticket: id, full: false })
    }
}
fn held() -> Fault {
    Fault::conflict(
        "Someone holds this ticket. They have to give it back, or someone who manages the team takes it over.",
    )
}
/// Ends the work of whoever holds it, because another agent is to do it (TKT-12).
fn taken_from(tx: &mut Tx, mut t: Ticket, to: &str, why: Option<&str>) -> Result<Ticket, Fault> {
    let Some(from) = t.hold.as_ref().map(|h| h.holder.clone()).filter(|_| t.category == Category::InProgress) else {
        return Err(held());
    };
    if from == to {
        return Err(Fault::conflict("This agent works on the ticket already. Write a comment there, and it reads it."));
    }
    // Whoever gave it out can stop the run and give it again, so they can do both at once.
    let gave = tx.as_system("only whether they gave it out", |tx| of(tx, &t.id))?;
    let gave = gave.is_some_and(|g| g.ended.is_none() && g.agent == from && g.by.member == tx.actor().member);
    if !gave && tx.level(&t.scope())? < Level::Manage {
        return Err(held());
    }
    let Some(why) = why else {
        return Err(Fault::conflict(
            "Someone works on this ticket. To give it to another agent, say in `why` what the reason is. Whoever goes on with it reads that.",
        ));
    };
    life::give_back(tx, &mut t)?;
    crate::work::because(tx, &mut t, why)?;
    t.assignee = None;
    tx.emit(&t.scope(), &t.subject(), &said::GivenToAnother { ticket: t.id.clone(), from, to: to.to_owned() })?;
    Ok(t)
}
/// Whoever gives it again has looked at what was handed in, and may say what is wrong or missing. That is about
/// work that an agent did, so there has to be some. The caller saves it.
fn comes_back(tx: &mut Tx, t: Ticket, why: Option<&str>) -> Result<Ticket, Fault> {
    if let Some(why) = why {
        let given = tx.as_system("only whether an agent worked on it", |tx| of(tx, &t.id))?;
        let worked = given.is_some_and(|g| g.done || g.ended.is_some());
        if !worked && crate::sent_back::before(tx, &t)?.is_none() {
            return Err(Fault::conflict(
                "No agent has finished or stopped working on this ticket yet, so there is nothing to send back. Leave out `why`, and write what the agent has to know in the description or in a comment.",
            ));
        }
        crate::sent_back::note(tx, &t, why)?;
    }
    let t = looked_at(tx, t)?;
    match why {
        Some(why) => says(tx, t, why),
        None => Ok(t),
    }
}
fn says(tx: &Tx, mut t: Ticket, why: &str) -> Result<Ticket, Fault> {
    let all: Vec<&str> = t.content().into_iter().chain([why]).collect();
    t.origin = tx.origin(&t.scope(), &all, Some(&t.origin))?;
    t.reopened_why = Some(why.to_owned());
    Ok(t)
}
/// Gives what an agent handed in or finished to it again, because something that it went by has changed. It did
/// nothing wrong, so this is not kept with what people found missing in its work. Everyone who reads the ticket
/// reads `why`.
pub fn once_more(tx: &mut Tx, ticket: &str, agent: &str, why: &str) -> Result<(), Fault> {
    let t = life::mine(tx, ticket)?;
    let t = if t.category.is_closed() {
        life::reopen(tx, t, Some(why.to_owned()))?
    } else {
        let t = looked_at(tx, t)?;
        says(tx, t, why)?
    };
    if t.hold.is_some() {
        return Err(Fault::conflict("Someone holds this ticket by now, so its work cannot be sent back."));
    }
    can_do(tx, agent, &t.team)?;
    give(tx, t, agent)
}
pub(crate) fn give(tx: &mut Tx, mut t: Ticket, agent: &str) -> Result<(), Fault> {
    t.assignee = Some(agent.to_owned());
    t.updated_at = tx.now();
    tx.put(&t)?;
    tx.emit(&t.scope(), &subject(&t.id), &said::Assigned { ticket: t.id.clone(), member: t.assignee.clone() })
}

/// Refuses, unless this is an agent that can do tickets of the team.
pub(crate) fn can_do(tx: &mut Tx, agent: &str, team: &str) -> Result<(), Fault> {
    ops::check_member(tx, agent, team)?;
    let agent = tx.as_system("only what kind of member it is", |tx| tx.get::<Member>(&agent.to_owned()))?;
    let Some(agent) = agent.filter(Member::is_agent) else {
        return Err(Fault::invalid("Only agents start by themselves. Assign the ticket to a person instead."));
    };
    if tx.level_for(&Actor::member(&agent.id, "api"), &Scope::team(team))? < Level::Write {
        return Err(Fault::conflict(format!(
            "{} cannot change tickets in this team, so it cannot do one. Give it write access to the team, or choose another agent.",
            agent.name
        )));
    }
    Ok(())
}

/// How many tickets are given out in one step.
const MOST: usize = 100;
/// A ticket, and the agent that should do it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TicketForAgent")]
pub struct ForAgent {
    pub ticket: String,
    pub agent: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GiveOutIn {
    /// Each ticket with the agent that should do it. `tickets.free_agents` lists tickets that are ready
    /// and agents without work. At most 100.
    pub to: Vec<ForAgent>,
    /// What you put right, or what they have to know, for those of them at which agents stopped. Agents that stopped for
    /// different reasons need different answers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub different_now: Vec<DifferentNow>,
}
/// What is different now for tickets at which agents stopped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DifferentNow {
    /// Some of those that are given out.
    pub tickets: Vec<String>,
    /// Whoever goes on with one of them reads this first. At most 2000 characters.
    pub what: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GiveOutOut {
    pub given: Vec<ForAgent>,
    /// Tickets that someone took, that were closed, or that were assigned to someone else before this. What was
    /// given to an agent that stopped at it goes to the new one.
    pub left: Vec<String>,
}
operation!(GiveOut: GiveOutIn => GiveOutOut, "tickets.give_out", "Give out tickets", "Assigns several tickets to agents in one step, each to the one you name, which starts on it by itself. An agent that runs elsewhere is told that it has the ticket. What someone else took meanwhile is left as it is.");
impl Command for GiveOut {
    fn run(tx: &mut Tx, i: GiveOutIn) -> Result<GiveOutOut, Fault> {
        if i.to.is_empty() || i.to.len() > MOST {
            return Err(Fault::invalid("Name at least one ticket with its agent, and at most 100."));
        }
        let mut different = BTreeMap::new();
        for d in i.different_now {
            let what = crate::work::reason(&d.what)?;
            different.extend(d.tickets.into_iter().map(|t| (t, what.clone())));
        }
        if let Some(other) = different.keys().find(|t| !i.to.iter().any(|one| one.ticket == **t)) {
            return Err(Fault::invalid(format!(
                "The ticket {other} is in `different_now` and not in `to`. Name it in both, or leave it out."
            )));
        }
        let mut out = GiveOutOut { given: vec![], left: vec![] };
        for one in i.to {
            let t = load(tx, &one.ticket)?;
            tx.require(&t.scope(), Level::Write)?;
            can_do(tx, &one.agent, &t.team)?;
            let is_free = t.hold.is_none()
                && !t.category.is_closed()
                && (t.assignee.as_ref().is_none_or(|a| *a == one.agent) || was_left(tx, &t)?);
            if is_free {
                let why = different.get(&t.id).cloned();
                let t = if why.is_some() { comes_back(tx, t, why.as_deref())? } else { t };
                give(tx, t, &one.agent)?;
                out.given.push(one);
            } else {
                out.left.push(one.ticket);
            }
        }
        Ok(out)
    }
}
