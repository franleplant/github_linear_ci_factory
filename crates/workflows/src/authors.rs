//! Who added or changed a workflow, and how that limits it (CODE-18, ACC-12).
//!
//! Each version keeps which agents had a part in it since a person last accepted it, with what each
//! could do then. It keeps one more limit for people: what those who accepted or changed it could do.
//! Its runs stay within all of that, and within what each of the agents may do at that moment. What
//! comes with a component counts for every workflow that uses it. The rule for one place is in
//! `rules::authors`, and `spec/lean/Plumbline/Authors.lean` has all of it together.

use crate::components;
use crate::definition::{Definition, Kind, reaches};
use crate::engine::version;
use crate::model::*;
use kernel::access::in_both;
use kernel::record::index;
use kernel::*;
use rules::access::{Level, narrowed};
use rules::authors::waits;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What an agent is limited to by what it is now, wherever it works. None if there is no such agent.
/// `crates/app` fills it in, because areas do not depend on each other.
#[derive(Clone, Copy)]
pub struct AgentLimits(pub fn(&View, &str) -> Result<Option<Caps>, Fault>);

/// Everything that someone could do at one moment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Could {
    pub caps: Caps,
    /// The network addresses that their run could reach. Any, if they were not in a run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Vec<String>>,
}
impl Could {
    fn anything() -> Self {
        Could { caps: Caps::only(Level::Manage), reach: None }
    }
    fn and(&self, other: &Could) -> Could {
        let reach = match (&self.reach, &other.reach) {
            (Some(a), Some(b)) => Some(within(a, b)),
            (a, b) => a.as_ref().or(b.as_ref()).cloned(),
        };
        Could { caps: self.caps.and(&other.caps), reach }
    }
    pub(crate) fn or(&self, other: &Could) -> Could {
        let reach = match (&self.reach, &other.reach) {
            (Some(a), Some(b)) => Some(a.iter().chain(b).cloned().collect()),
            _ => None,
        };
        Could { caps: self.caps.or(&other.caps), reach }
    }
}
/// Whether everything that `entry` names, which can begin with `*.`, is covered by these.
pub(crate) fn covers(entries: &[String], entry: &str) -> bool {
    // `*.a.example` is covered by `*.example`, and only by an entry of that kind.
    let inside = entry.strip_prefix("*.").map_or(entry.to_owned(), |h| format!("any.{h}"));
    entries.iter().any(|r| r == entry || (r.starts_with("*.") && reaches(r, &inside)))
}
/// The addresses that both lists name.
fn within(a: &[String], b: &[String]) -> Vec<String> {
    let half = |x: &[String], y: &[String]| x.iter().filter(|h| covers(y, h)).cloned().collect::<Vec<_>>();
    let all: BTreeSet<String> = half(a, b).into_iter().chain(half(b, a)).collect();
    all.into_iter().collect()
}

