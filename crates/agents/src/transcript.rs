//! Watching an agent, reading its record, and steering it (FAC-6, FAC-7, FAC-13).

use crate::at_limit::{self, DecidedTasks};
use crate::instead::What;
use crate::ops;
use crate::talk::Used;
use crate::work::{At, Entry, Milestone, Outcome, Part, Phase, Session, Told};
use crate::{event, operation};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use workflows::definition::Kind;
use workflows::doors::{self, Door};
use workflows::model::{Money, Run, RunState, StepRun, StepState, Workflow, run_subject};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Work>()
        .query::<Read>()
        .command::<Tell>()
        .command::<TellThese>()
        .command::<Limit>()
        .command::<TakeOver>()
        .command::<HandBack>()
        .event::<Steered>()
}
event!(Steered "agent.steered" "Someone told a working agent something, or changed what it may spend." { run: String, at: u64, item: u64 });

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct WhichWork {
    pub run: String,
    /// The step's position in its workflow, from 0.
    pub at: u64,
    /// For a step with `each`, which item, from 1.
    #[serde(default)]
    pub item: u64,
}
impl WhichWork {
    fn key(&self) -> At {
        (self.run.clone(), self.at, self.item)
    }
}

/// The run and the agent's session in it, if the actor may read its record.
fn seen(v: &View, i: &WhichWork) -> Result<(Run, StepRun, Option<Session>), Fault> {
    let missing = || Fault::not_found("such run");
    let run = v.get::<Run>(&i.run)?.ok_or_else(missing)?;
    v.allow(Action::ViewTranscript, &run.place)?;
    workflows::ops::may_know(v, &run.id)?;
    let step = v.get::<StepRun>(&i.key())?.filter(|s| s.kind == Kind::Agent);
    let step = step.ok_or_else(|| Fault::not_found("such step of an agent"))?;
    let session = v.as_system("whoever reads the run may read its record", |v| v.get::<Session>(&i.key()))?;
    Ok((run, step, session))
}
fn steers(v: &View, who: &str, level: Level, run: &Run, s: &Session) -> Result<bool, Fault> {
    let agent = v.as_system("who answers for it", |v| v.get::<Member>(&s.agent))?;
    let sponsor = agent.map(|a| ops::does_answer_for(v, who, &a)).transpose()?.unwrap_or(false);
    let started = run.cause.author.as_ref().is_some_and(|a| a.member == who);
    Ok(level >= Level::Manage || (level >= Level::Read && sponsor) || (level >= Level::Write && started))
}
/// Whether this person may steer an agent at work, by what they wrote and not by what they do now.
/// They have the limits of the program with which they wrote it.
pub fn may_tell(v: &View, who: &Actor, run: &Run, s: &Session) -> Result<bool, Fault> {
    let is_person = v.as_system("only what kind of member it is", |v| v.get::<Member>(&who.member))?;
    if !is_person.is_some_and(|m| m.is_active_person()) || !who.caps.iter().all(|c| c.allows(Tell::NAME)) {
        return Ok(false);
    }
    steers(v, &who.member, v.level_for(who, &run.place)?, run, s)
}
/// What a person told an agent that it read last. Ask first whether they may know the run.
pub fn heard(v: &View, s: &Session) -> Result<Option<AgentHeard>, Fault> {
    let line =
        |v: &View| s.heard.map(|n| v.get::<Entry>(&(s.run.clone(), s.at, s.item, n))).transpose().map(Option::flatten);
    let heard = v.as_system("whoever reads the run may read its record", line)?;
    Ok(heard.and_then(|e| match e.part {
        Part::Told { by: Some(by), text } => Some(AgentHeard { by, text, at: e.time }),
        _ => None,
    }))
}
/// Whoever started the run, whoever answers for the agent, and those who manage its place.
fn may_steer(v: &View, run: &Run, s: &Session) -> Result<bool, Fault> {
    let me = &v.actor().member;
    // What runs do is decided by their workflows. They do not steer each other.
    if me.is_empty() || v.actor().run.is_some() {
        return Ok(false);
    }
    let may = steers(v, me, v.level(&run.place)?, run, s)?;
    // Whoever answers for someone else tells only those what to do that get nowhere.
    let nowhere = || Ok::<_, Fault>(s.circle.since.is_some() && at_limit::can(v, run, s)?);
    Ok(may || nowhere()?)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentWork {
    pub agent: String,
    pub agent_version: u64,
    /// The model it uses now, as people call it.
    pub model: String,
    /// The program of the organization's own that does the work, if it is not the built-in one. It does not
    /// say what it plans.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<WorkingProgram>,
    pub phase: Phase,
    /// Its plan, which is what to watch it by.
    pub plan: Vec<Milestone>,
    /// The files in repositories that told it how to work there.
    pub guidance: Vec<crate::hands::Guide>,
    /// Other agents that it asked for help, in the order it did.
    pub helpers: Vec<AgentHelp>,
    /// What it is doing now, in a few words.
    pub now: String,
    /// In millionths of a dollar, with what its helpers cost or may still cost.
    pub cost: u64,
    pub limit: u64,
    pub used: Used,
    /// How often it asked its model.
    pub requests: u64,
    /// How many lines its record has.
    pub entries: u64,
    pub started_at: u64,
    pub ended_at: Option<u64>,
    pub can_steer: bool,
    /// It has a machine now that a person can take over, if they may steer it.
    pub has_machine: bool,
    /// Its run is paused, and its machine holds still for that.
    pub still: bool,
    /// The person who is at its machine. It waits until they hand it back.
    pub taken: Option<AgentTaken>,
    /// The line of its record with the last page that it saw in its browser, for `agents.transcript`.
    pub screen: Option<u64>,
    /// How it went, once it ended.
    pub outcome: Option<Outcome>,
    /// What people wrote to it that it has not read yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<Told>,
    /// What it read last of that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<AgentHeard>,
}
/// Something that an agent read while it worked.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentHeard {
    pub by: kernel::Author,
    pub text: String,
    pub at: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WorkingProgram {
    pub name: String,
    pub version: u64,
}
/// The machine of an agent, while a person is at it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentTaken {
    /// The terminal, for `previews.get`.
    pub terminal: String,
    pub by: kernel::Author,
}
/// Another agent at work on a part of it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentHelp {
    pub run: String,
    pub agent: String,
    pub task: String,
    pub state: workflows::model::RunState,
    /// In millionths of a dollar.
    pub cost: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentWorkOut {
    /// Absent if the agent has not begun.
    pub work: Option<AgentWork>,
}
operation!(Work: WhichWork => AgentWorkOut, "agents.work", "Agent at work", "How far an agent is with its step of a run: its plan, what it does now, and what it cost so far.");
impl Query for Work {
    fn run(v: &View, i: WhichWork) -> Result<AgentWorkOut, Fault> {
        let (run, step, session) = seen(v, &i)?;
        let Some(s) = session else { return Ok(AgentWorkOut { work: None }) };
        let taken = v.as_system("checked above", |v| doors::at_machine(v, &s.attempt()))?;
        let still = step.stood.is_some() && matches!(run.state, RunState::Paused | RunState::Queued);
        let now = match (step.state, s.phase) {
            _ if taken.is_some() => "Waiting for its machine".into(),
            (StepState::Running, _) if still => "Paused".into(),
            (StepState::Running, _) if run.stands_for_model() => "Waiting for its model".into(),
            (StepState::Running, _) if run.stands.is_some() => "Waiting for more".into(),
            (StepState::Running, Phase::Thinking) => "Thinking".into(),
            (StepState::Running, Phase::Acting) => {
                let next = s.wanted.iter().find(|w| w.result.is_none() && w.awaits.is_none()).map(|w| &w.what);
                match next.map(|u| (u.name.as_str(), &u.input)) {
                    None => String::new(),
                    Some((_, _)) if step.offered.is_some() => "Waiting for a machine".into(),
                    Some(("program", _)) => "Working with its own program".into(),
                    Some(("run", i)) => {
                        let command = i["command"].as_str().unwrap_or_default().trim();
                        format!("Running {}", workflows::expr::cut(command.lines().next().unwrap_or_default(), 80))
                    }
                    Some((name, i)) => format!("Using {}", i["operation"].as_str().unwrap_or(name)),
                }
            }
            (StepState::Waiting, Phase::Acting) => {
                let whom = s.wanted.iter().filter(|w| w.result.is_none() && w.what.name == "helper");
                let whom: Vec<&str> = whom.filter_map(|w| w.what.input["agent"].as_str()).collect();
                if whom.is_empty() { String::new() } else { format!("Waiting for {}", whom.join(", ")) }
            }
            _ => String::new(),
        };
        let mut helpers = Vec::new();
        for r in v.by::<Run>("cause", &(&s.run,), None, usize::MAX)?.items {
            if r.behind.is_some() || !r.within.as_ref().is_some_and(|w| (w.at, w.item) == (s.at, s.item)) {
                continue;
            }
            let of = v.get::<Workflow>(&r.workflow)?.and_then(|w| w.of_agent);
            helpers.push(AgentHelp {
                agent: of.unwrap_or_default(),
                task: r.inputs.get("task").and_then(Value::as_str).unwrap_or_default().to_owned(),
                state: r.state,
                cost: v.get::<Money>(&format!("run:{}", r.id))?.map_or(0, |m| m.spent),
                run: r.id,
            });
        }
        helpers.sort_by(|a, b| a.run.cmp(&b.run));
        let heard = heard(v, &s)?;
        Ok(AgentWorkOut {
            work: Some(AgentWork {
                can_steer: step.state == StepState::Running && may_steer(v, &run, &s)?,
                screen: s.screen,
                has_machine: step.hold.is_some() && s.program.is_none() && !still,
                still,
                taken: taken.map(|d| AgentTaken { terminal: d.id, by: d.opened_by }),
                outcome: if s.phase == Phase::Ended { serde_json::from_value(step.output).ok() } else { None },
                agent: s.agent,
                agent_version: s.version,
                model: s.model.title().to_owned(),
                program: s.program.map(|p| WorkingProgram { name: p.name, version: p.version }),
                phase: s.phase,
                plan: s.plan,
                guidance: s.guidance,
                helpers,
                now,
                cost: s.cost + s.lent,
                limit: s.limit,
                used: s.used,
                requests: s.requests,
                entries: s.entries,
                started_at: s.started_at,
                ended_at: s.ended_at,
                unread: s.told,
                heard,
            }),
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TranscriptIn {
    #[serde(flatten)]
    pub work: WhichWork,
    /// Begin at this line, counted from 0.
    #[serde(default)]
    pub from: u64,
    /// Only lines with this text in them, in upper or lower case.
    #[serde(default)]
    pub search: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Transcript {
    pub items: Vec<Entry>,
    /// Where to go on, if there is more.
    pub next: Option<u64>,
}
operation!(Read: TranscriptIn => Transcript, "agents.transcript", "Record of an agent", "Everything an agent was told, said, did and got back in a step of a run, in order. It can be searched.");
impl Query for Read {
    fn run(v: &View, i: TranscriptIn) -> Result<Transcript, Fault> {
        const PAGE: usize = 100;
        let (_, _, session) = seen(v, &i.work)?;
        let Some(s) = session else { return Ok(Transcript { items: Vec::new(), next: None }) };
        let search = i.search.map(|s| s.to_lowercase()).filter(|s| !s.is_empty());
        let (run, at, item) = i.work.key();
        let mut items = Vec::new();
        for n in i.from..s.entries {
            if items.len() == PAGE {
                return Ok(Transcript { items, next: Some(n) });
            }
            let e = v.as_system("checked above", |v| v.get::<Entry>(&(run.clone(), at, item, n)))?;
            let Some(mut e) = e else { continue };
            if let Part::Said { raw, .. } = &mut e.part {
                *raw = None;
            }
            if let Some(s) = &search
                && !serde_json::to_string(&e.part)?.to_lowercase().contains(s.as_str())
            {
                continue;
            }
            items.push(e);
        }
        Ok(Transcript { items, next: None })
    }
}

/// An agent at work, for someone who takes its work elsewhere (FAC-38).
pub struct Leaving {
    pub run: Run,
    pub agent: String,
    pub plan: Vec<Milestone>,
    pub entries: Vec<Entry>,
}
/// The agent at work in a run, with its record, if the actor may steer it.
pub fn leaving(v: &View, run: &str) -> Result<Option<Leaving>, Fault> {
    let steps = v.list::<StepRun>(&(run,), None, usize::MAX)?.items;
    let Some(step) = steps.into_iter().find(|s| s.kind == Kind::Agent && !s.state.is_over()) else { return Ok(None) };
    let i = WhichWork { run: run.into(), at: step.at, item: step.item };
    let (run, _, session) = seen(v, &i)?;
    let Some(s) = session.filter(|s| s.phase != Phase::Ended) else { return Ok(None) };
    if !may_steer(v, &run, &s)? {
        return Err(not_yours());
    }
    let entries = v.as_system("checked above", |v| v.list::<Entry>(&i.key(), None, usize::MAX))?.items;
    Ok(Some(Leaving { run, agent: s.agent, plan: s.plan, entries }))
}
fn not_yours() -> Fault {
    Fault::refuse(
        op::RefusalCode::Forbidden,
        "Only the person who started this run, whoever answers for the agent, or someone who manages the place can steer it.",
    )
}

fn steer(tx: &mut Tx, i: &WhichWork) -> Result<(Run, Session), Fault> {
    let (run, step, session) = seen(tx, i)?;
    let working = session.filter(|s| s.phase != Phase::Ended && !step.state.is_over());
    let s = working.ok_or_else(|| Fault::conflict("This agent is not working now. Give it a new task instead."))?;
    if !may_steer(tx, &run, &s)? {
        return Err(not_yours());
    }
    Ok((run, s))
}
fn steered(tx: &mut Tx, run: &Run, s: &Session) -> Result<(), Fault> {
    tx.as_system("whether they may was decided above", |tx| tx.put(s))?;
    tx.as_system("they may steer a run without being able to change its place", |tx| {
        let e = Steered { run: run.id.clone(), at: s.at, item: s.item };
        tx.emit(&run.place, &run_subject(&run.id), &e)
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TellIn {
    #[serde(flatten)]
    pub work: WhichWork,
    pub text: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SteeredOut {}
operation!(Tell: TellIn => SteeredOut, "agents.tell", "Tell a working agent", "Sends a message to an agent while it works. It reads it before it goes on thinking, and treats it as part of its task.");
impl Command for Tell {
    fn run(tx: &mut Tx, i: TellIn) -> Result<SteeredOut, Fault> {
        let (run, mut s) = steer(tx, &i.work)?;
        let text = i.text.trim();
        if text.is_empty() || text.chars().count() > 20_000 {
            return Err(Fault::invalid("A message has 1 to 20,000 characters."));
        }
        if s.told.len() >= 50 {
            return Err(Fault::conflict("It has not read your last 50 messages yet. Wait until it does."));
        }
        s.told.push(Told { by: tx.actor().author(), text: text.to_owned() });
        steered(tx, &run, &s)?;
        Ok(SteeredOut {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TellTheseIn {
    /// The runs in which they work.
    pub runs: Vec<String>,
    pub text: String,
}
operation!(TellThese: TellTheseIn => DecidedTasks, "agents.tell_these", "Tell several working agents", "Sends the same message to several agents while they work. Each reads it before it goes on thinking, and treats it as part of its task. If one of them cannot be told, none is.");
impl Command for TellThese {
    fn run(tx: &mut Tx, i: TellTheseIn) -> Result<DecidedTasks, Fault> {
        let runs: BTreeSet<String> = i.runs.into_iter().collect();
        if runs.is_empty() || runs.len() > 100 {
            return Err(Fault::invalid("Name between 1 and 100 runs."));
        }
        for run in &runs {
            let all = tx.as_system("whether they may is checked for each", |v| {
                Ok(v.list::<Session>(&(run,), None, usize::MAX)?.items)
            })?;
            // Several can work in one run. It is meant for the one that gets nowhere.
            let at_work = all.into_iter().filter(|s| s.phase != Phase::Ended).max_by_key(|s| s.circle.asked());
            let s = at_work.ok_or_else(|| Fault::not_found("agent at work in such a run"))?;
            let work = WhichWork { run: run.clone(), at: s.at, item: s.item };
            let r = tx.as_system("whether they may is checked next", |v| v.get::<Run>(run))?;
            let r = r.filter(|_| s.circle.since.is_some());
            <Tell as Command>::run(tx, TellIn { work, text: i.text.clone() })?;
            if let Some(r) = r {
                at_limit::settled(tx, &r, &s.agent, What::Told)?;
            }
        }
        Ok(DecidedTasks { runs: runs.into_iter().collect() })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentLimitIn {
    #[serde(flatten)]
    pub work: WhichWork,
    /// The most this step may cost in all, what it cost already included.
    pub dollars: f64,
}
operation!(Limit: AgentLimitIn => SteeredOut, "agents.set_limit", "Change an agent's limit", "Changes the most a working agent may cost in this step. The budgets of its run, workflow, team and organization still hold.");
impl Command for Limit {
    fn run(tx: &mut Tx, i: AgentLimitIn) -> Result<SteeredOut, Fault> {
        let (run, mut s) = steer(tx, &i.work)?;
        if !(0.0..=1e6).contains(&i.dollars) {
            return Err(Fault::invalid("Give an amount from 0 to 1,000,000 dollars."));
        }
        s.limit = crate::definition::millionths(i.dollars);
        s.sums_up = None;
        steered(tx, &run, &s)?;
        Ok(SteeredOut {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentTakeOverIn {
    #[serde(flatten)]
    pub work: WhichWork,
    /// How long you want it, in minutes. 30 if left out, and 240 at most.
    #[serde(default)]
    pub minutes: Option<u64>,
}
operation!(TakeOver: AgentTakeOverIn => Door, "agents.take_machine", "Take over its machine", "Opens a terminal on the machine that an agent works on now, with its files and its network. The agent waits until you hand it back. Its access is not there, and no secrets are. What is typed and shown is kept in the log of its step.", NEEDS_PERSON);
impl Command for TakeOver {
    fn run(tx: &mut Tx, i: AgentTakeOverIn) -> Result<Door, Fault> {
        let (run, s) = steer(tx, &i.work)?;
        let minutes = i.minutes.unwrap_or(30);
        if !(1..=240).contains(&minutes) {
            return Err(Fault::invalid("You can have it from 1 to 240 minutes."));
        }
        if s.program.is_some() {
            return Err(Fault::conflict(
                "This agent works with a program that cannot wait while you are there. Tell it something, or stop its run.",
            ));
        }
        let me = tx.actor().author();
        let d =
            tx.as_system("whether they may was decided above", |tx| doors::take_over(tx, &s.attempt(), me, minutes))?;
        steered(tx, &run, &s)?;
        Ok(d)
    }
}
operation!(HandBack: WhichWork => SteeredOut, "agents.hand_back", "Hand its machine back", "Closes the terminal on an agent's machine. The agent is told that you were there, and goes on.", NEEDS_PERSON);
impl Command for HandBack {
    fn run(tx: &mut Tx, i: WhichWork) -> Result<SteeredOut, Fault> {
        let (run, s) = steer(tx, &i)?;
        let who = tx.get::<Member>(&tx.actor().member)?.map_or_else(|| "someone".into(), |m| m.name);
        tx.as_system("whether they may was decided above", |tx| match doors::at_machine(tx, &s.attempt())? {
            Some(d) => doors::hand_back(tx, &d.id, &format!("Handed back by {who}.")),
            None => Err(Fault::conflict("Nobody is at its machine.")),
        })?;
        steered(tx, &run, &s)?;
        Ok(SteeredOut {})
    }
}
