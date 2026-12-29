//! Why a project is later than it was meant to be, and what can be left out of it (PLAN-6, PLAN-9):
//! by how much, what was added since it began, how long it waited for an answer, and who moved the
//! date. With many agents at work, tickets are added and dates moved without anyone deciding that.

use crate::insights::Planned;
use crate::life::mine;
use crate::links;
use crate::model::*;
use crate::ops::{self, Changed, Fields, UpdateIn};
use crate::projects::{self, Forecast, Project, counts};
use crate::{dates, dates::DAY, life, operation};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Shorter waits for an answer are how work goes.
const LONG: u64 = 2 * DAY;
/// How many of those who added tickets are named.
const NAMED: usize = 3;
/// How many tickets that were left out are shown.
const SHOWN: usize = 50;

/// The date that a project or a goal aims for was changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TargetMoved {
    /// `project:…` or `initiative:…`.
    pub of: String,
    pub seq: u64,
    pub at: u64,
    pub by: Author,
    /// `YYYY-MM-DD`.
    pub from: String,
    /// Absent if it aims for no date any more.
    pub to: Option<String>,
}
impl Record for TargetMoved {
    const TABLE: &'static str = "target_moved";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.of.clone(), self.seq)
    }
    fn scope(&self) -> Scope {
        Scope(self.of.clone())
    }
}
/// Keeps that a date was changed. The first date that is set is the plan, and not a change of it.
pub(crate) fn target_moved(tx: &mut Tx, of: &Scope, from: Option<&String>, to: Option<&String>) -> Result<(), Fault> {
    let Some(from) = from.filter(|f| Some(*f) != to) else { return Ok(()) };
    let (seq, at, by) = (tx.seq(), tx.now(), tx.actor().author());
    tx.put(&TargetMoved { of: of.0.clone(), seq, at, by, from: from.clone(), to: to.cloned() })
}
pub(crate) fn moves(v: &View, of: &Scope) -> Result<Vec<TargetMoved>, Fault> {
    Ok(v.list::<TargetMoved>(&(&of.0,), None, 1000)?.items)
}

/// How many days after its target something will be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Lateness {
    /// If the coming weeks go like the good ones of the past. 0 if it can still be in time.
    pub at_least: u64,
    /// If they go like the bad ones. Absent where too little has been finished to say.
    pub at_most: Option<u64>,
}
/// Nothing if it is likely to be in time, or if there is no target.
pub(crate) fn lateness(
    target: Option<&String>,
    early: Option<&String>,
    late: Option<&String>,
    now: u64,
) -> Result<Option<Lateness>, Fault> {
    let Some(target) = target else { return Ok(None) };
    let target = dates::parse(target)?;
    let after = |day: Option<i64>| day.map(|d| u64::try_from(d - target).unwrap_or(0));
    let day = |text: Option<&String>| text.map(|t| dates::parse(t)).transpose();
    // It is not done today, whatever is likely.
    let at_least = after(Some(day(early)?.unwrap_or(target).max(dates::of(now)))).unwrap_or(0);
    let at_most = after(day(late)?).map(|d| d.max(at_least));
    Ok((at_least > 0 || at_most.is_some_and(|d| d > 0)).then_some(Lateness { at_least, at_most }))
}

/// Who added tickets to a project after it began, and how many of those are still in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Adder {
    pub member: String,
    pub tickets: u32,
}
/// How a project grew after it began.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Grown {
    /// The day after its first ticket was there or its start date, whichever is later.
    pub since: u64,
    /// How many tickets it had then.
    pub before: u32,
    /// Those that came since and are still in it.
    pub tickets: Vec<String>,
    /// Who added them, those who added most first.
    pub adders: Vec<Adder>,
}
/// The longest time that its work waited for the answer to a question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WaitedLong {
    /// `decision:…`.
    pub on: String,
    pub since: u64,
    /// Absent while it still waits.
    pub until: Option<u64>,
}
/// What moved the end of a project away from the plan.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Slip {
    /// How late it is likely to be. Absent if it is likely to be in time, or aims for no date.
    pub late: Option<Lateness>,
    pub grown: Option<Grown>,
    pub waited: Option<WaitedLong>,
    /// Every change of its target date, the first one first. What it was at first is `from` there.
    pub moved: Vec<TargetMoved>,
}

