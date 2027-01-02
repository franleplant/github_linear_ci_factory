//! Whether a goal moves, waits for a person, or is stuck, and who works on it, from what happened to
//! its tickets and not from what someone says about it (PLAN-7).

use crate::direction;
use crate::first;
use crate::given;
use crate::life::Pauses;
use crate::links;
use crate::model::*;
use crate::projects::{Health, Initiative, Project, ProjectState, counts};
use kernel::*;
use rules::plan::{self, Typed};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How many of the things that wait are named.
const NAMED: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GoalStand {
    /// It has no tickets.
    Empty,
    /// It has tickets, and nobody has begun one.
    NotBegun,
    /// Someone works on it, or something moved within the past day.
    Moves,
    /// Nobody can go on, because the work of agents on it is paused.
    Paused,
    /// Nobody can go on until a person answers a question, or reviews or merges a change.
    WaitsForPerson,
    /// Work is left, nobody does any or nothing was heard for hours from those who should, and no
    /// person was asked for anything.
    Stuck,
    /// Every ticket is closed, and at least one is done.
    Finished,
}
impl From<plan::Stand> for GoalStand {
    fn from(s: plan::Stand) -> Self {
        match s {
            plan::Stand::Empty => GoalStand::Empty,
            plan::Stand::NotBegun => GoalStand::NotBegun,
            plan::Stand::Moves => GoalStand::Moves,
            plan::Stand::Paused => GoalStand::Paused,
            plan::Stand::Waits => GoalStand::WaitsForPerson,
            plan::Stand::Stuck => GoalStand::Stuck,
            plan::Stand::Finished => GoalStand::Finished,
        }
    }
}
/// Where the record says something else than a person did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Doubt {
    /// It is marked as over, and work is left or lacks the evidence it needs.
    WorkIsLeft,
    /// It is marked as planned or paused, and someone works on it.
    IsWorkedOn,
    /// It is marked as active or on track, and it is stuck.
    IsStuck,
    /// It was said to be on track, and is likely to be late.
    IsLate,
    /// It was said to be in trouble, and everything is done.
    IsFinished,
}
impl From<plan::Doubt> for Doubt {
    fn from(d: plan::Doubt) -> Self {
        match d {
            plan::Doubt::WorkIsLeft => Doubt::WorkIsLeft,
            plan::Doubt::IsWorkedOn => Doubt::IsWorkedOn,
            plan::Doubt::IsStuck => Doubt::IsStuck,
            plan::Doubt::IsLate => Doubt::IsLate,
            plan::Doubt::IsFinished => Doubt::IsFinished,
        }
    }
}
/// How a goal stands, worked out from its tickets that the reader can see.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Movement {
    pub stand: GoalStand,
    /// Who holds its tickets now, people and agents.
    pub workers: Vec<String>,
    /// Those of them of whom nothing was heard for hours.
    #[serde(default)]
    pub silent: Vec<String>,
    /// Those of them who cannot go on: all that they hold of it waits for a person's answer or review.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_up: Vec<String>,
    /// How many of its tickets wait for a person's answer or review.
    pub waiting: u32,
    /// What they wait for, such as `decision:…` or `pull:…`. The first few that the reader can see.
    pub waits_for: Vec<String>,
    /// Those of them that wait for whoever reads this, among others or alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub for_you: Vec<String>,
    /// Changes that wait only for the review of an agent, such as `pull:…`. The first few that the
    /// reader can see.
    pub on_agents: Vec<String>,
    /// Tickets that anyone could start now. Not those on which work is paused or was stopped.
    pub ready: u32,
    /// Of those, how many an agent stopped at or had until nothing more was heard, and nobody went on with them.
    #[serde(default)]
    pub stopped: u32,
    /// Which they are, such as `ticket:…`. The first few.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stopped_at: Vec<String>,
    /// Of those that are ready, how many an agent was given and could not begin.
    #[serde(default, skip_serializing_if = "is_none")]
    pub could_not_begin: u32,
    /// Which they are, such as `ticket:…`. The first few.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub could_not_begin_at: Vec<String>,
    /// Tickets that wait on other work.
    pub blocked: u32,
    /// When a ticket was last begun, handed on or finished. Only for a goal that nobody works on.
    pub quiet_since: Option<u64>,
    /// What was typed about it disagrees with this.
    pub doubt: Option<Doubt>,
    /// Projects that have to be done before this one and are not, such as `project:…`. Nobody is late
    /// to begin until then.
    #[serde(default)]
    pub after: Vec<String>,
    /// Nothing happens on it only because its turn has not come: none of what is left could be begun.
    /// It is not stuck then, whatever `stand` says.
    #[serde(default)]
    pub comes_later: bool,
    /// What has its turn before it: goals that were put first, such as `project:…`, and work outside
    /// it that its tickets wait on, such as `ticket:…`. The first few that the reader can see.
    #[serde(default)]
    pub behind: Vec<String>,
    /// The first day on which one of its tickets may be begun, in milliseconds since 1970, if all that
    /// is left was put off.
    #[serde(default)]
    pub until: Option<u64>,
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_none(n: &u32) -> bool {
    *n == 0
}
impl Movement {
    /// It is stuck, and not only waiting for its turn.
    pub fn is_stuck(&self) -> bool {
        self.stand == GoalStand::Stuck && !self.comes_later
    }
}

