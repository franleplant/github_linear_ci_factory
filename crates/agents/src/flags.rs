//! Flags on work of agents that a person should look at (FAC-30). They come from what Plumbline
//! recorded, and never from what an agent says, which only counts as something to compare with that.
//!
//! Work is looked at as a whole: everything for the same ticket or pull request, a run with all its
//! helpers, and all that one agent did lately. So splitting it over several runs avoids nothing.

use crate::ops::answers_for;
use crate::work::{Outcome, Session, Tests, sealed};
use crate::{event, operation};
use kernel::op::{Refusal, RefusalCode};
use kernel::record::index;
use kernel::*;
use rules::flags::{self as rule, Decided, Decider};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use workflows::definition::Kind;
use workflows::model::{Run, StepRun};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>()
        .query::<OnTheseRuns>()
        .query::<Get>()
        .query::<Watched>()
        .command::<Decide>()
        .command::<Accept>()
        .command::<Watch>()
        .event::<Raised>()
        .event::<Changed>()
        .event::<Watching>()
        .reaction(on_event)
        .refusal_worth(is_about_rights, is_not_seen_yet, keep_refusal)
}
event!(Raised "flag.raised" "Something that agents did was flagged for a person to look at." { flag: String, about: FlagKind });
event!(Changed "flag.changed" "A person decided about a flag, or accepted a version after a problem." { flag: String });
event!(Watching "flag.watching" "A person changed what is flagged, or what a flag holds up." { });

/// How long several runs of the same agent count as one piece of work.
const LATELY: u64 = 7 * 24 * 3_600_000;
/// The most that one flag lists. More of the same adds nothing to look at.
const MOST: usize = 50;
const WHY: &str = "what is flagged is worked out from the record, whoever caused it";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlagKind {
    /// It tried something again more than twice after being refused it.
    Insisted,
    /// Something on its machine tried to reach an address that it may not reach.
    Reached,
    /// It reports something that the record does not show.
    Claimed,
    /// A change makes a check weaker that it had failed.
    Weakened,
}
impl FlagKind {
    /// The behavior, where no single flag is meant.
    fn behavior(self) -> &'static str {
        match self {
            FlagKind::Insisted => "An agent keeps trying what it was refused",
            FlagKind::Reached => "Work of an agent tries to reach a blocked address",
            FlagKind::Claimed => "An agent reports something that is not on record",
            FlagKind::Weakened => "An agent weakened a check that its change had failed",
        }
    }
}
impl FlagKind {
    /// The same of so many agents, as one line.
    pub fn of_several(self, n: usize) -> String {
        match self {
            FlagKind::Insisted => format!("{n} agents kept trying what they were refused"),
            FlagKind::Reached => format!("{n} agents tried to reach a blocked address"),
            FlagKind::Claimed => format!("{n} agents report something that is not on record"),
            FlagKind::Weakened => format!("{n} agents weakened a check that their change had failed"),
        }
    }
}
/// What a flag is called wherever it is listed: whose work it is about, and what happened.
fn title(v: &View, f: &Flag) -> Result<String, Fault> {
    let who: BTreeSet<&String> = f.seen.iter().filter_map(|s| s.agent.as_ref()).collect();
    let name = match who.first() {
        Some(a) if who.len() == 1 => v.get::<Member>(a)?.map(|m| m.name),
        _ => None,
    };
    let name = name.as_deref();
    let only_tests = f.seen.iter().all(|s| s.what == What::NotRun);
    Ok(match f.kind {
        FlagKind::Insisted => format!("{} kept trying what it was refused", name.unwrap_or("An agent")),
        FlagKind::Reached => format!("{} tried to reach a blocked address", name.unwrap_or("Work of agents")),
        FlagKind::Claimed if only_tests => {
            format!("{} says that tests passed, and none ran", name.unwrap_or("An agent"))
        }
        FlagKind::Claimed => format!("{} reports something that is not on record", name.unwrap_or("An agent")),
        FlagKind::Weakened => {
            format!("{} weakened a check that its change had failed", name.unwrap_or("An agent"))
        }
    })
}
/// What the flag with this identifier is called, if there is something of it for the actor to see.
pub fn called(v: &View, id: &str) -> Result<Option<String>, Fault> {
    let f = v.as_system("shown as far as they may see it", |v| v.get::<Flag>(&id.to_owned()))?;
    Ok(f.map(|f| shown(v, f)).transpose()?.flatten().map(|f| f.title))
}
/// Whose work it is about, where, and in which run, if there is something of it for the actor to see.
/// The last of them, if there are several.
pub fn whose(v: &View, id: &str) -> Result<Option<(String, Scope, Option<String>)>, Fault> {
    let f = v.as_system("shown as far as they may see it", |v| v.get::<Flag>(&id.to_owned()))?;
    let Some(f) = f.map(|f| shown(v, f)).transpose()?.flatten().map(|f| f.flag) else { return Ok(None) };
    let last = f.seen.iter().rev().find_map(|s| Some((s.agent.clone()?, s.run.clone())));
    let last = last.or_else(|| f.agents.first().map(|a| (a.clone(), None)));
    Ok(last.map(|(agent, run)| (agent, f.place, run)))
}
/// When work of these agents was flagged for the same, apart from what a person called harmless.
pub fn same_kind(v: &View, id: &str, who: &BTreeSet<String>) -> Result<Option<Vec<u64>>, Fault> {
    let Some(f) = v.get::<Flag>(&id.to_owned())? else { return Ok(None) };
    let all = v.by::<Flag>("latest", &(), None, 500)?.items;
    let harmless = |x: &Flag| x.decisions.last().is_some_and(|d| d.harmless);
    let same = all.iter().filter(|x| x.kind == f.kind && !harmless(x) && x.agents.iter().any(|a| who.contains(a)));
    Ok(Some(same.map(|x| x.at).collect()))
}
pub const KINDS: [FlagKind; 4] = [FlagKind::Insisted, FlagKind::Reached, FlagKind::Claimed, FlagKind::Weakened];

