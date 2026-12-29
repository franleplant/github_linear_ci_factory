//! Work of agents that reached what one task may cost (FAC-16). It waits for whoever answers for it, who sees
//! what was done for the money and gives more, or ends it. Giving more raises all that holds the task.

use crate::ops;
use crate::work::{self, Entry, Part, Phase, Session};
use crate::{definition, event, lacks, operation};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use workflows::engine;
use workflows::jumps;
use workflows::model::{PauseCause, Run, RunState, Workflow, run_subject};

const WHY: &str = "who may decide about it is checked by the caller";
/// How far back it is looked for the last thing that an agent said.
const BACK: u64 = 30;
/// The most that is shown of it.
const SAID: usize = 240;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<GiveMore>().command::<EndTasks>().query::<AtLimit>().event::<ReachedLimit>().event::<GivenMore>()
}
event!(ReachedLimit "agent.at_limit" "An agent used up what one task may cost, and waits for someone who gives it more or ends it." { run: String, agent: String });
event!(GivenMore "agent.given_more" "Someone let an agent spend more on one task." { run: String, agent: String });

/// What such a task is called where something is about its cost, as in the inbox.
pub fn subject(run: &str) -> String {
    format!("task_cost:{run}")
}
/// Whether it is this task that has no money left, and not a budget that others share.
pub fn is_own(run: &Run) -> bool {
    let short = run.pause.as_ref().filter(|p| p.has(PauseCause::Budget)).and_then(|p| p.short.as_deref());
    short.is_some_and(|s| s == engine::TASK || s == format!("run:{}", run.id))
}
/// The run paused, because this session cannot pay for its next request.
pub(crate) fn reached(tx: &mut Tx, run: &str, agent: &str) -> Result<(), Fault> {
    let Some(r) = tx.get::<Run>(&run.to_owned())?.filter(is_own) else { return Ok(()) };
    let e = ReachedLimit { run: r.id.clone(), agent: agent.to_owned() };
    tx.emit(&r.place, &run_subject(&r.id), &e)
}
/// The agent whose work it is: the one with the least left, if several work in the run.
fn session(v: &View, run: &str) -> Result<Option<Session>, Fault> {
    let all = v.list::<Session>(&(run,), None, usize::MAX)?.items;
    Ok(all.into_iter().filter(|s| s.phase != Phase::Ended && !s.rehearses).min_by_key(Session::rest))
}
/// An agent's own task is limited by the agent. A workflow has a limit of its own.
fn is_task(v: &View, r: &Run, agent: &str) -> Result<bool, Fault> {
    Ok(v.get::<Workflow>(&r.workflow)?.is_some_and(|w| w.of_agent.as_deref() == Some(agent)))
}

/// Who decides about it: the people who answer for the agent, or for the workflow that it is a part of.
pub fn who_answers(v: &View, run: &str, agent: &str) -> Result<Vec<String>, Fault> {
    v.as_system("only who answers for it, which everyone may know", |v| {
        let Some(r) = v.get::<Run>(&run.to_owned())? else { return Ok(Vec::new()) };
        let answers = if is_task(v, &r, agent)? {
            people(v, agent)?
        } else {
            v.get::<Workflow>(&r.workflow)?.map_or(Ok(Vec::new()), |w| people(v, &w.owner))?
        };
        if !answers.is_empty() {
            return Ok(answers);
        }
        Ok(v.who_manages(&r.place)?.into_iter().filter(|m| m.is_active_person()).map(|m| m.id).collect())
    })
}
/// A person, or those who answer for an agent.
fn people(v: &View, member: &str) -> Result<Vec<String>, Fault> {
    let Some(m) = v.get::<Member>(&member.to_owned())? else { return Ok(Vec::new()) };
    if m.is_active_person() {
        return Ok(vec![m.id]);
    }
    let all: Vec<String> = match m.sponsor.filter(|_| m.kind != MemberKind::Person) {
        Some(Subject::Member(p)) => vec![p],
        Some(Subject::Team(t)) => v.everyone_in(&t)?.into_iter().collect(),
        None => Vec::new(),
    };
    let mut people = Vec::new();
    for id in all {
        if v.get::<Member>(&id)?.is_some_and(|m| m.is_active_person()) {
            people.push(id);
        }
    }
    Ok(people)
}
/// Who hears of it. One line tells of all that wait for the same person, so one message is enough: that about
/// the one that waits longest. Several can stop at once, and each is heard of only after that.
pub fn asks_whom(v: &View, run: &str, agent: &str) -> Result<Vec<String>, Fault> {
    let mut whom = who_answers(v, run, agent)?;
    let all = open(v)?;
    let since = |r: &Run| (r.pause.as_ref().map(|p| p.at), r.id.clone());
    let Some(this) = all.iter().find(|(r, _)| r.id == run).map(|(r, _)| since(r)) else { return Ok(Vec::new()) };
    for (r, s) in all {
        if since(&r) < this && !whom.is_empty() {
            let others = who_answers(v, &r.id, &s.agent)?;
            whom.retain(|m| !others.contains(m));
        }
    }
    Ok(whom)
}
fn open(v: &View) -> Result<Vec<(Run, Session)>, Fault> {
    let mut all = Vec::new();
    for r in v.by::<Run>("open", &(), None, usize::MAX)?.items {
        if r.state == RunState::Paused
            && is_own(&r)
            && let Some(s) = session(v, &r.id)?
        {
            all.push((r, s));
        }
    }
    Ok(all)
}
/// Only a person decides, as with every other budget that work counts against.
fn can(v: &View, r: &Run, s: &Session) -> Result<bool, Fault> {
    let level = v.level(&r.place)?;
    if level < Level::Read || !lacks::is_a_person(v)? {
        return Ok(false);
    }
    if is_task(v, r, &s.agent)? {
        return v.get::<Member>(&s.agent)?.map_or(Ok(false), |m| ops::may_change(v, &m));
    }
    Ok(level >= Level::Manage || jumps::answers(v, &format!("workflow:{}", r.workflow))?)
}