/// What is counted over the tickets of a project, or of every project of a larger goal.
#[derive(Default)]
pub struct Count {
    facts: plan::Facts,
    workers: BTreeSet<String>,
    silent: BTreeSet<String>,
    /// Who holds one that does not wait for a person.
    busy: BTreeSet<String>,
    waits_for: BTreeSet<String>,
    for_you: BTreeSet<String>,
    on_agents: BTreeSet<String>,
    ready: u32,
    stopped: BTreeSet<String>,
    could_not: BTreeSet<String>,
    blocked: u32,
    unsupported: bool,
    behind: BTreeSet<String>,
    put_off: u64,
    until: Option<u64>,
}
impl Count {
    /// Adds the tickets of a project that the reader can see. `after` is that other projects have to be
    /// done before it.
    pub fn add(&mut self, v: &View, project: &str, all: &[Ticket], after: bool) -> Result<(), Fault> {
        let mut firsts = first::Before::new(project);
        for t in all.iter().filter(|t| counts(t)) {
            let t = t.clone().at(v.now());
            if t.category.is_closed() {
                self.facts.done += 1;
                self.unsupported |= t.done_without_support();
                self.moved(t.closed_at);
                continue;
            }
            self.facts.open += 1;
            let halted = direction::is_stopped(v, &t.id)?;
            // Nobody is asked to go on with what a person paused or stopped.
            let ready = t.is_ready(v.now()) && !halted && !is_paused(v, &t)?;
            self.ready += u32::from(ready);
            if ready && agent_stopped(v, &t)? {
                self.stopped.insert(format!("ticket:{}", t.id));
            } else if ready && given::could_not_begin(v, &t)?.is_some() {
                self.could_not.insert(format!("ticket:{}", t.id));
            }
            self.blocked += u32::from(t.waiting);
            if !given::is_handed_in(v, &t)? {
                self.workers.extend(t.hold.as_ref().map(|h| h.holder.clone()));
            }
            let holder = t.hold.as_ref().map(|h| h.holder.clone());
            if halted {
                self.busy.extend(holder);
                // What is still open of it, such as a change, waits for nobody.
                self.facts.paused += 1;
                continue;
            }
            let asked = asked(v, &t.id)?;
            if asked.is_empty() || asked.iter().any(|a| a.by_agents.is_some()) {
                self.busy.extend(holder);
            }
            if asked.is_empty() {
                let queued = v.as_system("whether it moves is told, and not where", |v| links::closers(v, &t.id))?;
                let queued = queued.iter().any(|p| p.state == PullState::Queued);
                let since = quiet_since(v, &t)?;
                let quiet = t.hold.as_ref().zip(since);
                if queued {
                    self.facts.working += 1;
                } else if is_paused(v, &t)? {
                    self.facts.paused += 1;
                } else if let Some((h, since)) = quiet {
                    self.facts.silent += 1;
                    self.silent.insert(h.holder.clone());
                    self.moved(Some(since));
                } else if t.hold.is_some() {
                    self.facts.working += 1;
                } else if let Some(g) = given::of(v, &t.id)?.filter(|g| g.run.is_some() && g.ended.is_none()) {
                    // It is at work, and has only not taken the ticket yet.
                    self.facts.working += 1;
                    self.busy.insert(g.agent.clone());
                    self.workers.insert(g.agent);
                }
            } else if let Some(since) = asked.iter().map(|a| a.by_agents).min().flatten() {
                // Agents hand work to each other. That is work going on, until nothing comes of it.
                let last = asked.iter().filter_map(|a| a.by_agents).max().unwrap_or(since);
                if v.now().saturating_sub(last) < plan::SILENT {
                    self.facts.working += 1;
                } else {
                    self.facts.silent += 1;
                    self.moved(Some(last));
                }
                for a in asked {
                    self.on_agents.extend(readable(v, a)?);
                }
            } else {
                self.facts.waiting += 1;
                for a in asked.into_iter().filter(|a| a.by_agents.is_none()) {
                    // What they cannot read is counted and not named.
                    let Some(on) = readable(v, a)? else { continue };
                    if let Ok(f) = v.service::<ForYou>()
                        && (f.0)(v, &on)?
                    {
                        self.for_you.insert(on.clone());
                    }
                    self.waits_for.insert(on);
                }
            }
            if t.hold.is_none() {
                if t.waiting {
                    self.facts.held_back += 1;
                    self.behind.extend(outside(v, project, &t)?);
                } else if t.later > v.now() {
                    self.facts.held_back += 1;
                    self.put_off += 1;
                    self.until = Some(self.until.map_or(t.later, |u| u.min(t.later)));
                } else if after {
                    self.facts.held_back += 1;
                } else {
                    let first = firsts.of(v, &t)?;
                    self.facts.held_back += u64::from(first.is_some());
                    self.behind.extend(first.flatten());
                }
                let moves = v.list::<Moved>(&(&t.id,), None, usize::MAX)?.items;
                let begun = |m: &&Moved| matches!(m.to, Category::InProgress | Category::InReview | Category::Done);
                self.moved(moves.iter().rfind(begun).map(|m| m.at));
            }
        }
        Ok(())
    }
    fn moved(&mut self, at: Option<u64>) {
        self.facts.last_move = self.facts.last_move.max(at);
    }
    pub fn join(&mut self, other: &Count) {
        self.facts = self.facts.and(other.facts);
        self.workers.extend(other.workers.iter().cloned());
        self.silent.extend(other.silent.iter().cloned());
        self.busy.extend(other.busy.iter().cloned());
        self.stopped.extend(other.stopped.iter().cloned());
        self.could_not.extend(other.could_not.iter().cloned());
        self.waits_for.extend(other.waits_for.iter().cloned());
        self.for_you.extend(other.for_you.iter().cloned());
        self.on_agents.extend(other.on_agents.iter().cloned());
        self.ready += other.ready;
        self.blocked += other.blocked;
        self.unsupported |= other.unsupported;
        self.behind.extend(other.behind.iter().cloned());
        self.put_off += other.put_off;
        self.until = self.until.into_iter().chain(other.until).min();
    }
    pub fn movement(self, typed: Typed, late: bool, now: u64) -> Movement {
        let stand = plan::stand(self.facts, now);
        let comes_later = plan::comes_later(self.facts, stand);
        Movement {
            stand: stand.into(),
            doubt: plan::doubt(typed, self.facts, stand, self.unsupported, late).map(Into::into),
            quiet_since: self.facts.last_move.filter(|_| self.facts.working == 0),
            held_up: self.workers.difference(&self.busy).cloned().collect(),
            workers: self.workers.into_iter().collect(),
            silent: self.silent.into_iter().collect(),
            waiting: u32::try_from(self.facts.waiting).unwrap_or(u32::MAX),
            waits_for: self.waits_for.into_iter().take(NAMED).collect(),
            for_you: self.for_you.into_iter().take(NAMED).collect(),
            on_agents: self.on_agents.into_iter().take(NAMED).collect(),
            ready: self.ready,
            stopped: u32::try_from(self.stopped.len()).unwrap_or(u32::MAX),
            stopped_at: self.stopped.into_iter().take(NAMED).collect(),
            could_not_begin: u32::try_from(self.could_not.len()).unwrap_or(u32::MAX),
            could_not_begin_at: self.could_not.into_iter().take(NAMED).collect(),
            blocked: self.blocked,
            after: vec![],
            comes_later,
            behind: self.behind.into_iter().filter(|_| comes_later).take(NAMED).collect(),
            until: self.until.filter(|_| comes_later && self.put_off == self.facts.open),
        }
    }
}

