//! Agents that go on with the next ticket by themselves until a time that a person set (FAC-21, TKT-9).
//!
//! Giving out tickets gives each agent one, and then it stands idle until somebody comes back. Here a
//! person says once that some agents take the next ready ticket of a team whenever they have nothing left
//! to do. Each ticket is given in the name of that person, so they hear what comes of it, and only while
//! they could give it themselves. What an agent does is spread over the areas, so `crates/app` says when
//! one is free, and calls [`take`].

use crate::given::{self, ForAgent, GiveOut, GiveOutIn, Given};
use crate::model::*;
use crate::{operation, overlap, suits, triage, work};
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const HOUR: u64 = 3_600_000;
/// Longer than a long weekend. Whoever wants more looks once in between.
const LONGEST: u64 = 7 * 24 * HOUR;
/// How long it is shown after it ended.
const SHOWN: u64 = 24 * HOUR;
/// How many agents are named in one step.
const AGENTS: usize = 100;
/// How many tickets one agent takes, so that it ends also if something goes round in circles.
const TICKETS: usize = 200;
/// An agent that left this many tickets one after the other takes no more.
const LEFT: usize = 2;
/// How far down the ready tickets are looked through for one that may be taken.
const LOOKED_AT: usize = 100;

/// Why an agent takes no more tickets by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NoMore {
    /// The time that was set has come.
    Time,
    /// A person ended it.
    Stopped,
    /// It stopped at two tickets in a row, so a person should look first.
    Stuck,
    /// Whoever set it, or the agent, can no longer change tickets of the team.
    NoAccess,
    /// It took as many as one agent may.
    Enough,
    /// Someone let it go on in their name instead.
    Replaced,
}
/// That an agent takes the next ticket of a team by itself, and those it took.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KeepsOn {
    pub agent: String,
    pub team: String,
    pub by: Author,
    pub at: u64,
    pub until: u64,
    /// The tickets it was given this way, the first one first.
    pub took: Vec<String>,
    pub ended_at: Option<u64>,
    pub why: Option<NoMore>,
}
impl Record for KeepsOn {
    const TABLE: &'static str = "ticket_goes_on";
    /// What an agent took for someone stays on record when it goes on for someone else.
    type Key = (String, u64);
    fn key(&self) -> (String, u64) {
        (self.agent.clone(), self.at)
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("latest", (u64::MAX - self.at, &self.agent))];
        if self.ended_at.is_none() {
            all.push(index("team", (&self.team, &self.agent)));
            all.push(index("agent", (&self.agent,)));
        }
        all
    }
}
crate::events! {
    KeepOnBegan "ticket.agents_keep_on" "A person let agents take the next ticket of a team by themselves until a time." { team: String, agents: Vec<String>, until: u64 }
    KeepOnEnded "ticket.agent_keeps_on_no_more" "An agent no longer takes the next ticket of a team by itself." { team: String, agent: String, why: NoMore }
    KeepOnTaken "ticket.keep_on_ended_for" "Someone ended that agents go on by themselves for another person, or lets them go on in their own name instead." { team: String, agents: u64, of: String, replaced: bool }
}

