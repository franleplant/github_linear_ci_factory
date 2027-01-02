//! Projects with a goal and an end, the larger goals they serve, how far they have come, and when
//! they are likely to be done (PLAN-6 to PLAN-9).
//!
//! Each project is a place of its own. Its teams are given access to it, so it can span teams, and
//! people see in it only the tickets they could see anyway.

use crate::dates::{self, DAY};
use crate::direction::Direction;
use crate::first::{self, PutFirst};
use crate::model::*;
use crate::ops::{self, briefs};
use crate::outcome::{Ended, GoalOutcome};
use crate::slip::{self, Lateness, Slip, TargetMoved, TicketLeftOut};
use crate::standing::{Count, Movement, typed, typed_goal};
use crate::{links, operation, views};
use kernel::access::{Grant, Place};
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use rules::access::Visibility;
use rules::plan;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProjectState {
    /// Agreed on and not begun.
    #[default]
    Planned,
    Active,
    Paused,
    Done,
    Cancelled,
}
impl ProjectState {
    pub fn over(self) -> bool {
        matches!(self, ProjectState::Done | ProjectState::Cancelled)
    }
}
/// How the lead says it is going. What the numbers say is shown beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    OnTrack,
    AtRisk,
    OffTrack,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Milestone {
    /// Leave it out for a new one.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// `YYYY-MM-DD`.
    #[serde(default)]
    pub date: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Project {
    pub id: String,
    pub name: String,
    /// What should be true when it is done.
    pub goal: String,
    /// The teams that work on it, the one that leads it first.
    pub teams: Vec<String>,
    pub lead: Option<String>,
    pub state: ProjectState,
    pub start: Option<String>,
    pub target: Option<String>,
    pub milestones: Vec<Milestone>,
    /// The larger goal it serves.
    pub initiative: Option<String>,
    /// Projects that have to be done before this one can be.
    pub after: Vec<String>,
    /// From the latest update.
    pub health: Option<Health>,
    pub created_by: Author,
    pub created_at: u64,
    pub changed_at: u64,
    pub ended_at: Option<u64>,
    /// Who set its state, and when. Absent if nobody has since it was created.
    #[serde(default)]
    pub state_by: Option<Author>,
    #[serde(default)]
    pub state_at: Option<u64>,
    /// How many customers want it.
    #[serde(default)]
    pub wanted: u32,
    pub origin: Origin,
}
pub fn place(id: &str) -> Scope {
    Scope(format!("project:{id}"))
}
impl Record for Project {
    const TABLE: &'static str = "project";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        place(&self.id)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let name = self.name.to_lowercase();
        let mut all = vec![index("over", (self.state.over(), &name))];
        all.extend(self.teams.iter().map(|t| index("team", (t, self.state.over(), &name))));
        all.extend(self.initiative.iter().map(|i| index("initiative", (i, &name))));
        all.extend(self.after.iter().map(|a| index("after", (a, &self.id))));
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// What the lead tells everyone now and then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ProjectReport {
    pub project: String,
    pub seq: u64,
    pub at: u64,
    pub by: Author,
    pub health: Health,
    pub text: String,
    pub origin: Origin,
}
impl Record for ProjectReport {
    const TABLE: &'static str = "project_update";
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
/// A larger goal that several projects serve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Initiative {
    pub id: String,
    pub name: String,
    pub goal: String,
    pub owner: String,
    pub target: Option<String>,
    pub over: bool,
    /// Who marked it as over.
    #[serde(default)]
    pub over_by: Option<Author>,
    pub created_at: u64,
    pub origin: Origin,
}
fn initiative_place(id: &str) -> Scope {
    Scope(format!("initiative:{id}"))
}
impl Record for Initiative {
    const TABLE: &'static str = "initiative";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        initiative_place(&self.id)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
crate::events! {
    ProjectCreated "project.created" "A project was created." { project: String }
    ProjectChanged "project.changed" "A project was edited." { project: String, fields: Vec<String> }
    ProjectEnded "project.ended" "A project was done or cancelled." { project: String, state: ProjectState }
    ProjectUpdate "project.update_posted" "Someone said how a project is going." { project: String, health: Health }
    InitiativeCreated "initiative.created" "A larger goal for projects was created." { initiative: String }
    InitiativeChanged "initiative.changed" "A larger goal for projects was edited." { initiative: String }
}
impl Project {
    pub fn subject(&self) -> String {
        format!("project:{}", self.id)
    }
}

/// Whether a ticket of this team can be put into this project.
pub fn check(v: &View, team: &str, id: &str) -> Result<(), Fault> {
    let p = v.get::<Project>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such project"))?;
    if !p.teams.iter().any(|t| t == team) {
        return Err(Fault::invalid(format!(
            "The team {team} does not work on {}. Add it to the project first.",
            p.name
        )));
    }
    if p.state.over() {
        return Err(Fault::conflict(format!("{} is over. Open it again first, or choose another project.", p.name)));
    }
    Ok(())
}
pub fn check_milestone(v: &View, project: Option<&String>, id: &str) -> Result<(), Fault> {
    let Some(p) = project else {
        return Err(Fault::invalid("A milestone belongs to a project. Say which project the ticket is in."));
    };
    let p = v.get::<Project>(p)?.ok_or_else(|| Fault::not_found("such project"))?;
    if p.milestones.iter().any(|m| m.id == id) {
        Ok(())
    } else {
        Err(Fault::not_found("such milestone in this project"))
    }
}
pub(crate) fn load(v: &View, id: &str) -> Result<Project, Fault> {
    v.get::<Project>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such project"))
}
fn name(s: &str) -> Result<String, Fault> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > 200 {
        return Err(Fault::invalid("Give it a name of up to 200 characters."));
    }
    Ok(s.into())
}

/// Who may see something that these teams work on: only those who may see the most closed of them.
fn seen_by(v: &View, teams: &[String]) -> Result<Visibility, Fault> {
    let mut seen = Visibility::Organization;
    for t in teams {
        let p = v.get::<Place>(&Scope::team(t).0)?.ok_or_else(|| Fault::not_found("such team"))?;
        seen = match (seen, p.visibility) {
            (_, Visibility::Sealed) | (Visibility::Sealed, _) => Visibility::Sealed,
            (_, Visibility::Private) | (Visibility::Private, _) => Visibility::Private,
            _ => Visibility::Organization,
        };
    }
    Ok(seen)
}
/// Makes a place that these teams can write to and `me` manages, if anyone does. It is private if one of the teams
/// is.
pub(crate) fn make_place(
    tx: &mut Tx,
    scope: &Scope,
    name: &str,
    teams: &[String],
    me: Option<&str>,
) -> Result<(), Fault> {
    let visibility = seen_by(tx, teams)?;
    tx.as_system("whoever creates something manages it, and its teams work on it", |tx| {
        tx.put(&Place { scope: scope.clone(), name: name.into(), visibility })?;
        for t in teams {
            tx.put(&Grant { scope: scope.clone(), subject: Subject::Team(t.clone()), level: Level::Write })?;
        }
        if let Some(me) = me {
            tx.put(&Grant { scope: scope.clone(), subject: Subject::Member(me.into()), level: Level::Manage })?;
        }
        Ok(())
    })
}
pub(crate) fn rename_place(tx: &mut Tx, scope: &Scope, name: &str) -> Result<(), Fault> {
    tx.as_system("the place is called what the project is called", |tx| {
        if let Some(mut place) = tx.get::<Place>(&scope.0)? {
            place.name = name.into();
            tx.put(&place)?;
        }
        Ok(())
    })
}
pub(crate) fn leave_milestones(tx: &mut Tx, project: &str, gone: &[String]) -> Result<(), Fault> {
    if gone.is_empty() {
        return Ok(());
    }
    tx.as_system("tickets of a milestone that is gone stay in the project", |tx| {
        for t in tx.by::<Ticket>("project", &(project,), None, usize::MAX)?.items {
            if t.milestone.as_ref().is_some_and(|m| gone.contains(m)) {
                ops::edit(tx, t, |t| t.milestone = None)?;
            }
        }
        Ok(())
    })
}

/// What can be set on a project. What is left out stays as it is.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct ProjectFields {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// The person who leads it. They can change it from then on, if whoever names them may give access.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lead: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<ProjectState>,
    /// `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// All of its milestones. Those with a known identifier keep their tickets.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub milestones: Option<Vec<Milestone>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initiative: Option<String>,
    /// All the projects that have to be done before this one can be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Vec<String>>,
}
fn apply(tx: &mut Tx, p: &mut Project, f: ProjectFields) -> Result<(), Fault> {
    if let Some(g) = f.goal {
        if g.len() > 50_000 {
            return Err(Fault::invalid("A goal has at most 50,000 bytes. Put longer text in a document."));
        }
        p.goal = g;
    }
    if let Some(l) = f.lead {
        if !tx.get::<Member>(&l)?.is_some_and(|m| m.active) {
            return Err(Fault::not_found("such active member"));
        }
        p.lead = Some(l);
    }
    for (to, date) in [(&mut p.start, f.start), (&mut p.target, f.target)] {
        if let Some(d) = date {
            dates::parse(&d)?;
            *to = Some(d);
        }
    }
    if let (Some(s), Some(t)) = (&p.start, &p.target)
        && s > t
    {
        return Err(Fault::invalid("The start is after the target date. Correct one of them."));
    }
    if let Some(all) = f.milestones {
        if all.len() > 50 {
            return Err(Fault::invalid("A project has at most 50 milestones."));
        }
        let mut new = Vec::new();
        for m in all {
            if let Some(d) = &m.date {
                dates::parse(d)?;
            }
            let known = p.milestones.iter().any(|o| o.id == m.id);
            let id = if known { m.id } else { tx.new_id()[..6].to_owned() };
            new.push(Milestone { id, name: name(&m.name)?, date: m.date });
        }
        p.milestones = new;
    }
    if let Some(i) = f.initiative {
        tx.get::<Initiative>(&i)?.ok_or_else(|| Fault::not_found("such initiative"))?;
        p.initiative = Some(i);
    }
    if let Some(mut after) = f.after {
        after.sort();
        after.dedup();
        for a in after.iter().filter(|a| !p.after.contains(a)) {
            let other = load(tx, a)?;
            if waits_on(tx, a, &p.id)? {
                return Err(Fault::conflict(format!(
                    "{} already waits on {}, so neither could be done first. Remove that link before you add this one.",
                    other.name, p.name
                )));
            }
        }
        p.after = after;
    }
    if let Some(s) = f.state {
        p.state = s;
        p.ended_at = if s.over() { p.ended_at.or(Some(tx.now())) } else { None };
    }
    Ok(())
}
/// Whoever is to lead a project can change it. Only someone who may give access to it gives them that.
fn let_lead_write(tx: &mut Tx, p: &Project) -> Result<(), Fault> {
    let Some(lead) = &p.lead else { return Ok(()) };
    if tx.level(&p.scope())? < Level::Manage
        || tx.level_for(&Actor::member(lead, "system"), &p.scope())? >= Level::Write
    {
        return Ok(());
    }
    tx.put(&Grant { scope: p.scope(), subject: Subject::Member(lead.clone()), level: Level::Write })
}
/// Whether `from` has to come after `on`, directly or through others.
fn waits_on(tx: &mut Tx, from: &str, on: &str) -> Result<bool, Fault> {
    tx.as_system("a circle through projects the actor cannot see is still a circle", |v| {
        let mut ids = vec![from.to_owned()];
        let mut waits: Vec<Vec<usize>> = Vec::new();
        while let Some(id) = ids.get(waits.len()).cloned() {
            let after = v.get::<Project>(&id)?.map(|p| p.after).unwrap_or_default();
            let mut to = Vec::new();
            for a in after {
                to.push(ids.iter().position(|i| *i == a).unwrap_or_else(|| {
                    ids.push(a);
                    ids.len() - 1
                }));
            }
            waits.push(to);
        }
        Ok(ids.iter().position(|i| i == on).is_some_and(|on| plan::closes_circle(&waits, on, 0)))
    })
}