/// A task of an agent that waits because it cost all that it may.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TaskAtLimit {
    pub run: String,
    pub agent: String,
    pub agent_name: String,
    /// What the task is called.
    pub name: String,
    /// What it is about, such as `ticket:k3f9`.
    pub about: Option<String>,
    /// What it cost so far, in millionths of a dollar.
    pub cost: u64,
    /// What it may cost, with all that it was given since.
    pub limit: u64,
    /// What `agents.give_more` gives if you name no amount.
    pub more: u64,
    /// How many parts of its plan are done, and how many it has. 0 if it made no plan, or you may not see it.
    pub done: u64,
    pub parts: u64,
    /// The last thing it said. Absent if it said nothing, or you may not see what it does.
    pub said: Option<String>,
    /// It had read something from outside that nobody accepted, so what it said may come from there.
    pub untrusted: bool,
    pub since: u64,
    /// When it ends by itself if nobody decides.
    pub until: u64,
    /// It is for you to decide. If not, whoever answers for it was asked.
    pub for_you: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AtLimitIn {
    /// Only this run.
    #[serde(default)]
    pub run: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TasksAtLimit {
    pub items: Vec<TaskAtLimit>,
}
operation!(AtLimit: AtLimitIn => TasksAtLimit, "agents.at_limit", "Tasks at their limit", "Tasks of agents that cost all that they may and wait for you: what each cost, how far it is, and what it said last.");
impl Query for AtLimit {
    fn run(v: &View, i: AtLimitIn) -> Result<TasksAtLimit, Fault> {
        Ok(TasksAtLimit { items: known(v, i.run.as_deref())? })
    }
}
/// Those that the actor can decide about, what waits longest first.
pub fn known(v: &View, only: Option<&str>) -> Result<Vec<TaskAtLimit>, Fault> {
    let all = v.as_system(WHY, open)?;
    let me = v.actor().member.clone();
    let (mut out, mut words_from_outside) = (Vec::new(), false);
    for (r, s) in all {
        if only.is_some_and(|o| o != r.id) || !can(v, &r, &s)? {
            continue;
        }
        let told = v.allow(Action::ViewTranscript, &r.place).is_ok() && v.may_know_run(&r.id)?;
        let untrusted = v.is_untrusted_run(&r.id)?;
        let said = if told { v.as_system(WHY, |v| last(v, &s))? } else { None };
        if said.is_some() {
            for place in v.read_by_run(&r.id)? {
                v.note_read(&place)?;
            }
            words_from_outside |= untrusted;
        }
        let agent_name = v.get::<Member>(&s.agent)?.map_or_else(String::new, |m| m.name);
        let done = s.plan.iter().filter(|m| m.done).count() as u64;
        let pause = r.pause.as_ref();
        out.push(TaskAtLimit {
            name: r.name.strip_prefix(&format!("{agent_name}: ")).unwrap_or(&r.name).to_owned(),
            about: r.cause.event["subject"].as_str().filter(|s| !s.is_empty()).map(Into::into),
            cost: s.cost + s.lent,
            limit: s.limit,
            more: more(&s),
            done: if told { done } else { 0 },
            parts: if told { s.plan.len() as u64 } else { 0 },
            said,
            untrusted,
            since: pause.map_or(r.created_at, |p| p.at),
            until: pause.map_or(0, |p| p.until),
            for_you: who_answers(v, &r.id, &s.agent)?.contains(&me),
            run: r.id,
            agent: s.agent,
            agent_name,
        });
    }
    // Only now, because a run that has read such words answers nothing any more.
    if words_from_outside {
        v.note_untrusted();
    }
    out.sort_by_key(|t| t.since);
    Ok(out)
}
fn last(v: &View, s: &Session) -> Result<Option<String>, Fault> {
    for n in (s.entries.saturating_sub(BACK)..s.entries).rev() {
        let Some(e) = v.get::<Entry>(&(s.run.clone(), s.at, s.item, n))? else { continue };
        let Part::Said { blocks, unused: None, .. } = e.part else { continue };
        let text = work::words(&blocks);
        if !text.is_empty() {
            return Ok(Some(workflows::expr::cut(&text, SAID)));
        }
    }
    Ok(None)
}
/// As much as it had in the beginning, and enough for its next step.
fn more(s: &Session) -> u64 {
    let first = s.limit.saturating_sub(s.given);
    // Whole cents, because that is what people read.
    let needs = work::next_costs(s).saturating_sub(s.rest()).div_ceil(10_000) * 10_000;
    first.max(needs).max(1)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GiveMoreIn {
    /// The runs, as `agents.at_limit` shows them.
    pub runs: Vec<String>,
    /// How much more each may cost. As much as it had in the beginning if left out.
    #[serde(default)]
    pub dollars: Option<f64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DecidedTasks {
    pub runs: Vec<String>,
}
operation!(GiveMore: GiveMoreIn => DecidedTasks, "agents.give_more", "Give more", "Lets agents spend more on tasks that cost all that they may. Each goes on where it stopped, and only this task gets more. The budgets of the agent, team and organization still hold.");
impl Command for GiveMore {
    fn run(tx: &mut Tx, i: GiveMoreIn) -> Result<DecidedTasks, Fault> {
        if i.dollars.is_some_and(|d| !(d > 0.0 && d <= 1e6)) {
            return Err(Fault::invalid("Give more than nothing, and at most 1,000,000 dollars."));
        }
        let mut runs = Vec::new();
        for (r, mut s) in named(tx, &i.runs)? {
            let more = i.dollars.map_or_else(|| more(&s), definition::millionths);
            let needs = work::next_costs(&s).saturating_sub(s.rest());
            if more < needs {
                #[allow(clippy::cast_precision_loss)]
                let cents = needs.div_ceil(10_000) as f64 / 100.0;
                return Err(Fault::invalid(format!(
                    "That is not enough for the next step of {}, which can cost ${cents:.2}. Give at least that.",
                    r.name
                )));
            }
            (s.limit, s.given) = (s.limit.saturating_add(more), s.given.saturating_add(more));
            let e = GivenMore { run: r.id.clone(), agent: s.agent.clone() };
            tx.as_system("whether they may was decided above", |tx| {
                tx.put(&s)?;
                tx.emit(&r.place, &run_subject(&r.id), &e)?;
                engine::give_more(tx, &r, more, s.rest())
            })?;
            runs.push(r.id);
        }
        Ok(DecidedTasks { runs })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EndTasksIn {
    /// The runs, as `agents.at_limit` shows them.
    pub runs: Vec<String>,
}
operation!(EndTasks: EndTasksIn => DecidedTasks, "agents.end_tasks", "End these tasks", "Ends tasks that cost all that they may, instead of giving more. What the agents did stays, and their tickets are free for others.");
impl Command for EndTasks {
    fn run(tx: &mut Tx, i: EndTasksIn) -> Result<DecidedTasks, Fault> {
        let mut runs = Vec::new();
        for (r, _) in named(tx, &i.runs)? {
            tx.as_system("whether they may was decided above", |tx| {
                engine::stop(tx, &r.id, "It cost all that it may, and was not given more.")
            })?;
            runs.push(r.id);
        }
        Ok(DecidedTasks { runs })
    }
}
fn named(tx: &mut Tx, ids: &[String]) -> Result<Vec<(Run, Session)>, Fault> {
    if ids.is_empty() || ids.len() > 100 {
        return Err(Fault::invalid("Name between 1 and 100 of them."));
    }
    let mut all = Vec::new();
    for id in ids.iter().collect::<BTreeSet<_>>() {
        let none =
            || Fault::not_found("such task that waits for more. Someone may have decided already, so look again");
        let r = tx.get::<Run>(id)?.ok_or_else(none)?;
        let s = tx.as_system(WHY, |v| if is_own(&r) { session(v, id) } else { Ok(None) })?.ok_or_else(none)?;
        if !can(tx, &r, &s)? {
            return Err(Fault::refuse(
                op::RefusalCode::Forbidden,
                "Only a person who answers for this work can decide what it may cost. They were asked in their inbox.",
            ));
        }
        all.push((r, s));
    }
    Ok(all)
}