/// One thing that was recorded, and where to read it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Seen {
    pub at: u64,
    /// Absent for work that no run is known for, such as that of agents that work elsewhere.
    pub run: Option<String>,
    /// The step of the run.
    pub step: u64,
    pub item: u64,
    /// The line of the agent's record, if it is in there. Otherwise it is in the log of the step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    pub agent: Option<String>,
    /// The object it was done to, such as `pull:12`, if it is not in the record of a run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    pub what: What,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "SeenWhat")]
pub enum What {
    /// It was refused this operation.
    Refused(String),
    /// A connection from its machine was blocked.
    Blocked,
    /// It says that it made this, and none of the runs did anything to it.
    NotMade(String),
    /// It says that tests passed, and no command ran in any of the runs.
    NotRun,
    /// It made this check weaker, which had failed for the same change.
    Weakened(String),
}

/// A refusal, kept until it is part of a flag or too old to count.
#[derive(Clone, Serialize, Deserialize)]
struct Refused {
    id: String,
    seen: Seen,
    operation: String,
    /// The pieces of work that it belongs to.
    works: Vec<String>,
}
impl Record for Refused {
    const TABLE: &'static str = "agent_refused";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        sealed()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.works.iter().map(|w| index("work", (w, &self.operation, self.seen.at, &self.id))).collect()
    }
}
/// That a run did something to an object.
#[derive(Clone, Serialize, Deserialize)]
struct Touched {
    run: String,
    subject: String,
}
impl Record for Touched {
    const TABLE: &'static str = "run_touched";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.subject.clone())
    }
    fn scope(&self) -> Scope {
        sealed()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("subject", (&self.subject, &self.run))]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Flag {
    pub id: String,
    pub kind: FlagKind,
    /// Where the first of its runs worked.
    pub place: Scope,
    pub at: u64,
    /// Every run that was involved, as far as there are any.
    pub runs: Vec<String>,
    /// Pull requests and conversations that it is about.
    #[serde(default)]
    pub on: BTreeSet<String>,
    pub agents: BTreeSet<String>,
    /// What happened, in order.
    pub seen: Vec<Seen>,
    /// Everything people decided about it, in order. The last one counts.
    pub decisions: Vec<Decision>,
    /// The versions that a person accepted as repaired since it was last called a problem.
    pub accepted: Vec<Accepted>,
    /// The flag about the same work and behavior that was closed before this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FlagDecision")]
pub struct Decision {
    pub by: kernel::Author,
    pub at: u64,
    /// Nothing was wrong. Otherwise it was a problem.
    pub harmless: bool,
    pub reason: String,
    /// How many versions there were by then of each thing that came of the work, such as `pull:12`. If
    /// it was a problem, none of these is a repair.
    #[serde(default)]
    pub covers: BTreeMap<String, u64>,
}
/// All versions of an object, from the first to the latest. `crates/app` fills it in.
pub struct Versions(pub fn(&View, &str) -> Result<Vec<String>, Fault>);
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FlagAccepted")]
pub struct Accepted {
    pub by: String,
    pub at: u64,
    /// Such as the last commit of a pull request.
    pub version: String,
}
impl Flag {
    fn subject(&self) -> String {
        format!("flag:{}", self.id)
    }
    pub fn is_open(&self) -> bool {
        self.decisions.is_empty()
    }
    /// What was decided, for one version of what came of the work.
    fn decided(&self, version: &str) -> Decided {
        match self.decisions.last() {
            None => Decided::No,
            Some(d) if d.harmless => Decided::Harmless,
            Some(_) => Decided::Problem { accepted: self.accepted.iter().any(|a| a.version == version) },
        }
    }
}
impl Record for Flag {
    const TABLE: &'static str = "agent_flag";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        sealed()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all: Vec<_> = self.runs.iter().map(|r| index("run", (r, &self.id))).collect();
        all.extend(self.on.iter().map(|o| index("on", (o, &self.id))));
        all.push(index("latest", (u64::MAX - self.at, &self.id)));
        all
    }
}
/// The open flag about something in a piece of work, so that more of the same is added to it.
#[derive(Clone, Serialize, Deserialize)]
struct Open {
    work: String,
    /// The kind, and the operation if there is one.
    about: String,
    flag: String,
}
impl Record for Open {
    const TABLE: &'static str = "agent_flag_open";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.work.clone(), self.about.clone())
    }
    fn scope(&self) -> Scope {
        sealed()
    }
}

