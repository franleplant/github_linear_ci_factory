//! One goal that matters most for now (FAC-34, TKT-9).
//!
//! Someone puts a project first. Whoever takes the next ticket of its teams then gets one of its
//! tickets, or one that they wait on, before the rest. No priority is changed: the tickets keep the
//! order they were planned in, one that is added later counts too, and all of it can be taken back.
//! What is urgent still goes ahead of everything. The rule is `rules::tickets::turn`.

use crate::links::{self, On};
use crate::model::*;
use crate::operation;
use crate::projects::{Project, ProjectState, place};
use kernel::access::{Grant, TeamMember};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A project that someone put first, or the last time that someone did.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PutFirst {
    pub project: String,
    pub why: String,
    pub by: Author,
    pub at: u64,
    /// When it ends by itself. Absent if it holds until someone ends it, or the project does.
    #[serde(default)]
    pub until: Option<u64>,
    /// The teams it counts in: those of its teams whose tickets `by` could change.
    pub teams: Vec<String>,
    #[serde(default)]
    pub ended_at: Option<u64>,
    #[serde(default)]
    pub ended_by: Option<Author>,
    pub origin: Origin,
}
impl Record for PutFirst {
    const TABLE: &'static str = "project_first";
    type Key = String;
    fn key(&self) -> String {
        self.project.clone()
    }
    fn scope(&self) -> Scope {
        place(&self.project)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let open = self.ended_at.is_none();
        self.teams.iter().filter(|_| open).map(|t| index("team", (t, self.at, &self.project))).collect()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
impl PutFirst {
    fn holds(&self, now: u64) -> bool {
        self.ended_at.is_none() && self.until.is_none_or(|u| now < u)
    }
}
crate::events! {
    PutFirstOf "project.put_first" "A project was put first: agents take its tickets before others." { project: String }
    NotFirst "project.not_first" "A project is no longer put first." { project: String }
}

/// What was put first, as far as the reader can see the project.
pub fn now(v: &View, project: &str) -> Result<Option<PutFirst>, Fault> {
    Ok(v.get::<PutFirst>(&project.to_owned())?.filter(|f| f.holds(v.now())))
}
/// Projects of the same teams that go before this one, such as `project:…`, that the reader can see.
pub fn before(v: &View, p: &Project) -> Result<Vec<String>, Fault> {
    if p.state.over() || p.state == ProjectState::Paused || now(v, &p.id)?.is_some() {
        return Ok(vec![]);
    }
    let mut all = BTreeSet::new();
    for team in &p.teams {
        let its = v.by::<PutFirst>("team", &(team,), None, usize::MAX)?.items;
        all.extend(its.into_iter().filter(|f| f.holds(v.now())).map(|f| format!("project:{}", f.project)));
    }
    Ok(all.into_iter().collect())
}
/// Whether tickets of one project have to wait for a project that was put first.
pub struct Before<'a> {
    project: &'a str,
    teams: BTreeMap<String, Vec<String>>,
}
impl<'a> Before<'a> {
    pub fn new(project: &'a str) -> Self {
        Before { project, teams: BTreeMap::new() }
    }
    /// The project that goes before this ticket, such as `project:…`. `Some(None)` if the reader cannot
    /// see that project. What is urgent goes ahead all the same, and so does what the first one waits on.
    pub fn of(&mut self, v: &View, t: &Ticket) -> Result<Option<Option<String>>, Fault> {
        if t.priority == 0 {
            return Ok(None);
        }
        if !self.teams.contains_key(&t.team) {
            let its = v.as_system("a first project is named only if the reader can see it", |v| {
                let mut its = Vec::new();
                for f in v.by::<PutFirst>("team", &(&t.team,), None, usize::MAX)?.items {
                    // Once nothing of it is left, nobody has to wait for it.
                    let left = || v.by::<Ticket>("project", &(&f.project, false), None, 1).map(|p| !p.items.is_empty());
                    if f.holds(v.now()) && (f.project == self.project || left()?) {
                        its.push(f.project);
                    }
                }
                Ok(its)
            })?;
            self.teams.insert(t.team.clone(), its);
        }
        let its = &self.teams[&t.team];
        let Some(first) = its.first().filter(|_| !its.iter().any(|p| p == self.project)) else { return Ok(None) };
        if v.as_system("only that it goes ahead is told", |v| helps(v, &t.id, its))? {
            return Ok(None);
        }
        Ok(Some(v.get::<Project>(first)?.map(|p| p.subject())))
    }
}
/// Whether an open ticket of one of these projects waits on this one, also through others.
fn helps(v: &View, ticket: &str, projects: &[String]) -> Result<bool, Fault> {
    let mut seen = BTreeSet::from([ticket.to_owned()]);
    let mut todo = vec![ticket.to_owned()];
    while let Some(id) = todo.pop().filter(|_| seen.len() < 2000) {
        for t in links::waits_on_it(v, &id)? {
            if t.project.as_ref().is_some_and(|p| projects.contains(p)) {
                return Ok(true);
            }
            if seen.insert(t.id.clone()) {
                todo.push(t.id);
            }
        }
    }
    Ok(false)
}
/// A ticket that goes before others.
pub struct Ahead {
    pub ticket: Ticket,
    /// The priority it is taken by.
    pub priority: u8,
    /// The project it does it for.
    pub project: String,
}
type Turns = BTreeMap<String, Ahead>;
fn at_least(all: &mut Turns, a: Ahead) {
    if all.get(&a.ticket.id).is_none_or(|had| a.priority < had.priority) {
        all.insert(a.ticket.id.clone(), a);
    }
}
/// Its open tickets in the teams where it counts, and what is at the bottom of what they wait on
/// there. That is as pressing as the most urgent of those it holds up. What it waits on elsewhere
/// comes second.
fn covers(v: &View, project: &str, teams: &[String]) -> Result<(Turns, Turns), Fault> {
    let its = v.by::<Ticket>("project", &(project, false), None, usize::MAX)?.items;
    let (mut all, mut elsewhere) = (Turns::new(), Turns::new());
    let ahead = |ticket: Ticket, priority: u8| Ahead { priority, project: project.to_owned(), ticket };
    for t in its.into_iter().filter(|t| teams.contains(&t.team)) {
        let (id, priority) = (t.id.clone(), t.priority);
        let below = if t.waiting { links::roots(v, &id)? } else { BTreeSet::new() };
        at_least(&mut all, ahead(t, priority));
        for (on, _) in below {
            let On::Ticket(id) = on else { continue };
            // Often many wait on the same one.
            if all.get(&id).or_else(|| elsewhere.get(&id)).is_some_and(|had| had.priority <= priority) {
                continue;
            }
            let Some(root) = v.get::<Ticket>(&id)? else { continue };
            let to = if teams.contains(&root.team) { &mut all } else { &mut elsewhere };
            let priority = priority.min(root.priority);
            at_least(to, ahead(root, priority));
        }
    }
    Ok((all, elsewhere))
}
/// The tickets of a team that go before others.
pub fn ahead(v: &View, team: &str) -> Result<BTreeMap<String, Ahead>, Fault> {
    v.as_system("it only orders tickets that the reader can see anyway", |v| {
        let mut all = Turns::new();
        for f in v.by::<PutFirst>("team", &(team,), None, usize::MAX)?.items {
            if f.holds(v.now()) {
                for a in covers(v, &f.project, &f.teams)?.0.into_values().filter(|a| a.ticket.team == team) {
                    at_least(&mut all, a);
                }
            }
        }
        Ok(all)
    })
}
/// Why a ticket came before others, for whoever takes it. Nothing if they cannot see the project.
pub fn because(v: &View, a: &Ahead) -> Result<Option<String>, Fault> {
    let (Some(p), Some(f)) = (v.get::<Project>(&a.project)?, now(v, &a.project)?) else { return Ok(None) };
    let its = a.ticket.project.as_ref() == Some(&a.project);
    let what = if its { "This belongs to" } else { "This holds up" };
    Ok(Some(format!("{what} \"{}\", which goes first now: {}", p.name, f.why)))
}
/// It was paused, finished or cancelled, so it no longer goes first.
pub(crate) fn over(tx: &mut Tx, p: &Project) -> Result<(), Fault> {
    match now(tx, &p.id)? {
        Some(f) => end(tx, f),
        None => Ok(()),
    }
}
fn end(tx: &mut Tx, mut f: PutFirst) -> Result<(), Fault> {
    (f.ended_at, f.ended_by) = (Some(tx.now()), Some(tx.actor().author()));
    tx.put(&f)?;
    let project = f.project.clone();
    tx.emit(&f.scope(), &format!("project:{project}"), &NotFirst { project })
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WhichFirst")]
pub struct Which {
    pub project: String,
}
/// Another project whose tickets wait longer while this one goes first.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WaitsLonger")]
pub struct Later {
    pub project: String,
    pub name: String,
    pub lead: Option<String>,
    /// `YYYY-MM-DD`.
    pub target: Option<String>,
    /// How many of its tickets could be started now.
    pub ready: usize,
}
/// Something it waits on that does not belong to it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "HoldsItUp")]
pub struct Needed {
    pub ticket: Brief,
    /// It goes first too. Not where you cannot change tickets, or in a team that is not of the project.
    pub counts: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "GoesFirst")]
pub struct FirstOut {
    /// Absent if it is not first now. The rest then says what would happen.
    pub first: Option<PutFirst>,
    /// Its tickets that someone can take now, in the order they are taken.
    pub ready: Vec<Brief>,
    /// What they wait on that belongs to something else.
    pub needs: Vec<Needed>,
    /// How many more such tickets there are that you cannot see.
    pub needs_unseen: usize,
    /// Agents of the teams that hold no ticket, and would take one next.
    pub free: Vec<String>,
    /// How many agents of the teams hold one now.
    pub working: usize,
    /// `YYYY-MM-DD`. When it could be done at the earliest if its teams did nothing else, as fast as in
    /// their good weeks. Absent where nothing honest can be said.
    #[serde(default)]
    pub soonest: Option<String>,
    /// When it is likely to be done as things go now.
    #[serde(default)]
    pub forecast: Option<crate::projects::Forecast>,
    /// Projects of the same teams whose tickets wait longer, the one with the most of them first.
    pub later: Vec<Later>,
    /// Others that were put first in the same teams, such as `project:…`. They share the first place.
    pub beside: Vec<String>,
    /// The teams it counts in, or would.
    pub teams: Vec<String>,
    /// Teams of the project where you cannot change tickets, so that nothing changes there.
    pub not: Vec<String>,
    /// You can put it first, and end that.
    pub may: bool,
}
fn load(v: &View, id: &str) -> Result<Project, Fault> {
    v.get::<Project>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such project"))
}
fn may_change(v: &View, p: &Project) -> Result<Vec<String>, Fault> {
    let mut teams = Vec::new();
    for t in &p.teams {
        if v.level(&Scope::team(t))? >= Level::Write {
            teams.push(t.clone());
        }
    }
    Ok(teams)
}
fn is_person(v: &View) -> Result<bool, Fault> {
    let me = v.get::<Member>(&v.actor().member.clone())?;
    Ok(v.actor().run.is_none() && me.is_some_and(|m| m.is_active_person()))
}
fn show(v: &View, p: &Project) -> Result<FirstOut, Fault> {
    let first = now(v, &p.id)?;
    let mine = may_change(v, p)?;
    let teams = first.as_ref().map_or_else(|| mine.clone(), |f| f.teams.clone());
    let (all, elsewhere) = v.as_system("what the reader cannot see is only counted", |v| covers(v, &p.id, &teams))?;
    let (mut ready, mut needs, mut needs_unseen) = (Vec::new(), Vec::new(), 0);
    for (id, counts) in all.keys().map(|id| (id, true)).chain(elsewhere.keys().map(|id| (id, false))) {
        let Some(t) = v.get::<Ticket>(id)?.map(|t| t.at(v.now())) else {
            needs_unseen += 1;
            continue;
        };
        if t.project.as_deref() != Some(&p.id) {
            needs.push(Needed { ticket: t.brief(v.now()), counts });
        } else if t.is_ready(v.now()) && crate::life::paused(v, &t)?.is_none() {
            ready.push(t);
        }
    }
    ready.sort_by_key(|t| (t.priority, t.created()));

    let mut others: BTreeMap<String, usize> = BTreeMap::new();
    let mut beside = BTreeSet::new();
    let mut agents = BTreeSet::new();
    for team in &teams {
        let first_here = v.by::<PutFirst>("team", &(team,), None, usize::MAX)?.items;
        beside.extend(first_here.into_iter().filter(|f| f.holds(v.now()) && f.project != p.id).map(|f| f.project));
        for t in v.by::<Ticket>("free", &(team,), None, usize::MAX)?.items {
            // What is urgent does not wait for it.
            if let Some(o) = t.project.filter(|o| *o != p.id && t.priority > 0 && !all.contains_key(&t.id)) {
                *others.entry(o).or_default() += 1;
            }
        }
        for m in v.list::<TeamMember>(&(team,), None, usize::MAX)?.items {
            agents.insert(m.member);
        }
        for g in v.list::<Grant>(&(Scope::team(team).0,), None, usize::MAX)?.items {
            if let Subject::Member(m) = g.subject
                && g.level >= Level::Write
            {
                agents.insert(m);
            }
        }
    }
    let mut later = Vec::new();
    for (id, ready) in others.into_iter().filter(|(id, _)| !beside.contains(id)) {
        if let Some(o) = v.get::<Project>(&id)? {
            later.push(Later { project: id, name: o.name, lead: o.lead, target: o.target, ready });
        }
    }
    later.sort_by(|a, b| b.ready.cmp(&a.ready).then_with(|| a.name.cmp(&b.name)));
    let (mut free, mut working) = (Vec::new(), 0);
    for id in agents {
        if !v.get::<Member>(&id)?.is_some_and(|m| m.active && m.is_agent()) {
            continue;
        }
        if holds_nothing(v, &id)? { free.push(id) } else { working += 1 }
    }
    let its = v.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items;
    let mut known = BTreeSet::from([p.id.clone()]);
    Ok(FirstOut {
        first,
        soonest: crate::projects::soonest(v, p, &its)?,
        forecast: crate::projects::outlook(v, p, &its, &mut known)?.0,
        ready: ready.iter().map(|t| t.brief(v.now())).collect(),
        needs,
        needs_unseen,
        free,
        working,
        later,
        beside: beside.into_iter().map(|id| format!("project:{id}")).collect(),
        not: p.teams.iter().filter(|t| !teams.contains(t)).cloned().collect(),
        may: !mine.is_empty() && is_person(v)? && v.level(&p.scope())? >= Level::Write,
        teams,
    })
}
fn holds_nothing(v: &View, agent: &str) -> Result<bool, Fault> {
    v.as_system("only whether it holds anything is told", |v| {
        let its = v.by::<Ticket>("holder", &(agent,), None, usize::MAX)?.items;
        Ok(!its.into_iter().map(|t| t.at(v.now())).any(|t| t.hold.is_some_and(|h| h.holder == agent)))
    })
}

operation!(Get: Which => FirstOut, "projects.first", "What goes first", "Whether a project was put first, or what would happen if it were: which of its tickets agents take next, what they wait on elsewhere, how many agents are free, and which projects wait longer. Changes nothing.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<FirstOut, Fault> {
        show(v, &load(v, &i.project)?)
    }
}

