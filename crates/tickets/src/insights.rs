//! What a team's past weeks say (PLAN-14). Every number carries the tickets it counts, so that it
//! can be opened and checked, and nothing is counted that the reader cannot see.

use crate::dates::DAY;
use crate::model::*;
use crate::operation;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const WEEK: u64 = 7 * DAY;

/// A ticket came into a project or cycle, left it, or was estimated anew. Kept for reports.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Planned {
    pub ticket: String,
    pub team: String,
    pub seq: u64,
    pub at: u64,
    pub by: String,
    pub from: Plan,
    pub to: Plan,
}
/// Where a ticket was planned, and how much it counted for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Plan {
    pub project: Option<String>,
    pub cycle: Option<String>,
    pub work: u64,
}
impl Plan {
    fn of(t: &Ticket) -> Self {
        Plan { project: t.project.clone(), cycle: t.cycle.clone(), work: u64::from(t.estimate.unwrap_or(1)).max(1) }
    }
}
impl Record for Planned {
    const TABLE: &'static str = "ticket_planned";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.ticket.clone(), self.seq)
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let of = |a: &Option<String>, b: &Option<String>| -> BTreeSet<String> { a.iter().chain(b).cloned().collect() };
        let projects = of(&self.from.project, &self.to.project).into_iter().map(|p| index("project", (p, self.at)));
        let cycles = of(&self.from.cycle, &self.to.cycle).into_iter().map(|c| index("cycle", (c, self.at)));
        projects.chain(cycles).collect()
    }
}
/// Notes where a ticket is planned, if that changed. `None` before it was created.
pub fn planned(tx: &mut Tx, old: Option<&Ticket>, t: &Ticket) -> Result<(), Fault> {
    let (mut from, to) = (old.map(Plan::of).unwrap_or_default(), Plan::of(t));
    if from == to || [&from.project, &from.cycle, &to.project, &to.cycle].iter().all(|x| x.is_none()) {
        return Ok(());
    }
    let key = (t.id.clone(), tx.seq());
    // Two changes in one commit are one.
    if let Some(p) = tx.get::<Planned>(&key)? {
        from = p.from;
    }
    let by = tx.actor().member.clone();
    tx.put(&Planned { ticket: key.0, team: t.team.clone(), seq: key.1, at: tx.now(), by, from, to })
}