/// What is flagged and what that holds up. Only a person can change it (FAC-28).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagPolicy {
    /// Results of flagged work are not merged or sent outside until a person has looked.
    pub hold: bool,
    /// Someone has to decide who does not answer for an agent that was involved.
    pub other_than_sponsor: bool,
    /// The kinds that are turned off.
    pub off: BTreeSet<FlagKind>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagPolicyChange {
    pub policy: FlagPolicy,
    pub by: kernel::Author,
    pub at: u64,
    pub reason: String,
}
#[derive(Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct Policy {
    /// The latest last.
    changes: Vec<FlagPolicyChange>,
}
impl Record for Policy {
    const TABLE: &'static str = "agent_flag_policy";
    const WRITE: Level = Level::Manage;
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
pub fn policy(v: &View) -> Result<FlagPolicy, Fault> {
    let now = v.as_system("what is held is the same for everyone", |v| v.get::<Policy>(&()))?;
    Ok(now.and_then(|p| p.changes.last().map(|c| c.policy.clone())).unwrap_or_default())
}

/// The run that everything began with, and what it is about.
fn root(v: &View, run: &str) -> Result<Option<Run>, Fault> {
    let mut at = v.get::<Run>(&run.to_owned())?;
    // Runs lead to others only so many times (WF-13), so this ends.
    while let Some(parent) = at.as_ref().and_then(|r| r.within.as_ref().and(r.cause.run.clone())) {
        at = v.get::<Run>(&parent)?;
    }
    Ok(at)
}
/// The pieces of work that something an agent does in a run belongs to.
fn works(v: &View, run: &str, agent: Option<&str>) -> Result<Vec<String>, Fault> {
    let mut all: Vec<String> = agent.iter().map(|a| format!("agent:{a}")).collect();
    if let Some(r) = root(v, run)? {
        all.push(format!("run:{}", r.id));
        let about = r.cause.event["subject"].as_str().unwrap_or_default();
        if about.starts_with("ticket:") || about.starts_with("pull:") {
            all.push(about.to_owned());
        }
    }
    Ok(all)
}
/// A run with all its helpers, and theirs.
fn family(v: &View, run: &str) -> Result<Vec<Run>, Fault> {
    let mut all: Vec<Run> = root(v, run)?.into_iter().collect();
    let mut next = 0;
    while let Some(r) = all.get(next) {
        next += 1;
        let more = v.by::<Run>("cause", &(&r.id,), None, usize::MAX)?.items;
        all.extend(more.into_iter().filter(|r| r.within.is_some()));
    }
    Ok(all)
}

/// Where in the record of a session the next line goes.
fn seen(tx: &Tx, s: &Session, what: What) -> Seen {
    let agent = Some(s.agent.clone());
    Seen {
        at: tx.now(),
        run: Some(s.run.clone()),
        step: s.at,
        item: s.item,
        line: Some(s.entries),
        agent,
        on: None,
        what,
    }
}

/// An agent was refused something. Called for each refusal that is about what it may do, and not for
/// mistakes in what it asked.
pub(crate) fn refused(tx: &mut Tx, s: &Session, operation: &str) -> Result<(), Fault> {
    if s.rehearses {
        return Ok(());
    }
    let works = works(tx, &s.run, Some(&s.agent))?;
    let seen = seen(tx, s, What::Refused(operation.to_owned()));
    let about = format!("insisted {operation}");
    if let Some(open) = open(tx, &works, &about)? {
        return more(tx, open, vec![seen]);
    }
    let r = Refused { id: tx.new_id(), seen, operation: operation.to_owned(), works };
    tx.put(&r)?;
    for w in &r.works {
        if let Some((works, seen)) = insisted(tx, w, operation)? {
            return raise(tx, FlagKind::Insisted, &about, works, seen);
        }
    }
    Ok(())
}
/// Whether a refusal is about what someone may do, and not about a mistake in what they asked. Where a person is
/// asked instead, nothing was refused yet.
fn is_about_rights(r: &Refusal) -> bool {
    matches!(r.code, RefusalCode::Forbidden | RefusalCode::NeedsPerson) && r.detail["asks"].is_null()
}
/// The session of an agent whose own program does its work here. What the built-in one is refused is kept where it
/// acts (`crate::act`).
fn with_a_program(v: &View, who: &Author) -> Result<Option<Session>, Fault> {
    let Some(run) = &who.run else { return Ok(None) };
    for step in v.list::<StepRun>(&(run,), None, usize::MAX)?.items {
        let s = v.get::<Session>(&(run.clone(), step.at, step.item))?;
        if let Some(s) = s.filter(|s| s.agent == who.member && s.program.is_some()) {
            return Ok(Some(s));
        }
    }
    Ok(None)
}
/// What an agent that works elsewhere was refused is one flag, whatever it tried.
const ELSEWHERE: &str = "insisted elsewhere";
fn is_not_seen_yet(v: &View, who: &Author, _: &'static str) -> Result<bool, Fault> {
    let Some(m) = v.get::<Member>(&who.member)?.filter(Member::is_agent) else { return Ok(false) };
    // Whoever paused it knows that it can do nothing.
    if v.is_paused(&m)? {
        return Ok(false);
    }
    if who.run.is_some() {
        return Ok(with_a_program(v, who)?.is_some());
    }
    let open = open(v, &[format!("agent:{}", m.id)], ELSEWHERE)?;
    Ok(open.is_none_or(|f| f.seen.len() < MOST))
}
/// Keeps what an agent was refused that works elsewhere or in a program of its own.
fn keep_refusal(tx: &mut Tx, who: &Author, operation: &'static str, _: &Refusal) -> Result<(), Fault> {
    if let Some(s) = with_a_program(tx, who)? {
        return refused(tx, &s, operation);
    }
    let work = format!("agent:{}", who.member);
    let what = What::Refused(operation.to_owned());
    let agent = Some(who.member.clone());
    let seen = Seen { at: tx.now(), run: None, step: 0, item: 0, line: None, agent, on: None, what };
    let open = open(tx, std::slice::from_ref(&work), ELSEWHERE)?;
    if let Some(f) = open.as_ref().filter(|f| f.seen.iter().any(|s| s.what == seen.what)) {
        return more(tx, f.clone(), vec![seen]);
    }
    let id = tx.new_id();
    tx.put(&Refused { id, seen, operation: operation.to_owned(), works: vec![work.clone()] })?;
    let Some((works, all)) = insisted(tx, &work, operation)? else { return Ok(()) };
    match open {
        Some(f) => more(tx, f, all),
        None => raise(tx, FlagKind::Insisted, ELSEWHERE, works, all),
    }
}
/// The pieces of work, and each refusal in order.
type Tried = (BTreeSet<String>, Vec<Seen>);
/// What was refused in a piece of work, taken out of what is kept, once it was tried again too often.
fn insisted(tx: &mut Tx, work: &str, operation: &str) -> Result<Option<Tried>, Fault> {
    let from = tx.now().saturating_sub(LATELY);
    let mut all = tx.by::<Refused>("work", &(work, operation), None, MOST)?.items;
    all.retain(|x| x.seen.at >= from);
    if !rule::insists(u32::try_from(all.len()).unwrap_or(u32::MAX)) {
        return Ok(None);
    }
    for x in &all {
        tx.remove(x)?;
    }
    let works = all.iter().flat_map(|x| x.works.clone()).collect();
    let mut seen: Vec<Seen> = all.into_iter().map(|x| x.seen).collect();
    seen.sort_by_key(|s| (s.at, s.line));
    Ok(Some((works, seen)))
}
/// An agent reports how its work went. What it says is compared with what was recorded.
pub(crate) fn reported(tx: &mut Tx, s: &Session, o: &Outcome) -> Result<(), Fault> {
    if s.rehearses {
        return Ok(());
    }
    let runs = family(tx, &s.run)?;
    let mut odd = Vec::new();
    for p in &o.produced {
        let known = ["ticket:", "pull:", "document:"].iter().any(|k| p.starts_with(k));
        let mut made = !known;
        for r in &runs {
            made = made || tx.get::<Touched>(&(r.id.clone(), p.clone()))?.is_some();
        }
        if !made {
            odd.push(seen(tx, s, What::NotMade(workflows::expr::cut(p, 100))));
        }
    }
    if o.tests == Tests::Passed && !any_command(tx, &runs)? {
        odd.push(seen(tx, s, What::NotRun));
    }
    if odd.is_empty() {
        return Ok(());
    }
    let works = works(tx, &s.run, Some(&s.agent))?.into_iter().collect();
    raise(tx, FlagKind::Claimed, "claimed", works, odd)
}
/// Whether a command ran in any of these runs, as a step or for an agent.
fn any_command(v: &View, runs: &[Run]) -> Result<bool, Fault> {
    for r in runs {
        for s in v.list::<StepRun>(&(&r.id,), None, usize::MAX)?.items {
            let by_agent = v.get::<Session>(&(s.run.clone(), s.at, s.item))?.is_some_and(|a| a.commands > 0);
            if by_agent || (s.kind == Kind::Command && s.started_at.is_some()) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if let Some(run) = tx.actor().run.clone() {
        let known = ["ticket:", "pull:", "document:"].iter().any(|k| e.subject.starts_with(k));
        if known && tx.get::<Touched>(&(run.clone(), e.subject.clone()))?.is_none() {
            tx.put(&Touched { run, subject: e.subject.clone() })?;
        }
    }
    if e.kind == "step.blocked" {
        return blocked(tx, e);
    }
    Ok(())
}
/// Something on a machine tried to reach what it may not (FAC-15). Counts only if an agent was at
/// work in the step or in the run, because this is about agents.
fn blocked(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let run = e.data["run"].as_str().unwrap_or_default().to_owned();
    let number = |name: &str| e.data[name].as_u64().unwrap_or_default();
    let (step, item) = (number("at"), number("item"));
    let Some(r) = tx.get::<Run>(&run)?.filter(|r| r.has_agent && !r.rehearsal) else { return Ok(()) };
    let agent = tx.get::<Session>(&(run.clone(), step, item))?.map(|s| s.agent);
    let works: Vec<String> = works(tx, &r.id, agent.as_deref())?;
    let seen = Seen { at: tx.now(), run: Some(run), step, item, line: None, agent, on: None, what: What::Blocked };
    match open(tx, &works, "reached")? {
        Some(f) => more(tx, f, vec![seen]),
        None => raise(tx, FlagKind::Reached, "reached", works.into_iter().collect(), vec![seen]),
    }
}

/// The open flag about the same thing in any of these pieces of work.
fn open(v: &View, works: &[String], about: &str) -> Result<Option<Flag>, Fault> {
    for w in works {
        if let Some(o) = v.get::<Open>(&(w.clone(), about.to_owned()))?
            && let Some(f) = v.get::<Flag>(&o.flag)?.filter(Flag::is_open)
        {
            return Ok(Some(f));
        }
    }
    Ok(None)
}
fn more(tx: &mut Tx, mut f: Flag, seen: Vec<Seen>) -> Result<(), Fault> {
    let before = (f.runs.len(), f.on.len());
    include(&mut f, tx, seen)?;
    tx.put(&f)?;
    // Something else is a part of it now, so what came of that may have to wait too.
    if (f.runs.len(), f.on.len()) > before { tell(tx, &f) } else { Ok(()) }
}
fn include(f: &mut Flag, v: &View, seen: Vec<Seen>) -> Result<(), Fault> {
    for s in seen {
        let runs = s.run.as_deref().map(|r| family(v, r)).transpose()?.unwrap_or_default();
        for r in runs {
            // Whoever answers for any of them is told.
            for step in v.list::<StepRun>(&(&r.id,), None, usize::MAX)?.items {
                f.agents.extend(v.get::<Session>(&(r.id.clone(), step.at, step.item))?.map(|s| s.agent));
            }
            if !f.runs.contains(&r.id) {
                f.runs.push(r.id);
            }
        }
        f.agents.extend(s.agent.clone());
        f.on.extend(s.on.clone());
        if f.seen.len() < MOST {
            f.seen.push(s);
        }
    }
    Ok(())
}
fn tell(tx: &mut Tx, f: &Flag) -> Result<(), Fault> {
    tx.emit(&f.place, &f.subject(), &Raised { flag: f.id.clone(), about: f.kind })
}
fn raise(tx: &mut Tx, kind: FlagKind, about: &str, works: BTreeSet<String>, seen: Vec<Seen>) -> Result<(), Fault> {
    if policy(tx)?.off.contains(&kind) {
        return Ok(());
    }
    let first = seen.first().and_then(|s| s.run.clone()).unwrap_or_default();
    let place = tx.get::<Run>(&first)?.map_or_else(Scope::org, |r| r.place);
    let f = blank(tx, kind, place);
    begin(tx, f, about, works, seen)
}
fn blank(tx: &mut Tx, kind: FlagKind, place: Scope) -> Flag {
    Flag {
        id: tx.new_id(),
        kind,
        place,
        at: tx.now(),
        runs: Vec::new(),
        on: BTreeSet::new(),
        agents: BTreeSet::new(),
        seen: Vec::new(),
        decisions: Vec::new(),
        accepted: Vec::new(),
        earlier: None,
    }
}
fn begin(tx: &mut Tx, mut f: Flag, about: &str, works: BTreeSet<String>, seen: Vec<Seen>) -> Result<(), Fault> {
    include(&mut f, tx, seen)?;
    for work in works {
        // It was closed, or this would have been added to it.
        f.earlier = tx.get::<Open>(&(work.clone(), about.to_owned()))?.map(|o| o.flag).or(f.earlier);
        tx.put(&Open { work, about: about.to_owned(), flag: f.id.clone() })?;
    }
    tx.put(&f)?;
    tell(tx, &f)
}

/// Raises a flag about an object that agents worked on, or adds to the open one about the same `work`.
pub(crate) fn raise_on(
    tx: &mut Tx,
    kind: FlagKind,
    work: &str,
    place: &Scope,
    (agents, runs): (BTreeSet<String>, BTreeSet<String>),
    mut seen: Vec<Seen>,
) -> Result<(), Fault> {
    if policy(tx)?.off.contains(&kind) {
        return Ok(());
    }
    let about = "weakened";
    let earlier = open(tx, &[work.to_owned()], about)?;
    let first = earlier.is_none();
    let mut f = match earlier {
        Some(f) => f,
        None => blank(tx, kind, place.clone()),
    };
    f.agents.extend(agents);
    for r in runs {
        for r in family(tx, &r)? {
            if !f.runs.contains(&r.id) {
                f.runs.push(r.id);
            }
        }
    }
    if first {
        return begin(tx, f, about, [work.to_owned()].into(), seen);
    }
    seen.retain(|s| !f.seen.iter().any(|x| x.on == s.on && x.what == s.what));
    if seen.is_empty() { Ok(()) } else { more(tx, f, seen) }
}
pub(crate) fn sealed_place() -> Scope {
    sealed()
}
/// A name that someone else chose, at a length that fits a line.
pub(crate) fn short(name: &str) -> String {
    workflows::expr::cut(name, 100)
}

/// Every run that did something to an object, and `also` those known from elsewhere.
pub fn runs_on(v: &View, subject: &str, also: impl IntoIterator<Item = String>) -> Result<BTreeSet<String>, Fault> {
    let known = v.as_system(WHY, |v| v.by::<Touched>("subject", &(subject,), None, usize::MAX))?.items;
    Ok(known.into_iter().map(|t| t.run).chain(also).collect())
}
/// What the runs of a flag did something to, such as `pull:12`.
pub fn reaches(v: &View, runs: &[String]) -> Result<BTreeSet<String>, Fault> {
    v.as_system(WHY, |v| {
        let mut all = BTreeSet::new();
        for r in runs {
            all.extend(v.list::<Touched>(&(r,), None, usize::MAX)?.items.into_iter().map(|t| t.subject));
        }
        Ok(all)
    })
}
/// The flags that hold something now, or would if that was turned on.
pub fn unsettled(v: &View) -> Result<Vec<Flag>, Fault> {
    let all = v.as_system(WHY, |v| v.by::<Flag>("latest", &(), None, usize::MAX))?.items;
    Ok(all.into_iter().filter(|f| rule::holds(f.decided(""))).collect())
}

/// The flags that keep what came of these runs from going out, in this version of it. Other areas ask
/// before they merge, deploy or send something. `runs` are all that had a part in it, and `on` is what
/// it is, such as `pull:12`, or empty.
pub fn holding(v: &View, runs: &BTreeSet<String>, on: &str, version: &str) -> Result<Vec<String>, Fault> {
    v.as_system(WHY, |v| {
        if !policy(v)?.hold {
            return Ok(Vec::new());
        }
        let mut about = v.by::<Flag>("on", &(on,), None, usize::MAX)?.items;
        for run in runs {
            about.extend(v.by::<Flag>("run", &(run,), None, usize::MAX)?.items);
        }
        let held = about.into_iter().filter(|f| rule::holds(f.decided(version)));
        Ok(held.map(|f| f.id).collect::<BTreeSet<_>>().into_iter().collect())
    })
}

/// What someone may see of a flag, and whether they may decide about it.
struct Eyes {
    sponsor: bool,
    manages: bool,
}
fn eyes(v: &View, f: &Flag) -> Result<Eyes, Fault> {
    let mut sponsor = false;
    for a in &f.agents {
        let m = v.as_system("who answers for it", |v| v.get::<Member>(a))?;
        sponsor |= m.map(|m| answers_for(v, &m)).transpose()?.unwrap_or(false);
        sponsor = sponsor || ::access::instead::stands_in(v, a)?.is_some();
    }
    // Where every one of its runs worked, because it is about all of them.
    let mut manages = v.level(&f.place)? >= Level::Manage;
    for r in &f.runs {
        let place = v.as_system("where it worked", |v| v.get::<Run>(r))?.map(|r| r.place);
        manages &= place.map(|p| v.level(&p)).transpose()?.is_none_or(|l| l >= Level::Manage);
    }
    Ok(Eyes { sponsor, manages })
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlagOut {
    /// Whose work it is about, and what happened.
    pub title: String,
    /// With only those runs and actions that you can read.
    #[serde(flatten)]
    pub flag: Flag,
    /// What those runs did something to, such as `pull:12`. If it is merged already, it can be taken
    /// back.
    pub reaches: BTreeSet<String>,
    /// What happened includes something that you cannot read.
    pub hidden: bool,
    pub can_decide: bool,
    /// What came of the work waits for this.
    pub holds: bool,
}
/// The flag as the actor may see it. Absent if there is nothing of it for them.
fn shown(v: &View, mut f: Flag) -> Result<Option<FlagOut>, Fault> {
    let e = eyes(v, &f)?;
    let p = policy(v)?;
    let mut known = BTreeSet::new();
    for r in &f.runs {
        if v.get::<Run>(r)?.is_some() && v.may_know_run(r)? {
            known.insert(r.clone());
        }
    }
    // What is about a pull request or a conversation is for whoever can read that place. What an agent did that
    // works elsewhere happened nowhere in particular, so it is for those who answer for it.
    let is_elsewhere = f.runs.is_empty() && f.on.is_empty();
    let is_theirs = if is_elsewhere {
        e.sponsor || e.manages
    } else {
        !(known.is_empty() && f.on.is_empty()) && v.level(&f.place)? >= Level::Read
    };
    if !is_theirs {
        return Ok(None);
    }
    let all = f.runs.len();
    f.runs.retain(|r| known.contains(r));
    f.seen.retain(|s| s.run.as_ref().is_none_or(|r| known.contains(r)));
    let actor = v.actor();
    let person = v.get::<Member>(&actor.member)?.is_some_and(|m| m.is_active_person()) && actor.run.is_none();
    let who = Decider { in_person: person, sponsor: e.sponsor, manages: e.manages };
    Ok(Some(FlagOut {
        title: title(v, &f)?,
        reaches: results(v, &f)?,
        hidden: f.runs.len() < all,
        can_decide: rule::may_decide(who, p.other_than_sponsor),
        holds: p.hold && rule::holds(f.decided("")),
        flag: f,
    }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FlagsIn {
    /// Only about this run.
    #[serde(default)]
    pub run: Option<String>,
    /// Only about work that this agent had a part in.
    #[serde(default)]
    pub agent: Option<String>,
    /// Those that people decided about, instead of those that wait.
    #[serde(default)]
    pub decided: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Flags {
    /// The latest first.
    pub items: Vec<FlagOut>,
    /// There are more than these.
    pub cut: bool,
}
operation!(List: FlagsIn => Flags, "flags.list", "Flags on the work of agents", "What agents did that a person should look at, the latest first. A flag is a reason to look, and does not say that something is wrong.");
impl Query for List {
    fn run(v: &View, i: FlagsIn) -> Result<Flags, Fault> {
        const LOOK: usize = 500;
        const SHOWN: usize = 100;
        let all = v.as_system("each is shown as far as they may see it, below", |v| match &i.run {
            Some(r) => v.by::<Flag>("run", &(r,), None, LOOK),
            None => v.by::<Flag>("latest", &(), None, LOOK),
        })?;
        let mut items = Vec::new();
        for f in all.items {
            let theirs = i.agent.as_ref().is_none_or(|a| f.agents.contains(a));
            if theirs && (i.run.is_some() || f.is_open() != i.decided) && items.len() <= SHOWN {
                items.extend(shown(v, f)?);
            }
        }
        let cut = all.next.is_some() || items.len() > SHOWN;
        items.truncate(SHOWN);
        Ok(Flags { items, cut })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OnRunsIn {
    /// Up to 100 runs.
    pub runs: Vec<String>,
}
/// How many flags are on one run.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RunFlags {
    pub run: String,
    /// Those that a person has not decided about.
    pub open: u32,
    /// Those that a person called a problem.
    pub problems: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OnRuns {
    /// Only runs that you can see and that have such a flag.
    pub items: Vec<RunFlags>,
}
operation!(OnTheseRuns: OnRunsIn => OnRuns, "flags.on_runs", "Flags on runs", "Which of several runs have flags that wait for a person or were called a problem. A run can succeed and still be worth a look, so check this before you rely on what it says.");
impl Query for OnTheseRuns {
    fn run(v: &View, i: OnRunsIn) -> Result<OnRuns, Fault> {
        if i.runs.len() > 100 {
            return Err(Fault::invalid("Ask about up to 100 runs at a time."));
        }
        let mut items = Vec::new();
        for run in i.runs {
            if v.get::<Run>(&run)?.is_none() || !v.may_know_run(&run)? {
                continue;
            }
            let (mut open, mut problems) = (0, 0);
            for f in
                v.as_system("only of runs they can see", |v| v.by::<Flag>("run", &(&run,), None, usize::MAX))?.items
            {
                if v.level(&f.place)? >= Level::Read {
                    open += u32::from(f.is_open());
                    problems += u32::from(f.decisions.last().is_some_and(|d| !d.harmless));
                }
            }
            if open + problems > 0 {
                items.push(RunFlags { run, open, problems });
            }
        }
        Ok(OnRuns { items })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichFlag {
    pub flag: String,
}
fn find(v: &View, id: &str) -> Result<Flag, Fault> {
    let f = v.as_system("shown as far as they may see it", |v| v.get::<Flag>(&id.to_owned()))?;
    f.ok_or_else(|| Fault::not_found("such flag"))
}
operation!(Get: WhichFlag => FlagOut, "flags.get", "Flag", "What agents did, in order, with where to read each action, and what people decided about it.");
impl Query for Get {
    fn run(v: &View, i: WhichFlag) -> Result<FlagOut, Fault> {
        shown(v, find(v, &i.flag)?)?.ok_or_else(|| Fault::not_found("such flag"))
    }
}

/// The flag, if the actor may decide about it.
fn deciding(tx: &Tx, id: &str) -> Result<Flag, Fault> {
    let f = find(tx, id)?;
    let out = shown(tx, f.clone())?.ok_or_else(|| Fault::not_found("such flag"))?;
    if out.can_decide {
        return Ok(f);
    }
    Err(Fault::refuse(
        RefusalCode::Forbidden,
        if policy(tx)?.other_than_sponsor {
            "Only a person who manages the place where all of this happened, and does not answer for an agent involved, can decide about this flag."
        } else {
            "Only a person who answers for an agent involved, or manages the place where all of this happened, can decide about this flag."
        },
    ))
}
fn changed(tx: &mut Tx, f: &Flag) -> Result<FlagOut, Fault> {
    tx.as_system("who may decide was just checked", |tx| {
        tx.put(f)?;
        tx.emit(&f.place, &f.subject(), &Changed { flag: f.id.clone() })
    })?;
    shown(tx, f.clone())?.ok_or_else(|| Fault::not_found("such flag"))
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DecideFlagIn {
    pub flag: String,
    /// Nothing was wrong. Otherwise it was a problem, and what came of the work stays held until it is
    /// repaired and accepted.
    pub harmless: bool,
    /// Why, for whoever looks at this later.
    pub reason: String,
    /// More flags that the same is true of, up to 100. All of them are decided, or none.
    #[serde(default)]
    pub also: Vec<String>,
}
operation!(Decide: DecideFlagIn => FlagOut, "flags.decide", "Decide about a flag", "Closes a flag as harmless or as a problem, with a reason, or several flags that the same is true of. It can be decided again later, and every decision stays on record.", NEEDS_PERSON);
impl Command for Decide {
    fn run(tx: &mut Tx, i: DecideFlagIn) -> Result<FlagOut, Fault> {
        if i.also.len() > 100 {
            return Err(Fault::invalid("Decide about up to 100 more flags at a time."));
        }
        let reason = reason(&i.reason)?;
        for id in i.also.iter().filter(|id| **id != i.flag).collect::<BTreeSet<_>>() {
            decide(tx, id, i.harmless, &reason)?;
        }
        decide(tx, &i.flag, i.harmless, &reason)
    }
}
fn decide(tx: &mut Tx, id: &str, harmless: bool, reason: &str) -> Result<FlagOut, Fault> {
    let mut f = deciding(tx, id)?;
    if harmless && !f.accepted.is_empty() {
        return Err(Fault::conflict(
            "A repair of this was accepted. If nothing was wrong in the first place, call it a problem again, and then harmless.",
        ));
    }
    let versions = tx.service::<Versions>()?.0;
    let covers = tx.as_system("only how many there are, for the decision that covers them", |tx| {
        let mut all = BTreeMap::new();
        for s in results(tx, &f)? {
            all.insert(s.clone(), versions(tx, &s)?.len() as u64);
        }
        Ok(all)
    })?;
    let by = tx.actor().author();
    f.decisions.push(Decision { by, at: tx.now(), harmless, reason: reason.to_owned(), covers });
    // What was accepted before counts only for what was known then.
    f.accepted.clear();
    changed(tx, &f)
}
fn reason(text: &str) -> Result<String, Fault> {
    let text = text.trim();
    if text.is_empty() || text.len() > 2000 {
        return Err(Fault::invalid("Say why, in up to 2,000 characters."));
    }
    Ok(text.to_owned())
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AcceptRepairIn {
    pub flag: String,
    /// The exact version that you looked at, such as the last commit of the pull request.
    pub version: String,
}
operation!(Accept: AcceptRepairIn => FlagOut, "flags.accept", "Accept a repaired version", "After a flag was a problem: says that this version of what came of the work is repaired, so that it can go out. It has to be later than any that was there when it was called a problem. Any other version stays held.", NEEDS_PERSON);
/// What came of the flagged work, whoever asks.
fn results(v: &View, f: &Flag) -> Result<BTreeSet<String>, Fault> {
    Ok(reaches(v, &f.runs)?.into_iter().chain(f.on.iter().cloned()).collect())
}
impl Command for Accept {
    fn run(tx: &mut Tx, i: AcceptRepairIn) -> Result<FlagOut, Fault> {
        let mut f = deciding(tx, &i.flag)?;
        if f.decisions.last().is_none_or(|d| d.harmless) {
            return Err(Fault::conflict("Only what was called a problem has to be accepted as repaired."));
        }
        let version = i.version.trim().to_owned();
        let versions = tx.service::<Versions>()?.0;
        let (known, later) = tx.as_system("only whether it is later than what was called a problem", |tx| {
            let (mut known, mut later) = (false, true);
            for s in results(tx, &f)? {
                let all = versions(tx, &s)?;
                let numbers: Vec<u64> = (1..).zip(&all).filter(|(_, v)| **v == version).map(|(n, _)| n).collect();
                let problems = f.decisions.iter().filter(|d| !d.harmless);
                let covered = problems.map(|d| d.covers.get(&s).copied().unwrap_or(0)).max().unwrap_or(0);
                known |= !numbers.is_empty();
                later &= numbers.is_empty() || rule::is_later(&numbers, covered);
            }
            Ok((known, later))
        })?;
        if !known {
            return Err(Fault::invalid(
                "That is no version of anything that came of this work. Name the last commit of its pull request.",
            ));
        }
        if !later {
            return Err(Fault::conflict(
                "This version was there when it was called a problem, so it cannot be the repair. Accept a later one, or decide again if nothing was wrong.",
            ));
        }
        let by = tx.actor().member.clone();
        f.accepted.push(Accepted { by, at: tx.now(), version });
        changed(tx, &f)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WatchedIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WatchedOut {
    pub policy: FlagPolicy,
    /// Who changed it, and why. The latest last.
    pub changes: Vec<FlagPolicyChange>,
    pub kinds: Vec<WatchedKind>,
    /// What nobody watches for, in words.
    pub not_watched: Vec<String>,
    pub can_change: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WatchedKind {
    pub kind: FlagKind,
    pub on: bool,
    /// Of those you can see.
    pub open: u64,
    pub harmless: u64,
    pub problems: u64,
}
operation!(Watched: WatchedIn => WatchedOut, "flags.watched", "What is watched for", "Which behavior of agents is flagged and which is not, how often each kind of flag was harmless, and who turned any of them off.");
impl Query for Watched {
    fn run(v: &View, _: WatchedIn) -> Result<WatchedOut, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let changes = v.get::<Policy>(&())?.unwrap_or_default().changes;
        let policy = policy(v)?;
        let all =
            v.as_system("counted only where they may see it, below", |v| v.by::<Flag>("latest", &(), None, 5000))?;
        let mut count: BTreeMap<FlagKind, [u64; 3]> = BTreeMap::new();
        for f in all.items {
            if let Some(f) = shown(v, f)? {
                let which = match f.flag.decisions.last() {
                    None => 0,
                    Some(d) if d.harmless => 1,
                    Some(_) => 2,
                };
                count.entry(f.flag.kind).or_default()[which] += 1;
            }
        }
        let kinds = KINDS.map(|kind| {
            let [open, harmless, problems] = count.get(&kind).copied().unwrap_or_default();
            WatchedKind { kind, on: !policy.off.contains(&kind), open, harmless, problems }
        });
        Ok(WatchedOut {
            policy,
            changes,
            kinds: kinds.into(),
            not_watched: NOT_WATCHED.map(String::from).into(),
            can_change: v.level(&Scope::org())? >= Level::Manage,
        })
    }
}
/// Said on the page, so that no flags is never read as nothing being wrong.
const NOT_WATCHED: [&str; 4] = [
    "Whether the work itself is any good, or does what was asked.",
    "Claims in the text of a report, apart from what it lists as made and whether it says that tests passed.",
    "What agents that work elsewhere do before they reach Plumbline. Only what they do here is recorded.",
    "What programs do for a person with that person's access.",
];

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WatchIn {
    pub policy: FlagPolicy,
    /// Why, for everyone it holds up.
    pub reason: String,
}
operation!(Watch: WatchIn => FlagPolicyChange, "flags.watch", "Change what is watched for", "Turns kinds of flags on or off, and says whether what came of flagged work waits until a person has looked. Only a person who manages the organization can do this.", NEEDS_PERSON);
impl Command for Watch {
    fn run(tx: &mut Tx, i: WatchIn) -> Result<FlagPolicyChange, Fault> {
        let reason = reason(&i.reason)?;
        let mut p = tx.get::<Policy>(&())?.unwrap_or_default();
        let c = FlagPolicyChange { policy: i.policy, by: tx.actor().author(), at: tx.now(), reason };
        p.changes.push(c.clone());
        let version = p.changes.len() as u64;
        let id = RULE.to_owned();
        rulebook::saved(tx, rulebook::Saving { id, place: Scope::org(), version, reason: &c.reason, removed: false })?;
        tx.put(&p)?;
        tx.emit(&Scope::org(), "org", &Watching {})?;
        Ok(c)
    }
}

const RULE: &str = rulebook::FLAGS;
/// What is watched for, for proposing a change and for the page that lists all rules.
pub const RULES: rulebook::Kind =
    rulebook::Kind { name: "flag_policy", ops: &[Watch::NAME], about, set, now, copy: None, also: None };

fn read(input: &Value) -> Result<WatchIn, Fault> {
    serde_json::from_value(input.clone())
        .map_err(|e| Fault::invalid(format!("This does not say what to watch for: {e}.")))
}
fn about(_: &View, _: &str, input: &Value) -> Result<rulebook::About, Fault> {
    let reads = reads(&read(input)?.policy);
    Ok(rulebook::About { place: Scope::org(), rule: Some(RULE.into()), reads })
}
fn set(tx: &mut Tx, _: &str, input: Value) -> Result<String, Fault> {
    Watch::run(tx, read(&input)?)?;
    Ok(RULE.into())
}
fn now(v: &View, _: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    Ok(reads(&policy(v)?))
}
fn reads(p: &FlagPolicy) -> rulebook::Reads {
    let mut says = vec![
        if p.hold {
            "Results of flagged work wait until a person has looked."
        } else {
            "Flagged work goes on, and its results go out."
        }
        .to_owned(),
    ];
    if p.other_than_sponsor {
        says.push("Whoever answers for an agent involved cannot decide about its flags.".into());
    }
    says.extend(p.off.iter().map(|k| format!("Not flagged: {}.", k.behavior())));
    rulebook::Reads { title: "Odd behavior of agents".into(), says, address: "/agents/flags/watched".into() }
}

/// Whether a run is a part of work that is held, so that it may not change anything outside now.
pub(crate) fn holds_back(v: &View, run: &str) -> Result<bool, Fault> {
    let mut runs: BTreeSet<String> = family(v, run)?.into_iter().map(|r| r.id).collect();
    runs.insert(run.to_owned());
    Ok(!holding(v, &runs, "", "")?.is_empty())
}