operation!(Create: CreateIn => Project, "projects.create", "New project", "Creates a project for one or more teams, with a goal and, if you like, dates, milestones, and projects that come first.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateIn {
    pub name: String,
    /// The team that leads it first, then others that work on it.
    pub teams: Vec<String>,
    #[serde(flatten)]
    pub set: ProjectFields,
}
impl Command for Create {
    fn run(tx: &mut Tx, i: CreateIn) -> Result<Project, Fault> {
        let Some(first) = i.teams.first() else {
            return Err(Fault::invalid("Say which team leads the project."));
        };
        tx.require(&Scope::team(first), Level::Write)?;
        for t in &i.teams {
            tx.require(&Scope::team(t), Level::Read)?;
        }
        let me = tx.actor().member.clone();
        let id = tx.new_id()[..8].to_owned();
        let name = name(&i.name)?;
        make_place(tx, &place(&id), &name, &i.teams, Some(&me))?;
        let mut p = Project {
            origin: tx.origin(&place(&id), &[], None)?,
            id,
            name,
            goal: String::new(),
            teams: i.teams,
            lead: None,
            state: ProjectState::Planned,
            start: None,
            target: None,
            milestones: vec![],
            initiative: None,
            after: vec![],
            health: None,
            created_by: tx.actor().author(),
            created_at: tx.now(),
            changed_at: tx.now(),
            ended_at: None,
            state_by: None,
            state_at: None,
            wanted: 0,
        };
        apply(tx, &mut p, i.set)?;
        let_lead_write(tx, &p)?;
        p.origin = tx.origin(&p.scope(), &[&p.name, &p.goal], None)?;
        tx.put(&p)?;
        tx.emit(&p.scope(), &p.subject(), &ProjectCreated { project: p.id.clone() })?;
        crate::late::watch(tx, &p.id)?;
        Ok(p)
    }
}