/// A number and the tickets behind it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Figure {
    pub value: u64,
    pub tickets: Vec<String>,
}
impl Figure {
    fn add(&mut self, t: &str, value: u64) {
        self.value += value;
        if self.tickets.last().is_none_or(|l| l != t) && !self.tickets.iter().any(|x| x == t) {
            self.tickets.push(t.into());
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Week {
    /// When it began, in milliseconds since 1970. The last one ends now.
    pub from: u64,
    pub created: Figure,
    pub finished: Figure,
    /// The work that was finished, in estimates. A ticket without one counts as 1.
    pub work: Figure,
    pub by_people: Figure,
    pub by_agents: Figure,
    pub reopened: Figure,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Stay {
    pub category: Category,
    /// Half of the stays were shorter than this many minutes, and half were longer.
    pub usual: u64,
    /// One in ten took longer than this many minutes.
    pub slow: u64,
    /// Those that finished in these weeks, the longest in this state first.
    pub tickets: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Age {
    /// Open for at least this many days, and less than the next.
    pub days: u64,
    pub open: Figure,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Insights {
    /// The oldest first.
    pub weeks: Vec<Week>,
    pub stays: Vec<Stay>,
    pub ages: Vec<Age>,
    /// What came into the plan and what left it. Only for a project or cycle.
    pub scope: Option<ScopeChange>,
}
/// How the plan changed after it began.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct ScopeChange {
    /// From when on it counts: the first day of the cycle. For a project, once a day has passed since
    /// its first ticket was there, and since it was to begin.
    pub since: u64,
    /// The work that was there at that time.
    pub before: u64,
    pub added: Figure,
    pub removed: Figure,
    /// How much estimates of tickets in it went up.
    pub grew: Figure,
    /// How much they went down.
    pub shrank: Figure,
    pub now: u64,
}

operation!(Report: ReportIn => Insights, "insights.team", "Insights", "How a team's work went: pace, time in each state, age of open work, work by people and by agents, reopened work, and how a plan changed. Every number comes with the tickets it counts.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReportIn {
    pub team: String,
    /// 1 to 52. 12 if left out.
    #[serde(default)]
    pub weeks: Option<u32>,
    /// Only tickets that are in this project now, and how its plan changed.
    #[serde(default)]
    pub project: Option<String>,
    /// The same for a cycle.
    #[serde(default)]
    pub cycle: Option<String>,
}
impl Query for Report {
    fn run(v: &View, i: ReportIn) -> Result<Insights, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        let n = i.weeks.unwrap_or(12).clamp(1, 52) as usize;
        let from = v.now().saturating_sub(n as u64 * WEEK);
        let mut weeks: Vec<Week> = (0..n).map(|w| Week { from: from + w as u64 * WEEK, ..Week::default() }).collect();
        let mut agents: BTreeMap<String, bool> = BTreeMap::new();
        let mut tickets: BTreeMap<String, Option<Ticket>> = BTreeMap::new();
        let mut finished: Vec<String> = Vec::new();
        for m in v.by_from::<Moved>("team", &(&i.team,), &(&i.team, from), usize::MAX)?.items {
            if !tickets.contains_key(&m.ticket) {
                let wanted = |t: &Ticket| {
                    t.temporary_until.is_none()
                        && (i.project.is_none() || t.project == i.project)
                        && (i.cycle.is_none() || t.cycle == i.cycle)
                };
                tickets.insert(m.ticket.clone(), v.get::<Ticket>(&m.ticket)?.filter(wanted));
            }
            let Some(Some(t)) = tickets.get(&m.ticket) else { continue };
            let at = usize::try_from((m.at - from) / WEEK).unwrap_or(usize::MAX);
            let Some(week) = weeks.get_mut(at.min(n - 1)) else { continue };
            let was_closed = m.from.is_some_and(Category::is_closed);
            if m.from.is_none() {
                week.created.add(&t.id, 1);
            }
            if m.to == Category::Done && !was_closed {
                week.finished.add(&t.id, 1);
                week.work.add(&t.id, u64::from(t.estimate.unwrap_or(1)).max(1));
                // Whoever did the work: the assignee, who stays when the ticket closes.
                let who = t.assignee.clone().unwrap_or(m.by);
                if !agents.contains_key(&who) {
                    agents.insert(who.clone(), v.get::<Member>(&who)?.is_some_and(|m| m.is_agent()));
                }
                let by = if agents.get(&who) == Some(&true) { &mut week.by_agents } else { &mut week.by_people };
                by.add(&t.id, 1);
                finished.push(t.id.clone());
            }
            if was_closed && !m.to.is_closed() {
                week.reopened.add(&t.id, 1);
            }
        }
        finished.sort();
        finished.dedup();
        Ok(Insights { weeks, stays: stays(v, &finished)?, ages: ages(v, &i)?, scope: scope(v, &i)? })
    }
}

/// How long finished tickets were in each state on their way.
fn stays(v: &View, finished: &[String]) -> Result<Vec<Stay>, Fault> {
    let mut by: BTreeMap<rules::tickets::Category, Vec<(u64, String)>> = BTreeMap::new();
    for id in finished {
        let moves = v.list::<Moved>(&(id,), None, usize::MAX)?.items;
        let mut spent: BTreeMap<rules::tickets::Category, u64> = BTreeMap::new();
        for w in moves.windows(2) {
            if !w[0].to.is_closed() {
                *spent.entry(w[0].to.rule()).or_default() += w[1].at.saturating_sub(w[0].at);
            }
        }
        for (c, ms) in spent {
            by.entry(c).or_default().push((ms, id.clone()));
        }
    }
    let minutes = |all: &[(u64, String)], tenths: usize| {
        // `all` has the longest first.
        all.get((all.len() * (10 - tenths) / 10).min(all.len().saturating_sub(1))).map_or(0, |x| x.0 / 60_000)
    };
    let mut out = Vec::new();
    for (c, mut all) in by {
        all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let (usual, slow) = (minutes(&all, 5), minutes(&all, 9));
        out.push(Stay { category: c.into(), usual, slow, tickets: all.into_iter().map(|x| x.1).collect() });
    }
    Ok(out)
}
fn ages(v: &View, i: &ReportIn) -> Result<Vec<Age>, Fault> {
    let mut ages: Vec<Age> = [0, 7, 28, 90].map(|days| Age { days, open: Figure::default() }).into();
    let mut open = v.by::<Ticket>("listed", &(&i.team, false), None, usize::MAX)?.items;
    open.sort_by_key(|t| t.created_seq);
    for t in open {
        let days = v.now().saturating_sub(t.created_at) / DAY;
        let fits = t.temporary_until.is_none()
            && (i.project.is_none() || t.project == i.project)
            && (i.cycle.is_none() || t.cycle == i.cycle);
        if let Some(a) = ages.iter_mut().rev().find(|a| fits && days >= a.days) {
            a.open.add(&t.id, 1);
        }
    }
    Ok(ages)
}
fn scope(v: &View, i: &ReportIn) -> Result<Option<ScopeChange>, Fault> {
    let (name, id, start) = match (&i.project, &i.cycle) {
        (Some(p), _) => {
            let p = v.get::<crate::projects::Project>(p)?.ok_or_else(|| Fault::not_found("such project"))?;
            ("project", p.id, p.start)
        }
        (None, Some(c)) => {
            let c = v.get::<crate::cycles::Cycle>(c)?.ok_or_else(|| Fault::not_found("such cycle"))?;
            ("cycle", c.id, Some(c.start))
        }
        (None, None) => return Ok(None),
    };
    let all = v.by::<Planned>(name, &(&id,), None, usize::MAX)?.items;
    let since = match start {
        Some(day) if name == "cycle" => crate::dates::start(crate::dates::parse(&day)?),
        // Everything planned on the first day is what it began with.
        start => crate::slip::began(start.as_ref(), &all)?.unwrap_or(v.now()),
    };
    let mut s = ScopeChange { since, ..ScopeChange::default() };
    let work = |p: &Plan| {
        let there = if name == "project" { &p.project } else { &p.cycle };
        (there.as_ref() == Some(&id)).then_some(p.work)
    };
    let mut total: u64 = 0;
    for p in &all {
        let (was, is) = (work(&p.from), work(&p.to));
        total = (total + is.unwrap_or(0)).saturating_sub(was.unwrap_or(0));
        if p.at < since {
            s.before = total;
            continue;
        }
        match (was, is) {
            (None, Some(w)) => s.added.add(&p.ticket, w),
            (Some(w), None) => s.removed.add(&p.ticket, w),
            (Some(a), Some(b)) if b > a => s.grew.add(&p.ticket, b - a),
            (Some(a), Some(b)) if a > b => s.shrank.add(&p.ticket, a - b),
            _ => {}
        }
    }
    s.now = total;
    Ok(Some(s))
}

operation!(Behind: BehindIn => Vec<Brief>, "tickets.some", "These tickets", "Tickets by their identifiers, in the order given. Those you cannot see are left out.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BehindIn {
    /// 500 at most.
    pub tickets: Vec<String>,
}
impl Query for Behind {
    fn run(v: &View, i: BehindIn) -> Result<Vec<Brief>, Fault> {
        crate::ops::briefs(v, i.tickets.into_iter().take(500).collect())
    }
}