/// How it goes on for one agent now, if it does.
pub fn of(v: &View, agent: &str) -> Result<Option<KeepsOn>, Fault> {
    Ok(v.by::<KeepsOn>("agent", &(agent,), None, 1)?.items.pop())
}
/// The agents that go on in a team.
pub fn in_team(v: &View, team: &str, limit: usize) -> Result<Vec<KeepsOn>, Fault> {
    Ok(v.by::<KeepsOn>("team", &(team,), None, limit)?.items)
}
/// In whose name an agent took this ticket by itself.
pub fn in_name_of(v: &View, agent: &str, ticket: &str) -> Result<Option<Author>, Fault> {
    Ok(of(v, agent)?.filter(|k| k.took.last().is_some_and(|t| t == ticket)).map(|k| k.by))
}
pub fn end(tx: &mut Tx, k: KeepsOn, why: NoMore) -> Result<(), Fault> {
    let ended = KeepOnEnded { team: k.team.clone(), agent: k.agent.clone(), why };
    tx.emit(&k.scope(), &format!("team:{}", k.team), &ended)?;
    tx.put(&KeepsOn { ended_at: Some(tx.now()), why: Some(why), ..k })
}
/// Those in whose name agents went on until now are told, once for each team.
fn tell(tx: &mut Tx, ended: BTreeMap<(String, String), u64>, replaced: bool) -> Result<(), Fault> {
    let me = tx.actor().member.clone();
    for ((of, team), agents) in ended.into_iter().filter(|((of, _), _)| *of != me) {
        let scope = Scope::team(&team);
        tx.emit(&scope, &format!("member:{me}"), &KeepOnTaken { team, agents, of, replaced })?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Came {
    /// It is finished or in review.
    Done,
    /// The agent stopped, or could not begin, and nobody went on with it since.
    Left,
    /// It is at it, or it waits for something.
    Going,
    /// Someone else has it, or it was cancelled.
    Else,
}
fn came(v: &View, agent: &str, ticket: &str) -> Result<Came, Fault> {
    let Some(t) = v.get::<Ticket>(&ticket.to_owned())?.map(|t| t.at(v.now())) else { return Ok(Came::Else) };
    let given = given::of(v, ticket)?.filter(|g| g.agent == agent);
    Ok(match t.category {
        Category::Done | Category::InReview => Came::Done,
        c if c.is_closed() => Came::Else,
        _ if given.as_ref().is_some_and(|g| g.still_waits(&t)) => Came::Left,
        _ if t.hold.as_ref().map(|h| &h.holder).or(t.assignee.as_ref()).is_some_and(|w| w == agent) => Came::Going,
        _ => Came::Else,
    })
}

/// A ticket that nobody has, that no agent stopped at, and whose text came from inside.
fn may_take(tx: &Tx, t: &Ticket) -> Result<bool, Fault> {
    let left = given::of(tx, &t.id)?.is_some_and(|g: Given| g.still_waits(t));
    Ok(t.assignee.is_none() && !left && tx.is_trusted(&t.scope(), &t.origin)?)
}
/// Someone has a ticket already that seems to ask for the same. Nobody is there to say that both are needed.
fn twice(v: &View, t: &Ticket, known: &triage::Known) -> Result<bool, Fault> {
    Ok(overlap::same_as(v, t, known, overlap::is_taken)?.is_some())
}
/// Gives an agent that is free its next ticket, or ends it if it should take no more. Whether it took one.
pub fn take(tx: &mut Tx, mut k: KeepsOn) -> Result<bool, Fault> {
    if tx.now() >= k.until {
        return end(tx, k, NoMore::Time).map(|()| false);
    }
    let place = k.scope();
    // Both can lose it at any time, and nobody asks again otherwise.
    let may = |who: &str| Ok::<_, Fault>(tx.level_for(&Actor::member(who, "system"), &place)? >= Level::Write);
    if !may(&k.by.member)? || !may(&k.agent)? {
        return end(tx, k, NoMore::NoAccess).map(|()| false);
    }
    let mut last = Vec::new();
    for t in k.took.iter().rev().take(LEFT) {
        last.push(came(tx, &k.agent, t)?);
    }
    if last.len() == LEFT && last.iter().all(|c| *c == Came::Left) {
        return end(tx, k, NoMore::Stuck).map(|()| false);
    }
    if k.took.len() >= TICKETS {
        return end(tx, k, NoMore::Enough).map(|()| false);
    }
    let (able, known) = (suits::able(tx, &k.agent)?, triage::Known::default());
    let fits = |t: &Ticket| {
        may_take(tx, t).unwrap_or(false) && able.suits(tx, t).unwrap_or(false) && !twice(tx, t, &known).unwrap_or(true)
    };
    let (next, ahead) = work::ready(tx, &k.team, LOOKED_AT, &fits)?;
    // Of what is just as urgent, first what fewer agents can do. The rest is left for those who can do nothing else.
    let same = |t: &&Ticket| t.priority == next[0].priority && !ahead.contains_key(&next[0].id);
    let special = |t: &&Ticket| !t.needs.is_empty() || !t.repositories.is_empty();
    let first = next.iter().take_while(same).find(special).or(next.first()).cloned();
    let Some(t) = first else { return Ok(false) };
    k.took.push(t.id.clone());
    let agent = k.agent.clone();
    tx.put(&k)?;
    given::give(tx, t, &agent)?;
    Ok(true)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeepOnIn {
    pub team: String,
    /// The agents that go on, at most 100. Those that are at work now take the next one once they are free.
    pub agents: Vec<String>,
    /// When it ends, in milliseconds since 1970, at most 7 days from now. What they are at then they still finish.
    pub until: u64,
    /// Also take over agents that go on for someone else, or in another team. An agent goes on for one person in one
    /// team at a time. Whoever let it go on is told.
    #[serde(default)]
    pub replace: bool,
    /// Tickets to begin with, each with one of these agents, as in `tickets.give_out`. The most urgent ones, if left
    /// out.
    #[serde(default)]
    pub first: Vec<ForAgent>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeepOnOut {
    pub agents: Vec<String>,
    pub until: u64,
}
operation!(KeepOn: KeepOnIn => KeepOnOut, "tickets.keep_on", "Let agents go on until a time", "Lets agents take the next ready ticket of a team by themselves whenever they have nothing left to do, until the time you set. Work that waits for a look or for an answer does not hold them up. Each ticket is given in your name, so you hear what comes of it. An agent gets only what it can do (`tickets.can_do`). They leave out tickets that an agent stopped at and those whose text came from outside, and tickets with nearly the same title as one that someone has already. An agent that leaves two in a row takes no more. Only a person can do it.", NEEDS_PERSON);
impl Command for KeepOn {
    fn run(tx: &mut Tx, i: KeepOnIn) -> Result<KeepOnOut, Fault> {
        let place = Scope::team(&i.team);
        tx.require(&place, Level::Write)?;
        let me = tx.get::<Member>(&tx.actor().member.clone())?;
        if tx.actor().run.is_some() || !me.is_some_and(|m| m.is_active_person()) {
            return Err(Fault::refuse(
                op::RefusalCode::Forbidden,
                "Only a person can let agents go on by themselves. Ask one, and say until when.",
            ));
        }
        if i.until <= tx.now() || i.until > tx.now() + LONGEST {
            return Err(Fault::invalid("Give a time in the future, at most 7 days from now."));
        }
        let mut agents = i.agents;
        agents.sort();
        agents.dedup();
        if agents.is_empty() || agents.len() > AGENTS {
            return Err(Fault::invalid("Name at least one agent, and at most 100."));
        }
        let me = tx.actor().author();
        let mut replaced = BTreeMap::new();
        for id in &agents {
            given::can_do(tx, id, &i.team)?;
            let mut new = KeepsOn {
                agent: id.clone(),
                team: i.team.clone(),
                by: me.clone(),
                at: tx.now(),
                until: i.until,
                took: vec![],
                ended_at: None,
                why: None,
            };
            let old = tx.as_system("an agent goes on for one person at a time", |tx| of(tx, id))?;
            match old {
                // Only the time is another one.
                Some(old) if old.team == i.team && old.by.member == me.member => {
                    tx.remove(&old)?;
                    new.took = old.took;
                }
                Some(old) => {
                    ask_first(tx, &old, i.replace)?;
                    *replaced.entry((old.by.member.clone(), old.team.clone())).or_default() += 1;
                    end(tx, old, NoMore::Replaced)?;
                }
                None => {}
            }
            tx.put(&new)?;
        }
        tell(tx, replaced, true)?;
        begin_with(tx, i.first, &agents)?;
        let began = KeepOnBegan { team: i.team.clone(), agents: agents.clone(), until: i.until };
        tx.emit(&place, &format!("team:{}", i.team), &began)?;
        Ok(KeepOnOut { agents, until: i.until })
    }
}

/// What the person chose goes out first, also if an agent stopped at it before.
fn begin_with(tx: &mut Tx, first: Vec<ForAgent>, agents: &[String]) -> Result<(), Fault> {
    if first.is_empty() {
        return Ok(());
    }
    if first.iter().any(|f| !agents.contains(&f.agent)) {
        return Err(Fault::invalid("Name in `first` only agents that are also in `agents`."));
    }
    for one in GiveOut::run(tx, GiveOutIn { to: first, different_now: vec![] })?.given {
        if let Some(mut k) = of(tx, &one.agent)? {
            k.took.push(one.ticket);
            tx.put(&k)?;
        }
    }
    Ok(())
}
/// Nobody ends what someone else set without knowing it, or where they could not end it by hand.
fn ask_first(tx: &mut Tx, old: &KeepsOn, replace: bool) -> Result<(), Fault> {
    let name = |id: &str, tx: &mut Tx| {
        let m = tx.as_system("whoever goes on by itself, and for whom", |tx| tx.get::<Member>(&id.to_owned()))?;
        Ok::<_, Fault>(m.map_or_else(|| id.to_owned(), |m| m.name))
    };
    let agent = name(&old.agent, tx)?;
    if tx.level(&old.scope())? < Level::Write {
        return Err(Fault::conflict(format!(
            "{agent} goes on by itself in another team, where you cannot end that. Leave it out, or ask someone who answers for it."
        )));
    }
    if replace {
        return Ok(());
    }
    let by = name(&old.by.member, tx)?;
    Err(Fault::conflict(format!(
        "{agent} already goes on by itself in the team {}, as {by} set it, until {}. Leave it out, or set `replace` to let it go on for you instead. {by} is told then.",
        old.team,
        crate::dates::text(crate::dates::of(old.until)),
    )))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeepOnStopIn {
    pub team: String,
    /// Only these agents. All that go on in the team, if left out.
    #[serde(default)]
    pub agents: Option<Vec<String>>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeepOnStopOut {
    /// The agents that take no more tickets by themselves.
    pub agents: Vec<String>,
}
operation!(Stop: KeepOnStopIn => KeepOnStopOut, "tickets.keep_on_no_more", "Take no more tickets", "Ends that agents take the next ticket of a team by themselves. They still finish what they are at.");
impl Command for Stop {
    fn run(tx: &mut Tx, i: KeepOnStopIn) -> Result<KeepOnStopOut, Fault> {
        tx.require(&Scope::team(&i.team), Level::Write)?;
        let mut out = KeepOnStopOut { agents: vec![] };
        let mut ended = BTreeMap::new();
        for k in in_team(tx, &i.team, usize::MAX)? {
            if i.agents.as_ref().is_none_or(|a| a.contains(&k.agent)) {
                out.agents.push(k.agent.clone());
                *ended.entry((k.by.member.clone(), k.team.clone())).or_default() += 1;
                end(tx, k, NoMore::Stopped)?;
            }
        }
        tell(tx, ended, false)?;
        Ok(out)
    }
}

/// One agent that goes on by itself, and what came of the tickets it took.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KeptOn {
    pub agent: String,
    pub took: usize,
    /// Finished, or in review.
    pub done: usize,
    /// It stopped at these, and nobody went on with them since.
    pub left: usize,
    /// Why it takes no more, if it does not.
    pub why: Option<NoMore>,
}
/// Agents of a team that someone let go on by themselves in one step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KeptOnTeam {
    pub team: String,
    pub by: Author,
    pub at: u64,
    pub until: u64,
    /// At least one of them still takes tickets.
    pub on: bool,
    pub agents: Vec<KeptOn>,
    /// You can end it.
    pub can_stop: bool,
}
/// What goes on, and what ended within the last day, the latest first.
pub(crate) fn shown(v: &View, agent: Option<&String>) -> Result<Vec<KeptOnTeam>, Fault> {
    let mut all: BTreeMap<(std::cmp::Reverse<u64>, String, String), KeptOnTeam> = BTreeMap::new();
    // Nothing goes on for longer than a week, so what is older ended long ago.
    let since = v.now().saturating_sub(LONGEST + SHOWN);
    let mut recent = Vec::new();
    let mut after = None;
    loop {
        let page = v.by::<KeepsOn>("latest", &(), after.as_deref(), 100)?;
        let is_over = page.items.last().is_none_or(|k| k.at < since);
        recent.extend(page.items);
        after = page.next;
        if is_over || after.is_none() {
            break;
        }
    }
    for k in recent {
        if agent.is_some_and(|a| *a != k.agent) || k.ended_at.is_some_and(|at| at + SHOWN < v.now()) {
            continue;
        }
        let mut one = KeptOn { agent: k.agent.clone(), took: k.took.len(), done: 0, left: 0, why: k.why };
        for t in &k.took {
            match came(v, &k.agent, t)? {
                Came::Done => one.done += 1,
                Came::Left => one.left += 1,
                Came::Going | Came::Else => {}
            }
        }
        let can_stop = v.level(&k.scope())? >= Level::Write;
        let key = (std::cmp::Reverse(k.at), k.team.clone(), k.by.member.clone());
        let of = all.entry(key).or_insert_with(|| KeptOnTeam {
            team: k.team.clone(),
            by: k.by.clone(),
            at: k.at,
            until: k.until,
            on: false,
            agents: vec![],
            can_stop,
        });
        of.on |= k.ended_at.is_none();
        of.agents.push(one);
    }
    Ok(all.into_values().collect())
}
