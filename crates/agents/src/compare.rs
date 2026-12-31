//! Two versions of an agent on the same past tasks (FAC-23). Each does every task again as a
//! rehearsal: it reads what is there now, what it would change is checked and answered as always but
//! not kept, and nothing goes to an outside service that would change something there.
//!
//! Two versions of a workflow are compared in the same way. Its agents rehearse, its commands run
//! without secrets, and the rest only says what it would do.
//!
//! Which was better is said by `rules::compare`, and only if there were enough tasks.

use crate::definition::millionths;
use crate::ops::{self, Agent};
use crate::work::{Entry, How, Outcome, Part, Phase, Session};
use crate::{definition, draft, event, operation, own};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use rules::compare as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use workflows::engine::Start;
use workflows::expr;
use workflows::model::{Cause, Money, Run, RunState, StartedBy, StepRun, Workflow};
use workflows::trial;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Compare>()
        .command::<CompareWorkflow>()
        .command::<Judge>()
        .query::<Get>()
        .query::<List>()
        .query::<ListOfWorkflow>()
        .event::<Compared>()
        .event::<Judged>()
}
event!(Compared "agent.compared" "Two versions of an agent or a workflow began to do the same past tasks, to compare them." { comparison: String, agent: String, workflow: Option<String> });
event!(Judged "agent.judged" "A person said which version did a task better." { comparison: String, agent: String, workflow: Option<String> });

/// What an agent is told when it rehearses.
pub(crate) const ABOUT: &str = "\n\nThis is a rehearsal of a task from the past. You read what is there now. What you \
    change is checked and answered as always, but it is not kept, so you will not find it afterwards. Go on as if it \
    had been done, and report as you always would.";
pub(crate) const NOT_SENT: &str = "Rehearsed, so nothing was sent. Go on as if it had worked.";
pub(crate) const NOT_KEPT: &str = "Rehearsed, so your memory stays as it was.";
pub(crate) const NOBODY: &str =
    "Nobody is asked in a rehearsal. Say what you would have asked, and go on with the option you recommend.";
pub(crate) const NO_HELP: &str = "Other agents do not help in a rehearsal. Do this part yourself.";

/// The most tasks if nobody says how many.
const USUAL: usize = 20;
/// How much of a task is shown, in bytes.
const BEGINNING: usize = 200;
/// How far back it looks for tasks.
const BACK: usize = 1000;