operation!(Edit: EditIn => Project, "projects.edit", "Edit project", "Changes what you give and leaves the rest. Tickets in a milestone that you leave out stay in the project.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditIn {
    pub project: String,
    #[serde(default)]
    pub name: Option<String>,
    /// All of its teams, the one that leads it first.
    #[serde(default)]
    pub teams: Option<Vec<String>>,
    #[serde(flatten)]
    pub set: ProjectFields,
    /// Fields to empty: `lead`, `start`, `target`, `initiative`.
    #[serde(default)]
    pub clear: Vec<String>,
}
impl Command for Edit {
    fn run(tx: &mut Tx, i: EditIn) -> Result<Project, Fault> {
        edit(tx, i, None)
    }
}
/// Edits a project, maybe because of a change of direction (PLAN-16).
pub(crate) fn edit(tx: &mut Tx, i: EditIn, because: Option<&Direction>) -> Result<Project, Fault> {
    let mut p = load(tx, &i.project)?;
    let was_like = p.clone();
    tx.require(&p.scope(), Level::Write)?;
    let before = serde_json::to_value(&p)?;
    let (was, had) = (p.state, p.milestones.clone());
    for c in &i.clear {
        match c.as_str() {
            "lead" => p.lead = None,
            "start" => p.start = None,
            "target" => p.target = None,
            "initiative" => p.initiative = None,
            other => return Err(Fault::invalid(format!("\"{other}\" cannot be emptied."))),
        }
    }
    if let Some(n) = &i.name {
        p.name = name(n)?;
    }
    if let Some(teams) = i.teams {
        if teams.is_empty() {
            return Err(Fault::invalid("A project needs a team that leads it."));
        }
        // Its teams can write to it, so this gives and takes access.
        tx.require(&p.scope(), Level::Manage)?;
        let new: Vec<String> = teams.iter().filter(|t| !p.teams.contains(t)).cloned().collect();
        for t in &new {
            tx.require(&Scope::team(t), Level::Read)?;
            tx.put(&Grant { scope: p.scope(), subject: Subject::Team(t.clone()), level: Level::Write })?;
        }
        // It closes with a team that is closed, and never opens up by itself.
        let seen = seen_by(tx, &new)?;
        if let Some(mut place) = tx.get::<Place>(&p.scope().0)?
            && seen != Visibility::Organization
            && place.visibility != Visibility::Sealed
        {
            place.visibility = seen;
            tx.put(&place)?;
        }
        let gone: Vec<String> = p.teams.iter().filter(|t| !teams.contains(t)).cloned().collect();
        for t in &gone {
            let key = (p.scope().0, "team".to_owned(), t.clone());
            if let Some(g) = tx.get::<Grant>(&key)? {
                tx.remove(&g)?;
            }
        }
        tx.as_system("tickets of a team that no longer works on it leave the project", |tx| {
            for t in tx.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items {
                if gone.contains(&t.team) {
                    ops::edit(tx, t, |t| (t.project, t.milestone) = (None, None))?;
                }
            }
            Ok(())
        })?;
        p.teams = teams;
    }
    let says = i.set.state.is_some();
    // The day has come to look again, and saying the same as before answers that.
    let looked = says && crate::look_again::of(tx, &p.id)?.is_some_and(|l| l.due);
    apply(tx, &mut p, i.set)?;
    if p.lead != was_like.lead {
        let_lead_write(tx, &p)?;
    }
    if p.state != was && !matches!(p.state, ProjectState::Planned | ProjectState::Active) {
        crate::first::over(tx, &p)?;
    }
    if p.state != was {
        (p.state_by, p.state_at) = (Some(tx.actor().author()), Some(tx.now()));
    } else if says
        && crate::outcome::is_person(tx, &tx.actor().author())?
        && (looked || p.state.over() && crate::outcome::ended(tx, &p)? != Ended::Settled)
    {
        // An agent had said so, or the day had come to look again, and now a person says it.
        (p.state_by, p.state_at) = (Some(tx.actor().author()), Some(tx.now()));
    }
    let ended = p.state != was && p.state.over();
    let after = serde_json::to_value(&p)?;
    let fields: Vec<String> = after
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, v)| before.get(k) != Some(v))
        .map(|(k, _)| k.clone())
        .collect();
    if fields.is_empty() {
        return Ok(p);
    }
    if fields.iter().any(|f| f == "name") {
        rename_place(tx, &p.scope(), &p.name)?;
    }
    let gone: Vec<String> =
        had.into_iter().map(|m| m.id).filter(|id| !p.milestones.iter().any(|m| m.id == *id)).collect();
    leave_milestones(tx, &p.id, &gone)?;
    p.origin = tx.origin(&p.scope(), &[&p.name, &p.goal], Some(&p.origin))?;
    p.changed_at = tx.now();
    slip::target_moved(tx, &p.scope(), was_like.target.as_ref(), p.target.as_ref())?;
    if p.goal != was_like.goal {
        crate::direction::goal_changed(tx, &was_like, &p, because)?;
    }
    tx.put(&p)?;
    if p.state == ProjectState::Done
        && (p.state_at, &p.state_by) != (was_like.state_at, &was_like.state_by)
        && crate::outcome::ended(tx, &p)? == Ended::Settled
    {
        crate::outcome::settled(tx, &p)?;
    }
    if says && (looked || p.state.over()) && crate::outcome::is_person(tx, &tx.actor().author())? {
        crate::look_again::answered(tx, &p.id)?;
    }
    tx.emit(&p.scope(), &p.subject(), &ProjectChanged { project: p.id.clone(), fields })?;
    crate::late::watch(tx, &p.id)?;
    if ended {
        tx.emit(&p.scope(), &p.subject(), &ProjectEnded { project: p.id.clone(), state: p.state })?;
    }
    if p.state != was && p.wanted > 0 {
        crate::customers::moved(tx, &p.subject(), p.state.over())?;
    }
    Ok(p)
}

