//! Changing what a goal is, stopping work on it, or taking it up again, in one place (PLAN-16).
//!
//! Someone says what they want, and sees what it means for each ticket and for the runs and pull
//! requests about it. People and agents can alter that. Nothing happens until a person agrees to
//! exactly what they were shown, and then it happens where they may change things themselves. The
//! rest waits for someone who may. The rule is in `rules::direction`.

use crate::bulk::{self, Change, NewTicket};
use crate::life;
use crate::model::*;
use crate::operation;
use crate::ops::{self, Fields, UpdateIn};
use crate::projects::{self, Project, ProjectFields, ProjectState, place};
use crate::work::reason;
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use rules::direction::{self as rule, Agreeing, Carry, Not};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DirectionKind {
    /// The goal becomes another.
    NewGoal,
    /// Work on the goal stops, and is kept.
    Stop,
    /// Work that was stopped is taken up again.
    GoOn,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DirectionState {
    /// Nobody agreed yet, so nothing happened.
    Open,
    /// Someone agreed for what they may change. The rest waits for someone who may change it.
    Partly,
    Agreed,
    Dropped,
}
/// What becomes of a ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TicketFate")]
pub enum Fate {
    /// It stays as it is.
    Keep,
    /// It says something else from now on.
    Rewrite,
    /// It goes to the backlog.
    Aside,
    Cancel,
    /// It can be worked on again, after it was set aside, stopped or cancelled.
    Back,
}
/// What agents and people who work on a ticket do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkOn {
    /// They go on, and are told what changed.
    #[default]
    GoOn,
    /// Runs pause where they are, and the ticket is released. All that was made is kept.
    Stop,
    /// Runs begin again from nothing, knowing what changed, and the ticket is released.
    StartOver,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DirectionAgreedBy")]
pub struct AgreedBy {
    pub by: Author,
    pub at: u64,
}
/// A change of a goal that someone wants.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChangeOfDirection")]
pub struct Direction {
    pub id: String,
    pub project: String,
    pub kind: DirectionKind,
    /// What the goal becomes. Empty unless it becomes another.
    pub goal: String,
    /// In the words of whoever wants it. Those who work on it are told.
    pub why: String,
    pub state: DirectionState,
    pub by: Author,
    pub at: u64,
    pub seq: u64,
    /// The log position at which someone last altered what is to happen.
    pub edited: u64,
    /// Tickets to create.
    pub new: Vec<NewTicket>,
    /// The tickets that were created.
    pub made: Vec<String>,
    pub goal_done: Option<AgreedBy>,
    pub new_done: Option<AgreedBy>,
    /// The log position at which someone first agreed. Tickets from after that are not part of it.
    pub begun: Option<u64>,
    pub origin: Origin,
}
impl Direction {
    pub fn subject(&self) -> String {
        format!("direction:{}", self.id)
    }
    pub fn is_open(&self) -> bool {
        matches!(self.state, DirectionState::Open | DirectionState::Partly)
    }
    fn stamp(&mut self, tx: &Tx) -> Result<(), Fault> {
        let new = serde_json::to_string(&self.new)?;
        self.origin = tx.origin(&place(&self.project), &[&self.goal, &self.why, &new], Some(&self.origin))?;
        self.edited = tx.seq();
        Ok(())
    }
}
impl Record for Direction {
    const TABLE: &'static str = "direction";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        place(&self.project)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let latest = u64::MAX - self.seq;
        vec![index("project", (&self.project, latest)), index("open", (self.is_open(), latest))]
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// What was done to a ticket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TicketCarriedOut")]
pub struct CarriedOut {
    pub by: Author,
    pub at: u64,
    /// Who held it until then, if their hold was ended.
    pub holder: Option<String>,
    /// The runs that were stopped or began again.
    pub runs: Vec<String>,
    /// What could not be done, and why.
    pub problem: Option<String>,
    /// The agent that held it and works where no run here can be told, so it has to hear of this by itself.
    #[serde(default)]
    pub told: Option<String>,
    /// When that agent got to know it.
    #[serde(default)]
    pub heard_at: Option<u64>,
}
/// What a change of direction means for one ticket. Seen by those who can see the ticket.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct DirectionPart {
    pub direction: String,
    pub ticket: String,
    pub place: Scope,
    pub seq: u64,
    pub fate: Fate,
    pub work: WorkOn,
    /// What it is called and says from now on, if that changes.
    pub title: Option<String>,
    pub description: Option<String>,
    pub criteria: Option<Vec<String>>,
    pub done: Option<CarriedOut>,
    pub origin: Origin,
}
impl Record for DirectionPart {
    const TABLE: &'static str = "direction_part";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.direction.clone(), self.ticket.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let latest = u64::MAX - self.seq;
        let mut all: Vec<_> = self.done.iter().map(|_| index("done", (&self.ticket, latest))).collect();
        if let Some(CarriedOut { told: Some(agent), heard_at: None, .. }) = &self.done {
            all.push(index("untold", (agent, latest)));
        }
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// What a project's goal was from some moment on. Whoever began before the latest one may not know it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GoalVersion {
    pub project: String,
    /// The log position at which it was set.
    pub seq: u64,
    pub goal: String,
    pub by: Author,
    pub at: u64,
    pub why: Option<String>,
    /// The change of direction that it came with.
    pub direction: Option<String>,
    pub origin: Origin,
}
impl Record for GoalVersion {
    const TABLE: &'static str = "project_goal";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.project.clone(), u64::MAX - self.seq)
    }
    fn scope(&self) -> Scope {
        place(&self.project)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
crate::events! {
    Proposed "direction.proposed" "Someone wants to change a goal, stop work on it, or take it up again. Nothing happens until a person agrees." { direction: String, project: String }
    Altered "direction.altered" "What a change of direction would do was edited." { direction: String }
    Agreed "direction.agreed" "A person agreed to a change of direction, for what they may change." { direction: String, project: String, rest: bool }
    Dropped "direction.dropped" "A change of direction was dropped." { direction: String }
    Carried "direction.carried_out" "A change of direction reached a ticket, and those who work on it are told." { direction: String, ticket: String, fate: Fate, work: WorkOn, holder: Option<String> }
    HeardOf "direction.heard" "An agent got to know what a change of direction means for the ticket it held." { direction: String, ticket: String }
}

/// A run about a ticket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunAboutTicket")]
pub struct RunAbout {
    pub id: String,
    pub name: String,
    /// The agent that works in it, if one does.
    pub agent: Option<String>,
    pub is_over: bool,
    pub is_paused: bool,
    /// In millionths of a dollar.
    pub spent: u64,
    /// The reader may stop it.
    pub may_stop: bool,
}
/// A pull request about a ticket that has not merged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullAboutTicket")]
pub struct PullAbout {
    pub id: String,
    pub title: String,
    pub state: PullState,
    /// Its latest commit.
    pub head: String,
    /// What runs that did something to it have spent, in millionths of a dollar.
    pub spent: u64,
}
type Act<T> = fn(&mut Tx, &str) -> Result<T, Fault>;
type Look<T> = fn(&View, &str) -> Result<T, Fault>;
/// What came of it, or why it could not be done.
type Tried<T> = Result<T, String>;
/// Runs and pull requests belong to other areas, so `crates/app` fills this in. What reads shows
/// only what the reader may see. What changes something is called once that was allowed.
#[derive(Clone, Copy)]
pub struct Workers {
    /// Every run about a ticket, the latest first.
    pub runs: Look<Vec<RunAbout>>,
    /// The latest commit of a pull request, and what was spent on it.
    pub pull: Look<(String, u64)>,
    /// Tells the agent in a run something. The last says that it came from outside.
    pub tell: fn(&mut Tx, &str, &str, bool) -> Result<(), Fault>,
    pub pause: Act<bool>,
    /// Lets a paused run go on, or says why it cannot.
    pub resume: Act<Tried<()>>,
    /// Stops a run and begins another like it, with something to know on top.
    pub again: fn(&mut Tx, &str, &str) -> Result<Tried<String>, Fault>,
}
impl Default for Workers {
    fn default() -> Self {
        Workers {
            runs: |_, _| Ok(vec![]),
            pull: |_, _| Ok((String::new(), 0)),
            tell: |_, _, _, _| Ok(()),
            pause: |_, _| Ok(false),
            resume: |_, _| Ok(Ok(())),
            again: |_, _, _| Ok(Err("Nothing here can run it.".into())),
        }
    }
}
fn workers(v: &View) -> Workers {
    v.service::<Workers>().copied().unwrap_or_default()
}

/// What someone was shown about a ticket. Sent back by whoever agrees.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
#[schemars(rename = "TicketShown")]
pub struct Shown {
    /// The log position at which its words last changed.
    pub words: u64,
    pub status: String,
    /// Who holds it, and which hold that is.
    pub holder: String,
    /// Runs about it that are not over.
    pub runs: Vec<String>,
    /// Pull requests about it, with their latest commits.
    pub pulls: Vec<String>,
}
/// Everything someone was shown. Send it back as it came to agree to exactly that.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DirectionSeen")]
pub struct Seen {
    /// What is to happen, as of its last edit.
    pub direction: u64,
    /// The goal as it is now.
    pub goal: u64,
    pub tickets: BTreeMap<String, Shown>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "DirectionDiffers")]
pub enum Differs {
    /// What is to happen was edited.
    Plan,
    /// The goal was changed in the meantime.
    Goal,
    /// It was not there before.
    New,
    /// It was finished, or left the project.
    Gone,
    Words,
    Status,
    Holder,
    Runs,
    PullRequests,
}
/// What is not as it was shown, by what it is about, such as `ticket:k3f9`.
fn differences(d: &Direction, was: &Seen, is: &Seen) -> BTreeMap<String, Vec<Differs>> {
    let mut all = BTreeMap::new();
    if was.direction != is.direction {
        all.insert(d.subject(), vec![Differs::Plan]);
    }
    if was.goal != is.goal {
        all.insert(format!("project:{}", d.project), vec![Differs::Goal]);
    }
    for (id, new) in &is.tickets {
        let what = match was.tickets.get(id) {
            None => vec![Differs::New],
            Some(old) => [
                (Differs::Words, old.words == new.words),
                (Differs::Status, old.status == new.status),
                (Differs::Holder, old.holder == new.holder),
                (Differs::Runs, old.runs == new.runs),
                (Differs::PullRequests, old.pulls == new.pulls),
            ]
            .into_iter()
            .filter_map(|(what, same)| (!same).then_some(what))
            .collect(),
        };
        if !what.is_empty() {
            all.insert(subject(id), what);
        }
    }
    for id in was.tickets.keys().filter(|id| !is.tickets.contains_key(*id)) {
        all.insert(subject(id), vec![Differs::Gone]);
    }
    all
}

/// One ticket that a change of direction is about.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TicketAffected")]
pub struct Affected {
    pub ticket: Brief,
    /// What it says now.
    pub description: String,
    pub criteria: Vec<String>,
    pub fate: Fate,
    pub work: WorkOn,
    /// What it would say.
    pub new_title: Option<String>,
    pub new_description: Option<String>,
    pub new_criteria: Option<Vec<String>>,
    /// Nobody chose this. It is what happens unless someone says otherwise.
    pub is_default: bool,
    pub runs: Vec<RunAbout>,
    pub pulls: Vec<PullAbout>,
    /// What all runs about it have spent, in millionths of a dollar.
    pub spent: u64,
    /// The reader may do this themselves.
    pub may_change: bool,
    pub done: Option<CarriedOut>,
    /// What the agent that was told of it holds now, if the reader can see it. This same ticket if it
    /// took it again.
    #[serde(default)]
    pub now_on: Option<Brief>,
}
impl Affected {
    fn shown(&self, t: &Ticket) -> Shown {
        let words = ["title", "description", "criteria", "project"];
        Shown {
            words: words.iter().filter_map(|w| t.changed.get(*w)).max().copied().unwrap_or(t.created_seq),
            status: t.status.clone(),
            holder: t.hold.as_ref().map(|h| format!("{}/{}", h.holder, h.epoch)).unwrap_or_default(),
            runs: self
                .runs
                .iter()
                .filter(|r| !r.is_over)
                .map(|r| format!("{}{}", r.id, if r.is_paused { "/paused" } else { "" }))
                .collect(),
            pulls: self.pulls.iter().map(|p| format!("{}/{:?}/{}", p.id, p.state, p.head)).collect(),
        }
    }
    /// Nothing happens to it, and nobody works on it who should know.
    fn is_untouched(&self) -> bool {
        self.fate == Fate::Keep
            && self.work == WorkOn::GoOn
            && self.ticket.holder.is_none()
            && self.runs.iter().all(|r| r.is_over)
    }
}

/// The last time that work on a ticket was stopped, if it has not begun again.
fn stopped(v: &View, t: &Ticket) -> Result<Option<DirectionPart>, Fault> {
    let last = v.by::<DirectionPart>("done", &(&t.id,), None, 1)?.items.pop();
    let rests =
        t.hold.is_none() && matches!(t.category, Category::Backlog | Category::NotStarted | Category::Cancelled);
    Ok(last.filter(|p| rests && p.work == WorkOn::Stop && p.fate != Fate::Back))
}
/// Work on a ticket was stopped with its goal, and nobody took it up since.
pub fn is_stopped(v: &View, ticket: &str) -> Result<bool, Fault> {
    let Some(t) = v.get::<Ticket>(&ticket.to_owned())? else { return Ok(false) };
    Ok(stopped(v, &t.at(v.now()))?.is_some())
}
fn default_for(kind: DirectionKind, t: &Ticket) -> (Fate, WorkOn) {
    match kind {
        DirectionKind::NewGoal => (Fate::Keep, WorkOn::GoOn),
        DirectionKind::Stop if matches!(t.category, Category::Triage | Category::Backlog) => (Fate::Keep, WorkOn::Stop),
        DirectionKind::Stop => (Fate::Aside, WorkOn::Stop),
        // Someone decided that it was not wanted at all.
        DirectionKind::GoOn if t.category == Category::Cancelled => (Fate::Keep, WorkOn::GoOn),
        DirectionKind::GoOn => (Fate::Back, WorkOn::GoOn),
    }
}
/// The tickets it is about that the reader can see, with what happens to each.
fn affected(v: &View, d: &Direction) -> Result<Vec<(Ticket, Affected)>, Fault> {
    let parts = v.list::<DirectionPart>(&(&d.id,), None, usize::MAX)?.items;
    let mut parts: BTreeMap<String, DirectionPart> = parts.into_iter().map(|p| (p.ticket.clone(), p)).collect();
    let mut all = Vec::new();
    let mut tickets = v.by::<Ticket>("project", &(&d.project,), None, usize::MAX)?.items;
    for id in parts.keys() {
        if !tickets.iter().any(|t| t.id == *id) {
            // It left the project since.
            tickets.extend(v.get::<Ticket>(id)?);
        }
    }
    let (writes, do_it) = (v.level(&place(&d.project))? >= Level::Write, workers(v));
    for t in tickets {
        let t = t.at(v.now());
        let part = parts.remove(&t.id);
        let done = part.as_ref().and_then(|p| p.done.clone());
        if done.is_none() {
            let chosen = part.is_some();
            let is_here = t.project.as_ref() == Some(&d.project);
            let concerns = match d.kind {
                DirectionKind::GoOn => stopped(v, &t)?.is_some() || chosen && !t.category.is_closed(),
                _ => !t.category.is_closed() || part.as_ref().is_some_and(|p| p.fate == Fate::Back),
            };
            let late = !chosen && d.begun.is_some_and(|b| t.created_seq > b);
            if !d.is_open() || !is_here || !concerns || late {
                continue;
            }
        }
        let (fate, work) = part.as_ref().map_or_else(|| default_for(d.kind, &t), |p| (p.fate, p.work));
        let runs = (do_it.runs)(v, &t.id)?;
        let mut pulls = Vec::new();
        for p in v.by::<Pull>("closes", &(&t.id,), None, usize::MAX)?.items {
            if matches!(p.state, PullState::Draft | PullState::Open | PullState::Queued) {
                let (head, spent) = (do_it.pull)(v, &p.id)?;
                pulls.push(PullAbout { id: p.id, title: p.title, state: p.state, head, spent });
            }
        }
        let own = t.hold.as_ref().is_none_or(|h| h.holder == v.actor().member);
        let level = v.level(&t.scope())?;
        let may_change = match (fate, work) {
            // They are only told.
            (Fate::Keep, WorkOn::GoOn) => writes,
            (Fate::Rewrite, WorkOn::GoOn) => level >= Level::Write,
            _ => level >= Level::Manage || (level >= Level::Write && own),
        } && (work == WorkOn::GoOn || runs.iter().all(|r| r.is_over || r.may_stop));
        let part = part.as_ref();
        let now_on = match done.as_ref().and_then(|d| d.told.as_ref()) {
            Some(agent) => holds(v, agent, &t.id)?,
            None => None,
        };
        let a = Affected {
            ticket: t.brief(v.now()),
            description: t.description.clone(),
            criteria: t.criteria.iter().map(|c| c.text.clone()).collect(),
            fate,
            work,
            new_title: part.and_then(|p| p.title.clone()),
            new_description: part.and_then(|p| p.description.clone()),
            new_criteria: part.and_then(|p| p.criteria.clone()),
            is_default: part.is_none(),
            spent: runs.iter().map(|r| r.spent).sum(),
            runs,
            pulls,
            may_change,
            done,
            now_on,
        };
        all.push((t, a));
    }
    Ok(all)
}
/// What an agent holds that the reader can see: this ticket if it is among it, or else the latest.
fn holds(v: &View, agent: &str, this: &str) -> Result<Option<Brief>, Fault> {
    let all = v.by::<Ticket>("holder", &(agent,), None, 50)?.items.into_iter().map(|t| t.at(v.now()));
    let mut held: Vec<Ticket> = all.filter(|t| t.hold.as_ref().is_some_and(|h| h.holder == agent)).collect();
    let at = held.iter().position(|t| t.id == this).unwrap_or(0);
    Ok((!held.is_empty()).then(|| held.swap_remove(at).brief(v.now())))
}
fn seen(v: &View, d: &Direction, all: &[(Ticket, Affected)]) -> Result<Seen, Fault> {
    let goal = v.list::<GoalVersion>(&(&d.project,), None, 1)?.items.pop();
    Ok(Seen {
        direction: d.edited,
        goal: goal.map_or(0, |g| g.seq),
        tickets: all.iter().filter(|(_, a)| a.done.is_none()).map(|(t, a)| (t.id.clone(), a.shown(t))).collect(),
    })
}
/// What still has to happen, among these.
fn left<'a>(d: &Direction, all: &'a [(Ticket, Affected)]) -> impl Iterator<Item = &'a (Ticket, Affected)> {
    let begun = d.begun.is_some();
    all.iter().filter(move |(_, a)| a.done.is_none() && !(begun && a.is_untouched()))
}
fn new_team(p: &Project, n: &NewTicket) -> String {
    n.team.clone().unwrap_or_else(|| p.teams.first().cloned().unwrap_or_default())
}
fn may_create(v: &View, p: &Project, d: &Direction) -> Result<bool, Fault> {
    for n in &d.new {
        if v.level(&Scope::team(&new_team(p, n)))? < Level::Write {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A change of direction, and what it means for each ticket that the reader can see.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct DirectionOut {
    pub direction: Direction,
    /// What the project is called, and what its goal is now.
    pub project: String,
    pub goal_now: String,
    pub tickets: Vec<Affected>,
    /// Other tickets it is about, which the reader cannot see and which are not private.
    pub hidden: u32,
    /// The reader can alter what is to happen.
    pub can_edit: bool,
    /// The reader may change the goal itself.
    pub may_change_goal: bool,
    /// The reader may create the new tickets.
    pub may_create: bool,
    /// How many parts would happen if the reader agreed now. The goal and the new tickets count as one each.
    pub yours: u32,
    /// How many would wait for someone else.
    pub others: u32,
    /// Send this back to agree to exactly what is here.
    pub seen: Seen,
    /// Its words came from outside, and nobody here has accepted them.
    pub untrusted: bool,
}
fn project_of(v: &View, d: &Direction) -> Result<Project, Fault> {
    v.get::<Project>(&d.project)?.ok_or_else(|| Fault::not_found("such project"))
}
pub fn show(v: &View, mut d: Direction) -> Result<DirectionOut, Fault> {
    let p = project_of(v, &d)?;
    let all = affected(v, &d)?;
    let may_change_goal = v.level(&p.scope())? >= Level::Write;
    let may_create = may_create(v, &p, &d)?;
    let (mut yours, mut others) = (0, 0);
    if d.is_open() {
        let mut count = |may: bool| if may { yours += 1 } else { others += 1 };
        if d.goal_done.is_none() {
            count(may_change_goal);
        }
        if d.new_done.is_none() && !d.new.is_empty() {
            count(may_create);
        }
        left(&d, &all).for_each(|(_, a)| count(a.may_change));
    }
    let hidden = if d.is_open() {
        v.as_system("only how many there are is told, and only where that is not private", |v| {
            let every = affected(v, &d)?;
            let mut n = 0;
            for (t, _) in left(&d, &every).filter(|(t, _)| !all.iter().any(|(s, _)| s.id == t.id)) {
                let open = v.get::<Place>(&t.scope().0)?.is_some_and(|p| p.visibility == Visibility::Organization);
                n += u32::from(open);
            }
            Ok(n)
        })?
    } else {
        0
    };
    if d.state == DirectionState::Partly && yours + others + hidden == 0 {
        // What is left is private, and that there is something is not told.
        d.state = DirectionState::Agreed;
    }
    Ok(DirectionOut {
        project: p.name,
        goal_now: p.goal,
        hidden,
        can_edit: d.is_open() && may_change_goal,
        may_change_goal,
        may_create,
        yours,
        others,
        seen: seen(v, &d, &all)?,
        untrusted: !v.is_trusted(&place(&d.project), &d.origin)?,
        tickets: all.into_iter().map(|(_, a)| a).collect(),
        direction: d,
    })
}

/// What someone wants to happen to a ticket.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TicketChoice")]
pub struct Choice {
    pub ticket: String,
    pub fate: Fate,
    /// What those who work on it do. Setting a ticket aside or cancelling it always stops them.
    #[serde(default)]
    pub work: WorkOn,
    /// Only for one that is rewritten. What is left out stays as it is.
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub criteria: Option<Vec<String>>,
}
fn choose(tx: &mut Tx, d: &Direction, c: Choice) -> Result<(), Fault> {
    let t = life::load(tx, &c.ticket)?;
    let old = tx.get::<DirectionPart>(&(d.id.clone(), t.id.clone()))?;
    if old.as_ref().is_some_and(|p| p.done.is_some()) {
        return Err(Fault::conflict(format!("What was agreed for {} has happened already.", t.id)));
    }
    if t.project.as_ref() != Some(&d.project) {
        return Err(Fault::invalid(format!(
            "{} is not part of this project. Leave it out, or add it to the project first.",
            t.id
        )));
    }
    if t.category.is_closed() && (c.fate != Fate::Back || t.category != Category::Cancelled) {
        return Err(Fault::conflict(format!("{} is closed. Only a cancelled ticket can be taken up again.", t.id)));
    }
    if c.fate == Fate::Back && !matches!(t.category, Category::Backlog | Category::NotStarted | Category::Cancelled) {
        return Err(Fault::invalid(format!(
            "{} is being worked on, so it cannot be taken up again. Leave it out.",
            t.id
        )));
    }
    let says = c.title.is_some() || c.description.is_some() || c.criteria.is_some();
    if says != (c.fate == Fate::Rewrite) {
        return Err(Fault::invalid(format!(
            "Give a new title, description or criteria for {} if it is rewritten, and only then.",
            t.id
        )));
    }
    let title = c.title.as_deref().map(ops::check_title).transpose()?;
    let work = match c.fate {
        Fate::Aside | Fate::Cancel => WorkOn::Stop,
        Fate::Back => WorkOn::GoOn,
        Fate::Keep | Fate::Rewrite => c.work,
    };
    let criteria = c.criteria.iter().flatten().map(String::as_str);
    let words: Vec<&str> = [title.as_deref(), c.description.as_deref()].into_iter().flatten().chain(criteria).collect();
    if words.iter().map(|w| w.len()).sum::<usize>() > 200_000 {
        return Err(Fault::invalid("A ticket has at most 200,000 bytes. Put longer text in a document."));
    }
    let origin = tx.origin(&t.scope(), &words, old.as_ref().map(|p| &p.origin))?;
    let part = DirectionPart {
        direction: d.id.clone(),
        ticket: t.id.clone(),
        place: t.scope(),
        seq: tx.seq(),
        fate: c.fate,
        work,
        title,
        description: c.description,
        criteria: c.criteria,
        done: None,
        origin,
    };
    // What someone wants is not yet a change, so reading the ticket is enough to say it.
    tx.as_system("nothing happens to the ticket until someone who may change it agrees", |tx| tx.put(&part))
}
fn check_new(tx: &mut Tx, d: &mut Direction, new: Vec<NewTicket>) -> Result<(), Fault> {
    if d.new_done.is_some() {
        return Err(Fault::conflict("The new tickets were created already."));
    }
    let p = project_of(tx, d)?;
    d.new = new;
    for n in &mut d.new {
        n.title = ops::check_title(&n.title)?;
        n.set.project = Some(p.id.clone());
        let team = new_team(&p, n);
        if !p.teams.contains(&team) {
            return Err(Fault::invalid(format!(
                "The team {team} does not work on {}. Choose one that does, or add this team to the project.",
                p.name
            )));
        }
    }
    if d.new.is_empty() { Ok(()) } else { bulk::check(&creates(d)) }
}
fn creates(d: &Direction) -> Vec<Change> {
    d.new.iter().map(|n| Change::Create(Box::new(n.clone()))).collect()
}
fn check_goal(kind: DirectionKind, goal: &str) -> Result<String, Fault> {
    let goal = goal.trim();
    if kind != DirectionKind::NewGoal {
        return if goal.is_empty() {
            Ok(String::new())
        } else {
            Err(Fault::invalid("A goal is only given with the kind new_goal."))
        };
    }
    if goal.is_empty() || goal.len() > 50_000 {
        return Err(Fault::invalid("Say what the goal is from now on, in at most 50,000 bytes."));
    }
    Ok(goal.into())
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DirectionProposeIn")]
pub struct ProposeIn {
    pub project: String,
    pub kind: DirectionKind,
    /// What the goal becomes, for the kind `new_goal`.
    #[serde(default)]
    pub goal: String,
    /// Why, in your own words. Everyone who works on it is told.
    pub why: String,
    /// What happens to tickets, where that is not what would happen anyway.
    #[serde(default)]
    pub tickets: Vec<Choice>,
    /// Tickets to create for it.
    #[serde(default)]
    pub new: Vec<NewTicket>,
}
operation!(Propose: ProposeIn => DirectionOut, "directions.propose", "Change direction", "Says that a project's goal should become another, that work on it should stop, or that it should be taken up again. Shows what that means for each ticket, run and pull request. Nothing changes until a person agrees with `directions.agree`.");
impl Command for Propose {
    fn run(tx: &mut Tx, i: ProposeIn) -> Result<DirectionOut, Fault> {
        let p = tx.get::<Project>(&i.project)?.ok_or_else(|| Fault::not_found("such project"))?;
        tx.require(&p.scope(), Level::Write)?;
        if matches!(p.state, ProjectState::Done | ProjectState::Cancelled) && i.kind != DirectionKind::GoOn {
            return Err(Fault::conflict(format!("{} is over. Take it up again first.", p.name)));
        }
        let why = reason(&i.why)?;
        let mut d = Direction {
            id: tx.new_id()[..8].to_owned(),
            project: p.id.clone(),
            kind: i.kind,
            goal: check_goal(i.kind, &i.goal)?,
            why,
            state: DirectionState::Open,
            by: tx.actor().author(),
            at: tx.now(),
            seq: tx.seq(),
            edited: tx.seq(),
            new: vec![],
            made: vec![],
            goal_done: None,
            new_done: None,
            begun: None,
            origin: tx.origin(&p.scope(), &[], None)?,
        };
        check_new(tx, &mut d, i.new)?;
        for c in i.tickets {
            choose(tx, &d, c)?;
        }
        d.stamp(tx)?;
        tx.put(&d)?;
        tx.emit(&p.scope(), &d.subject(), &Proposed { direction: d.id.clone(), project: p.id })?;
        show(tx, d)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WhichDirection")]
pub struct Which {
    pub direction: String,
}
fn load(v: &View, id: &str) -> Result<Direction, Fault> {
    v.get::<Direction>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such change of direction"))
}
fn open(v: &View, id: &str) -> Result<Direction, Fault> {
    let d = load(v, id)?;
    if d.is_open() { Ok(d) } else { Err(closed()) }
}
fn closed() -> Fault {
    Fault::conflict("This change of direction is over. Propose another.")
}
operation!(Get: Which => DirectionOut, "directions.get", "Change of direction", "What a change of direction does to each ticket, with who holds it, the runs and pull requests about it, and what was spent on each. Says what you may do yourself and what waits for someone else.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<DirectionOut, Fault> {
        show(v, load(v, &i.direction)?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DirectionAlterIn")]
pub struct AlterIn {
    pub direction: String,
    #[serde(default)]
    pub goal: Option<String>,
    #[serde(default)]
    pub why: Option<String>,
    /// What happens to these tickets. The others stay as they are here.
    #[serde(default)]
    pub tickets: Vec<Choice>,
    /// All of the tickets to create.
    #[serde(default)]
    pub new: Option<Vec<NewTicket>>,
}
operation!(Alter: AlterIn => DirectionOut, "directions.alter", "Alter a change of direction", "Changes what would happen before anyone agrees: the goal, the reason, what becomes of each ticket and of the work on it, and which tickets are created.");
impl Command for Alter {
    fn run(tx: &mut Tx, i: AlterIn) -> Result<DirectionOut, Fault> {
        let mut d = open(tx, &i.direction)?;
        tx.require(&place(&d.project), Level::Write)?;
        if let Some(g) = &i.goal {
            if d.goal_done.is_some() {
                return Err(Fault::conflict("The goal was changed already. Propose another change instead."));
            }
            d.goal = check_goal(d.kind, g)?;
        }
        if let Some(w) = &i.why {
            d.why = reason(w)?;
        }
        if let Some(new) = i.new {
            check_new(tx, &mut d, new)?;
        }
        for c in i.tickets {
            choose(tx, &d, c)?;
        }
        d.stamp(tx)?;
        tx.put(&d)?;
        tx.emit(&place(&d.project), &d.subject(), &Altered { direction: d.id.clone() })?;
        show(tx, d)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DirectionAgreeIn")]
pub struct AgreeIn {
    pub direction: String,
    /// What you were shown, as `directions.get` gave it.
    pub seen: Seen,
}
operation!(Agree: AgreeIn => DirectionOut, "directions.agree", "Agree to a change of direction", "Makes it happen, for everything that you may change yourself. The rest waits for someone who may. Agents at work are told, and go on, stop or start over as agreed. Refused if anything is not as you were shown, and says what.", NEEDS_PERSON);
impl Command for Agree {
    fn run(tx: &mut Tx, i: AgreeIn) -> Result<DirectionOut, Fault> {
        let mut d = load(tx, &i.direction)?;
        for t in i.seen.tickets.keys() {
            // Holds that ran out are over before anything is compared.
            life::expire(tx, t)?;
        }
        let all = affected(tx, &d)?;
        let differ = differences(&d, &i.seen, &seen(tx, &d, &all)?);
        let (in_person, open) = (tx.actor().in_person, d.is_open());
        let as_shown = differ.is_empty();
        let ask = |may_change, done| rule::carry(Agreeing { in_person, open, as_shown, may_change, done });
        match ask(false, false) {
            Carry::Refuse(Not::NeedsPerson) => return Err(Fault::needs_person()),
            Carry::Refuse(Not::Closed) => return Err(closed()),
            Carry::Refuse(Not::Changed) => {
                let why = "Something changed since you were shown this. Look at what is different, and agree again.";
                return Err(Fault::conflict(why).with(json!({ "changed": differ })));
            }
            _ => {}
        }
        let mut p = project_of(tx, &d)?;
        let me = AgreedBy { by: tx.actor().author(), at: tx.now() };
        let mut did = 0;
        if ask(tx.level(&p.scope())? >= Level::Write, d.goal_done.is_some()) == Carry::Now {
            p = change_goal(tx, &d, &p)?;
            d.goal_done = Some(me.clone());
            did += 1;
        }
        let trusted = tx.is_trusted(&p.scope(), &d.origin)?;
        let mut told = Vec::new();
        for (t, a) in all {
            if a.done.is_none() && ask(a.may_change || a.is_untouched(), false) == Carry::Now {
                did += u32::from(!a.is_untouched());
                told.extend(carry_out(tx, &d, &p, &t, &a, trusted)?);
            }
        }
        // After the rest, because a new ticket can come after one that was there.
        if ask(may_create(tx, &p, &d)?, d.new_done.is_some() || d.new.is_empty()) == Carry::Now {
            d.made = bulk::apply(tx, p.teams.first(), creates(&d))?.tickets.into_iter().map(|t| t.id).collect();
            d.new_done = Some(me);
            did += 1;
        }
        if did == 0 {
            let why = "You may change none of what is left here. It waits for someone who can.";
            return Err(Fault::refuse(RefusalCode::Forbidden, why));
        }
        d.begun = d.begun.or(Some(tx.seq()));
        let rest = tx.as_system("whether anything is left, whoever can see it", |tx| {
            let all = affected(tx, &d)?;
            Ok(d.goal_done.is_none() || d.new_done.is_none() && !d.new.is_empty() || left(&d, &all).next().is_some())
        })?;
        d.state = if rest { DirectionState::Partly } else { DirectionState::Agreed };
        tx.put(&d)?;
        for c in told {
            tx.emit(&c.0, &subject(&c.1.ticket), &c.1)?;
        }
        let e = Agreed { direction: d.id.clone(), project: d.project.clone(), rest };
        tx.emit(&p.scope(), &d.subject(), &e)?;
        show(tx, d)
    }
}
fn change_goal(tx: &mut Tx, d: &Direction, p: &Project) -> Result<Project, Fault> {
    let set = match d.kind {
        DirectionKind::NewGoal => ProjectFields { goal: Some(d.goal.clone()), ..Default::default() },
        DirectionKind::Stop => ProjectFields { state: Some(ProjectState::Paused), ..Default::default() },
        DirectionKind::GoOn => ProjectFields { state: Some(ProjectState::Active), ..Default::default() },
    };
    let i = projects::EditIn { project: p.id.clone(), name: None, teams: None, set, clear: vec![] };
    projects::edit(tx, i, Some(d))
}
/// What those who work on a ticket are told.
fn message(d: &Direction, p: &Project, (ticket, fate, work): (&str, Fate, WorkOn), by: &str, may_read: bool) -> String {
    let what = match d.kind {
        _ if !may_read => "The goal that this ticket serves was changed.".to_owned(),
        DirectionKind::NewGoal => format!("{by} changed the goal of {}. It is now:\n{}", p.name, p.goal),
        DirectionKind::Stop => format!("{by} stopped work on {}.", p.name),
        DirectionKind::GoOn => format!("{by} took up work on {} again. Its goal is:\n{}", p.name, p.goal),
    };
    let why = if may_read { format!("\n\nWhy: {}", d.why) } else { String::new() };
    let becomes = match fate {
        Fate::Keep | Fate::Back => "stays as it was",
        Fate::Rewrite => "says something else now, so read it again",
        Fate::Aside => "was set aside",
        Fate::Cancel => "was cancelled",
    };
    let then = match work {
        WorkOn::GoOn => "Go on with it, and check first whether what you have done still fits.",
        WorkOn::Stop => "Stop here. What you made is kept.",
        WorkOn::StartOver => "Start over from what it says now, and do not build on what was made before.",
    };
    format!("{what}{why}\n\nThe ticket {ticket} {becomes}. {then}")
}
fn carry_out(
    tx: &mut Tx,
    d: &Direction,
    p: &Project,
    t: &Ticket,
    a: &Affected,
    trusted: bool,
) -> Result<Option<(Scope, Carried)>, Fault> {
    const WHY: &str = "what a person agreed to and may do was checked before";
    let do_it = workers(tx);
    let me = tx.actor().author();
    let by = tx.get::<Member>(&me.member)?.map_or_else(|| "Someone".into(), |m| m.name);
    // All of them, because those that the person cannot see should know as well.
    let runs = tx.as_system(WHY, |tx| (do_it.runs)(tx, &t.id))?;
    let live: Vec<&RunAbout> = runs.iter().filter(|r| !r.is_over).collect();
    if a.is_untouched() && live.is_empty() {
        return Ok(None);
    }
    let mut out = CarriedOut {
        by: me,
        at: tx.now(),
        holder: None,
        runs: vec![],
        problem: None,
        told: outside(tx, t, &live)?,
        heard_at: None,
    };
    let before = if a.fate == Fate::Back { stopped(tx, t)?.and_then(|p| p.done) } else { None };
    if a.fate == Fate::Rewrite {
        let set =
            Fields { description: a.new_description.clone(), criteria: a.new_criteria.clone(), ..Default::default() };
        ops::update(tx, UpdateIn { ticket: t.id.clone(), title: a.new_title.clone(), set, clear: vec![] })?;
    }
    for r in live {
        let agent = r.agent.clone().unwrap_or_default();
        let may_read = tx.level_for(&Actor::member(&agent, "system"), &p.scope())? >= Level::Read;
        let text = message(d, p, (&t.id, a.fate, a.work), &by, may_read);
        let may_stop = a.runs.iter().any(|s| s.id == r.id && s.may_stop);
        tx.as_system(WHY, |tx| match a.work {
            WorkOn::StartOver if may_stop => {
                match (do_it.again)(tx, &r.id, &text)? {
                    Ok(new) => out.runs.push(new),
                    Err(why) => out.problem = Some(why),
                }
                Ok(())
            }
            WorkOn::Stop if may_stop => {
                (do_it.tell)(tx, &r.id, &text, !trusted)?;
                // One that somebody had paused before stays theirs to continue.
                if (do_it.pause)(tx, &r.id)? {
                    out.runs.push(r.id.clone());
                }
                Ok(())
            }
            _ => (do_it.tell)(tx, &r.id, &text, !trusted),
        })?;
    }
    let mut now = tx.get::<Ticket>(&t.id)?.ok_or_else(|| Fault::not_found("such ticket"))?;
    if a.work != WorkOn::GoOn && now.category.is_held() {
        out.holder = now.hold.as_ref().map(|h| h.holder.clone());
        let home = Some(now.home.clone()).filter(|h| !h.is_empty());
        life::enter(tx, &mut now, Category::NotStarted, Cause::HoldEnded, home)?;
        if let Some(holder) = out.holder.clone() {
            tx.emit(&now.scope(), &now.subject(), &said::Released { ticket: now.id.clone(), holder })?;
        }
    }
    match a.fate {
        Fate::Keep | Fate::Rewrite => {}
        Fate::Aside if now.category == Category::Backlog => {}
        Fate::Aside => life::enter(tx, &mut now, Category::Backlog, Cause::Planned, None)?,
        Fate::Cancel => drop(life::close(tx, now, Category::Cancelled, Cause::Cancelled, Some(d.why.clone()), None)?),
        Fate::Back => {
            if now.category == Category::Cancelled {
                now = life::reopen(tx, now, None)?;
            } else if now.category == Category::Backlog {
                life::enter(tx, &mut now, Category::NotStarted, Cause::Planned, None)?;
            }
            if let Some(b) = before {
                take_up(tx, d, p, a, now, &b, &by, &mut out)?;
            }
        }
    }
    let holder = out.holder.clone().or_else(|| t.hold.as_ref().map(|h| h.holder.clone()));
    let part = tx.get::<DirectionPart>(&(d.id.clone(), t.id.clone()))?;
    let mut part = match part {
        Some(p) => p,
        None => DirectionPart {
            direction: d.id.clone(),
            ticket: t.id.clone(),
            place: t.scope(),
            seq: 0,
            fate: a.fate,
            work: a.work,
            title: None,
            description: None,
            criteria: None,
            done: None,
            origin: tx.origin(&t.scope(), &[], None)?,
        },
    };
    part.seq = tx.seq();
    part.done = Some(out);
    tx.as_system("what happened is recorded, also by someone who may only tell them", |tx| tx.put(&part))?;
    let e = Carried { direction: d.id.clone(), ticket: t.id.clone(), fate: a.fate, work: a.work, holder };
    Ok(Some((t.scope(), e)))
}
/// The agent that holds a ticket, unless it does so in a run, which is told directly.
fn outside(v: &View, t: &Ticket, live: &[&RunAbout]) -> Result<Option<String>, Fault> {
    let Some(h) = &t.hold else { return Ok(None) };
    let is_agent = v.get::<Member>(&h.holder)?.is_some_and(|m| m.kind == MemberKind::Agent);
    Ok((is_agent && live.iter().all(|r| r.agent.as_ref() != Some(&h.holder))).then(|| h.holder.clone()))
}
/// Lets the runs that were stopped go on, and gives the ticket back to the agent that had it.
#[allow(clippy::too_many_arguments)]
fn take_up(
    tx: &mut Tx,
    d: &Direction,
    p: &Project,
    a: &Affected,
    mut t: Ticket,
    before: &CarriedOut,
    by: &str,
    out: &mut CarriedOut,
) -> Result<(), Fault> {
    let do_it = workers(tx);
    let runs = (do_it.runs)(tx, &t.id)?;
    let trusted = tx.is_trusted(&p.scope(), &d.origin)?;
    for r in runs.iter().filter(|r| before.runs.contains(&r.id) && r.is_paused) {
        if !r.may_stop {
            out.problem = Some("The run that was stopped needs someone who manages it to go on.".into());
            continue;
        }
        let agent = r.agent.clone().unwrap_or_default();
        let actor = Actor::member(&agent, "system");
        let mut text = message(d, p, (&t.id, a.fate, a.work), by, tx.level_for(&actor, &p.scope())? >= Level::Read);
        tx.as_system("they may let this run go on", |tx| {
            if let Err(why) = (do_it.resume)(tx, &r.id)? {
                out.problem = Some(why);
                return Ok(());
            }
            out.runs.push(r.id.clone());
            let had_it = before.holder.as_ref() == Some(&agent) && t.hold.is_none();
            if had_it && t.is_ready(tx.now()) && tx.level_for(&actor, &t.scope())? >= Level::Write {
                let length = life::duration(tx, &t, &agent, None)?;
                life::give(tx, &mut t, agent.clone(), length, false)?;
                life::enter(tx, &mut t, Category::InProgress, Cause::Claimed, None)?;
                let e = said::Claimed { ticket: t.id.clone(), holder: agent.clone(), epoch: t.claims };
                tx.emit(&t.scope(), &t.subject(), &e)?;
                text += &format!(" You hold the ticket again, with the epoch {}.", t.claims);
            }
            (do_it.tell)(tx, &r.id, &text, !trusted)
        })?;
    }
    Ok(())
}

/// So long what was changed is news to an agent.
const NEWS: u64 = 7 * 86_400_000;
/// What a change of direction means for a ticket that an agent held.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ChangedForMe {
    pub direction: String,
    pub ticket: String,
    pub fate: Fate,
    pub work: WorkOn,
    /// What changed, why, and what to do now.
    pub say: String,
    pub at: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AllChangedForMe {
    pub items: Vec<ChangedForMe>,
}
/// What an agent has yet to hear, the latest first, and only the latest for each ticket.
pub fn untold(v: &View, agent: &str) -> Result<Vec<ChangedForMe>, Fault> {
    let reader = Actor::member(agent, "system");
    v.as_system("it held the ticket when this was agreed to", |v| {
        let mut all: Vec<ChangedForMe> = Vec::new();
        for part in v.by::<DirectionPart>("untold", &(agent,), None, 50)?.items {
            let Some(done) = part.done.filter(|d| d.at + NEWS > v.now()) else { continue };
            if all.iter().any(|x| x.ticket == part.ticket) {
                continue;
            }
            let d = load(v, &part.direction)?;
            let p = project_of(v, &d)?;
            let by = v.get::<Member>(&done.by.member)?.map_or_else(|| "Someone".into(), |m| m.name);
            // Words from outside that nobody accepted are not passed on as what a person says.
            let may_read = v.level_for(&reader, &p.scope())? >= Level::Read && v.is_trusted(&p.scope(), &d.origin)?;
            let mut say = message(&d, &p, (&part.ticket, part.fate, part.work), &by, may_read);
            if part.work == WorkOn::Stop {
                say += " Do not push more or open a pull request for it. Take other work with tickets.claim_next.";
            }
            let (fate, work) = (part.fate, part.work);
            all.push(ChangedForMe { direction: d.id, ticket: part.ticket, fate, work, say, at: done.at });
        }
        Ok(all)
    })
}
/// Notes that an agent got to know it, with anything older about the same ticket.
pub fn note_heard(tx: &mut Tx, agent: &str, direction: &str) -> Result<(), Fault> {
    let now = tx.now();
    tx.as_system("only that it was told", |tx| {
        let all = tx.by::<DirectionPart>("untold", &(agent,), None, usize::MAX)?.items;
        let of_this = all.iter().filter(|p| p.direction == direction);
        let tickets: BTreeMap<String, u64> = of_this.map(|p| (p.ticket.clone(), p.seq)).collect();
        for mut part in all {
            if tickets.get(&part.ticket).is_none_or(|seq| part.seq > *seq) {
                continue;
            }
            let Some(done) = part.done.as_mut() else { continue };
            done.heard_at = Some(now);
            tx.put(&part)?;
            let e = HeardOf { direction: part.direction.clone(), ticket: part.ticket.clone() };
            tx.emit(&part.place, &subject(&part.ticket), &e)?;
        }
        Ok(())
    })
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChangedForMeIn {}
operation!(Mine: ChangedForMeIn => AllChangedForMe, "directions.mine", "What changed for your tickets", "What a change of direction within a week means for tickets that you held, and that you have not said you read. Empty for people. With MCP it comes with the next answer by itself.");
impl Query for Mine {
    fn run(v: &View, _: ChangedForMeIn) -> Result<AllChangedForMe, Fault> {
        Ok(AllChangedForMe { items: untold(v, &v.actor().member)? })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeardChangeIn {
    /// Those of `directions.mine` that you read.
    pub directions: Vec<String>,
}
operation!(Heard: HeardChangeIn => AllChangedForMe, "directions.heard", "Say which changes you read", "Says that you read what changed, from `directions.mine`, so that people see whom it reached. Answers with what is left. With MCP this happens by itself.");
impl Command for Heard {
    fn run(tx: &mut Tx, i: HeardChangeIn) -> Result<AllChangedForMe, Fault> {
        let me = tx.actor().member.clone();
        for d in &i.directions {
            note_heard(tx, &me, d)?;
        }
        Mine::run(tx, ChangedForMeIn {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DirectionDropIn")]
pub struct DropIn {
    pub direction: String,
}
operation!(Drop: DropIn => Direction, "directions.drop", "Drop a change of direction", "Gives up what has not happened yet. What someone agreed to before stays as it is.");
impl Command for Drop {
    fn run(tx: &mut Tx, i: DropIn) -> Result<Direction, Fault> {
        let mut d = open(tx, &i.direction)?;
        tx.require(&place(&d.project), Level::Write)?;
        d.state = if d.begun.is_some() { DirectionState::Agreed } else { DirectionState::Dropped };
        tx.put(&d)?;
        tx.emit(&place(&d.project), &d.subject(), &Dropped { direction: d.id.clone() })?;
        Ok(d)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DirectionsIn")]
pub struct ListIn {
    pub project: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Directions")]
pub struct ListOut {
    /// Those that wait for someone to agree, the latest first.
    pub open: Vec<DirectionOut>,
    /// What the goal was over time, the latest first, with who changed it and why.
    pub goals: Vec<GoalVersion>,
    /// Changes of direction that are over, the latest first.
    pub earlier: Vec<Direction>,
}
operation!(List: ListIn => ListOut, "directions.list", "Changes of direction", "What was wanted of a project over time: each version of its goal, who changed it and why, and the changes of direction that wait for someone to agree.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<ListOut, Fault> {
        let p = v.get::<Project>(&i.project)?.ok_or_else(|| Fault::not_found("such project"))?;
        let all = v.by::<Direction>("project", &(&p.id,), None, 200)?.items;
        let mut out = ListOut { open: vec![], goals: vec![], earlier: vec![] };
        for d in all {
            let o = if d.is_open() { Some(show(v, d.clone())?) } else { None };
            match o {
                Some(o) if o.direction.is_open() => out.open.push(o),
                Some(o) => out.earlier.push(o.direction),
                None => out.earlier.push(d),
            }
        }
        out.goals = v.list::<GoalVersion>(&(&p.id,), None, 200)?.items;
        if out.goals.is_empty() && !p.goal.is_empty() {
            out.goals.push(first(&p));
        }
        Ok(out)
    }
}
/// The goal that a project had before anyone changed it.
fn first(p: &Project) -> GoalVersion {
    GoalVersion {
        project: p.id.clone(),
        seq: 0,
        goal: p.goal.clone(),
        by: p.created_by.clone(),
        at: p.created_at,
        why: None,
        direction: None,
        origin: p.origin.clone(),
    }
}
/// Keeps what the goal was. Called with the project before and after its goal changed.
pub(crate) fn goal_changed(tx: &mut Tx, old: &Project, new: &Project, d: Option<&Direction>) -> Result<(), Fault> {
    if tx.list::<GoalVersion>(&(&old.id,), None, 1)?.items.is_empty() && !old.goal.is_empty() {
        tx.put(&first(old))?;
    }
    tx.put(&GoalVersion {
        seq: tx.seq(),
        by: tx.actor().author(),
        at: tx.now(),
        why: d.map(|d| d.why.clone()),
        direction: d.map(|d| d.id.clone()),
        origin: tx.origin(&new.scope(), &[&new.goal, d.map_or("", |d| &d.why)], Some(&new.origin))?,
        ..first(new)
    })
}

/// Changes of direction that wait for the reader in particular: they lead the project, manage it,
/// proposed it, or manage a team that what is left belongs to.
pub fn for_reader(v: &View) -> Result<Vec<DirectionOut>, Fault> {
    let me = v.actor().member.clone();
    let mut all = Vec::new();
    for d in v.by::<Direction>("open", &(true,), None, 200)?.items {
        let o = show(v, d)?;
        if o.yours == 0 {
            continue;
        }
        let p = project_of(v, &o.direction)?;
        let mut theirs =
            p.lead.as_ref() == Some(&me) || o.direction.by.member == me || v.level(&p.scope())? >= Level::Manage;
        let teams: BTreeSet<&String> =
            o.tickets.iter().filter(|a| a.done.is_none() && a.may_change).map(|a| &a.ticket.team).collect();
        for t in teams {
            theirs |= v.level(&Scope::team(t))? >= Level::Manage;
        }
        if theirs {
            all.push(o);
        }
    }
    Ok(all)
}
/// The places whose managers can do what is left. Called as the system.
pub fn waits_at(v: &View, d: &Direction) -> Result<BTreeSet<Scope>, Fault> {
    let all = affected(v, d)?;
    let mut places: BTreeSet<Scope> = left(d, &all).map(|(t, _)| t.scope()).collect();
    if d.goal_done.is_none() {
        places.insert(place(&d.project));
    }
    if d.new_done.is_none() && !d.new.is_empty() {
        let p = project_of(v, d)?;
        places.extend(d.new.iter().map(|n| Scope::team(&new_team(&p, n))));
    }
    Ok(places)
}
/// The last time a goal was changed or stopped in a way that reached this ticket, in words for
/// whoever begins on it.
pub(crate) fn lately(v: &View, t: &Ticket) -> Result<Option<(String, String)>, Fault> {
    let Some(p) = v.by::<DirectionPart>("done", &(&t.id,), None, 1)?.items.pop() else { return Ok(None) };
    let Some(d) = v.get::<Direction>(&p.direction)? else { return Ok(None) };
    let what = match d.kind {
        DirectionKind::NewGoal => format!("The goal became: {}", d.goal),
        DirectionKind::Stop => "Work on the goal was stopped.".into(),
        DirectionKind::GoOn => "Work on the goal was taken up again.".into(),
    };
    let work = match p.work {
        WorkOn::GoOn => "",
        WorkOn::Stop => "\nWork on this ticket was stopped then. What was made is kept.",
        WorkOn::StartOver => "\nWork on this ticket starts over. Do not build on what was made before.",
    };
    Ok(Some((format!("{what}\nWhy: {}{work}", d.why), d.subject())))
}
