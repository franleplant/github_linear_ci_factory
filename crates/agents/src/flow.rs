//! All work of all workflows on one page: what waits, runs, is blocked on a person, and is done
//! (FAC-21), and how much of it there was.

use crate::lacks::{self, AccessAsk};
use crate::operation;
use crate::stopped::{self, Cause};
use crate::work::{Phase, Session};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use workflows::definition::Kind;
use workflows::model::{Money, Pause, PauseCause, PausedBy, Run, RunState, StepRun, StepState, Stop, Workflow};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Flow>()
}

const DAY: u64 = 86_400_000;
/// The most runs of one place that are looked at.
const MOST: usize = 2000;
/// The most finished runs of one workflow that are shown one by one.
const SHOWN: usize = 5;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FlowIn {
    /// Only this team or repository. Everything you can see if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    /// How many days back to count what was done, up to 90. 7 if left out.
    #[serde(default)]
    pub days: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlowStage {
    /// In line, or until a time or an event.
    Waiting,
    Running,
    /// Goes on only once a person did something.
    Blocked,
    Done,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FlowItem {
    pub run: String,
    pub stage: FlowStage,
    pub state: RunState,
    /// It succeeded, but an agent in it did only a part of its work.
    pub partly: bool,
    pub place: Scope,
    /// What it is about, such as `ticket:k3f9`.
    pub about: Option<String>,
    /// Why it is where it is, in words.
    pub note: String,
    /// The agents working on it now, and what each is at, if you may see that.
    pub agents: Vec<FlowAgent>,
    /// Since when it is at this stage, or when it was created.
    pub since: u64,
    /// In millionths of a dollar.
    pub cost: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FlowAgent {
    pub agent: String,
    pub at: Option<String>,
    /// How many parts of its plan are done, and how many it has, if you may see that and it made one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<Parts>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PlanParts")]
pub struct Parts {
    pub done: u64,
    pub parts: u64,
}
#[derive(Default, Serialize, Deserialize, JsonSchema)]
pub struct FlowCount {
    pub succeeded: u64,
    /// How many of those did only a part of the work.
    pub partly: u64,
    pub failed: u64,
    pub cancelled: u64,
    /// In millionths of a dollar.
    pub cost: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FlowLane {
    pub workflow: String,
    pub name: String,
    /// The agent, if this is what one was asked to do directly.
    pub agent: Option<String>,
    pub place: Scope,
    /// What the place is called. Left out for the whole organization.
    pub place_name: Option<String>,
    /// Open work, oldest first, then the latest that ended.
    pub items: Vec<FlowItem>,
    /// What ended in the period.
    pub ended: FlowCount,
    /// Half of what ended in the period took no longer than this, in milliseconds.
    pub usual_time: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FlowDay {
    /// The end of these 24 hours. The last one ends now.
    pub until: u64,
    pub ended: FlowCount,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FlowOut {
    pub lanes: Vec<FlowLane>,
    /// Oldest first.
    pub days: Vec<FlowDay>,
    /// Emergency stops in force.
    pub stops: Vec<Stop>,
    /// There was more than could be counted, so the numbers are too low.
    pub cut: bool,
}

operation!(Flow: FlowIn => FlowOut, "agents.flow", "Flow of work", "All work of all workflows at once: what is waiting, running, blocked on a person and done, with how much ended, what failed and what it cost.");
impl Query for Flow {
    fn run(v: &View, i: FlowIn) -> Result<FlowOut, Fault> {
        let days = i.days.unwrap_or(7).clamp(1, 90);
        let places = match i.place {
            Some(p) => {
                v.require(&p, Level::Read)?;
                vec![p]
            }
            None => {
                let mut all = vec![Scope::org()];
                all.extend(v.list::<kernel::access::Place>(&(), None, usize::MAX)?.items.into_iter().map(|p| p.scope));
                all.retain(|p| v.level(p).is_ok_and(|l| l >= Level::Read));
                all
            }
        };
        let now = v.now();
        let from = now.saturating_sub(days * DAY);
        let mut out = FlowOut { lanes: Vec::new(), days: Vec::new(), stops: Vec::new(), cut: false };
        out.days.extend(
            (0..days).rev().map(|back| FlowDay { until: now.saturating_sub(back * DAY), ended: FlowCount::default() }),
        );
        let mut runs: BTreeMap<String, Vec<Run>> = BTreeMap::new();
        for p in places {
            out.stops.extend(v.get::<Stop>(&p.0)?);
            let open = v.by::<Run>("open", &(&p.0,), None, MOST)?;
            out.cut |= open.next.is_some();
            // Newest first, and none that ended in the period was created more than a while before.
            let recent = v.by::<Run>("place", &(&p.0,), None, MOST)?;
            out.cut |= recent.next.is_some() && recent.items.last().is_some_and(|r| r.created_at >= from);
            let ended = recent.items.into_iter().filter(|r| r.ended_at.is_some_and(|at| at >= from));
            // Help for an agent is a part of the work that it helps with, and is shown there.
            for r in open.items.into_iter().chain(ended).filter(|r| r.within.is_none()) {
                runs.entry(r.workflow.clone()).or_default().push(r);
            }
        }
        for (workflow, runs) in runs {
            let Some(w) = v.get::<Workflow>(&workflow)? else { continue };
            let mut lane = FlowLane {
                workflow,
                name: w.name,
                agent: w.of_agent,
                place_name: v.get::<kernel::access::Place>(&w.place.0)?.map(|p| p.name),
                place: w.place,
                items: Vec::new(),
                ended: FlowCount::default(),
                usual_time: None,
            };
            let mut took = Vec::new();
            let mut done = 0;
            for r in runs {
                let cost = v.get::<Money>(&format!("run:{}", r.id))?.map_or(0, |m| m.spent);
                if let Some(at) = r.ended_at {
                    took.push(at.saturating_sub(r.started_at.unwrap_or(r.created_at)));
                    lane.ended.count(&r, cost);
                    let back = usize::try_from((now - at.min(now)) / DAY).unwrap_or(usize::MAX);
                    if let Some(day) = out.days.iter_mut().rev().nth(back) {
                        day.ended.count(&r, cost);
                    }
                    done += 1;
                    if done > SHOWN {
                        continue;
                    }
                }
                lane.items.push(item(v, r, cost)?);
            }
            took.sort_unstable();
            lane.usual_time = took.get(took.len() / 2).copied();
            out.lanes.push(lane);
        }
        out.lanes.sort_by(|a, b| (&a.name, &a.workflow).cmp(&(&b.name, &b.workflow)));
        Ok(out)
    }
}
impl FlowCount {
    fn count(&mut self, r: &Run, cost: u64) {
        self.partly += u64::from(r.partly);
        match r.state {
            RunState::Succeeded => self.succeeded += 1,
            RunState::Failed => self.failed += 1,
            _ => self.cancelled += 1,
        }
        self.cost += cost;
    }
}

/// A run that an agent is at work in now.
pub struct AtWork {
    pub run: String,
    pub name: String,
    /// What it is about, such as `ticket:k3f9`.
    pub about: Option<String>,
    /// What the agent is at, if whoever asks may see that.
    pub at: Option<String>,
    /// How much of its plan is done, if whoever asks may see that.
    pub plan: Option<Parts>,
    /// Goes on only once a person did something.
    pub blocked: bool,
    /// Goes on by itself once its model answers.
    pub no_model: bool,
    /// Where it runs.
    pub place: Scope,
    /// What keeps it paused, in the order it came.
    pub paused: Vec<PausedBy>,
    /// The pause of many agents that it is a part of.
    pub steering: Option<String>,
    /// The budget that cannot cover its next step. See `Pause::short`.
    pub short: Option<String>,
    /// The access that the agent asked for and waits for, if whoever asks may see what the agent does.
    pub lacks: Option<AccessAsk>,
    /// The service that it cannot use and waits for, by its short name, and why.
    pub service: Option<(String, Cause)>,
    /// It gets nowhere, also after it was told.
    pub circling: bool,
    pub since: u64,
}
/// The runs an agent is at work in, as far as whoever asks can see them.
pub fn at_work(v: &View, agent: &str) -> Result<Vec<AtWork>, Fault> {
    /// The latest pieces of work that are looked at, as many as go on at once (see `own::workflow`).
    /// Older ones have ended.
    const LATEST: usize = 50;
    let latest =
        v.as_system("each is shown only with its run", |v| v.by::<Session>("agent", &(agent,), None, LATEST))?;
    let mut all = Vec::new();
    let mut seen = BTreeSet::new();
    for s in latest.items {
        if s.phase == Phase::Ended || s.rehearses || !seen.insert(s.run.clone()) {
            continue;
        }
        let Some(r) = v.get::<Run>(&s.run)?.filter(|r| !r.state.is_final()) else { continue };
        let name = r.name.clone();
        let no_model = waits_for_model(&r);
        let mut paused = r.pause.as_ref().map(Pause::all).unwrap_or_default();
        // It does not end or give up its machine for it, but it needs the same.
        let cause = if no_model { PauseCause::Model } else { PauseCause::Budget };
        paused.extend(r.stands.as_ref().map(|s| PausedBy { cause, by: None, at: s.since }));
        let steering = r.pause.as_ref().and_then(|p| p.steering.clone());
        let short = r.is_short().map(|(short, ..)| short.to_owned());
        let may_see = v.allow(Action::ViewTranscript, &r.place).is_ok() && v.may_know_run(&r.id)?;
        let lacks = if may_see { lacks::waited_for(v, agent, &r.id)? } else { None };
        let i = item(v, r, 0)?;
        let blocked = i.stage == FlowStage::Blocked;
        let (at, plan) = i.agents.into_iter().find(|a| a.agent == agent).map_or((None, None), |a| (a.at, a.plan));
        all.push(AtWork {
            run: i.run,
            name,
            about: i.about,
            at,
            plan,
            blocked,
            no_model,
            place: i.place,
            paused,
            steering,
            short,
            lacks,
            service: stopped::waited_for(v, &s)?.map(|o| (o.connection, o.cause)),
            circling: s.circle.since.is_some(),
            since: i.since,
        });
    }
    Ok(all)
}

/// Nothing holds it but a model that does not answer.
pub fn waits_for_model(r: &Run) -> bool {
    r.stands_for_model() || r.pause.as_ref().is_some_and(|p| p.is_only(PauseCause::Model))
}

fn item(v: &View, r: Run, cost: u64) -> Result<FlowItem, Fault> {
    let mut agents = Vec::new();
    let no_model = waits_for_model(&r);
    let mut needs_person = r.state == RunState::Paused && !no_model || r.stands.is_some() && !no_model;
    let mut has_help = false;
    if !r.state.is_final() {
        let may_see = v.allow(Action::ViewTranscript, &r.place).is_ok() && v.may_know_run(&r.id)?;
        for s in v.list::<StepRun>(&(&r.id,), None, usize::MAX)?.items {
            needs_person |= s.state == StepState::Unknown || (s.state == StepState::Waiting && s.decision.is_some());
            let rests = s.rest.is_some() && s.decision.is_none();
            has_help |= rests;
            if s.kind != Kind::Agent || !matches!(s.state, StepState::Running | StepState::Waiting) {
                continue;
            }
            let key = (s.run, s.at, s.item);
            if let Some(w) = v.as_system("what it is at is shown only with the right", |v| v.get::<Session>(&key))? {
                needs_person |= rests && w.waits_for_people();
                let at = w.plan.iter().find(|m| !m.done).map(|m| m.text.clone()).filter(|_| may_see);
                let done = w.plan.iter().filter(|m| m.done).count() as u64;
                let plan = Parts { done, parts: w.plan.len() as u64 };
                agents.push(FlowAgent { agent: w.agent, at, plan: Some(plan).filter(|p| may_see && p.parts > 0) });
            }
        }
    }
    let stage = match r.state {
        s if s.is_final() => FlowStage::Done,
        _ if needs_person => FlowStage::Blocked,
        _ if no_model => FlowStage::Waiting,
        RunState::Queued | RunState::Waiting if !has_help => FlowStage::Waiting,
        _ => FlowStage::Running,
    };
    Ok(FlowItem {
        about: r.cause.event["subject"].as_str().filter(|s| !s.is_empty()).map(Into::into),
        since: r.ended_at.or(r.pause.as_ref().map(|p| p.at)).or(r.started_at).unwrap_or(r.created_at),
        run: r.id,
        stage,
        state: r.state,
        partly: r.partly,
        place: r.place,
        note: r.note,
        agents,
        cost,
    })
}