operation!(Post: PostIn => ProjectReport, "projects.post_update", "Post update", "Says how a project is going, for everyone who follows it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PostIn {
    pub project: String,
    pub health: Health,
    pub text: String,
}
impl Command for Post {
    fn run(tx: &mut Tx, i: PostIn) -> Result<ProjectReport, Fault> {
        let mut p = load(tx, &i.project)?;
        tx.require(&p.scope(), Level::Write)?;
        if i.text.trim().is_empty() || i.text.len() > 50_000 {
            return Err(Fault::invalid("Say how it is going, in at most 50,000 bytes."));
        }
        let u = ProjectReport {
            project: p.id.clone(),
            seq: tx.seq(),
            at: tx.now(),
            by: tx.actor().author(),
            health: i.health,
            origin: tx.origin(&p.scope(), &[&i.text], None)?,
            text: i.text,
        };
        tx.put(&u)?;
        p.health = Some(i.health);
        p.changed_at = tx.now();
        tx.put(&p)?;
        tx.emit(&p.scope(), &p.subject(), &ProjectUpdate { project: p.id.clone(), health: i.health })?;
        Ok(u)
    }
}

/// How far something has come, from what can be shown (PLAN-8).
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct HowFar {
    /// In percent. Merged changes and supported criteria count. A status someone set counts only for
    /// tickets that have neither. Estimates weigh, and a ticket without one counts as 1.
    pub percent: u32,
    pub tickets: u32,
    pub done: u32,
    /// Marked done, although not all of their criteria are supported by evidence.
    pub done_without_support: Vec<Brief>,
    /// Done, but only the agent that did it says so, or it says that something is left. They are counted as done.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_word: Vec<Brief>,
    pub criteria: u32,
    pub supported: u32,
    /// Pull requests that close these tickets, and how many of them merged.
    pub changes: u32,
    pub merged: u32,
    /// Tickets that are in places you cannot see. They are not counted above.
    pub hidden: u32,
}
fn weight(t: &Ticket) -> u64 {
    u64::from(t.estimate.unwrap_or(1)).max(1)
}
pub fn counts(t: &Ticket) -> bool {
    t.temporary_until.is_none() && !matches!(t.category, Category::Cancelled | Category::Duplicate)
}
pub fn progress(v: &View, all: &[Ticket], hidden: usize) -> Result<HowFar, Fault> {
    let mut p = HowFar { hidden: u32::try_from(hidden).unwrap_or(u32::MAX), ..HowFar::default() };
    // In millionths, so that adding up shares loses next to nothing.
    let (mut part, mut whole) = (0u128, 0u128);
    let len = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    for t in all.iter().filter(|t| counts(t)) {
        // Only how many there are is told, so that everyone who sees the ticket sees the same.
        let pulls = v.as_system("pull requests elsewhere count too", |v| links::closers(v, &t.id))?;
        let pulls: Vec<_> = pulls.iter().filter(|p| p.state != PullState::Closed).collect();
        let merged = pulls.iter().filter(|p| p.state == PullState::Merged).count();
        let supported = t.criteria.iter().filter(|c| c.supported).count();
        let done = t.category == Category::Done;
        let (a, b) = plan::credit(done, t.criteria.len() as u64, supported as u64, pulls.len() as u64, merged as u64);
        part += u128::from(weight(t)) * 1_000_000 * u128::from(a) / u128::from(b.max(1));
        whole += u128::from(weight(t)) * 1_000_000;
        p.tickets += 1;
        p.done += u32::from(done);
        p.criteria += len(t.criteria.len());
        p.supported += len(supported);
        p.changes += len(pulls.len());
        p.merged += len(merged);
        if done && supported < t.criteria.len() {
            p.done_without_support.push(t.brief(v.now()));
        } else if t.on_word().is_some() {
            p.on_word.push(t.brief(v.now()));
        }
    }
    p.percent = u32::try_from((part * 100).checked_div(whole).unwrap_or(0)).unwrap_or(0);
    Ok(p)
}

/// When it is likely to be done (PLAN-9).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Forecast {
    /// `YYYY-MM-DD`, if the coming weeks go like the good ones of the past.
    pub early: String,
    /// The same for the bad ones.
    pub late: String,
    /// What this rests on, in a sentence.
    pub because: String,
    /// The same in parts: the work that is left, the weeks looked at, whether they are of its teams
    /// because the project has too few of its own, and the project that has to be done first.
    pub left: u64,
    pub weeks: u32,
    pub of_teams: bool,
    pub once: Option<String>,
    /// More work on it now than did in any of those weeks. The early date counts on them to stay.
    #[serde(default)]
    pub more_hands: Option<MoreHands>,
    /// `YYYY-MM-DD`. Something that is left was put off until then, so it cannot be done before.
    #[serde(default)]
    pub not_before: Option<String>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