/// Since when nothing was heard from whoever holds a ticket, if that is hours. Nobody is silent while
/// they wait for others, so it counts from the last answer or review at the earliest.
pub fn quiet_since(v: &View, t: &Ticket) -> Result<Option<u64>, Fault> {
    let Some(heard) = t.hold.as_ref().and_then(|h| h.quiet_since(v.now())) else { return Ok(None) };
    let since = heard.max(given_at(v, &t.id)?.unwrap_or_default());
    // It may have done something else since, such as merge a change for another ticket.
    let elsewhere = match (v.service::<HeardFrom>(), &t.hold) {
        (Ok(f), Some(h)) if since.saturating_add(plan::SILENT) <= v.now() => (f.0)(v, &h.holder)?,
        _ => None,
    };
    let since = since.max(elsewhere.unwrap_or_default());
    Ok(Some(since).filter(|at| at.saturating_add(plan::SILENT) <= v.now()))
}
/// When others last gave what a ticket waited for: the answer to a question, or a review.
fn given_at(v: &View, ticket: &str) -> Result<Option<u64>, Fault> {
    v.as_system("whether its holder is silent is told, and not what was answered", |v| {
        let decision = OutsideKind::Decision.name();
        let mut all = v.by::<Outside>("about", &(subject(ticket), decision), None, usize::MAX)?.items;
        for a in v.list::<Await>(&(ticket, decision), None, usize::MAX)?.items {
            all.extend(v.get::<Outside>(&(decision.into(), a.id))?);
        }
        let answers = all.into_iter().filter_map(|o| o.finished_at);
        let reviews = links::closers(v, &ticket.to_owned())?.into_iter().filter_map(|p| p.given_back_at);
        Ok(answers.chain(reviews).max())
    })
}