/// From when on what comes into a project was not in the plan: once a day has passed since its first
/// ticket was there, and since it was to begin.
pub(crate) fn began(start: Option<&String>, all: &[Planned]) -> Result<Option<u64>, Fault> {
    let Some(first) = all.first() else { return Ok(None) };
    let start = start.map(|s| dates::parse(s).map(dates::start)).transpose()?.unwrap_or(0);
    Ok(Some(first.at.max(start).saturating_add(DAY)))
}
/// The latest time each ticket came into a project, and those that were in it when it began.
fn grown(v: &View, p: &Project, all: &[Ticket]) -> Result<Option<Grown>, Fault> {
    let planned = v.by::<Planned>("project", &(&p.id,), None, usize::MAX)?.items;
    let Some(since) = began(p.start.as_ref(), &planned)? else { return Ok(None) };
    let (mut before, mut came) = (BTreeSet::new(), BTreeMap::new());
    for x in &planned {
        let is_in = x.to.project.as_ref() == Some(&p.id);
        if x.at < since {
            if is_in {
                before.insert(&x.ticket)
            } else {
                before.remove(&x.ticket)
            };
        } else if is_in && x.from.project.as_ref() != Some(&p.id) && !before.contains(&x.ticket) {
            came.insert(&x.ticket, &x.by);
        }
    }
    let mut by: BTreeMap<&String, u32> = BTreeMap::new();
    let mut tickets = Vec::new();
    for t in all.iter().filter(|t| counts(t)) {
        if let Some(who) = came.get(&t.id) {
            *by.entry(*who).or_default() += 1;
            tickets.push(t.id.clone());
        }
    }
    if tickets.is_empty() {
        return Ok(None);
    }
    let mut adders: Vec<_> = by.into_iter().map(|(m, n)| Adder { member: m.clone(), tickets: n }).collect();
    adders.sort_by_key(|a| std::cmp::Reverse(a.tickets));
    adders.truncate(NAMED);
    let before = u32::try_from(before.len()).unwrap_or(u32::MAX);
    Ok(Some(Grown { since, before, tickets, adders }))
}
fn waited(v: &View, all: &[Ticket]) -> Result<Option<WaitedLong>, Fault> {
    let mut longest: Option<(u64, WaitedLong)> = None;
    let kind = OutsideKind::Decision;
    for t in all.iter().filter(|t| counts(t)) {
        let mut asked = v.by::<Outside>("about", &(t.subject(), kind.name()), None, usize::MAX)?.items;
        for a in v.list::<Await>(&(&t.id, kind.name()), None, usize::MAX)?.items {
            asked.extend(v.get::<Outside>(&(kind.name().into(), a.id))?);
        }
        for o in asked {
            let Some(since) = o.began_at else { continue };
            let long = o.finished_at.unwrap_or(v.now()).saturating_sub(since);
            if long >= LONG && longest.as_ref().is_none_or(|(l, _)| long > *l) {
                let on = format!("{}:{}", kind.name(), o.id);
                longest = Some((long, WaitedLong { on, since, until: o.finished_at }));
            }
        }
    }
    Ok(longest.map(|(_, w)| w))
}
/// By how much a project that is not over will miss its target. `all` are its tickets that count.
pub(crate) fn late(
    v: &View,
    p: &Project,
    all: &[Ticket],
    forecast: Option<&Forecast>,
) -> Result<Option<Lateness>, Fault> {
    let left = all.iter().any(|t| counts(t) && !t.category.is_closed());
    if !left && forecast.is_none_or(|f| f.once.is_none()) {
        return Ok(None);
    }
    lateness(p.target.as_ref(), forecast.map(|f| &f.early), forecast.map(|f| &f.late), v.now())
}
/// `all` are its tickets that the reader can see.
pub(crate) fn slip(v: &View, p: &Project, all: &[Ticket], forecast: Option<&Forecast>) -> Result<Slip, Fault> {
    if p.state.over() {
        return Ok(Slip { moved: moves(v, &p.scope())?, ..Slip::default() });
    }
    let late = late(v, p, all, forecast)?;
    Ok(Slip { late, grown: grown(v, p, all)?, waited: waited(v, all)?, moved: moves(v, &p.scope())? })
}