/// Says that a run is a rehearsal, and of which version.
#[derive(Clone, Serialize, Deserialize)]
struct Rehearsal {
    run: String,
    agent: String,
    version: u64,
    /// What it is, if it was only proposed (FAC-24).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}
impl Record for Rehearsal {
    const TABLE: &'static str = "agent_rehearsal";
    type Key = String;
    fn key(&self) -> String {
        self.run.clone()
    }
    fn scope(&self) -> Scope {
        crate::work::sealed()
    }
}
/// What the agent is in this run, if that is not simply the version in force.
pub(crate) fn rehearsed(v: &View, run: &str) -> Result<Option<Agent>, Fault> {
    match v.get::<Rehearsal>(&run.to_owned())? {
        Some(Rehearsal { text: Some(text), agent, version, .. }) => as_proposed(&agent, version, &text).map(Some),
        Some(r) => ops::at_version(v, &r.agent, r.version),
        None => Ok(None),
    }
}
fn as_proposed(agent: &str, version: u64, text: &str) -> Result<Agent, Fault> {
    let d = definition::read(text).map_err(|p| Fault::invalid(format!("The proposal has mistakes. {}", p.message)))?;
    Ok(Agent { id: agent.to_owned(), version, definition: d })
}
/// The same access for reading, and none for anything else. For programs on a machine, whose
/// changes cannot be rehearsed.
pub(crate) fn only_looks(v: &View, mut caps: Caps) -> Caps {
    for level in caps.places.values_mut() {
        *level = (*level).min(Level::Read);
    }
    caps.elsewhere = caps.elsewhere.min(Level::Read);
    let queries = v.registry().ops.values().filter(|o| o.is_query() && caps.allows(o.name));
    caps.operations = Some(queries.map(|o| o.name.to_owned()).collect());
    caps
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Comparison {
    pub id: String,
    /// Empty if it is about a workflow.
    pub agent: String,
    /// The workflow, if it is about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// The versions that are compared.
    pub first: u64,
    pub second: u64,
    pub by: kernel::Author,
    pub at: u64,
    pub tasks: Vec<Pair>,
    /// The second version was only proposed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<Proposed>,
}
/// A change to an agent or a workflow that was proposed because of what went wrong (FAC-24).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProposedImprovement")]
pub struct Proposed {
    pub text: String,
    /// What the model says about it.
    pub about: String,
    /// The runs that went wrong. Only those who can read them all see the proposal.
    pub goes_by: Vec<String>,
    /// The version that it became, once a person put it in force.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied: Option<u64>,
}
/// Whether the actor can read everything that these runs read.
pub(crate) fn may_read(v: &View, runs: &[String]) -> Result<bool, Fault> {
    for r in runs {
        if v.get::<Run>(r)?.is_none() || !v.may_know_run(r)? {
            return Ok(false);
        }
    }
    Ok(true)
}
/// Whether one of the two is still at work on it.
pub(crate) fn is_open(v: &View, t: &Pair) -> Result<bool, Fault> {
    let open = |id: &String| Ok::<_, Fault>(v.get::<Run>(id)?.is_some_and(|r| r.ended_at.is_none()));
    v.as_system("only whether the comparison is over", |_| Ok(open(&t.first)? || open(&t.second)?))
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ComparisonPair")]
pub struct Pair {
    /// The run that did this task in the past.
    pub past: String,
    /// The rehearsals by the first and by the second version.
    pub first: String,
    pub second: String,
    /// What a person said about it, which counts instead of how the agents say it went.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judged: Option<Judgement>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Judgement {
    pub better: Better,
    pub by: kernel::Author,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Better {
    First,
    Second,
    Same,
}
impl Record for Comparison {
    const TABLE: &'static str = "agent_comparison";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let (name, of) = match &self.workflow {
            Some(w) => ("workflow", w),
            None => ("agent", &self.agent),
        };
        vec![index(name, (of, u64::MAX - self.at, &self.id))]
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentCompareIn")]
pub struct CompareIn {
    /// Its identifier or its name.
    pub agent: String,
    /// The versions to compare.
    pub first: u64,
    /// Leave it out if you give `draft`.
    #[serde(default)]
    pub second: Option<u64>,
    /// A draft of yours from `agents.improve`, to compare with the version that it would change.
    #[serde(default)]
    pub draft: Option<String>,
    /// Runs whose tasks they do again. The agent's latest ones, if left out.
    #[serde(default)]
    pub tasks: Option<Vec<String>>,
    /// How many of the latest tasks, up to 100. 20 if left out.
    #[serde(default)]
    pub most: Option<usize>,
    /// The most that one version may spend on one task. What the agent may spend, if left out.
    #[serde(default)]
    pub dollars: Option<f64>,
}
operation!(Compare: CompareIn => Comparison, "agents.compare", "Compare versions of an agent", "Has two versions of an agent do the same past tasks again, to compare how they went, what they cost and how long they took. They only rehearse: nothing they do is kept. It costs what the models cost, for each version and task.");
impl Command for Compare {
    fn run(tx: &mut Tx, i: CompareIn) -> Result<Comparison, Fault> {
        by_no_run(tx)?;
        let (m, _) = own::known(tx, &i.agent)?.map_err(Fault::conflict)?;
        let version = |n| ops::at_version(tx, &m.id, n)?.ok_or_else(|| Fault::not_found("such version"));
        let (second, proposed) = match (i.second, &i.draft) {
            (Some(n), None) if n == i.first => return Err(Fault::invalid("Choose two different versions.")),
            (Some(n), None) => (version(n)?, None),
            (None, Some(d)) => {
                let (text, about, of) = draft::ready(tx, d)?.ok_or_else(|| Fault::not_found("such proposal"))?;
                if of.workflow.is_some() || (&of.agent, of.version) != (&m.id, i.first) {
                    return Err(Fault::invalid("This proposal changes another agent, or another version of it."));
                }
                let new = as_proposed(&m.id, i.first + 1, &text)?;
                // As in saving it: a rehearsal reads what the text asks for.
                ops::may_have(tx, &new.definition)?;
                (new, Some(Proposed { text, about, goes_by: of.runs, applied: None }))
            }
            _ => return Err(Fault::invalid("Give a second version, or a draft.")),
        };
        let agents = [version(i.first)?, second];
        let past = match i.tasks {
            Some(runs) => chosen(tx, &m.id, &runs)?,
            None => latest(tx, &m.id, i.most.unwrap_or(USUAL).clamp(1, rule::MOST))?,
        };
        if past.is_empty() {
            return Err(Fault::conflict("There is no finished task of this agent that you could have done again."));
        }
        let me = tx.actor().clone();
        let mut tasks = Vec::new();
        for (run, task) in past {
            let mut both = Vec::new();
            for a in &agents {
                let cause = Cause {
                    by: StartedBy::Hand,
                    event: run.cause.event.clone(),
                    run: None,
                    author: Some(me.author()),
                    repeats: None,
                    replays: None,
                };
                let start = Start {
                    contents: run.contents.clone(),
                    asked_by: Some(me.asked_by.clone().unwrap_or_else(|| me.member.clone())),
                    most: i.dollars.map(millionths),
                    untrusted: run.untrusted || tx.is_untrusted_run(&run.id)?,
                    rehearsal: true,
                    ..Start::new(cause)
                };
                let new = tx.as_system("they may have work done there, as was just checked", |tx| {
                    let new = own::rehearse(tx, &m, a, &run.place, &task, start)?;
                    if let Ok(new) = &new {
                        let text = proposed.as_ref().filter(|_| a.version != i.first).map(|p| p.text.clone());
                        tx.put(&Rehearsal { run: new.id.clone(), agent: m.id.clone(), version: a.version, text })?;
                        // The task may say what the run before had read.
                        tx.has_read_all(&new.id, &run.id)?;
                    }
                    Ok(new)
                })?;
                both.push(new.map_err(Fault::conflict)?.id);
            }
            let second = both.pop().unwrap_or_default();
            tasks.push(Pair { past: run.id, first: both.pop().unwrap_or_default(), second, judged: None });
        }
        let c = Comparison {
            id: tx.new_id(),
            agent: m.id,
            workflow: None,
            first: i.first,
            second: agents[1].version,
            by: me.author(),
            at: tx.now(),
            tasks,
            proposed,
        };
        began(tx, c)
    }
}
fn by_no_run(tx: &Tx) -> Result<(), Fault> {
    if tx.actor().run.is_none() {
        return Ok(());
    }
    Err(Fault::refuse(RefusalCode::Forbidden, "A run cannot start a comparison. Someone who answers for it can."))
}
fn began(tx: &mut Tx, c: Comparison) -> Result<Comparison, Fault> {
    tx.as_system("who may compare was checked for each task", |tx| {
        tx.put(&c)?;
        let e = Compared { comparison: c.id.clone(), agent: c.agent.clone(), workflow: c.workflow.clone() };
        tx.emit(&Scope::org(), &format!("comparison:{}", c.id), &e)
    })?;
    Ok(c)
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowCompareIn")]
pub struct CompareWorkflowIn {
    pub workflow: String,
    /// The versions to compare.
    pub first: u64,
    /// Leave it out if you give `draft`.
    #[serde(default)]
    pub second: Option<u64>,
    /// A draft of yours from `agents.improve_workflow`, to compare with the version that it would change.
    #[serde(default)]
    pub draft: Option<String>,
    /// Runs to do again. The workflow's latest ones, if left out.
    #[serde(default)]
    pub runs: Option<Vec<String>>,
    /// How many of the latest runs, up to 100. 20 if left out.
    #[serde(default)]
    pub most: Option<usize>,
    /// The most that one version may spend on one run. What the workflow may spend, if left out.
    #[serde(default)]
    pub dollars: Option<f64>,
}
operation!(CompareWorkflow: CompareWorkflowIn => Comparison, "agents.compare_workflow", "Compare versions of a workflow", "Has two versions of a workflow do again what it did for past events, to compare how they went, what they cost and how long they took. Its agents only rehearse, its commands run without secrets, and every other step only says what it would do. It costs what the models and machines cost, for each version and run.");
impl Command for CompareWorkflow {
    fn run(tx: &mut Tx, i: CompareWorkflowIn) -> Result<Comparison, Fault> {
        by_no_run(tx)?;
        let w = tx.get::<Workflow>(&i.workflow)?.filter(|w| w.of_agent.is_none());
        let w = w.ok_or_else(|| Fault::not_found("such workflow"))?;
        tx.require(&w.place, Level::Manage)?;
        let (second, proposed) = match (i.second, &i.draft) {
            (Some(n), None) if n == i.first => return Err(Fault::invalid("Choose two different versions.")),
            (Some(n), None) => (n, None),
            (None, Some(d)) => {
                let (text, about, of) = draft::ready(tx, d)?.ok_or_else(|| Fault::not_found("such proposal"))?;
                if (of.workflow.as_ref(), of.version) != (Some(&w.id), i.first) {
                    return Err(Fault::invalid("This proposal changes another workflow, or another version of it."));
                }
                (w.latest + 1, Some(Proposed { text, about, goes_by: of.runs, applied: None }))
            }
            _ => return Err(Fault::invalid("Give a second version, or a draft.")),
        };
        for n in [Some(i.first), i.second].into_iter().flatten() {
            if !(1..=w.latest).contains(&n) {
                return Err(Fault::invalid(format!(
                    "There is no version {n} of this workflow. The latest is {}.",
                    w.latest
                )));
            }
        }
        let past = match i.runs {
            Some(runs) if runs.len() > rule::MOST => return Err(Fault::invalid("Choose at most 100 runs.")),
            Some(mut runs) => {
                runs.sort();
                runs.dedup();
                let of_it = |r: String| {
                    let found = tx.get::<Run>(&r)?.filter(|x| x.workflow == w.id);
                    match found {
                        Some(x) if repeatable(tx, &x)? => Ok(x),
                        _ => Err(Fault::conflict(format!(
                            "Run {r} cannot be done again: it has to be a finished run of this workflow, and you have to be able to read all it read."
                        ))),
                    }
                };
                runs.into_iter().map(of_it).collect::<Result<_, _>>()?
            }
            None => latest_runs(tx, &w.id, i.most.unwrap_or(USUAL).clamp(1, rule::MOST))?,
        };
        if past.is_empty() {
            return Err(Fault::conflict("There is no finished run of this workflow that you could have done again."));
        }
        let most = i.dollars.map_or(u64::MAX, millionths);
        let text = proposed.as_ref().map(|p| p.text.clone());
        let mut tasks = Vec::new();
        for run in past {
            let mut both = Vec::new();
            for (n, text) in [(i.first, None), (second, text.as_deref())] {
                let n = if text.is_some() { i.first } else { n };
                let new = trial::again(tx, &w, n, text, &run, most)?;
                tx.as_system("what started it may say what the run before had read", |tx| {
                    tx.has_read_all(&new.id, &run.id)
                })?;
                both.push(new.id);
            }
            let second = both.pop().unwrap_or_default();
            tasks.push(Pair { past: run.id, first: both.pop().unwrap_or_default(), second, judged: None });
        }
        let c = Comparison {
            id: tx.new_id(),
            agent: String::new(),
            workflow: Some(w.id),
            first: i.first,
            second,
            by: tx.actor().author(),
            at: tx.now(),
            tasks,
            proposed,
        };
        began(tx, c)
    }
}
/// Whether the actor may have this run done again.
fn repeatable(v: &View, r: &Run) -> Result<bool, Fault> {
    let whole = r.trial.is_none() && r.only().is_none() && !r.rehearsal && !r.edited;
    Ok(whole && r.ended_at.is_some() && r.state != RunState::Cancelled && v.may_know_run(&r.id)?)
}
/// The latest finished runs of a workflow that the actor can read all of.
pub(crate) fn latest_runs(v: &View, workflow: &str, most: usize) -> Result<Vec<Run>, Fault> {
    let mut out = Vec::new();
    for r in v.by::<Run>("workflow", &(workflow,), None, BACK)?.items {
        if out.len() == most {
            break;
        }
        if repeatable(v, &r)? {
            out.push(r);
        }
    }
    Ok(out)
}

/// A finished task of the agent that the actor can read all of, and could have done there.
fn task_of(v: &View, agent: &str, s: &Session) -> Result<Option<(Run, String)>, Fault> {
    if s.agent != agent || s.phase != Phase::Ended {
        return Ok(None);
    }
    let Some(run) = v.get::<Run>(&s.run)?.filter(|r| !r.rehearsal) else { return Ok(None) };
    if v.level(&run.place)? < Level::Write || !v.may_know_run(&run.id)? {
        return Ok(None);
    }
    let began = v.as_system("whoever reads the run may read its record", |v| {
        v.get::<Entry>(&(s.run.clone(), s.at, s.item, 0))
    })?;
    Ok(match began.map(|e| e.part) {
        Some(Part::Began { task, .. }) => Some((run, task)),
        _ => None,
    })
}
pub(crate) fn latest(v: &View, agent: &str, most: usize) -> Result<Vec<(Run, String)>, Fault> {
    let all =
        v.as_system("only of runs that they may see, below", |v| v.by::<Session>("agent", &(agent,), None, BACK))?;
    let mut out = Vec::new();
    for s in all.items {
        if out.len() == most {
            break;
        }
        out.extend(task_of(v, agent, &s)?);
    }
    Ok(out)
}
fn chosen(v: &View, agent: &str, runs: &[String]) -> Result<Vec<(Run, String)>, Fault> {
    if runs.len() > rule::MOST {
        return Err(Fault::invalid("Choose at most 100 tasks."));
    }
    let mut runs = runs.to_vec();
    runs.sort();
    runs.dedup();
    let mut out = Vec::new();
    for run in runs {
        let of =
            v.as_system("only of runs that they may see, below", |v| v.list::<Session>(&(&run,), None, usize::MAX))?;
        let mut found = None;
        for s in of.items {
            found = found.or(task_of(v, agent, &s)?);
        }
        out.push(found.ok_or_else(|| {
            Fault::conflict(format!(
                "Run {run} cannot be done again: it has to be a finished task of this agent, in a place where you can change things, and you have to be able to read all it read."
            ))
        })?);
    }
    Ok(out)
}

/// How one version did one task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Attempted {
    pub run: String,
    /// Absent while it is at work.
    pub outcome: Option<Outcome>,
    /// In millionths of a dollar.
    pub cost: u64,
    /// In milliseconds.
    pub time: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ComparedTask {
    /// The run that did this task in the past.
    pub past: String,
    /// How the task begins. For a workflow, what started it was about, such as `ticket:k3f9a`.
    pub task: String,
    pub first: Attempted,
    pub second: Attempted,
    pub judged: Option<Judgement>,
}
/// Everything that one version did.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ComparedTotal {
    pub done: u64,
    pub partly: u64,
    pub failed: u64,
    /// In millionths of a dollar.
    pub cost: u64,
    /// In milliseconds.
    pub time: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ComparisonVerdict")]
pub enum Verdict {
    /// Fewer than 10 tasks tell nothing.
    TooFew,
    /// Two equally good versions could differ as much by chance.
    NotClear,
    /// The first version was better. A difference like this comes up less than once in 20 times
    /// between two versions that are equally good.
    First,
    Second,
}
/// How the versions compare at one thing, task by task.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ComparisonMeasure")]
pub struct Measure {
    /// On how many tasks the first version was better, the second, and neither.
    pub first: u32,
    pub second: u32,
    pub same: u32,
    pub verdict: Verdict,
}
impl From<rule::Pairs> for Measure {
    fn from(p: rule::Pairs) -> Self {
        let verdict = match rule::verdict(p) {
            rule::Verdict::TooFew => Verdict::TooFew,
            rule::Verdict::NotClear => Verdict::NotClear,
            rule::Verdict::First => Verdict::First,
            rule::Verdict::Second => Verdict::Second,
        };
        Measure { first: p.first, second: p.second, same: p.same, verdict }
    }
}
fn count(p: &mut rule::Pairs, order: std::cmp::Ordering) {
    match order {
        std::cmp::Ordering::Greater => p.first += 1,
        std::cmp::Ordering::Less => p.second += 1,
        std::cmp::Ordering::Equal => p.same += 1,
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ComparisonOut {
    pub id: String,
    /// Empty if it is about a workflow.
    pub agent: String,
    /// The workflow, if it is about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    pub first: u64,
    pub second: u64,
    pub by: kernel::Author,
    pub at: u64,
    /// How many tasks both versions finished. Only these count.
    pub counted: u32,
    /// Tasks that are still being done.
    pub open: u32,
    /// Tasks left out because you cannot read all that was read for them.
    pub hidden: u32,
    pub totals: [ComparedTotal; 2],
    /// By how each went, as the agent says or as a person judged it.
    pub outcome: Measure,
    /// Only tasks that neither version failed.
    pub cost: Measure,
    pub time: Measure,
    pub tasks: Vec<ComparedTask>,
    /// What the second version would be, if it was only proposed. Absent if you cannot read all that
    /// it goes by.
    pub proposed: Option<Proposed>,
    /// Whether you could put it in force now.
    pub can_apply: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichComparison {
    pub comparison: String,
}
operation!(Get: WhichComparison => ComparisonOut, "agents.comparison", "Comparison of two versions", "How two versions of an agent or a workflow did on the same past tasks: how each task went, what it cost and how long it took. It says how many tasks count, and names a better version only if there were enough.");
impl Query for Get {
    fn run(v: &View, i: WhichComparison) -> Result<ComparisonOut, Fault> {
        let c = v.get::<Comparison>(&i.comparison)?.ok_or_else(|| Fault::not_found("such comparison"))?;
        let proposed = match c.proposed.clone() {
            Some(p) if may_read(v, &p.goes_by)? => Some(p),
            _ => None,
        };
        let (mut open, mut hidden) = (0, 0);
        let mut can_apply = proposed.as_ref().is_some_and(|p| p.applied.is_none())
            && match &c.workflow {
                Some(w) => match v.get::<Workflow>(w)? {
                    Some(w) => w.version == c.first && w.path.is_none() && v.level(&w.place)? >= Level::Manage,
                    None => false,
                },
                None => {
                    v.get::<Agent>(&c.agent)?.is_some_and(|a| a.version == c.first)
                        && ops::may_change(v, &ops::member(v, &c.agent)?)?
                }
            };
        for t in &c.tasks {
            can_apply = can_apply && !is_open(v, t)?;
        }
        let mut tasks = Vec::new();
        for t in c.tasks {
            let whole = c.workflow.is_some();
            match (attempted(v, &t.first, whole)?, attempted(v, &t.second, whole)?) {
                (Some(first), Some(second)) => {
                    open += u32::from(first.outcome.is_none() || second.outcome.is_none());
                    let run = v.get::<Run>(&t.first)?;
                    let text = run.as_ref().and_then(|r| r.inputs.get("task")?.as_str()).unwrap_or_default();
                    // What started a workflow says best what it was about.
                    let of = || run.as_ref().and_then(|r| r.cause.event["subject"].as_str()).unwrap_or_default();
                    let task = expr::cut(if c.workflow.is_some() { of() } else { text.trim() }, BEGINNING);
                    tasks.push(ComparedTask { past: t.past, task, first, second, judged: t.judged });
                }
                _ => hidden += 1,
            }
        }
        let mut totals = [ComparedTotal::default(), ComparedTotal::default()];
        let (mut outcome, mut cost, mut time) = Default::default();
        let mut counted = 0;
        for t in &tasks {
            let (Some(a), Some(b)) = (&t.first.outcome, &t.second.outcome) else { continue };
            counted += 1;
            for (total, one, how) in [(0, &t.first, a.outcome), (1, &t.second, b.outcome)] {
                let total = &mut totals[total];
                match how {
                    How::Done => total.done += 1,
                    How::Partly => total.partly += 1,
                    How::Failed => total.failed += 1,
                }
                total.cost += one.cost;
                total.time += one.time;
            }
            let order = match t.judged.as_ref().map(|j| j.better) {
                Some(Better::First) => std::cmp::Ordering::Greater,
                Some(Better::Second) => std::cmp::Ordering::Less,
                Some(Better::Same) => std::cmp::Ordering::Equal,
                None => worth(a.outcome).cmp(&worth(b.outcome)),
            };
            count(&mut outcome, order);
            // Giving up at once is cheap and quick, and no advantage.
            if a.outcome != How::Failed && b.outcome != How::Failed {
                count(&mut cost, t.second.cost.cmp(&t.first.cost));
                count(&mut time, t.second.time.cmp(&t.first.time));
            }
        }
        Ok(ComparisonOut {
            id: c.id,
            agent: c.agent,
            workflow: c.workflow,
            first: c.first,
            second: c.second,
            by: c.by,
            at: c.at,
            counted,
            open,
            hidden,
            totals,
            outcome: outcome.into(),
            cost: cost.into(),
            time: time.into(),
            tasks,
            proposed,
            can_apply,
        })
    }
}
fn worth(how: How) -> u8 {
    match how {
        How::Done => 2,
        How::Partly => 1,
        How::Failed => 0,
    }
}
/// How all of a workflow's run went, going by its state and by what its agents reported.
fn of_all(v: &View, r: &Run) -> Result<Outcome, Fault> {
    let outcome = match r.state {
        RunState::Succeeded if r.partly => How::Partly,
        RunState::Succeeded => How::Done,
        _ => How::Failed,
    };
    let mut out = Outcome { outcome, summary: r.note.clone(), ..Outcome::default() };
    for s in v.list::<StepRun>(&(&r.id,), None, usize::MAX)?.items {
        if let (true, Ok(said)) = (s.items.is_none(), serde_json::from_value::<Outcome>(s.output)) {
            if !out.summary.is_empty() {
                out.summary += "\n\n";
            }
            out.summary += &said.summary;
            out.not_done.extend(said.not_done);
            out.assumed.extend(said.assumed);
        }
    }
    Ok(out)
}
/// Absent if the reader cannot see it.
fn attempted(v: &View, run: &str, whole: bool) -> Result<Option<Attempted>, Fault> {
    let Some(r) = v.get::<Run>(&run.to_owned())? else { return Ok(None) };
    if !v.may_know_run(run)? {
        return Ok(None);
    }
    let ended = r.ended_at.is_some();
    let said = if whole {
        Some(of_all(v, &r)?)
    } else {
        let step = v.get::<StepRun>(&(run.to_owned(), 0, 0))?;
        step.and_then(|s| serde_json::from_value::<Outcome>(s.output).ok())
    };
    let outcome = ended.then(|| {
        said.unwrap_or_else(|| Outcome { outcome: How::Failed, summary: r.note.clone(), ..Outcome::default() })
    });
    Ok(Some(Attempted {
        outcome,
        cost: v.get::<Money>(&format!("run:{run}"))?.map_or(0, |m| m.spent),
        time: r.worked + r.since.map_or(0, |s| v.now().saturating_sub(s)),
        run: r.id,
    }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ComparisonsIn {
    /// Its identifier.
    pub agent: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Comparisons {
    /// The latest first.
    pub items: Vec<ComparisonLine>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ComparisonLine {
    pub id: String,
    pub first: u64,
    pub second: u64,
    pub tasks: usize,
    pub by: kernel::Author,
    pub at: u64,
}
operation!(List: ComparisonsIn => Comparisons, "agents.comparisons", "Comparisons of an agent", "Which versions of an agent were compared with each other, the latest first.");
impl Query for List {
    fn run(v: &View, i: ComparisonsIn) -> Result<Comparisons, Fault> {
        comparisons(v, "agent", &i.agent)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowComparisonsIn")]
pub struct WorkflowComparisonsIn {
    pub workflow: String,
}
operation!(ListOfWorkflow: WorkflowComparisonsIn => Comparisons, "agents.workflow_comparisons", "Comparisons of a workflow", "Which versions of a workflow were compared with each other, the latest first.");
impl Query for ListOfWorkflow {
    fn run(v: &View, i: WorkflowComparisonsIn) -> Result<Comparisons, Fault> {
        v.get::<Workflow>(&i.workflow)?.ok_or_else(|| Fault::not_found("such workflow"))?;
        comparisons(v, "workflow", &i.workflow)
    }
}
fn comparisons(v: &View, name: &'static str, of: &str) -> Result<Comparisons, Fault> {
    let line = |c: Comparison| ComparisonLine {
        id: c.id,
        first: c.first,
        second: c.second,
        tasks: c.tasks.len(),
        by: c.by,
        at: c.at,
    };
    let all = v.by::<Comparison>(name, &(of,), None, 50)?.items;
    Ok(Comparisons { items: all.into_iter().map(line).collect() })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct JudgeIn {
    pub comparison: String,
    /// The run that did the task in the past.
    pub task: String,
    /// Which did it better. Leave it out to go by what the agents say again.
    #[serde(default)]
    pub better: Option<Better>,
}
operation!(Judge: JudgeIn => Comparison, "agents.judge", "Judge a task", "Says which version did a task better, after reading what both did. That counts instead of how the agents say it went.", NEEDS_PERSON);
impl Command for Judge {
    fn run(tx: &mut Tx, i: JudgeIn) -> Result<Comparison, Fault> {
        let mut c = tx.get::<Comparison>(&i.comparison)?.ok_or_else(|| Fault::not_found("such comparison"))?;
        let by = tx.actor().author();
        let task = c.tasks.iter_mut().find(|t| t.past == i.task).ok_or_else(|| Fault::not_found("such task"))?;
        for run in [&task.first, &task.second] {
            let r = tx.get::<Run>(run)?.ok_or_else(|| Fault::not_found("such task"))?;
            tx.require(&r.place, Level::Write)?;
            workflows::ops::may_know(tx, run)?;
            if r.ended_at.is_none() {
                return Err(Fault::conflict("Wait until both versions are done with this task."));
            }
        }
        task.judged = i.better.map(|better| Judgement { better, by });
        tx.as_system("who may judge was just checked", |tx| {
            tx.put(&c)?;
            let e = Judged { comparison: c.id.clone(), agent: c.agent.clone(), workflow: c.workflow.clone() };
            tx.emit(&Scope::org(), &format!("comparison:{}", c.id), &e)
        })?;
        // Not everyone who may judge can read what a proposal goes by.
        Ok(Comparison { proposed: None, ..c })
    }
}
