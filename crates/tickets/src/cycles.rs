//! Repeating cycles, and what happens to work that is not finished when one ends (PLAN-5).
//!
//! Days begin and end at midnight UTC.

use crate::flow::{CyclePlan, Flow, WhichTeam};
use crate::model::*;
use crate::{dates, operation, ops};
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// How a cycle ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Ended {
    pub finished: u32,
    /// Tickets that went on to the next cycle.
    pub rolled_over: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Cycle {
    /// Such as `core-12`.
    pub id: String,
    pub team: String,
    pub number: u32,
    /// The first day, `YYYY-MM-DD`.
    pub start: String,
    /// The last day.
    pub end: String,
    /// How much fits, in estimates, or in tickets where they have none.
    pub capacity: Option<u32>,
    pub ended: Option<Ended>,
}
impl Record for Cycle {
    const TABLE: &'static str = "ticket_cycle";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // The latest first.
        vec![index("team", (&self.team, u64::from(u32::MAX - self.number)))]
    }
}
crate::events! {
    CycleStarted "cycle.started" "A cycle of a team began." { cycle: String }
    CycleEnded "cycle.ended" "A cycle of a team ended, and its unfinished tickets went on to the next." { cycle: String, rolled_over: u32 }
    CyclesPlanned "cycle.planned" "The coming cycles of a team were laid out, or changed." { team: String }
}

/// How many cycles after the current one there always are, so that work can be put in them.
const AHEAD: usize = 3;

/// The latest first.
pub(crate) fn all(v: &View, team: &str, most: usize) -> Result<Vec<Cycle>, Fault> {
    Ok(v.by::<Cycle>("team", &(team,), None, most)?.items)
}
/// The cycle a team is in now.
pub fn current(v: &View, flow: &Flow) -> Result<Option<String>, Fault> {
    let today = dates::text(dates::of(v.now()));
    let recent = all(v, &flow.team, AHEAD + 2)?;
    Ok(recent.into_iter().find(|c| c.ended.is_none() && c.start <= today && today <= c.end).map(|c| c.id))
}
/// A cycle that work can be put in.
pub fn check(v: &View, team: &str, id: &str) -> Result<(), Fault> {
    match v.get::<Cycle>(&id.to_owned())? {
        Some(c) if c.team != team => Err(Fault::invalid("This cycle belongs to another team.")),
        Some(c) if c.ended.is_some() => {
            Err(Fault::conflict("This cycle is over. Choose the current one or one that comes after it."))
        }
        Some(_) => Ok(()),
        None => Err(Fault::not_found("such cycle")),
    }
}