/// An agent that counts for a workflow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Counted {
    pub agent: String,
    /// What each of its runs that had a part in the workflow could do, all at once.
    pub could: Could,
}
/// Who made one version of a workflow what it is. It says where they have access, so nobody reads it
/// whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Authors {
    pub workflow: String,
    pub version: u64,
    /// What the people who accepted or changed it could do then. No limit if there were none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<Could>,
    pub agents: Vec<Counted>,
    /// On a branch: what each of those who changed it there could do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_branch: Vec<Could>,
    /// While it waits: who accepted their part of it so far, and what each could do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepted: Vec<(String, Could)>,
}
impl Record for Authors {
    const TABLE: &'static str = "workflow_authors";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.workflow.clone(), self.version)
    }
    fn scope(&self) -> Scope {
        Scope("workflow_authors".into())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.agents.iter().map(|a| index("agent", (&a.agent, &self.workflow, self.version))).collect()
    }
}
impl Authors {
    pub(crate) fn none(workflow: &str, version: u64) -> Self {
        Authors {
            workflow: workflow.into(),
            version,
            limit: None,
            agents: Vec::new(),
            on_branch: Vec::new(),
            accepted: Vec::new(),
        }
    }
    /// Every limit at once, without what the agents may do now.
    fn could(&self) -> Could {
        let limits = self.limit.iter().chain(self.agents.iter().map(|a| &a.could));
        limits.fold(Could::anything(), |all, c| all.and(c))
    }
    fn add(&mut self, new: &Counted) {
        match self.agents.iter_mut().find(|a| a.agent == new.agent) {
            Some(a) => a.could = a.could.and(&new.could),
            None => self.agents.push(new.clone()),
        }
    }
    fn narrow(&mut self, to: &Could) {
        self.limit = Some(self.limit.as_ref().map_or(to.clone(), |l| l.and(to)));
    }
    /// What comes with a component, or with a change that was made before.
    fn take(&mut self, part: &Authors) {
        if let Some(l) = &part.limit {
            self.narrow(l);
        }
        part.agents.iter().for_each(|a| self.add(a));
    }
}
pub(crate) fn of(v: &View, workflow: &str, number: u64) -> Result<Authors, Fault> {
    let found =
        v.as_system("a limit on the workflow, for deciding", |v| v.get::<Authors>(&(workflow.to_owned(), number)))?;
    Ok(found.unwrap_or_else(|| Authors::none(workflow, number)))
}
pub(crate) fn keep(tx: &mut Tx, a: &Authors) -> Result<(), Fault> {
    tx.as_system("kept beside the version by whoever could change it", |tx| tx.put(a))
}

/// Someone, also for a run that cannot look around in the organization.
pub(crate) fn member(v: &View, id: &str) -> Result<Option<Member>, Fault> {
    v.as_system("only for deciding what kind of member it is", |v| v.get::<Member>(&id.to_owned()))
}

/// Who makes a change: the agents that have a part in it, and what they or the person could do.
pub(crate) struct Who {
    agents: BTreeSet<String>,
    pub could: Could,
    /// It read something from outside, so a person has to agree with whatever it does here.
    pub outside: bool,
}
pub(crate) fn who(tx: &Tx, also: &[&Definition]) -> Result<Who, Fault> {
    let me = tx.actor();
    let places: Vec<Scope> = also.iter().flat_map(|d| d.caps(&Scope::org()).places.into_keys()).collect();
    let mut agents = BTreeSet::new();
    for id in [Some(&me.member), me.owner.as_ref()].into_iter().flatten().chain(&me.helps) {
        if member(tx, id)?.is_some_and(|m| m.is_agent()) {
            agents.insert(id.clone());
        }
    }
    let reach = match &me.run {
        Some(run) => Some(crate::engine::Doing::load(tx, run)?.reach()),
        None => None,
    };
    Ok(Who { agents, could: Could { caps: tx.could(me, &places)?, reach }, outside: tx.in_untrusted_run() })
}
/// What a person may do at this moment, who accepted something that takes effect now.
pub(crate) fn person(v: &View, id: &str, d: &Definition) -> Result<Could, Fault> {
    let places: Vec<Scope> = d.caps(&Scope::org()).places.into_keys().collect();
    Ok(Could { caps: v.could(&Actor::member(id, "web"), &places)?, reach: None })
}
impl Who {
    /// A person did it, and no agent had a part in it.
    pub fn is_person(&self) -> bool {
        self.agents.is_empty()
    }
    fn change(&self, a: &mut Authors) {
        if self.is_person() {
            a.narrow(&self.could);
        }
        for agent in &self.agents {
            a.add(&Counted { agent: agent.clone(), could: self.could.clone() });
        }
    }
}

