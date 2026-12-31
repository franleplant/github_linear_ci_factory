//! Agents that do nothing, and why (FAC-21). Someone who answers for many sees in one look which of
//! them could work, what keeps the rest from it, and what to do about that.
//!
//! What an agent does is spread over the areas, so `crates/app` says who has nothing open ([`Idle`]).
//! Here is worked out what they could take: which team they are in, and how its tickets stand.

use crate::keeps_on::{self, KeptOnTeam};
use crate::life::Pauses;
use crate::links::{self, On};
use crate::model::*;
use crate::{operation, work};
use kernel::access::{Grant, TeamMember};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The agents that whoever asks can see, by name, except those that can do nothing now. `crates/app` fills it in.
pub struct Idle(pub fn(&View) -> Result<AgentsNow, Fault>);
pub struct AgentsNow {
    /// Nothing is left for them to do. Work that only waits for someone to look at it does not count.
    pub idle: Vec<Member>,
    pub busy: Vec<Member>,
}

/// How many tickets of each kind are counted in a team.
const MOST: usize = 200;
/// How many ready tickets are listed for a team.
const READY: usize = 100;
/// For how many tickets that wait it is worked out what is at the bottom of it.
const LOOKED_AT: usize = 50;
/// How many of those are shown.
const ROOTS: usize = 2;