operation!(Put: PutIn => FirstOut, "projects.put_first", "Put first", "Has agents take the tickets of a project, and what those wait on, before others of its teams. Priorities stay as they are, tickets added later count too, and urgent work still goes ahead. Nobody has to drop what they hold. Only a person can do it.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PutFirstIn")]
pub struct PutIn {
    pub project: String,
    /// Whoever takes one of its tickets reads it, and so do those whose work waits longer.
    pub why: String,
    /// When it ends by itself, in milliseconds since 1970. Left out, it holds until someone ends it or
    /// the project is paused or over.
    #[serde(default)]
    pub until: Option<u64>,
}
impl Command for Put {
    fn run(tx: &mut Tx, i: PutIn) -> Result<FirstOut, Fault> {
        let p = load(tx, &i.project)?;
        tx.require(&p.scope(), Level::Write)?;
        person(tx)?;
        let why = i.why.trim().to_owned();
        if why.is_empty() || why.chars().count() > 500 {
            return Err(Fault::invalid("Say why, in up to 500 characters. Those whose work waits longer read it."));
        }
        if i.until.is_some_and(|u| u <= tx.now()) {
            return Err(Fault::invalid("Give a time in the future, or none."));
        }
        if !matches!(p.state, ProjectState::Planned | ProjectState::Active) {
            return Err(Fault::conflict(
                "Nobody works on this project now. Take it up again first, then put it first.",
            ));
        }
        let mut teams = may_change(tx, &p)?;
        if teams.is_empty() {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "You cannot change tickets in any team of this project. Ask someone who can.",
            ));
        }
        // Whoever did it before counts for the teams that this person cannot change.
        if let Some(had) = now(tx, &p.id)? {
            teams.extend(had.teams.into_iter().filter(|t| p.teams.contains(t)));
            teams.sort();
            teams.dedup();
        }
        let f = PutFirst {
            origin: tx.origin(&p.scope(), &[&why], None)?,
            project: p.id.clone(),
            why,
            by: tx.actor().author(),
            at: tx.now(),
            until: i.until,
            teams,
            ended_at: None,
            ended_by: None,
        };
        tx.put(&f)?;
        tx.emit(&p.scope(), &p.subject(), &PutFirstOf { project: p.id.clone() })?;
        show(tx, &p)
    }
}
fn person(v: &View) -> Result<(), Fault> {
    if is_person(v)? {
        return Ok(());
    }
    Err(Fault::refuse(RefusalCode::Forbidden, "Only a person can say which goal goes first. Ask one, and say why."))
}

operation!(End: Which => FirstOut, "projects.not_first", "No longer first", "Has agents take tickets by their priority again, whichever project they belong to. Nobody has to drop what they hold. Only a person can do it.", NEEDS_PERSON);
impl Command for End {
    fn run(tx: &mut Tx, i: Which) -> Result<FirstOut, Fault> {
        let p = load(tx, &i.project)?;
        tx.require(&p.scope(), Level::Write)?;
        person(tx)?;
        let Some(f) = now(tx, &p.id)? else {
            return Err(Fault::conflict("This project is not put first, so there is nothing to end."));
        };
        end(tx, f)?;
        show(tx, &p)
    }
}