/// The components that a version uses, with the version of each.
fn parts(v: &View, d: &Definition) -> Result<Vec<Authors>, Fault> {
    let mut all = BTreeSet::new();
    for s in &d.steps {
        if let Some((id, n)) = s.uses.as_deref().and_then(components::parts) {
            all.insert((id.to_owned(), n));
        }
        if let Some(c) = &s.workflow {
            let now = || Ok::<_, Fault>(v.get::<Workflow>(&c.id)?.map(|w| w.version));
            if let Some(n) = c.version.map_or_else(now, |n| Ok(Some(n)))? {
                all.insert((c.id.clone(), n));
            }
        }
    }
    all.iter().map(|(id, n)| of(v, id, *n)).collect()
}
/// The workflows in force that run whatever is in force of this one, directly or through others.
/// Those that name a version stay as they are.
fn users(v: &View, id: &str) -> Result<Vec<(Workflow, Definition)>, Fault> {
    let mut found: BTreeMap<String, (Workflow, Definition)> = BTreeMap::new();
    let mut next = vec![id.to_owned()];
    while let Some(id) = next.pop() {
        for w in v.by::<Workflow>("uses", &(&id,), None, usize::MAX)?.items {
            if w.status == Status::Draft || found.contains_key(&w.id) {
                continue;
            }
            let d = version(v, &w.id, w.version)?.definition;
            if d.steps.iter().filter_map(|s| s.workflow.as_ref()).any(|c| c.id == id && c.version.is_none()) {
                next.push(w.id.clone());
                found.insert(w.id.clone(), (w, d));
            }
        }
    }
    Ok(found.into_values().collect())
}

/// Keeps that whoever acts made this version out of the one before it. If it is in force already,
/// whatever uses it takes that up too.
pub(crate) fn changed(tx: &mut Tx, w: &Workflow, number: u64, d: &Definition, before: u64) -> Result<(), Fault> {
    let by = who(tx, &[d])?;
    tx.as_system("what follows for a workflow from who changed it", |tx| {
        let mut a = Authors { version: number, accepted: Vec::new(), ..of(tx, &w.id, before)? };
        by.change(&mut a);
        with_parts(tx, &mut a, d)?;
        if w.status == Status::Draft { Ok(()) } else { hand_on(tx, &w.id, &a) }
    })
}
fn with_parts(tx: &mut Tx, a: &mut Authors, d: &Definition) -> Result<(), Fault> {
    for p in parts(tx, d)? {
        a.take(&p);
    }
    keep(tx, a)
}
/// The same for a version that only a branch has. `before` is the one that the branch had, if it had
/// one of its own, and the one in force otherwise.
pub(crate) fn changed_on_branch(
    tx: &mut Tx,
    w: &Workflow,
    number: u64,
    d: &Definition,
    before: u64,
) -> Result<(), Fault> {
    let by = who(tx, &[d])?;
    let mut a = Authors { version: number, accepted: Vec::new(), ..of(tx, &w.id, before)? };
    if before == w.version {
        a.on_branch.clear();
    }
    by.change(&mut a);
    a.on_branch.push(by.could);
    with_parts(tx, &mut a, d)
}
/// The default branch brings a version. Gives what each of those who had a part in it could do: whoever
/// moved the branch, and those who wrote it on other branches.
/// `written` is what the pull requests said that it was put together from.
pub(crate) fn landed(tx: &mut Tx, w: &Workflow, new: &Version, written: &[String]) -> Result<Vec<Could>, Fault> {
    let mut a = Authors { version: new.number, ..of(tx, &w.id, w.version)? };
    a.on_branch.clear();
    let newer = tx.list::<Version>(&(&w.id,), None, usize::MAX)?.items;
    let newer = newer.iter().filter(|v| v.number > w.version && v.number != new.number);
    let mut each = Vec::new();
    for v in newer.filter(|v| v.text == new.text || written.contains(&v.text)) {
        let there = of(tx, &w.id, v.number)?;
        a.take(&there);
        each.extend(there.on_branch);
    }
    // The merge queue moves a branch by itself. Then only those who wrote it and accepted it count.
    if !tx.actor().member.is_empty() {
        let by = who(tx, &[&new.definition])?;
        by.change(&mut a);
        each.push(by.could);
    }
    with_parts(tx, &mut a, &new.definition)?;
    Ok(each)
}
/// A version that landed is in force.
pub(crate) fn in_force(tx: &mut Tx, w: &Workflow) -> Result<(), Fault> {
    let a = of(tx, &w.id, w.version)?;
    hand_on(tx, &w.id, &a)
}
fn hand_on(tx: &mut Tx, id: &str, from: &Authors) -> Result<(), Fault> {
    for (u, _) in users(tx, id)?.into_iter().filter(|(u, _)| u.id != id) {
        let mut a = of(tx, &u.id, u.version)?;
        a.take(from);
        keep(tx, &a)?;
    }
    Ok(())
}
/// People accept this version as it stands. Between them they could do this much.
pub(crate) fn accepted(tx: &mut Tx, w: &Workflow, number: u64, could: Could) -> Result<(), Fault> {
    let a = Authors { limit: Some(could), ..Authors::none(&w.id, number) };
    keep(tx, &a)
}
/// The same for something that people put into force, which changes whatever uses it.
pub(crate) fn accepted_change(tx: &mut Tx, w: &Workflow, number: u64, could: Could) -> Result<(), Fault> {
    accepted(tx, w, number, could)?;
    let a = of(tx, &w.id, number)?;
    tx.as_system("what follows for a workflow from who changed a component", |tx| hand_on(tx, &w.id, &a))
}