/// A ticket that was in a project and was taken out of it, and is not done elsewhere.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct TicketLeftOut {
    pub ticket: Brief,
    pub at: u64,
    /// Whoever took it out.
    pub member: String,
}
/// Those that are open and in no other project, the latest first.
pub(crate) fn left_out(v: &View, p: &Project) -> Result<Vec<TicketLeftOut>, Fault> {
    let mut last = BTreeMap::new();
    for x in v.by::<Planned>("project", &(&p.id,), None, usize::MAX)?.items {
        last.insert(x.ticket.clone(), x);
    }
    let mut all = Vec::new();
    for x in last.into_values().filter(|x| x.from.project.as_ref() == Some(&p.id) && x.to.project.is_none()) {
        if let Some(t) = v.get::<Ticket>(&x.ticket)?.filter(|t| t.project.is_none() && !t.category.is_closed()) {
            all.push(TicketLeftOut { ticket: t.brief(v.now()), at: x.at, member: x.by });
        }
    }
    all.sort_by_key(|l| std::cmp::Reverse(l.at));
    all.truncate(SHOWN);
    Ok(all)
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SomeOf {
    pub project: String,
    /// Open tickets of the project, 500 at most.
    pub tickets: Vec<String>,
}
/// A ticket that cannot be left out alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StillNeeded {
    pub ticket: String,
    /// The ticket that stays in the project and waits on it.
    pub waits: String,
}
/// How a project would go on without some of its tickets.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Without {
    /// How many open tickets stay.
    pub left: u32,
    /// Absent where too little has been finished to say.
    pub forecast: Option<Forecast>,
    /// Absent if it would likely be in time.
    pub late: Option<Lateness>,
    /// Those that others wait on, which stay. Leave out both or neither.
    pub needed: Vec<StillNeeded>,
}
fn load(v: &View, i: &SomeOf) -> Result<Project, Fault> {
    if i.tickets.len() > 500 {
        return Err(Fault::invalid("Name at most 500 tickets at once."));
    }
    v.get::<Project>(&i.project)?.ok_or_else(|| Fault::not_found("such project"))
}
fn needed(v: &View, open: &[Ticket], out: &BTreeSet<&String>) -> Result<Vec<StillNeeded>, Fault> {
    let mut all = Vec::new();
    for t in open.iter().filter(|t| !out.contains(&t.id)) {
        for on in links::unfinished(v, &t.id)?.into_iter().filter(|on| out.contains(on)) {
            all.push(StillNeeded { ticket: on, waits: t.id.clone() });
        }
    }
    Ok(all)
}
operation!(TryWithout: SomeOf => Without, "projects.without", "Project without some tickets", "When a project would likely be done if you left these tickets out of it, before you decide. Changes nothing.");
impl Query for TryWithout {
    fn run(v: &View, i: SomeOf) -> Result<Without, Fault> {
        let p = load(v, &i)?;
        let out: BTreeSet<&String> = i.tickets.iter().collect();
        let all = v.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items;
        let open: Vec<Ticket> = all.iter().filter(|t| counts(t) && !t.category.is_closed()).cloned().collect();
        let needed = needed(v, &open, &out)?;
        let stays: Vec<Ticket> = all.into_iter().filter(|t| t.category.is_closed() || !out.contains(&t.id)).collect();
        let forecast = projects::outlook(v, &p, &stays, &mut BTreeSet::from([p.id.clone()]))?.0;
        let left = stays.iter().filter(|t| counts(t) && !t.category.is_closed()).count();
        Ok(Without {
            left: u32::try_from(left).unwrap_or(u32::MAX),
            late: slip(v, &p, &stays, forecast.as_ref())?.late,
            forecast,
            needed,
        })
    }
}

operation!(LeaveOut: SomeOf => Changed, "projects.leave_out", "Leave out of project", "Takes tickets that nobody works on out of a project and puts them in the backlog, so that nobody begins them and the project ends sooner. The project keeps a list of them, and they can be taken back.");
impl Command for LeaveOut {
    fn run(tx: &mut Tx, i: SomeOf) -> Result<Changed, Fault> {
        let p = load(tx, &i)?;
        tx.require(&p.scope(), Level::Write)?;
        let out: BTreeSet<&String> = i.tickets.iter().collect();
        let all = tx.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items;
        let open: Vec<Ticket> = all.into_iter().filter(|t| counts(t) && !t.category.is_closed()).collect();
        if let Some(n) = needed(tx, &open, &out)?.first() {
            return Err(Fault::conflict(format!(
                "{} stays in the project and waits on {}. Leave out both or neither.",
                n.waits, n.ticket
            )));
        }
        for id in &out {
            let t = mine(tx, id)?;
            if t.project.as_ref() != Some(&p.id) || t.category.is_closed() {
                return Err(Fault::conflict(format!("{id} is not an open ticket of {}. Look at it again.", p.name)));
            }
            if t.category.is_held() || t.hold.is_some() {
                return Err(Fault::conflict(format!(
                    "Someone works on {id}, so it stays. To stop that work, change the direction of the project."
                )));
            }
            let clear = vec!["project".to_owned()];
            let mut t = ops::update(tx, UpdateIn { ticket: t.id, title: None, set: Fields::default(), clear })?;
            if t.category == Category::NotStarted {
                life::enter(tx, &mut t, Category::Backlog, Cause::Planned, None)?;
            }
        }
        Ok(Changed {})
    }
}
operation!(TakeBack: SomeOf => Changed, "projects.take_back", "Take back into project", "Puts tickets that were left out back into the project, ready to be taken.");
impl Command for TakeBack {
    fn run(tx: &mut Tx, i: SomeOf) -> Result<Changed, Fault> {
        let p = load(tx, &i)?;
        tx.require(&p.scope(), Level::Write)?;
        for id in &i.tickets {
            let t = mine(tx, id)?;
            if t.project.is_some() || t.category.is_closed() {
                return Err(Fault::conflict(format!("{id} is in a project already, or closed. Look at it again.")));
            }
            let set = Fields { project: Some(p.id.clone()), ..Fields::default() };
            let mut t = ops::update(tx, UpdateIn { ticket: t.id, title: None, set, clear: vec![] })?;
            if t.category == Category::Backlog {
                life::enter(tx, &mut t, Category::NotStarted, Cause::Planned, None)?;
            }
        }
        Ok(Changed {})
    }
}