pub struct MoreHands {
    /// How many hold its tickets now and give signs of life.
    pub now: u32,
    /// How many began its tickets in the busiest of the weeks looked at.
    pub before: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct LikelyDelay {
    /// `ticket:…` or `project:…`.
    pub subject: String,
    pub title: String,
    /// In a sentence.
    pub why: String,
    /// The same in parts.
    pub cause: DelayCause,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DelayCause {
    /// This ticket is where it says, and so many more wait on it one after another.
    Chain { category: Category, behind: usize },
    /// It waits on so many unfinished tickets that are not in this project.
    Elsewhere(usize),
    /// This project has to be done first. Without days, nothing says when that will be.
    Project { early: Option<String>, late: Option<String> },
}
const WEEK: u64 = 7 * DAY;
const WEEKS: u64 = 12;

/// How much work of these tickets was finished in each of the past weeks, without the weeks before
/// the first ticket was there.
fn pace(all: &[Ticket], now: u64) -> Vec<u64> {
    let Some(first) = all.iter().map(|t| t.created_at).min() else { return Vec::new() };
    let known = (now.saturating_sub(first) / WEEK).min(WEEKS);
    let mut weeks = vec![0; usize::try_from(known).unwrap_or(0)];
    for t in all.iter().filter(|t| t.category == Category::Done) {
        let ago = now.saturating_sub(t.closed_at.unwrap_or(0)) / WEEK;
        if let Some(w) = usize::try_from(ago).ok().and_then(|a| weeks.get_mut(a)) {
            *w += weight(t);
        }
    }
    weeks
}
/// The tickets of its teams, which tell their pace where the project has none of its own.
fn of_its_teams(v: &View, p: &Project) -> Result<Vec<Ticket>, Fault> {
    let mut theirs = Vec::new();
    for t in &p.teams {
        theirs.extend(v.by::<Ticket>("listed", &(t, true), None, 2000)?.items);
        // Open ones tell since when the team has been here.
        theirs.extend(v.by::<Ticket>("listed", &(t, false), None, 2000)?.items);
    }
    Ok(theirs)
}
/// How work on these tickets went: how long one thing takes from being taken to being done, in weeks
/// times 100, and how many began one in the busiest of the past weeks.
struct Habits {
    alone: u64,
    hands: usize,
}
fn habits(v: &View, all: &[Ticket]) -> Result<Habits, Fault> {
    let (mut spans, mut weeks) = (Vec::new(), BTreeMap::<u64, BTreeSet<String>>::new());
    for t in all.iter().filter(|t| t.category == Category::Done) {
        let moves = v.list::<Moved>(&(&t.id,), None, 1000)?.items;
        let begun = moves.iter().find(|m| m.to == Category::InProgress).map(|m| m.at);
        if let (Some(a), Some(b)) = (begun, t.closed_at) {
            spans.push(b.saturating_sub(a) * 100 / WEEK / weight(t));
        }
        for m in moves.into_iter().filter(|m| m.to == Category::InProgress) {
            weeks.entry(v.now().saturating_sub(m.at) / WEEK).or_default().insert(m.by);
        }
    }
    spans.sort_unstable();
    let hands = weeks.into_iter().filter(|(ago, _)| *ago < WEEKS).map(|(_, who)| who.len()).max().unwrap_or(0);
    Ok(Habits { alone: spans.get(spans.len() / 2).copied().unwrap_or(0), hands })
}
/// Who holds one of these open tickets and was heard within the past hours.
fn hands(v: &View, open: &[Ticket]) -> Result<usize, Fault> {
    let mut all = BTreeSet::new();
    for t in open {
        let t = t.clone().at(v.now());
        if crate::standing::quiet_since(v, &t)?.is_none() {
            all.extend(t.hold.map(|h| h.holder));
        }
    }
    Ok(all.len())
}
/// The first day it could be done if its teams did nothing else from now on, as fast as in their good
/// weeks. Absent where too little is known, or where it has to wait for something else.
pub(crate) fn soonest(v: &View, p: &Project, all: &[Ticket]) -> Result<Option<String>, Fault> {
    let open: Vec<Ticket> = all.iter().filter(|t| counts(t) && !t.category.is_closed()).cloned().collect();
    let waits = !comes_after(v, p)?.is_empty() || open.iter().any(|t| t.later > v.now());
    if open.is_empty() || waits {
        return Ok(None);
    }
    let left = open.iter().map(weight).sum();
    let chain = views::graph(v, open, false)?.length;
    let weeks = pace(&of_its_teams(v, p)?, v.now());
    let r = plan::forecast(&weeks, left, chain, habits(v, all)?.alone);
    Ok(r.map(|r| dates::text(dates::of(v.now().saturating_add(r.early.min(520) * WEEK)))))
}
type Outlook = (Option<Forecast>, Vec<LikelyDelay>);
pub(crate) fn outlook(v: &View, p: &Project, all: &[Ticket], seen: &mut BTreeSet<String>) -> Result<Outlook, Fault> {
    let now = v.now();
    let mut delays = Vec::new();
    let open: Vec<Ticket> = all.iter().filter(|t| counts(t) && !t.category.is_closed()).cloned().collect();
    let graph = views::graph(v, open.clone(), false)?;
    for (n, id) in graph.chain.iter().take(3).enumerate() {
        let Some(t) = open.iter().find(|t| t.id == *id) else { continue };
        let behind = graph.chain.len() - n - 1;
        let state = match t.category {
            Category::InReview => "It is in review",
            Category::InProgress => "It is being worked on",
            Category::Backlog => "It is still in the backlog",
            _ if n == 0 => "Nobody has taken it",
            _ => continue,
        };
        if behind > 0 {
            let why = format!("{state}, and {behind} more in a row wait on it.");
            let cause = DelayCause::Chain { category: t.category, behind };
            delays.push(LikelyDelay { subject: t.subject(), title: t.title.clone(), why, cause });
        }
    }
    for node in graph.nodes.iter().filter(|n| n.elsewhere > 0).take(5) {
        delays.push(LikelyDelay {
            subject: format!("ticket:{}", node.ticket.id),
            title: node.ticket.title.clone(),
            why: format!("It waits on work outside this project: {} so far unfinished.", node.elsewhere),
            cause: DelayCause::Elsewhere(node.elsewhere),
        });
    }

    let left: u64 = open.iter().map(weight).sum();
    let mut weeks = pace(all, now);
    let mut of_teams = false;
    let mut from = format!("the past {} weeks of this project", weeks.len());
    if weeks.len() < 3 || weeks.iter().all(|w| *w == 0) {
        weeks = pace(&of_its_teams(v, p)?, now);
        of_teams = true;
        from = format!("the past {} weeks of its teams, which may be busy with other work too", weeks.len());
    }
    let was = habits(v, all)?;
    let mut own = plan::forecast(&weeks, left, graph.length, was.alone);
    let mut more_hands = None;
    let working = hands(v, &open)?;
    // The pace of its teams is not that of those who worked on it.
    if let Some(r) = own.filter(|_| !of_teams && was.hands > 0 && working > was.hands) {
        own = Some(plan::with_hands(r, working as u64, was.hands as u64, graph.length, was.alone));
        let short = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        more_hands = Some(MoreHands { now: short(working), before: short(was.hands) });
    }

    // Nothing can be done before what was put off, and work begins with the first of it.
    let put_off = |t: &Ticket| if t.hold.is_some() { now } else { t.later.max(now) };
    let begins = open.iter().map(put_off).min().unwrap_or(now);
    let ends = open.iter().map(put_off).max().unwrap_or(now);
    // It cannot be done before what comes first. A goal that was put first only counts where this one
    // waits for its turn because of it.
    let (mut early, mut late, mut first) = (begins, begins, None);
    let mut before = first::before(v, p)?;
    if !before.is_empty() {
        let mut count = Count::default();
        count.add(v, &p.id, &open, !p.after.is_empty())?;
        let behind = count.movement(typed(p), false, now).behind;
        before.retain(|b| behind.contains(b));
    }
    let before = before.iter().filter_map(|s| s.strip_prefix("project:")).map(str::to_owned);
    for id in p.after.iter().cloned().chain(before).collect::<Vec<_>>().iter() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(other) = v.get::<Project>(id)?.filter(|o| !o.state.over()) else { continue };
        let theirs = v.by::<Ticket>("project", &(id,), None, usize::MAX)?.items;
        let (forecast, _) = outlook(v, &other, &theirs, seen)?;
        let why = match &forecast {
            Some(f) => format!("It has to be done first, and that is likely between {} and {}.", f.early, f.late),
            None => "It has to be done first, and nothing says when that will be.".into(),
        };
        let cause = DelayCause::Project {
            early: forecast.as_ref().map(|f| f.early.clone()),
            late: forecast.as_ref().map(|f| f.late.clone()),
        };
        delays.insert(0, LikelyDelay { subject: other.subject(), title: other.name.clone(), why, cause });
        let Some(f) = forecast else { return Ok((None, delays)) };
        early = early.max(dates::start(dates::parse(&f.early)?));
        late = late.max(dates::start(dates::parse(&f.late)?));
        first = Some(other.name);
    }
    let Some(own) = own else { return Ok((None, delays)) };
    // More than ten years ahead is not a date.
    let after = |from: u64, weeks: u64| dates::text(dates::of(from.saturating_add(weeks.min(520) * WEEK)));
    let mut because = match &first {
        Some(f) => format!("{left} of work left, at the pace of {from}, once {f} is done."),
        None => format!("{left} of work left, at the pace of {from}."),
    };
    if let Some(m) = more_hands {
        because += &format!(
            " {} work on it now, and at most {} did in one of those weeks. The early date counts on them to stay.",
            m.now, m.before
        );
    }
    let not_before = (ends > now).then(|| dates::text(dates::of(ends)));
    if let Some(day) = &not_before {
        because += &format!(" Some of it was put off until {day}.");
    }
    let forecast = Forecast {
        early: after(early, own.early).max(dates::text(dates::of(ends))),
        late: after(late, own.late).max(dates::text(dates::of(ends))),
        more_hands,
        not_before,
        because,
        left,
        weeks: u32::try_from(weeks.len()).unwrap_or(0),
        of_teams,
        once: first,
    };
    Ok((Some(forecast), delays))
}

/// A project and everything there is to say about how it goes.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ProjectStanding {
    pub project: Project,
    /// Whether it moves, waits for a person or is stuck, and who works on it.
    pub now: Movement,
    pub progress: HowFar,
    /// Absent where too little has been finished to say.
    pub forecast: Option<Forecast>,
    /// It is likely to be later than its target date.
    pub likely_late: bool,
    /// What is most likely to delay it, first.
    pub delays: Vec<LikelyDelay>,
    pub milestones: Vec<MilestoneStanding>,
    /// The latest first.
    pub updates: Vec<ProjectReport>,
    /// Its text came from outside, and nobody here has accepted it.
    pub untrusted: bool,
    pub version: u64,
    /// Tickets that were proposed for it and that nobody has decided about, latest first.
    pub proposals: Vec<crate::proposals::ProposalBrief>,
    /// By how much it is likely to miss its target, and what moved it away from the plan.
    #[serde(default)]
    pub slip: Slip,
    /// Someone knows that it will be late, and said that its target stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<crate::late::KeptTarget>,
    /// Open tickets that were taken out of it, latest first.
    #[serde(default)]
    pub left_out: Vec<TicketLeftOut>,
    /// Someone put it first, so agents take its tickets before others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<PutFirst>,
    /// Other projects of its teams that were put first, such as `project:…`. Its own tickets wait for theirs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goes_after: Vec<String>,
    /// What came of its tickets. Only once every one of them is closed or an agent says that it is over, for a person to say whether the goal is reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<GoalOutcome>,
    /// Someone said that it is too early to tell whether the goal is reached, and when to look again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_again: Option<crate::look_again::LookStanding>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MilestoneStanding {
    #[serde(flatten)]
    pub milestone: Milestone,
    pub progress: HowFar,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichProject {
    pub project: String,
}
/// Its tickets that the reader can see, and how many others there are.
fn tickets_of(v: &View, id: &str) -> Result<(Vec<Ticket>, usize), Fault> {
    let mut seen = v.by::<Ticket>("project", &(id,), None, usize::MAX)?.items;
    // As it was planned, the most urgent first.
    seen.sort_by_key(|t| (t.priority, t.created()));
    let all = v.as_system("only how many there are is told", |v| {
        Ok(v.by::<Ticket>("project", &(id,), None, usize::MAX)?.items.iter().filter(|t| counts(t)).count())
    })?;
    let hidden = all.saturating_sub(seen.iter().filter(|t| counts(t)).count());
    Ok((seen, hidden))
}
operation!(Get: WhichProject => ProjectStanding, "projects.get", "Project", "A project with its goal, whether it moves, waits for a person or is stuck, who works on it, how far it has come by merged changes and supported criteria, when it is likely to be done, what is most likely to delay it, and the latest updates. Once every ticket is closed, also what came of them: which were cancelled and why, and what each finished one rests on.");
impl Query for Get {
    fn run(v: &View, i: WhichProject) -> Result<ProjectStanding, Fault> {
        let p = load(v, &i.project)?;
        let (all, hidden) = tickets_of(v, &p.id)?;
        let (forecast, delays) =
            if p.state.over() { (None, vec![]) } else { outlook(v, &p, &all, &mut BTreeSet::from([p.id.clone()]))? };
        let mut milestones = Vec::new();
        for m in &p.milestones {
            let its: Vec<Ticket> = all.iter().filter(|t| t.milestone.as_ref() == Some(&m.id)).cloned().collect();
            milestones.push(MilestoneStanding { milestone: m.clone(), progress: progress(v, &its, 0)? });
        }
        let slip = slip::slip(v, &p, &all, forecast.as_ref())?;
        let likely_late = slip.late.is_some();
        let mut count = Count::default();
        let after = comes_after(v, &p)?;
        count.add(v, &p.id, &all, !after.is_empty())?;
        Ok(ProjectStanding {
            now: Movement { after, ..count.movement(typed(&p), likely_late, v.now()) },
            slip,
            goes_after: first::before(v, &p)?,
            first: first::now(v, &p.id)?,
            left_out: slip::left_out(v, &p)?,
            outcome: crate::outcome::of(v, &p, &all)?,
            look_again: crate::look_again::show(v, &p.id)?,
            kept: crate::late::kept(v, &p)?,
            progress: progress(v, &all, hidden)?,
            likely_late,
            forecast,
            delays,
            milestones,
            updates: v.list::<ProjectReport>(&(&p.id,), None, 20)?.items,
            proposals: crate::proposals::open_for(v, &p.id)?,
            untrusted: !v.is_trusted(&p.scope(), &p.origin)?,
            version: v.version(&p.subject())?,
            project: p,
        })
    }
}

/// One line about a project.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ProjectBrief {
    pub project: Project,
    /// Whether it moves, waits for a person or is stuck, and who works on it.
    pub now: Movement,
    pub percent: u32,
    pub tickets: u32,
    pub forecast: Option<Forecast>,
    pub likely_late: bool,
    /// By how much it is likely to miss its target, and what moved it away from the plan.
    #[serde(default)]
    pub slip: Slip,
    /// Someone put it first, so agents take its tickets before others.
    #[serde(default)]
    pub first: bool,
}
operation!(List: ListIn => Page<ProjectBrief>, "projects.list", "Projects", "Projects you can see, by name, with how far each has come and when it is likely to be done. Those still going, unless you ask for the others.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// Only those this team works on.
    #[serde(default)]
    pub team: Option<String>,
    /// Done and cancelled ones, instead.
    #[serde(default)]
    pub over: bool,
    #[serde(default)]
    pub after: Option<String>,
}
/// How it stands now, as far as whoever asks can see its tickets. Without whether it is likely late.
pub fn movement(v: &View, p: &Project) -> Result<Movement, Fault> {
    let mut count = Count::default();
    let after = comes_after(v, p)?;
    count.add(v, &p.id, &tickets_of(v, &p.id)?.0, !after.is_empty())?;
    Ok(Movement { after, ..count.movement(typed(p), false, v.now()) })
}
/// What moved its end away from the plan, as far as whoever asks can see its tickets.
pub fn slip_of(v: &View, p: &Project) -> Result<Slip, Fault> {
    slip::slip(v, p, &tickets_of(v, &p.id)?.0, None)
}
/// The projects that have to be done before it and are not, as far as the reader can see them.
fn comes_after(v: &View, p: &Project) -> Result<Vec<String>, Fault> {
    if p.state.over() {
        return Ok(vec![]);
    }
    let before = p.after.iter().map(|id| v.get::<Project>(id)).collect::<Result<Vec<_>, _>>()?;
    Ok(before.into_iter().flatten().filter(|o| !o.state.over()).map(|o| o.subject()).collect())
}
fn short(v: &View, p: Project) -> Result<(ProjectBrief, Count), Fault> {
    let (all, hidden) = tickets_of(v, &p.id)?;
    let done = progress(v, &all, hidden)?;
    let forecast = if p.state.over() { None } else { outlook(v, &p, &all, &mut BTreeSet::from([p.id.clone()]))?.0 };
    let slip = slip::slip(v, &p, &all, forecast.as_ref())?;
    let likely_late = slip.late.is_some();
    let (mut count, mut its) = (Count::default(), Count::default());
    let after = comes_after(v, &p)?;
    count.add(v, &p.id, &all, !after.is_empty())?;
    its.join(&count);
    let brief = ProjectBrief {
        now: Movement { after, ..its.movement(typed(&p), likely_late, v.now()) },
        slip,
        first: first::now(v, &p.id)?.is_some(),
        percent: done.percent,
        tickets: done.tickets,
        likely_late,
        forecast,
        project: p,
    };
    Ok((brief, count))
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<ProjectBrief>, Fault> {
        let page = match &i.team {
            Some(t) => v.by::<Project>("team", &(t, i.over), i.after.as_deref(), 50)?,
            None => v.by::<Project>("over", &(i.over,), i.after.as_deref(), 50)?,
        };
        let items = page.items.into_iter().map(|p| short(v, p).map(|(brief, _)| brief)).collect::<Result<_, _>>()?;
        Ok(Page { items, next: page.next })
    }
}