/// What something may do or asks for, as far as it matters who allows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Needs {
    places: kernel::access::Places,
    reach: Vec<String>,
    /// The operations it carries out. None if it can be any, because a command or an agent decides.
    acts: Option<BTreeSet<String>>,
}
impl Needs {
    /// What every workflow of a place has anyway does not count: reading that place, and telling how
    /// it went.
    fn of(v: &View, place: &Scope, d: &Definition) -> Result<Needs, Fault> {
        let mut places = d.caps(place).places;
        for name in &d.may.deploy {
            // Whoever deploys has to be able to change where the target belongs (ACC-13).
            if let Some(t) = crate::deploy::target(v, place, name)? {
                places.insert(t, Level::Write);
            }
        }
        if places.get(place) == Some(&Level::Read) {
            places.remove(place);
        }
        let mut acts = Some(BTreeSet::new());
        let changes = places.values().any(|l| *l > Level::Read);
        for s in d.steps.iter().filter(|_| changes) {
            match (s.kind(), &s.act, &s.agent, &mut acts) {
                (Kind::Command, ..) => acts = None,
                (_, Some(a), _, Some(all)) => _ = all.insert(a.op.clone()),
                (_, _, Some(a), Some(all)) => match agent_limits(v, &a.agent)?.and_then(|c| c.operations) {
                    Some(more) => all.extend(more),
                    None => acts = None,
                },
                _ => {}
            }
        }
        Ok(Needs { places, reach: d.may.reach.clone(), acts })
    }
    /// What is left of it within a limit.
    fn within(mut self, c: &Could) -> Needs {
        for (at, level) in self.places.iter_mut() {
            *level = narrowed(*level, &[c.caps.at(at)]);
        }
        if let Some(r) = &c.reach {
            self.reach = within(&self.reach, r);
        }
        self.acts = match (self.acts, &c.caps.operations) {
            (Some(a), Some(b)) => Some(in_both(&a, b)),
            (a, b) => a.or_else(|| b.clone()),
        };
        self
    }
    /// How much of it there is, counted like [`Needs::beyond`].
    pub fn beyond_nothing(&self) -> usize {
        self.beyond(&Could { caps: Caps::only(Level::None), reach: Some(Vec::new()) }).len()
    }
    /// In words, what of it goes beyond a limit.
    pub fn beyond(&self, c: &Could) -> Vec<String> {
        let mut all = Vec::new();
        for (at, level) in &self.places {
            if waits(*level, Level::None, c.caps.at(at), false) {
                all.push(crate::ops::ability(at, *level));
            }
        }
        if let Some(r) = &c.reach {
            all.extend(self.reach.iter().filter(|h| !covers(r, h)).map(|h| format!("Reach {h}")));
        }
        if let Some(allowed) = &c.caps.operations
            && self.places.values().any(|l| *l > Level::Read)
        {
            match &self.acts {
                None => all.push("Change things in ways that you are not allowed to".into()),
                Some(acts) => {
                    // `tickets.*` goes beyond `tickets.create`, although they have something in common.
                    let over = acts.iter().filter(|a| !in_both(&BTreeSet::from([(*a).clone()]), allowed).contains(*a));
                    all.extend(over.map(|a| format!("Use {a}")));
                }
            }
        }
        all
    }
    fn and_also(mut self, more: Needs) -> Needs {
        for (at, level) in more.places {
            let has = self.places.entry(at).or_insert(Level::None);
            *has = (*has).max(level);
        }
        self.reach.extend(more.reach.into_iter().filter(|h| !self.reach.contains(h)).collect::<Vec<_>>());
        self.acts = match (self.acts, more.acts) {
            (Some(a), Some(b)) => Some(a.into_iter().chain(b).collect()),
            _ => None,
        };
        self
    }
}