/// Why the agents of a team have nothing to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FreeWhy {
    /// They have something to do: tickets are ready, and nobody took them.
    Ready,
    /// The tickets that are left wait on something unfinished.
    Waits,
    /// Work of agents is paused there.
    Paused,
    /// The tickets that are left are put off.
    PutOff,
    /// The tickets that are left are in the backlog or in triage, so nobody planned them.
    NotPlanned,
    /// Others have all that is left.
    Taken,
    /// The team has no open tickets.
    Nothing,
}
/// What has to be done first, so that tickets of a team can begin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FreeRoot {
    /// Such as `ticket:k3f9` or `decision:x7k2`.
    pub about: String,
    pub title: String,
    /// Who has it, if it is a ticket.
    pub with: Option<String>,
    /// The team, if it is a ticket.
    pub team: Option<String>,
    /// It is a ticket that can be started now, and nobody has it.
    pub ready: bool,
}
/// The agents of a team without work, and how its tickets stand. Each agent is in one team here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FreeTeam {
    pub team: String,
    /// By name.
    pub agents: Vec<String>,
    pub why: FreeWhy,
    /// Tickets that any of them could start now, as many as there are agents. What agents of another
    /// team wait for comes first, then the most urgent.
    pub ready: Vec<Brief>,
    /// How many tickets are ready in all, counted up to 100.
    pub ready_count: usize,
    /// How many of those an agent stopped at, and nobody went on with them since.
    #[serde(default)]
    pub stopped_at: usize,
    /// Open tickets that wait on something unfinished. This and the next ones are counted up to 200.
    pub waiting: usize,
    /// What is at the bottom of that, as far as you can see it. At most two, with what holds up most first.
    pub first: Vec<FreeRoot>,
    pub paused: usize,
    pub put_off: usize,
    /// The first day that one of those can begin.
    pub until: Option<u64>,
    pub not_planned: usize,
    /// Tickets that someone works on, or that are assigned.
    pub taken: usize,
    /// You can give out its tickets.
    pub can_give: bool,
}
/// Agents of a team that are at work, while more of its tickets are ready.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MoreReady {
    pub team: String,
    pub agents: Vec<String>,
    pub ready_count: usize,
    pub can_give: bool,
}
/// A ticket that an agent was given, and that it did not begin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NotBegun {
    pub agent: String,
    pub ticket: Brief,
}
#[derive(Default, Serialize, Deserialize, JsonSchema)]
pub struct FreeAgentsIn {
    /// Only this agent.
    #[serde(default)]
    pub agent: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FreeAgents {
    /// How many agents have nothing left to do that you can see. Paused ones are left out.
    pub agents: usize,
    /// Teams whose agents have something to do come first.
    pub teams: Vec<FreeTeam>,
    /// Agents that have a ticket already and did not begin. One ticket for each.
    pub not_begun: Vec<NotBegun>,
    /// Agents that can change tickets in no team that you can see.
    pub no_team: Vec<String>,
    /// Agents at work whose team has more tickets that are ready, and that do not take the next one by themselves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub at_work: Vec<MoreReady>,
    /// Agents that take the next ticket by themselves until a time, or did until a day ago.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep_on: Vec<KeptOnTeam>,
}
operation!(Free: FreeAgentsIn => FreeAgents, "tickets.free_agents", "Agents without work", "Agents that have nothing left to do, or whose work only waits for someone to look at it, by team, and why: tickets are ready and nobody took them, the rest waits on something, nothing is planned, or nothing is left. It lists what they could start now, and what has to be done first. Give them tickets with `tickets.give_out`, or let them go on by themselves until a time with `tickets.keep_on`.");
impl Query for Free {
    fn run(v: &View, i: FreeAgentsIn) -> Result<FreeAgents, Fault> {
        let AgentsNow { mut idle, mut busy } = (v.service::<Idle>()?.0)(v)?;
        idle.retain(|m| i.agent.as_ref().is_none_or(|a| *a == m.id));
        busy.retain(|_| i.agent.is_none());
        let mut out = FreeAgents {
            agents: idle.len(),
            teams: vec![],
            not_begun: vec![],
            no_team: vec![],
            at_work: vec![],
            keep_on: keeps_on::shown(v, i.agent.as_ref())?,
        };
        if idle.is_empty() && busy.is_empty() {
            return Ok(out);
        }
        // Only teams that they can see.
        let teams: BTreeSet<String> = v
            .list_from::<Place>(&"team:", usize::MAX)?
            .items
            .into_iter()
            .filter_map(|p| p.scope.0.strip_prefix("team:").map(str::to_owned))
            .collect();
        let mut stand: BTreeMap<String, FreeTeam> = BTreeMap::new();
        for m in idle {
            if let Some(ticket) = given(v, &m.id)? {
                out.not_begun.push(NotBegun { agent: m.id, ticket });
                continue;
            }
            let mut its = Vec::new();
            for t in theirs(v, &m.id, &teams)? {
                if !stand.contains_key(&t) {
                    stand.insert(t.clone(), how_it_stands(v, &t)?);
                }
                its.push((stand[&t].why, t));
            }
            // Where there is something to do, if there is.
            match its.into_iter().min().and_then(|(_, t)| stand.get_mut(&t)) {
                Some(t) => t.agents.push(m.id),
                None => out.no_team.push(m.id),
            }
        }
        out.at_work = more(v, busy, &teams, &mut stand)?;
        out.teams = stand.into_values().filter(|t| !t.agents.is_empty()).collect();
        // One that keeps others waiting is worth more than its own priority says.
        let holds_up: BTreeSet<String> = out.teams.iter().flat_map(|t| &t.first).map(|f| f.about.clone()).collect();
        for t in &mut out.teams {
            t.ready.sort_by_key(|x| !holds_up.contains(&subject(&x.id)));
            t.ready.truncate(t.agents.len());
        }
        out.teams.sort_by_key(|t| (t.why, std::cmp::Reverse(t.agents.len())));
        Ok(out)
    }
}
/// The agents at work that could go on with another ticket afterwards, by team.
fn more(
    v: &View,
    busy: Vec<Member>,
    teams: &BTreeSet<String>,
    stand: &mut BTreeMap<String, FreeTeam>,
) -> Result<Vec<MoreReady>, Fault> {
    let mut all: BTreeMap<String, MoreReady> = BTreeMap::new();
    for m in busy {
        if keeps_on::of(v, &m.id)?.is_some() {
            continue;
        }
        for t in theirs(v, &m.id, teams)? {
            if !stand.contains_key(&t) {
                stand.insert(t.clone(), how_it_stands(v, &t)?);
            }
            let s = &stand[&t];
            if s.why == FreeWhy::Ready {
                let new =
                    || MoreReady { team: t.clone(), agents: vec![], ready_count: s.ready_count, can_give: s.can_give };
                all.entry(t.clone()).or_insert_with(new).agents.push(m.id);
                break;
            }
        }
    }
    Ok(all.into_values().collect())
}
/// The teams whose tickets an agent takes: those it is in, or else those where it can change tickets.
fn theirs(v: &View, agent: &str, teams: &BTreeSet<String>) -> Result<BTreeSet<String>, Fault> {
    let who = Actor::member(agent, "api");
    let writes = |all: BTreeSet<String>| {
        let mut out = BTreeSet::new();
        for t in all {
            if teams.contains(&t) && v.level_for(&who, &Scope::team(&t))? >= Level::Write {
                out.insert(t);
            }
        }
        Ok::<_, Fault>(out)
    };
    let is_in = v.by::<TeamMember>("member", &(agent,), None, usize::MAX)?.items.into_iter().map(|t| t.team).collect();
    let own = writes(is_in)?;
    if !own.is_empty() {
        return Ok(own);
    }
    // Only whoever manages the organization writes in teams that neither it nor a team of its was given.
    // To ask about every team for hundreds of agents takes long.
    if v.level_for(&who, &Scope::org())? >= Level::Manage {
        return writes(teams.clone());
    }
    let given = v.as_system("each is asked about above, and only teams that whoever asks can see count", |v| {
        let mut all = BTreeSet::new();
        for s in v.teams_of(agent)?.iter().map(|t| ("team", t.as_str())).chain([("member", agent)]) {
            let its = v.by::<Grant>("subject", &s, None, usize::MAX)?.items;
            all.extend(its.into_iter().filter_map(|g| g.scope.0.strip_prefix("team:").map(str::to_owned)));
        }
        Ok(all)
    })?;
    writes(given)
}
/// The first ticket that is planned and assigned to them.
fn given(v: &View, agent: &str) -> Result<Option<Brief>, Fault> {
    let now = v.now();
    let its = v.by::<Ticket>("assignee", &(agent, false), None, MOST)?.items.into_iter().map(|t| t.at(now));
    let planned = its.filter(|t| t.hold.is_none() && t.category == Category::NotStarted);
    // What they could begin with says more than what waits.
    let first = planned.min_by_key(|t| (!t.is_ready(now), t.priority, t.created()));
    Ok(first.map(|t| t.brief(now)))
}
/// It was given a ticket that it can begin with, and has not begun yet.
pub fn has_one(v: &View, agent: &str) -> Result<bool, Fault> {
    let its = v.by::<Ticket>("assignee", &(agent, false), None, MOST)?.items;
    for t in its.into_iter().map(|t| t.at(v.now())).filter(|t| t.hold.is_none() && t.is_ready(v.now())) {
        if !crate::given::of(v, &t.id)?.is_some_and(|g| g.still_waits(&t)) {
            return Ok(true);
        }
    }
    Ok(false)
}
fn how_it_stands(v: &View, team: &str) -> Result<FreeTeam, Fault> {
    let now = v.now();
    let pauses = v.service::<Pauses>().map(|p| p.0).ok();
    let (ready, _) = work::ready(v, team, READY, &|t| t.assignee.is_none())?;
    let all = ready.len();
    let mut free = Vec::new();
    let mut stopped_at = 0;
    for t in ready {
        if pauses.map(|p| p(v, &t)).transpose()?.flatten().is_none() {
            stopped_at += usize::from(crate::given::of(v, &t.id)?.is_some_and(|g| g.still_waits(&t)));
            free.push(t.brief(now));
        }
    }
    let mut s = FreeTeam {
        team: team.to_owned(),
        agents: vec![],
        why: FreeWhy::Nothing,
        waiting: 0,
        first: vec![],
        paused: all - free.len(),
        put_off: 0,
        until: None,
        not_planned: 0,
        taken: 0,
        can_give: v.level(&Scope::team(team))? >= Level::Write,
        ready_count: free.len(),
        stopped_at,
        ready: free,
    };
    let of = |c: Category| v.by::<Ticket>(BY_CATEGORY, &(team, c.name()), None, MOST).map(|p| p.items);
    let mut waiting = Vec::new();
    for t in of(Category::NotStarted)? {
        if t.waiting {
            waiting.push(t.id);
        } else if t.assignee.is_some() {
            s.taken += 1;
        } else if t.later > now {
            s.put_off += 1;
            s.until = Some(s.until.map_or(t.later, |u| u.min(t.later)));
        }
    }
    s.waiting = waiting.len();
    s.not_planned = of(Category::Backlog)?.len() + of(Category::Triage)?.len();
    s.taken += of(Category::InProgress)?.len() + of(Category::InReview)?.len();
    s.why = match () {
        () if !s.ready.is_empty() => FreeWhy::Ready,
        () if s.waiting > 0 => FreeWhy::Waits,
        () if s.paused > 0 => FreeWhy::Paused,
        () if s.put_off > 0 => FreeWhy::PutOff,
        () if s.not_planned > 0 => FreeWhy::NotPlanned,
        () if s.taken > 0 => FreeWhy::Taken,
        () => FreeWhy::Nothing,
    };
    if s.why == FreeWhy::Waits {
        s.first = roots(v, &waiting)?;
    }
    Ok(s)
}
/// What is at the bottom of what these wait on, with what holds up most of them first.
fn roots(v: &View, waiting: &[String]) -> Result<Vec<FreeRoot>, Fault> {
    let now = v.now();
    let held_up = v.as_system("each is read again below as whoever asks", |v| {
        let mut all: BTreeMap<On, usize> = BTreeMap::new();
        for t in waiting.iter().take(LOOKED_AT) {
            for (on, _) in links::roots(v, t)? {
                *all.entry(on).or_default() += 1;
            }
        }
        Ok(all)
    })?;
    let mut held_up: Vec<(On, usize)> = held_up.into_iter().collect();
    held_up.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let mut seen = Vec::new();
    for (on, _) in held_up {
        if seen.len() == ROOTS {
            break;
        }
        if let On::Ticket(id) = &on {
            let Some(t) = v.get::<Ticket>(id)?.map(|t| t.at(now)) else { continue };
            seen.push(FreeRoot {
                about: t.subject(),
                ready: t.is_ready(now) && t.assignee.is_none(),
                with: t.hold.map(|h| h.holder).or(t.assignee),
                team: Some(t.team),
                title: t.title,
            });
            continue;
        }
        let (found, _) = links::show(v, "", [(on, String::new())])?;
        seen.extend(found.into_iter().map(|x| {
            let kind = if x.kind == "pull_request" { "pull" } else { x.kind.as_str() };
            FreeRoot { about: format!("{kind}:{}", x.id), title: x.title, with: None, team: None, ready: false }
        }));
    }
    Ok(seen)
}