operation!(CreateInitiative: InitiativeIn => Initiative, "initiatives.create", "New goal", "Creates a larger goal that several projects serve.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct InitiativeIn {
    pub name: String,
    #[serde(default)]
    pub goal: String,
    /// Teams that can change it. The first one leads.
    pub teams: Vec<String>,
    /// `YYYY-MM-DD`.
    #[serde(default)]
    pub target: Option<String>,
}
impl Command for CreateInitiative {
    fn run(tx: &mut Tx, i: InitiativeIn) -> Result<Initiative, Fault> {
        let Some(first) = i.teams.first() else {
            return Err(Fault::invalid("Say which team leads it."));
        };
        tx.require(&Scope::team(first), Level::Write)?;
        if let Some(d) = &i.target {
            dates::parse(d)?;
        }
        let me = tx.actor().member.clone();
        let id = tx.new_id()[..8].to_owned();
        let name = name(&i.name)?;
        make_place(tx, &initiative_place(&id), &name, &i.teams, Some(&me))?;
        let x = Initiative {
            origin: tx.origin(&initiative_place(&id), &[&name, &i.goal], None)?,
            id,
            name,
            goal: i.goal,
            owner: me,
            target: i.target,
            over: false,
            over_by: None,
            created_at: tx.now(),
        };
        tx.put(&x)?;
        tx.emit(&x.scope(), &format!("initiative:{}", x.id), &InitiativeCreated { initiative: x.id.clone() })?;
        Ok(x)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichInitiative {
    pub initiative: String,
}
/// A larger goal with the projects that serve it, and the version to quote when changing it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct InitiativeNow {
    #[serde(flatten)]
    pub lane: Lane,
    pub version: u64,
}
operation!(GetInitiative: WhichInitiative => InitiativeNow, "initiatives.get", "Goal", "A larger goal, whether it moves, waits for a person or is stuck, who works on it, every project that serves it, and how far they have come.");
impl Query for GetInitiative {
    fn run(v: &View, i: WhichInitiative) -> Result<InitiativeNow, Fault> {
        let x = v.get::<Initiative>(&i.initiative)?.ok_or_else(|| Fault::not_found("such initiative"))?;
        let mut open = Open { initiative: Some(x), ..Open::default() };
        for p in v.by::<Project>("initiative", &(&i.initiative,), None, 500)?.items {
            open.add(short(v, p)?);
        }
        let version = v.version(&format!("initiative:{}", i.initiative))?;
        Ok(InitiativeNow { lane: open.close(v)?, version })
    }
}
operation!(EditInitiative: EditInitiativeIn => Initiative, "initiatives.edit", "Edit goal", "Changes what you give and leaves the rest.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditInitiativeIn {
    pub initiative: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub goal: Option<String>,
    /// `YYYY-MM-DD`, or empty for none.
    #[serde(default)]
    pub target: Option<String>,
    /// It is reached or given up.
    #[serde(default)]
    pub over: Option<bool>,
}
impl Command for EditInitiative {
    fn run(tx: &mut Tx, i: EditInitiativeIn) -> Result<Initiative, Fault> {
        let mut x = tx.get::<Initiative>(&i.initiative)?.ok_or_else(|| Fault::not_found("such initiative"))?;
        tx.require(&x.scope(), Level::Write)?;
        if let Some(n) = &i.name {
            x.name = name(n)?;
        }
        if let Some(g) = i.goal {
            x.goal = g;
        }
        let had = x.target.clone();
        if let Some(d) = i.target {
            x.target = if d.is_empty() { None } else { dates::parse(&d).map(|_| Some(d))? };
        }
        if let Some(over) = i.over.filter(|o| *o != x.over) {
            x.over = over;
            x.over_by = over.then(|| tx.actor().author());
        }
        slip::target_moved(tx, &x.scope(), had.as_ref(), x.target.as_ref())?;
        x.origin = tx.origin(&x.scope(), &[&x.name, &x.goal], Some(&x.origin))?;
        tx.put(&x)?;
        tx.emit(&x.scope(), &format!("initiative:{}", x.id), &InitiativeChanged { initiative: x.id.clone() })?;
        Ok(x)
    }
}

/// One goal on the roadmap with the projects that serve it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Lane {
    /// Absent for projects that serve no larger goal.
    pub initiative: Option<Initiative>,
    /// Whether it moves, waits for a person or is stuck, and who works on it, over all its projects
    /// that you can see.
    pub now: Movement,
    /// The average of its projects, by how many tickets they have.
    pub percent: u32,
    pub projects: Vec<ProjectBrief>,
    /// By how much it is likely to miss its target, by the project that ends last. Absent if it is
    /// likely to be in time, or aims for no date.
    #[serde(default)]
    pub late: Option<Lateness>,
    /// Every change of its target date, the first one first.
    #[serde(default)]
    pub moved: Vec<TargetMoved>,
}
/// A lane while its projects are added up.
#[derive(Default)]
struct Open {
    initiative: Option<Initiative>,
    projects: Vec<ProjectBrief>,
    count: Count,
}
impl Open {
    fn add(&mut self, (p, count): (ProjectBrief, Count)) {
        self.projects.push(p);
        self.count.join(&count);
    }
    fn close(self, v: &View) -> Result<Lane, Fault> {
        let now = v.now();
        let n: u64 = self.projects.iter().map(|p| u64::from(p.tickets)).sum();
        let sum: u64 = self.projects.iter().map(|p| u64::from(p.tickets) * u64::from(p.percent)).sum();
        let typed = self.initiative.as_ref().map(typed_goal).unwrap_or_default();
        let moved = self.initiative.as_ref().map(|x| slip::moves(v, &x.scope())).transpose()?.unwrap_or_default();
        // It ends with the last of its projects. Those without a forecast only say that it is not yet.
        let goal = self.initiative.as_ref().filter(|x| !x.over);
        let going = self.projects.iter().any(|p| !p.project.state.over());
        let ends = |f: fn(&Forecast) -> &String| self.projects.iter().filter_map(|p| p.forecast.as_ref()).map(f).max();
        let target = goal.filter(|_| going).and_then(|x| x.target.as_ref());
        let late = slip::lateness(target, ends(|f| &f.early), ends(|f| &f.late), now)?;
        Ok(Lane {
            late,
            moved,
            initiative: self.initiative,
            now: self.count.movement(typed, false, now),
            percent: u32::try_from(sum.checked_div(n).unwrap_or(0)).unwrap_or(0),
            projects: self.projects,
        })
    }
}
operation!(Roadmap: RoadmapIn => Vec<Lane>, "initiatives.roadmap", "Roadmap", "Every larger goal and its projects, whether each moves, waits for a person or is stuck, with their dates, what each has to wait for, and when each is likely to be done.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RoadmapIn {
    /// Also goals that were reached or given up, and projects that are over.
    #[serde(default)]
    pub over: bool,
}
impl Query for Roadmap {
    fn run(v: &View, i: RoadmapIn) -> Result<Vec<Lane>, Fault> {
        let mut projects = v.by::<Project>("over", &(false,), None, 500)?.items;
        if i.over {
            projects.extend(v.by::<Project>("over", &(true,), None, 500)?.items);
        }
        let mut goals: BTreeMap<String, Open> = BTreeMap::new();
        for x in v.list::<Initiative>(&(), None, 500)?.items {
            if i.over || !x.over {
                goals.insert(x.id.clone(), Open { initiative: Some(x), ..Open::default() });
            }
        }
        let mut alone = Open::default();
        for p in projects {
            let s = short(v, p)?;
            match s.0.project.initiative.as_ref().and_then(|g| goals.get_mut(g)) {
                Some(lane) => lane.add(s),
                None => alone.add(s),
            }
        }
        let mut all: Vec<Lane> = goals.into_values().map(|g| g.close(v)).collect::<Result<_, _>>()?;
        all.sort_by_key(|l| l.initiative.as_ref().map(|x| (x.target.is_none(), x.target.clone(), x.name.clone())));
        if !alone.projects.is_empty() {
            all.push(alone.close(v)?);
        }
        Ok(all)
    }
}
operation!(TicketsOf: WhichProject => Vec<Brief>, "projects.tickets", "Tickets of project", "Every ticket in a project that you can see, also closed ones.");
impl Query for TicketsOf {
    fn run(v: &View, i: WhichProject) -> Result<Vec<Brief>, Fault> {
        let p = load(v, &i.project)?;
        briefs(v, tickets_of(v, &p.id)?.0.into_iter().map(|t| t.id).collect())
    }
}
