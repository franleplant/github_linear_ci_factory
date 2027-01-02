//! Agents that do nothing, and why (FAC-21). Someone who answers for many sees in one look which of
//! them could work, what keeps the rest from it, and what to do about that.
//!
//! What an agent does is spread over the areas, so `crates/app` says who has nothing open ([`Idle`]).
//! Here is worked out what they could take: which team they are in, and how its tickets stand.

use crate::given::{self, ForAgent};
use crate::keeps_on::{self, KeptOnTeam};
use crate::life::Pauses;
use crate::links::{self, On};
use crate::model::*;
use crate::standing::{agent_stopped, last_had, may_be_at_it, stopped_by};
use crate::suits::{self, Able, Lacks};
use crate::{before, operation, overlap, projects, triage, work};
use kernel::access::{Grant, TeamMember};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The agents that whoever asks can see, by name. `crates/app` fills it in.
pub struct Idle(pub fn(&View) -> Result<AgentsNow, Fault>);
pub struct AgentsNow {
    /// Nothing is left for them to do. Work that only waits for someone to look at it does not count.
    pub idle: Vec<Member>,
    pub busy: Vec<Member>,
    /// They had a ticket until the hold ran out, and were not heard from since.
    pub silent: Vec<Member>,
    /// They can do nothing now, whatever there is.
    pub paused: Vec<Member>,
}

/// How many tickets of each kind are counted in a team.
const MOST: usize = 200;
/// How many ready tickets are listed for a team.
const READY: usize = 100;
/// For how many tickets that wait it is worked out what is at the bottom of it.
const LOOKED_AT: usize = 50;
/// How many tickets are listed that nobody can do.
const SHOWN: usize = 20;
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
    /// Tickets that they can start now and are able to do, as many as there are agents. What agents of another
    /// team wait for comes first, then the most urgent.
    pub ready: Vec<Brief>,
    /// Which of these goes to which agent, so that each gets one that it can do.
    #[serde(default)]
    pub gives: Vec<ForAgent>,
    /// Those of `gives` that an agent stopped at before, or could not begin. Another one gets it where there is one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stopped: Vec<StoppedAt>,
    /// Those of `gives` that a person should look at before an agent begins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub look_first: Vec<LookFirst>,
    /// Tickets that are ready and that no agent of the team can do, with what is missing. At most 20.
    #[serde(default)]
    pub suits_none: Vec<SuitsNone>,
    #[serde(default)]
    pub suits_none_count: usize,
    /// How many tickets are ready in all, counted up to 100.
    pub ready_count: usize,
    /// How many of those an agent stopped at, or had until nothing more was heard, and nobody went on with them since.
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
/// Why a ticket should be looked at before it is given out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LookFirst {
    pub ticket: String,
    /// It has nothing but a title: no description, no criteria, no ticket above it and no answered question. Comments
    /// do not count.
    pub only_title: bool,
    /// Another one that someone has already, or that comes before it in `gives`, has nearly the same title. If both
    /// are given out, the same is done twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<SameAs>,
    /// An agent had it until its hold ran out, less than two hours after it was last heard from. It may still be at
    /// it, and then the same is done twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub had: Option<Had>,
    /// Several agents took it one after the other in the last seven days and left it unfinished, the latest last, and no
    /// person has said anything on it or changed what it asks for since. What stopped them may stop the next one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_by: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SameAs {
    pub ticket: String,
    pub title: String,
    /// Who has it.
    pub with: Option<String>,
}
impl From<Ticket> for SameAs {
    fn from(o: Ticket) -> Self {
        SameAs { ticket: o.id, title: o.title, with: o.hold.map(|h| h.holder).or(o.assignee) }
    }
}
/// A ticket that an agent had, or was given, and that nobody went on with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StoppedAt {
    pub ticket: String,
    pub agent: String,
    /// It was given the ticket and could not begin. What kept it from that may keep the next one from it too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub could_not_begin: bool,
    /// When it was last heard from, if it did not say that it stops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<u64>,
    /// Why, in its words or those of Plumbline, as far as you may know that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}