/// Whether nobody goes on with a ticket because the work of agents on it is paused. A person who
/// holds it goes on.
fn is_paused(v: &View, t: &Ticket) -> Result<bool, Fault> {
    if let Some(h) = &t.hold {
        return Ok(h.paused.as_ref().is_some_and(|p| !p.waits()));
    }
    let Ok(pauses) = v.service::<Pauses>().map(|p| p.0) else { return Ok(false) };
    Ok(pauses(v, t)?.is_some())
}
/// What a ticket waits on that does not belong to the goal, as far as the reader can see it.
fn outside(v: &View, project: &str, t: &Ticket) -> Result<Vec<String>, Fault> {
    let below = v.as_system("what it waits on is named only if the reader can see it", |v| links::roots(v, &t.id))?;
    let mut all = Vec::new();
    for (on, _) in below {
        if let links::On::Ticket(id) = on
            && let Some(on) = v.get::<Ticket>(&id)?.filter(|on| on.project.as_deref() != Some(project))
        {
            all.push(on.subject());
        }
    }
    Ok(all)
}
/// Says when something that a member did last shows, whatever it was for. `crates/app` fills it in.
pub struct HeardFrom(pub fn(&View, &str) -> Result<Option<u64>, Fault>);
/// Whether an agent stopped at it, or had it until nothing more was heard, and nobody went on with it since.
pub fn agent_stopped(v: &View, t: &Ticket) -> Result<bool, Fault> {
    Ok(stopped_by(v, t)?.is_some())
}
/// Which agent that was.
pub fn stopped_by(v: &View, t: &Ticket) -> Result<Option<String>, Fault> {
    let holder = t.stopped().map(|h| v.get::<Member>(&h.holder)).transpose()?.flatten();
    match holder.filter(Member::is_agent) {
        Some(m) => Ok(Some(m.id)),
        // One that could not even begin did not stop.
        None => Ok(given::of(v, &t.id)?.filter(|g| g.not_started.is_none() && g.still_waits(t)).map(|g| g.agent)),
    }
}
/// Says when a member wrote about a ticket, if that is the last that they wrote anywhere. `crates/app` fills it in.
pub struct SaidOn(pub fn(&View, &str, &str) -> Result<Option<u64>, Fault>);
/// Who had a ticket until the hold ran out. What they wrote there since is a sign of life as well.
pub fn last_had(v: &View, t: &Ticket) -> Result<Option<Had>, Fault> {
    let Some(mut had) = t.stopped().cloned() else { return Ok(None) };
    if let Ok(f) = v.service::<SaidOn>() {
        had.heard = had.heard.max((f.0)(v, &had.holder, &t.id)?.unwrap_or_default());
    }
    Ok(Some(had))
}
/// The same, if they were heard from so lately that they may still be at it.
pub fn may_be_at_it(v: &View, t: &Ticket) -> Result<Option<Had>, Fault> {
    Ok(last_had(v, t)?.filter(|h| v.now() < h.heard.saturating_add(plan::SILENT)))
}
/// Says whether a question or a change, such as `decision:…`, waits for whoever reads. `crates/app` fills
/// it in.
pub struct ForYou(pub fn(&View, &str) -> Result<bool, Fault>);
/// Says since when a pull request waits for the review of agents, if it waits for no person.
/// `crates/app` fills it in.
pub struct ByAgents(pub fn(&View, &str) -> Result<Option<u64>, Fault>);

