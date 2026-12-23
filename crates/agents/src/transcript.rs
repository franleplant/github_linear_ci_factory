//! Watching an agent, reading its record, and steering it (FAC-6, FAC-7, FAC-13).

use crate::ops::answers_for;
use crate::talk::Used;
use crate::work::{At, Entry, Milestone, Part, Phase, Session, Told};
use crate::{event, operation};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use workflows::definition::Kind;
use workflows::model::{Run, StepRun, StepState, run_subject};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Work>().query::<Read>().command::<Tell>().command::<Limit>().event::<Steered>()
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
    let step = v.get::<StepRun>(&i.key())?.filter(|s| s.kind == Kind::Agent);
    let step = step.ok_or_else(|| Fault::not_found("such step of an agent"))?;
    let session = v.as_system("whoever reads the run may read its record", |v| v.get::<Session>(&i.key()))?;
    Ok((run, step, session))
}
/// Whoever started the run, whoever answers for the agent, and those who manage its place.
fn may_steer(v: &View, run: &Run, s: &Session) -> Result<bool, Fault> {
    let me = &v.actor().member;
    // What runs do is decided by their workflows. They do not steer each other.
    if me.is_empty() || v.actor().run.is_some() {
        return Ok(false);
    }
    let level = v.level(&run.place)?;
    let agent = v.as_system("who answers for it", |v| v.get::<Member>(&s.agent))?;
    let sponsor = agent.map(|a| answers_for(v, &a)).transpose()?.unwrap_or(false);
    let started = run.cause.author.as_ref().is_some_and(|a| a.member == *me);
    Ok(level >= Level::Manage || (level >= Level::Read && sponsor) || (level >= Level::Write && started))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentWork {
    pub agent: String,
    pub agent_version: u64,
    /// The model it uses now, as people call it.
    pub model: String,
    pub phase: Phase,
    /// Its plan, which is what to watch it by.
    pub plan: Vec<Milestone>,
    /// What it is doing now, in a few words.
    pub now: String,
    /// In millionths of a dollar.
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
        let now = match (step.state, s.phase) {
            (StepState::Running, Phase::Thinking) => "Thinking".into(),
            (StepState::Running, Phase::Acting) => {
                let next = s.wanted.iter().find(|w| w.result.is_none()).map(|w| &w.what);
                next.map_or(String::new(), |u| format!("Using {}", u.input["operation"].as_str().unwrap_or(&u.name)))
            }
            _ => String::new(),
        };
        Ok(AgentWorkOut {
            work: Some(AgentWork {
                can_steer: step.state == StepState::Running && may_steer(v, &run, &s)?,
                agent: s.agent,
                agent_version: s.version,
                model: s.model.title().to_owned(),
                phase: s.phase,
                plan: s.plan,
                now,
                cost: s.cost,
                limit: s.limit,
                used: s.used,
                requests: s.requests,
                entries: s.entries,
                started_at: s.started_at,
                ended_at: s.ended_at,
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

fn steer(tx: &mut Tx, i: &WhichWork) -> Result<(Run, Session), Fault> {
    let (run, step, session) = seen(tx, i)?;
    let working = session.filter(|s| s.phase != Phase::Ended && !step.state.is_over());
    let s = working.ok_or_else(|| Fault::conflict("This agent is not working now."))?;
    if !may_steer(tx, &run, &s)? {
        return Err(Fault::refuse(
            op::RefusalCode::Forbidden,
            "Only the person who started this run, whoever answers for the agent, or someone who manages the place can steer it.",
        ));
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
        s.told.push(Told { by: tx.actor().member.clone(), text: text.to_owned() });
        steered(tx, &run, &s)?;
        Ok(SteeredOut {})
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
        steered(tx, &run, &s)?;
        Ok(SteeredOut {})
    }
}