/// Says why an agent went no further with a ticket. `crates/app` fills it in.
pub struct WhyLeft(pub fn(&View, &Ticket, &str) -> Result<Option<String>, Fault>);
/// A ticket that no agent of its team can do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SuitsNone {
    pub ticket: Brief,
    #[serde(flatten)]
    pub lacks: Lacks,
    /// Agents of the team that could do it, and are paused. Let one go on instead of looking for another.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paused: Vec<String>,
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
    /// Only for the tickets of this project. Then only teams are listed in which one of them is ready, and with them
    /// tickets that an agent was given and stopped at. Agents that could do none of them are left out.
    #[serde(default)]
    pub project: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FreeAgents {
    /// How many agents have nothing left to do that you can see. Paused ones are left out.
    pub agents: usize,
    /// Teams where you can give out tickets come first, and among them those whose agents have something to do.
    pub teams: Vec<FreeTeam>,
    /// Only with `project`: how many of its tickets are ready in all teams where you can give them out, also where no
    /// agent is free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready_count: Option<usize>,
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
operation!(Free: FreeAgentsIn => FreeAgents, "tickets.free_agents", "Agents without work", "Agents that have nothing left to do, or whose work only waits for someone to look at it, by team, and why: tickets are ready and nobody took them, the rest waits on something, nothing is planned, or nothing is left. It lists what they could start now, and what has to be done first. Give them tickets with `tickets.give_out`, after a look at those in `look_first`, or let them go on by themselves until a time with `tickets.keep_on`.");
impl Query for Free {
    fn run(v: &View, i: FreeAgentsIn) -> Result<FreeAgents, Fault> {
        let AgentsNow { mut idle, mut busy, mut silent, paused } = (v.service::<Idle>()?.0)(v)?;
        let project = i.project.as_deref();
        let goal = project.map(|p| projects::load(v, p)).transpose()?;
        idle.retain(|m| i.agent.as_ref().is_none_or(|a| *a == m.id));
        busy.retain(|_| i.agent.is_none() && project.is_none());
        silent.retain(|_| i.agent.is_none());
        let mut out = FreeAgents {
            agents: idle.len(),
            teams: vec![],
            ready_count: None,
            not_begun: vec![],
            no_team: vec![],
            at_work: vec![],
            keep_on: keeps_on::shown(v, i.agent.as_ref())?,
        };
        if let Some(goal) = goal {
            let mut n = 0;
            for team in &goal.teams {
                if v.level(&Scope::team(team))? >= Level::Write {
                    n += how_it_stands(v, team, project)?.ready_count;
                }
            }
            out.ready_count = Some(n);
        }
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
        // All agents that take tickets of a team, also those that do something else now.
        let mut of_team: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for m in idle {
            if let Some(ticket) = given(v, &m.id, project.is_some())? {
                if project.is_none() {
                    out.not_begun.push(NotBegun { agent: m.id, ticket });
                }
                continue;
            }
            let mut its = Vec::new();
            for t in theirs(v, &m.id, &teams)? {
                if !stand.contains_key(&t) {
                    stand.insert(t.clone(), how_it_stands(v, &t, project)?);
                }
                of_team.entry(t.clone()).or_default().push(m.id.clone());
                its.push((stand[&t].why, t));
            }
            // Where there is something to do, if there is.
            match its.into_iter().min().and_then(|(_, t)| stand.get_mut(&t)) {
                Some(t) => t.agents.push(m.id),
                None if project.is_none() => out.no_team.push(m.id),
                None => {}
            }
        }
        // They do not go on by themselves, and still count among those who can do a ticket.
        for m in silent {
            for t in theirs(v, &m.id, &teams)? {
                of_team.entry(t).or_default().push(m.id.clone());
            }
        }
        out.at_work = more(v, busy, &teams, &mut stand, &mut of_team)?;
        out.teams = stand.into_values().filter(|t| !t.agents.is_empty()).collect();
        if project.is_some() {
            out.teams.retain(|t| t.why == FreeWhy::Ready);
            out.agents = out.teams.iter().map(|t| t.agents.len()).sum();
        }
        // One that keeps others waiting is worth more than its own priority says.
        let holds_up: BTreeSet<String> = out.teams.iter().flat_map(|t| &t.first).map(|f| f.about.clone()).collect();
        let mut able = BTreeMap::new();
        for t in &mut out.teams {
            t.ready.sort_by_key(|x| !holds_up.contains(&subject(&x.id)));
            let rest = of_one(v, &paused, &t.team)?;
            hand_out(v, t, of_team.get(&t.team).map_or(&[], Vec::as_slice), &rest, &mut able)?;
        }
        // Whoever reads this can do something about their own teams only.
        out.teams.sort_by_key(|t| (!t.can_give, t.why, std::cmp::Reverse(t.agents.len())));
        Ok(out)
    }
}
/// Says who gets which ticket, and which tickets nobody can do.
fn hand_out(
    v: &View,
    t: &mut FreeTeam,
    all: &[String],
    paused: &[String],
    able: &mut BTreeMap<String, Able>,
) -> Result<(), Fault> {
    let now = v.now();
    let mut tickets = Vec::new();
    for b in &t.ready {
        tickets.extend(v.get::<Ticket>(&b.id)?.map(|x| x.at(now)));
    }
    // Others come first, as long as whoever had one may still be at it.
    let mut had = BTreeMap::new();
    for x in &tickets {
        had.extend(may_be_at_it(v, x)?.map(|h| (x.id.clone(), h)));
    }
    tickets.sort_by_key(|x| had.contains_key(&x.id));
    t.ready.sort_by_key(|b| tickets.iter().position(|x| x.id == b.id));
    for a in all.iter().chain(&t.agents).chain(paused) {
        if !able.contains_key(a) {
            able.insert(a.clone(), suits::able(v, a)?);
        }
    }
    let of = |ids: &[String]| ids.iter().filter_map(|a| able.get(a).map(|x| (a.clone(), x))).collect::<Vec<_>>();
    let everyone: Vec<&Able> = of(all).into_iter().map(|(_, a)| a).collect();
    for (b, x) in t.ready.iter().zip(&tickets) {
        if let Some(lacks) = suits::nobody(v, &everyone, x)? {
            t.suits_none_count += 1;
            if t.suits_none.len() < SHOWN {
                let paused = suits::who_suits(v, &of(paused), x)?;
                t.suits_none.push(SuitsNone { ticket: b.clone(), lacks, paused });
            }
        }
    }
    let (mut left, mut could_not) = (Vec::new(), BTreeSet::new());
    for x in &tickets {
        let not = given::could_not_begin(v, x)?;
        could_not.extend(not.as_ref().map(|_| x.id.clone()));
        left.push(not.or(stopped_by(v, x)?));
    }
    t.gives = suits::pair(v, &of(&t.agents), &tickets, &left)?;
    for (x, agent) in tickets.iter().zip(left) {
        let Some(agent) = agent.filter(|_| t.gives.iter().any(|g| g.ticket == x.id)) else { continue };
        t.stopped.push(how_it_stopped(v, x, agent, could_not.contains(&x.id))?);
    }
    let given: BTreeSet<&String> = t.gives.iter().map(|g| &g.ticket).collect();
    t.ready.retain(|b| given.contains(&b.id));
    tickets.retain(|x| given.contains(&x.id));
    let (known, mut earlier) = (triage::Known::default(), Vec::<&str>::new());
    for x in &tickets {
        let same = overlap::same_as(v, x, &known, |o| overlap::is_taken(o) || earlier.contains(&o.id.as_str()))?;
        let only_title = only_title(v, x)?;
        let had = had.remove(&x.id);
        let left_by: Vec<_> = before::left(v, &x.id)?.into_iter().map(|l| l.agent).collect();
        if only_title || same.is_some() || had.is_some() || !left_by.is_empty() {
            let same_as = same.map(SameAs::from);
            t.look_first.push(LookFirst { ticket: x.id.clone(), only_title, same_as, had, left_by });
        }
        earlier.push(&x.id);
    }
    Ok(())
}
fn how_it_stopped(v: &View, t: &Ticket, agent: String, could_not_begin: bool) -> Result<StoppedAt, Fault> {
    let why = v.service::<WhyLeft>().map(|f| f.0).ok();
    let why = why.map(|f| f(v, t, &agent)).transpose()?.flatten();
    let given = given::of(v, &t.id)?.filter(|g| g.agent == agent && g.still_waits(t));
    let heard = match given {
        Some(g) => g.silent,
        None => last_had(v, t)?.map(|h| h.heard),
    };
    Ok(StoppedAt { ticket: t.id.clone(), agent, could_not_begin, heard, why })
}
/// The agent that had the ticket last, if it stopped there and nobody went on with it.
pub(crate) fn stopped_at(v: &View, t: &Ticket) -> Result<Option<StoppedAt>, Fault> {
    stopped_by(v, t)?.map(|agent| how_it_stopped(v, t, agent, false)).transpose()
}
pub(crate) fn only_title(v: &View, t: &Ticket) -> Result<bool, Fault> {
    if !t.description.trim().is_empty() || !t.criteria.is_empty() || t.parent.is_some() || t.reopened_why.is_some() {
        return Ok(false);
    }
    let asked = v.by::<Outside>("about", &(t.subject(), OutsideKind::Decision.name()), None, MOST)?.items;
    Ok(!asked.iter().any(|d| d.finished))
}
/// The agents that take tickets of a team, by name, as far as whoever asks can see them, and then those that are
/// paused.
pub(crate) fn agents_of(v: &View, team: &str) -> Result<(Vec<String>, Vec<String>), Fault> {
    let AgentsNow { idle, busy, silent, paused } = (v.service::<Idle>()?.0)(v)?;
    let mut all: Vec<Member> = idle.into_iter().chain(busy).chain(silent).collect();
    all.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    Ok((of_one(v, &all, team)?, of_one(v, &paused, team)?))
}
fn of_one(v: &View, all: &[Member], team: &str) -> Result<Vec<String>, Fault> {
    let only = BTreeSet::from([team.to_owned()]);
    let mut out = Vec::new();
    for m in all {
        if !theirs(v, &m.id, &only)?.is_empty() {
            out.push(m.id.clone());
        }
    }
    Ok(out)
}
/// The agents at work that could go on with another ticket afterwards, by team.
fn more(
    v: &View,
    busy: Vec<Member>,
    teams: &BTreeSet<String>,
    stand: &mut BTreeMap<String, FreeTeam>,
    of_team: &mut BTreeMap<String, Vec<String>>,
) -> Result<Vec<MoreReady>, Fault> {
    let mut all: BTreeMap<String, MoreReady> = BTreeMap::new();
    for m in busy {
        let its = theirs(v, &m.id, teams)?;
        for t in &its {
            of_team.entry(t.clone()).or_default().push(m.id.clone());
        }
        if keeps_on::of(v, &m.id)?.is_some() {
            continue;
        }
        for t in its {
            if !stand.contains_key(&t) {
                stand.insert(t.clone(), how_it_stands(v, &t, None)?);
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
    let writes = |all: BTreeSet<String>| {
        let mut out = BTreeSet::new();
        for t in all {
            if teams.contains(&t) && v.level_when_it_goes_on(agent, &Scope::team(&t))? >= Level::Write {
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
    if v.level_when_it_goes_on(agent, &Scope::org())? >= Level::Manage {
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
/// The first ticket that is planned and assigned to them. `going` leaves out those at which they stopped.
fn given(v: &View, agent: &str, going: bool) -> Result<Option<Brief>, Fault> {
    let now = v.now();
    let its = v.by::<Ticket>("assignee", &(agent, false), None, MOST)?.items.into_iter().map(|t| t.at(now));
    let planned = its.filter(|t| t.hold.is_none() && t.category == Category::NotStarted);
    let planned = planned.filter(|t| !going || !given::was_left(v, t).unwrap_or(false));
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
/// Whether a ticket that it did was ever accepted.
pub fn finished_one(v: &View, agent: &str) -> Result<bool, Fault> {
    v.as_system("only whether there is one", |v| {
        let its = v.by::<Ticket>("assignee", &(agent, true), None, MOST)?.items;
        Ok(its.iter().any(|t| t.category == Category::Done))
    })
}
/// With a project, only its tickets count, and only those that are ready are looked at.
fn how_it_stands(v: &View, team: &str, project: Option<&str>) -> Result<FreeTeam, Fault> {
    let now = v.now();
    let pauses = v.service::<Pauses>().map(|p| p.0).ok();
    let fits = |t: &Ticket| match project {
        // Whoever it was given to stopped, and has it only by name.
        Some(p) => t.project.as_deref() == Some(p) && (t.assignee.is_none() || given::was_left(v, t).unwrap_or(false)),
        None => t.assignee.is_none(),
    };
    let (ready, _) = work::ready(v, team, READY, &fits)?;
    let all = ready.len();
    let mut free = Vec::new();
    let mut stopped_at = 0;
    for t in ready {
        if pauses.map(|p| p(v, &t)).transpose()?.flatten().is_none() {
            stopped_at += usize::from(agent_stopped(v, &t)?);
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
        gives: vec![],
        stopped: vec![],
        look_first: vec![],
        suits_none: vec![],
        suits_none_count: 0,
        ready_count: free.len(),
        stopped_at,
        ready: free,
    };
    if project.is_some() {
        if !s.ready.is_empty() {
            s.why = FreeWhy::Ready;
        }
        return Ok(s);
    }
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