/// Everything that a workflow, as it is in force, may do now.
fn able(v: &View, w: &Workflow, d: &Definition) -> Result<Needs, Fault> {
    let needs = Needs::of(v, &w.place, d)?;
    let own = needs.places.keys().map(|p| Ok((p.clone(), v.level_for(&Actor::member(&w.owner, "run"), p)?)));
    let places = own.collect::<Result<_, Fault>>()?;
    let owner = Could { caps: Caps { places, ..Caps::only(Level::None) }, reach: None };
    let mut all = needs.within(&owner);
    let a = of(v, &w.id, w.version)?;
    for limit in a.limit.iter().chain(a.agents.iter().map(|c| &c.could)) {
        all = all.within(limit);
    }
    Ok(all)
}
/// What whoever puts a version in force has to be able to do: all that it did not say before, what
/// it can already do, and what whatever uses it can do.
pub(crate) fn needed(v: &View, w: &Workflow, d: &Definition) -> Result<Needs, Fault> {
    v.as_system("what a workflow may do decides who can change it", |v| {
        let (said, can) = if matches!(w.status, Status::On | Status::Paused) {
            let before = version(v, &w.id, w.version)?.definition;
            (Needs::of(v, &w.place, &before)?, able(v, w, &before)?)
        } else {
            Default::default()
        };
        let mut all = Needs::of(v, &w.place, d)?;
        for (at, level) in all.places.iter_mut() {
            if said.places.get(at).is_some_and(|l| *l >= *level) {
                *level = narrowed(*level, &[can.places.get(at).copied().unwrap_or(Level::None)]);
            }
        }
        all.reach.retain(|h| !covers(&said.reach, h) || covers(&can.reach, h));
        for (u, d) in users(v, &w.id)? {
            all = all.and_also(able(v, &u, &d)?);
        }
        Ok(all)
    })
}