/// Lays out the cycles to come after a team changed its plan or a cycle began. One that has begun
/// keeps its days.
pub fn lay_out(tx: &mut Tx, flow: &Flow) -> Result<(), Fault> {
    let today = dates::of(tx.now());
    let mut known = all(tx, &flow.team, usize::MAX)?;
    known.reverse();
    let begun = |c: &Cycle| c.ended.is_some() || c.start <= dates::text(today);
    let (kept, mut later): (Vec<Cycle>, Vec<Cycle>) = known.into_iter().partition(begun);
    let Some(plan) = &flow.cycles else {
        for c in later {
            leave(tx, &c, None)?;
            tx.remove(&c)?;
        }
        return next_bell(tx, &flow.team);
    };
    let length = i64::from(plan.weeks) * 7;
    let mut start = match kept.last() {
        Some(last) => (dates::parse(&last.end)? + 1).max(first_after(plan, dates::parse(&last.end)?)?),
        // The first cycle is the one that today is in.
        None => first_after(plan, today - length)?,
    };
    let mut number = kept.last().map_or(0, |c| c.number);
    let wanted = AHEAD + usize::from(kept.last().is_none_or(|c| c.ended.is_some()));
    for _ in 0..wanted {
        number += 1;
        let c = Cycle {
            id: format!("{}-{number}", flow.team),
            team: flow.team.clone(),
            number,
            start: dates::text(start),
            end: dates::text(start + length - 1),
            capacity: plan.capacity,
            ended: None,
        };
        tx.put(&c)?;
        later.retain(|l| l.id != c.id);
        start += length;
    }
    // Fewer are needed than there were. Work in those is in no cycle again.
    for c in later {
        leave(tx, &c, None)?;
        tx.remove(&c)?;
    }
    tx.emit(&flow.scope(), &format!("team:{}", flow.team), &CyclesPlanned { team: flow.team.clone() })?;
    next_bell(tx, &flow.team)
}
/// The first day after `day` on which the plan begins a cycle.
fn first_after(plan: &CyclePlan, day: i64) -> Result<i64, Fault> {
    let (first, length) = (dates::parse(&plan.first_day)?, i64::from(plan.weeks) * 7);
    if first > day {
        return Ok(first);
    }
    Ok(first + ((day - first) / length + 1) * length)
}
/// Rings when the current cycle is over.
pub(crate) fn next_bell(tx: &mut Tx, team: &str) -> Result<(), Fault> {
    let open = all(tx, team, usize::MAX)?.into_iter().rev().find(|c| c.ended.is_none());
    if let Some(c) = open {
        let due = dates::start(dates::parse(&c.end)? + 1);
        tx.at("tickets.cycle", &Scope::team(team), json!({ "team": team }), due)?;
    }
    Ok(())
}
/// Takes the open tickets of a cycle out of it, into `next` if there is one. Returns how many.
fn leave(tx: &mut Tx, c: &Cycle, next: Option<&Cycle>) -> Result<u32, Fault> {
    let open = tx.by::<Ticket>("cycle", &(&c.id, false), None, usize::MAX)?.items;
    let n = u32::try_from(open.len()).unwrap_or(u32::MAX);
    for t in open {
        ops::edit(tx, t, |t| {
            t.cycle = next.map(|n| n.id.clone());
            t.rolled_over += u32::from(c.ended.is_some() || next.is_some());
        })?;
    }
    Ok(n)
}
pub fn ring(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let team = payload["team"].as_str().unwrap_or_default().to_owned();
    let today = dates::text(dates::of(tx.now()));
    let flow = Flow::of(tx, &team)?;
    let mut open = all(tx, &team, usize::MAX)?;
    open.retain(|c| c.ended.is_none());
    open.reverse();
    // Every change of the plan sets a bell of its own. One that comes too early, or after another
    // did the work, has nothing to do.
    if open.first().is_none_or(|c| c.end >= today) {
        return Ok(());
    }
    // More than one can be over, if nobody was there to ring for a while.
    while open.first().is_some_and(|c| c.end < today) {
        let mut c = open.remove(0);
        let finished = tx.by::<Ticket>("cycle", &(&c.id, true), None, usize::MAX)?.items;
        let finished = finished.iter().filter(|t| t.category == Category::Done).count();
        c.ended = Some(Ended { finished: u32::try_from(finished).unwrap_or(u32::MAX), rolled_over: 0 });
        if open.is_empty() && flow.cycles.is_some() {
            tx.put(&c)?;
            lay_out(tx, &flow)?;
            open = all(tx, &team, AHEAD + 1)?;
            open.retain(|c| c.ended.is_none());
            open.reverse();
        }
        let rolled_over = leave(tx, &c, open.first())?;
        c.ended = c.ended.map(|e| Ended { rolled_over, ..e });
        tx.put(&c)?;
        let subject = format!("cycle:{}", c.id);
        tx.emit(&c.scope(), &subject, &CycleEnded { cycle: c.id.clone(), rolled_over })?;
        if let Some(next) = open.first().filter(|n| n.start <= today) {
            tx.emit(&c.scope(), &format!("cycle:{}", next.id), &CycleStarted { cycle: next.id.clone() })?;
        }
    }
    if flow.cycles.is_some() { lay_out(tx, &flow) } else { next_bell(tx, &team) }
}

/// A cycle and how it stands.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CycleStanding {
    #[serde(flatten)]
    pub cycle: Cycle,
    pub is_current: bool,
    /// Tickets in it, without cancelled ones and duplicates.
    pub tickets: u32,
    pub finished: u32,
    /// The work in it, in estimates, where a ticket without one counts as 1.
    pub planned: u64,
    pub finished_work: u64,
}
fn standing(v: &View, c: Cycle, today: &str) -> Result<CycleStanding, Fault> {
    let mut s = CycleStanding {
        is_current: c.ended.is_none() && *c.start <= *today && *today <= *c.end,
        cycle: c,
        tickets: 0,
        finished: 0,
        planned: 0,
        finished_work: 0,
    };
    for t in v.by::<Ticket>("cycle", &(&s.cycle.id,), None, usize::MAX)?.items {
        if matches!(t.category, Category::Cancelled | Category::Duplicate) {
            continue;
        }
        let work = u64::from(t.estimate.unwrap_or(1));
        s.tickets += 1;
        s.planned += work;
        if t.category == Category::Done {
            s.finished += 1;
            s.finished_work += work;
        }
    }
    Ok(s)
}
operation!(List: WhichTeam => Vec<CycleStanding>, "cycles.list", "Cycles", "The cycles of a team, latest first: the ones to come, the current one, and those before it, with how much is planned and finished in each.");
impl Query for List {
    fn run(v: &View, i: WhichTeam) -> Result<Vec<CycleStanding>, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        let today = dates::text(dates::of(v.now()));
        all(v, &i.team, 30)?.into_iter().map(|c| standing(v, c, &today)).collect()
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichCycle {
    pub cycle: String,
}
operation!(Get: WhichCycle => CycleStanding, "cycles.get", "Cycle", "One cycle of a team, and how much is planned and finished in it. Use tickets.list with the cycle in the filter for its tickets.");
impl Query for Get {
    fn run(v: &View, i: WhichCycle) -> Result<CycleStanding, Fault> {
        let c = v.get::<Cycle>(&i.cycle)?.ok_or_else(|| Fault::not_found("such cycle"))?;
        standing(v, c, &dates::text(dates::of(v.now())))
    }
}