/// Something that has to be done before a ticket can go on.
struct Asked {
    /// None if a person has to look at the ticket itself, because its agent says that it is done.
    kind: Option<OutsideKind>,
    id: String,
    /// Only agents were asked, the last of them at this time.
    by_agents: Option<u64>,
}
/// The open decisions about a ticket or that it waits on, and the pull requests that wait for a
/// review before they can finish it.
fn asked(v: &View, ticket: &str) -> Result<Vec<Asked>, Fault> {
    v.as_system("a goal waits for a person, whoever can see the question", |v| {
        let decision = OutsideKind::Decision;
        let question = |id| Asked { kind: Some(decision), id, by_agents: None };
        let about = v.by::<Outside>("about", &(subject(ticket), decision.name()), None, usize::MAX)?.items;
        let mut all: Vec<_> = about.into_iter().filter(|o| !o.finished).map(|o| question(o.id)).collect();
        for a in v.list::<Await>(&(ticket, decision.name()), None, usize::MAX)?.items {
            if v.get::<Outside>(&(decision.name().into(), a.id.clone()))?.is_some_and(|o| !o.finished) {
                all.push(question(a.id));
            }
        }
        for p in links::closers(v, &ticket.to_owned())? {
            if p.state == PullState::Open && !p.needs_work {
                let by_agents = v.service::<ByAgents>().map(|s| s.0).map_or(Ok(None), |by| by(v, &p.id))?;
                all.push(Asked { kind: Some(OutsideKind::PullRequest), id: p.id, by_agents });
            }
        }
        let its = v.get::<Ticket>(&ticket.to_owned())?;
        if its.map(|t| given::is_handed_in(v, &t)).transpose()? == Some(true) {
            all.push(Asked { kind: None, id: ticket.into(), by_agents: None });
        }
        Ok(all)
    })
}
fn readable(v: &View, Asked { kind, id, .. }: Asked) -> Result<Option<String>, Fault> {
    Ok(match kind {
        None => v.get::<Ticket>(&id)?.map(|t| t.subject()),
        Some(OutsideKind::PullRequest) => v.get::<Pull>(&id)?.map(|p| format!("pull:{}", p.id)),
        Some(kind) => v.get::<Outside>(&(kind.name().into(), id))?.map(|o| format!("{}:{}", kind.name(), o.id)),
    })
}

/// What people typed about a project.
pub fn typed(p: &Project) -> Typed {
    Typed {
        over: matches!(p.state, ProjectState::Done | ProjectState::Cancelled),
        given_up: p.state == ProjectState::Cancelled,
        // Every project starts as planned. Only where someone set that does it say that nobody should be at it.
        resting: p.state == ProjectState::Paused || p.state == ProjectState::Planned && p.state_by.is_some(),
        going: p.state == ProjectState::Active,
        well: p.health == Some(Health::OnTrack),
        badly: matches!(p.health, Some(Health::AtRisk | Health::OffTrack)),
    }
}
pub fn typed_goal(x: &Initiative) -> Typed {
    // Nobody says whether it was reached or given up.
    Typed { over: x.over, given_up: x.over, ..Typed::default() }
}