/// Everything that limits what a workflow does because of who made it what it is.
#[derive(Clone, Debug, Default)]
pub(crate) struct Held {
    pub agents: Vec<String>,
    pub caps: Vec<Caps>,
    /// The place inside of the workflow's own that the run was started from.
    pub heard: Option<Scope>,
    reach: Vec<Vec<String>>,
}
fn agent_limits(v: &View, agent: &str) -> Result<Option<Caps>, Fault> {
    match v.service::<AgentLimits>() {
        Ok(f) => v.as_system("a limit on the workflow, for deciding", |v| (f.0)(v, agent)),
        Err(_) => Ok(None),
    }
}
/// The limits of a workflow and of those that started this run of it. `own` is what every workflow
/// may read: its own place, and the code it is about.
///
/// `heard` is the place inside of its own that it was started from. Everyone who can read the workflow
/// can read that one now, so it is no more than a person who accepted it could give it, even if the
/// place is newer. What an agent wrote stays within what that agent could read.
pub(crate) fn held(v: &View, made: &[(String, u64)], own: &[Scope], heard: Option<&Scope>) -> Result<Held, Fault> {
    let mut held = Held { heard: heard.cloned(), ..Held::default() };
    let with = |mut c: Caps, places: &mut dyn Iterator<Item = &Scope>| {
        for p in places {
            let has = c.at(p);
            // Changing it means a copy of all places.
            if c.places.get(p).is_none_or(|l| *l < Level::Read) {
                c.places.insert(p.clone(), has.max(Level::Read));
            }
        }
        c
    };
    for (workflow, number) in made {
        let a = of(v, workflow, *number)?;
        for (c, heard) in a.limit.iter().map(|c| (c, heard)).chain(a.agents.iter().map(|c| (&c.could, None))) {
            held.caps.push(with(c.caps.clone(), &mut own.iter().chain(heard)));
            held.reach.extend(c.reach.clone());
        }
        for c in &a.agents {
            held.agents.push(c.agent.clone());
            held.caps.extend(agent_limits(v, &c.agent)?.map(|c| with(c, &mut own.iter())));
        }
    }
    held.agents.sort();
    held.agents.dedup();
    Ok(held)
}
impl Held {
    /// For something that must not act.
    pub fn nothing() -> Self {
        Held { caps: vec![Caps::only(Level::None)], reach: vec![Vec::new()], ..Held::default() }
    }
    pub fn reach(&self, stated: &[String]) -> Vec<String> {
        self.reach.iter().fold(stated.to_vec(), |all, r| within(&all, r))
    }
}
/// Whoever answers for something new that a member brings: for an agent, whoever answers for that.
pub(crate) fn owner(v: &View, by: &str) -> Result<String, Fault> {
    Ok(match member(v, by)?.and_then(|m| m.sponsor) {
        Some(Subject::Member(sponsor)) => sponsor,
        _ => by.to_owned(),
    })
}
/// What a workflow's text lets it do, with the place that it was started from if it hears that one.
pub(crate) fn caps_of(w: &Workflow, d: &Definition, heard: Option<&Scope>) -> Caps {
    let mut caps = d.caps(&w.place);
    if let Some(at) = heard {
        let has = caps.at(at);
        caps.places.insert(at.clone(), has.max(Level::Read));
    }
    caps
}
/// Whoever a workflow reads as, outside a run.
pub(crate) fn reader(v: &View, w: &Workflow, d: &Definition, heard: Option<&Scope>) -> Result<Actor, Fault> {
    let held = held(v, &[(w.id.clone(), w.version)], std::slice::from_ref(&w.place), heard)?;
    let caps = [caps_of(w, d, heard)].into_iter().chain(held.caps).collect();
    Ok(Actor { caps, helps: held.agents, ..Actor::member(&w.owner, "run") })
}

/// Who made a workflow what it is, for its page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowAuthors")]
pub struct Shown {
    /// The agents that added or changed it, or something it uses, since a person last accepted it as
    /// it stands. It pauses when one of them does.
    pub agents: Vec<String>,
    /// What its text allows, and it may not do because of who made it what it is.
    pub held_back: Vec<String>,
    /// What it still could not do if you accepted it as it stands, because you may not do it.
    pub beyond_you: Vec<String>,
}
pub(crate) fn shown(v: &View, w: &Workflow, number: u64, d: &Definition) -> Result<Shown, Fault> {
    let a = of(v, &w.id, number)?;
    let needs = v.as_system("only what the text says, and whether it may", |v| Needs::of(v, &w.place, d))?;
    let mut mine = Caps::only(Level::None);
    for p in needs.places.keys() {
        mine.places.insert(p.clone(), v.level_for(v.actor(), p)?);
    }
    Ok(Shown {
        held_back: needs.beyond(&a.could()),
        beyond_you: needs.beyond(&Could { caps: mine, reach: None }),
        agents: a.agents.into_iter().map(|c| c.agent).collect(),
    })
}

pub(crate) fn by_agents(v: &View, workflow: &str, number: u64) -> Result<bool, Fault> {
    Ok(!of(v, workflow, number)?.agents.is_empty())
}

/// The budgets of the agents that count for any of these versions, and of those that added or changed
/// them.
pub(crate) fn budgets(v: &View, made: &[(String, u64)]) -> Result<Vec<String>, Fault> {
    let mut agents = BTreeSet::new();
    for (workflow, number) in made {
        for a in of(v, workflow, *number)?.agents {
            agents.extend(v.added_by(&a.agent)?);
            agents.insert(a.agent);
        }
    }
    Ok(agents.into_iter().map(|a| format!("agent:{a}")).collect())
}
/// The workflows in force that an agent added or changed since a person accepted them, with their
/// names, as far as the reader sees them.
pub fn made_by(v: &View, agent: &str) -> Result<Vec<(String, String)>, Fault> {
    let all = v.as_system("each workflow is read as the reader below", |v| {
        v.by::<Authors>("agent", &(agent,), None, usize::MAX)
    })?;
    let mut found = Vec::new();
    for a in all.items {
        if let Some(w) = v.get::<Workflow>(&a.workflow)?.filter(|w| w.version == a.version)
            && v.level(&w.place)? >= Level::Read
        {
            found.push((w.id, w.name));
        }
    }
    Ok(found)
}

/// Whether nobody answers for an agent now, or it was removed. Then what it made pauses too.
fn is_away(v: &View, agent: &str) -> Result<bool, Fault> {
    match member(v, agent)? {
        Some(m) if m.active => v.is_paused(&m),
        _ => Ok(true),
    }
}
/// The first agent that counts for a version and is paused or gone.
pub(crate) fn away(v: &View, workflow: &str, number: u64) -> Result<Option<String>, Fault> {
    for a in of(v, workflow, number)?.agents {
        if is_away(v, &a.agent)? {
            return Ok(Some(a.agent));
        }
    }
    Ok(None)
}
/// Call this when an agent was paused, stopped or removed, or can work again. Every workflow for which
/// it counts pauses with it, or goes on if nothing else holds it.
pub fn agent_changed(tx: &mut Tx, agent: &str) -> Result<(), Fault> {
    let gone = is_away(tx, agent)?;
    let all =
        tx.as_system("what an agent made pauses with it", |tx| tx.by::<Authors>("agent", &(agent,), None, usize::MAX))?;
    let ids: BTreeSet<String> = all.items.into_iter().map(|a| a.workflow).collect();
    for id in ids {
        let Some(mut w) = tx.get::<Workflow>(&id)? else { continue };
        let holds = away(tx, &id, w.version)?.is_some();
        // One that is paused by hand keeps this cause too.
        if holds && !w.held && (w.status == Status::On || w.is_paused_by_hand() && w.paused_by.is_some()) {
            (w.status, w.held) = (Status::Paused, true);
            tx.put(&w)?;
            tx.emit(&w.place, &subject(&id), &PausedWith { workflow: id.clone(), agent: agent.into() })?;
        } else if !holds && w.held {
            crate::ops::go_on(&mut w);
            tx.put(&w)?;
            if w.status == Status::On {
                tx.emit(&w.place, &subject(&id), &TurnedOn { workflow: id.clone(), version: w.version })?;
            }
        }
        for r in tx.by::<Run>("unfinished", &(&id,), None, usize::MAX)?.items {
            let holds = away(tx, &id, r.version)?.is_some();
            if gone && holds && r.state != RunState::Queued {
                crate::engine::pause(tx, &r.id, PauseCause::Author, None)?;
            } else if !holds {
                crate::engine::over(tx, &r, PauseCause::Author)?;
            }
        }
    }
    Ok(())
}
/// Someone left, or answers for an agent now or no longer.
pub(crate) fn on_people(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    const PEOPLE: [&str; 6] =
        ["member.removed", "team.left", "team.joined", "team.placed", "team.taken_out", "agent.sponsor_changed"];
    if !PEOPLE.contains(&e.kind.as_str()) {
        return Ok(());
    }
    let all =
        tx.as_system("what an agent made pauses with it", |tx| tx.by::<Authors>("agent", &(), None, usize::MAX))?;
    let agents: BTreeSet<String> = all.items.into_iter().flat_map(|a| a.agents).map(|a| a.agent).collect();
    agents.iter().try_for_each(|a| agent_changed(tx, a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn could() -> impl Strategy<Value = Could> {
        let some = |all: &'static [&'static str]| {
            proptest::option::of(proptest::sample::subsequence(all, 0..=all.len()))
                .prop_map(|o| o.map(|all| all.into_iter().map(str::to_owned).collect::<Vec<_>>()))
        };
        let level = || prop::sample::select(vec![Level::None, Level::Read, Level::Write, Level::Manage]);
        let places = prop::collection::btree_map(prop::sample::select(vec!["team:a", "team:b", "org"]), level(), 0..3);
        let reach = some(&["*.e.example", "a.e.example", "*.a.e.example", "b.example"]);
        let operations = some(&["tickets.*", "tickets.create", "chat.post"]);
        (places, level(), operations, reach).prop_map(|(places, elsewhere, operations, reach)| Could {
            caps: Caps {
                elsewhere,
                places: places.into_iter().map(|(p, l)| (Scope(p.into()), l)).collect(),
                operations: operations.map(|o| o.into_iter().collect()),
            },
            reach,
        })
    }
    fn reached(c: &Could, host: &str) -> bool {
        c.reach.as_ref().is_none_or(|r| r.iter().any(|e| reaches(e, host)))
    }
    proptest! {
        /// CODE-18: two limits together allow exactly what both do, and people who accept together what
        /// one of them could.
        #[test]
        fn limits_add_up_and_acceptance_is_shared(a in could(), b in could()) {
            let (both, one) = (a.and(&b), a.or(&b));
            for p in ["team:a", "team:b", "team:c", "org"] {
                let at = |c: &Could| c.caps.at(&Scope(p.into()));
                prop_assert_eq!(at(&both), at(&a).min(at(&b)));
                prop_assert_eq!(at(&one), at(&a).max(at(&b)));
            }
            for o in ["tickets.create", "tickets.move", "chat.post", "code.push"] {
                prop_assert_eq!(both.caps.allows(o), a.caps.allows(o) && b.caps.allows(o));
                prop_assert_eq!(one.caps.allows(o), a.caps.allows(o) || b.caps.allows(o));
            }
            for h in ["a.e.example", "x.a.e.example", "c.e.example", "b.example", "e.example"] {
                prop_assert_eq!(reached(&both, h), reached(&a, h) && reached(&b, h));
                prop_assert_eq!(reached(&one, h), reached(&a, h) || reached(&b, h));
            }
        }
        /// What is said to go beyond a limit is everything that does, so nothing goes through unseen.
        #[test]
        fn what_goes_beyond_a_limit_is_named(a in could(), limit in could()) {
            let needs = Needs { places: a.caps.places.clone(), reach: a.reach.clone().unwrap_or_default(), acts: a.caps.operations.clone() };
            if needs.beyond(&limit).is_empty() {
                for (p, l) in &needs.places {
                    prop_assert!(*l <= limit.caps.at(p));
                }
                for h in ["a.e.example", "x.a.e.example", "c.e.example", "b.example"] {
                    prop_assert!(!needs.reach.iter().any(|e| reaches(e, h)) || reached(&limit, h));
                }
                if needs.places.values().any(|l| *l > Level::Read) {
                    for o in ["tickets.create", "tickets.move", "chat.post"] {
                        prop_assert!(!a.caps.allows(o) || limit.caps.allows(o), "{}", o);
                    }
                }
            }
        }
    }
}
