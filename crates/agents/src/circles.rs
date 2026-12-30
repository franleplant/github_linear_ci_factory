//! Agents that get nowhere in one task (FAC-37): they go in circles, which means that they do the same steps
//! again and get the same results, or they use much without a part of their plan getting done. The agent is
//! told first. If it goes on, whoever answers for it is asked, long before its money, requests or time are gone.
//! Only what is on record counts: steps that are the same to the letter, and parts that the agent itself says
//! are done.

use crate::at_limit::{self, LimitOf, UsedOf, Words};
use crate::talk::Use;
use crate::work::{Phase, Session, Wanted};
use crate::{event, operation};
use kernel::log::sha256_hex;
use kernel::*;
use rules::trouble::{Circle, LAST_STEPS, Standstill, Turned};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use workflows::expr;
use workflows::model::{Run, RunState, run_subject};

const WHY: &str = "who may see it is checked for each";
/// The most different things that are named.
const NAMED: usize = 3;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Circling>().event::<InCircles>().event::<OutOfCircles>()
}
event!(InCircles "agent.in_circles" "An agent gets nowhere in a task, also after it was told, and whoever answers for it is asked what it should do. It does the same steps again and again, or no part of its plan gets done." { run: String, agent: String });
event!(OutOfCircles "agent.out_of_circles" "An agent that got nowhere goes on now, was told what to do, or ended." { run: String, agent: String });

/// How an agent goes on: whether its steps repeat each other, and whether its plan gets done.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentGoing")]
pub struct Going {
    /// Its last steps with their results, by their hashes.
    pub last: Vec<String>,
    /// How many of its steps were ones that it had done before.
    pub repeats: u32,
    /// How many were none since.
    pub other: u32,
    /// What it repeats, in a few words each.
    pub what: Vec<String>,
    /// Since when someone was asked about it.
    pub since: Option<u64>,
    /// The most parts of its plan that were done at once.
    #[serde(default)]
    pub done: u64,
    /// When that was, or when it began or was told something, and what it had cost by then.
    #[serde(default)]
    pub further_at: Option<u64>,
    #[serde(default)]
    pub further_cost: u64,
    /// How often it had asked its model by then, and how long its run had worked, in milliseconds.
    #[serde(default)]
    pub further_requests: Option<u64>,
    #[serde(default)]
    pub further_worked: Option<u64>,
    /// How many steps it did since.
    #[serde(default)]
    pub steps: u32,
    /// It was told that it gets no further, and a person was asked about that.
    #[serde(default)]
    pub told: bool,
    #[serde(default)]
    pub still: bool,
}
impl Going {
    fn circle(&self) -> Circle {
        Circle { repeats: self.repeats, other: self.other }
    }
    /// How often it repeated itself, if whoever answers for it was asked about that.
    pub(crate) fn asked(&self) -> Option<u32> {
        self.circle().is_asked().then_some(self.repeats)
    }
}
fn done_of(s: &Session) -> u64 {
    s.plan.iter().filter(|m| m.done).count() as u64
}

/// What identifies a request in the inbox.
pub fn subject(run: &str) -> String {
    format!("circles:{run}")
}

/// It did all of this in one step.
pub(crate) fn did(tx: &mut Tx, s: &mut Session, all: &[Wanted]) -> Result<(), Fault> {
    circled(tx, s, all)?;
    got_further(tx, s)?;
    // Nothing comes of what is only rehearsed.
    let asks = !s.rehearses && (s.circle.still || s.circle.asked().is_some());
    match s.circle.since {
        None if asks => {
            s.circle.since = Some(tx.now());
            say(tx, s, &InCircles { run: s.run.clone(), agent: s.agent.clone() })
        }
        Some(_) if !asks => out(tx, s),
        _ => Ok(()),
    }
}
/// Whether it did this before.
fn circled(tx: &mut Tx, s: &mut Session, all: &[Wanted]) -> Result<(), Fault> {
    let result = |w: &Wanted| w.result.as_ref().map(|r| (r.failed, r.text.clone(), r.picture.is_some()));
    // Two pages of a browser can read the same and look different.
    if all.iter().any(|w| w.result.as_ref().is_some_and(|r| r.picture.is_some())) {
        return Ok(());
    }
    let step: Vec<_> = all.iter().map(|w| json!([w.what.name, w.what.input, result(w)])).collect();
    let hash = sha256_hex(serde_json::to_string(&step)?.as_bytes());
    let g = &mut s.circle;
    g.last.push(hash[..16].to_owned());
    if g.last.len() > LAST_STEPS {
        g.last.remove(0);
    }
    let same = g.last.iter().filter(|h| **h == hash[..16]).count();
    let (next, turned) = g.circle().step(same);
    (g.repeats, g.other) = (next.repeats, next.other);
    if next.repeats == 0 {
        g.what.clear();
    } else if next.other == 0 {
        for w in all {
            let what = in_words(tx, &w.what);
            if !g.what.contains(&what) && g.what.len() < NAMED {
                g.what.push(what);
            }
        }
    }
    if turned == Turned::TellAgent {
        let text = "You have done this step three times lately and got the same answer each time. Doing it again \
                    will not change that. Try another way, or ask a person if you need something that only they \
                    know. If neither helps, call finish and say what is missing. If you go on like this, whoever \
                    answers for you is asked to step in.";
        s.news.push(text.into());
    }
    Ok(())
}
/// Whether more of its plan is done than ever before. Another plan alone gets it no further.
fn got_further(v: &View, s: &mut Session) -> Result<(), Fault> {
    let Some(r) = v.get::<Run>(&s.run)? else { return Ok(()) };
    let all = at_limit::used(v, &r, s)?;
    let [(cost, _), (requests, _), (worked, _)] = all;
    let (now, done) = (v.now(), done_of(s));
    let g = &mut s.circle;
    let further = done > g.done;
    if further {
        (g.done, g.further_at, g.further_cost, g.steps) = (done, Some(now), cost, 0);
        (g.further_requests, g.further_worked) = (Some(requests), Some(worked));
    } else {
        g.steps = g.steps.saturating_add(1);
    }
    // From its first step on, because others may have worked in the run before.
    let since = [g.further_cost, *g.further_requests.get_or_insert(requests), *g.further_worked.get_or_insert(worked)];
    let mut used = all;
    used.iter_mut().zip(since).for_each(|((n, _), before)| *n = n.saturating_sub(before));
    let was = Standstill { told: g.told, asked: g.still };
    let (is, turned) = was.step(further, used, g.steps);
    (g.told, g.still) = (is.told, is.asked);
    if turned == Turned::TellAgent {
        let what = if s.plan.is_empty() { "you made no plan" } else { "no part of your plan got done meanwhile" };
        let used = match at_limit::nearest(used) {
            None => format!(
                "You spent {} of the {} that this task may cost",
                at_limit::cents(used[0].0),
                at_limit::cents(s.limit)
            ),
            Some(UsedOf { of: LimitOf::Time, used, limit }) => {
                format!("You worked {used} of the {limit} minutes that this task may take")
            }
            Some(u) => format!("You gave {} of the {} answers that you may be asked for in this task", u.used, u.limit),
        };
        s.news.push(format!(
            "{used}, and {what}. Call `plan` now. If parts are done, say so \
             there. If the part that you are at is large, split it. If something keeps you from it, ask a person who \
             can help, or call finish and say what is missing. If you go on like this, whoever answers for you is \
             asked to step in."
        ));
    }
    Ok(())
}
/// Someone told it something or gave it more, or it ended. What it did before does not count any more.
pub(crate) fn told(tx: &mut Tx, s: &mut Session) -> Result<(), Fault> {
    let was_asked = s.circle.since.is_some();
    let worked = tx.get::<Run>(&s.run)?.map(|r| r.worked_by(tx.now()));
    s.circle = Going {
        done: done_of(s),
        further_at: Some(tx.now()),
        further_cost: s.cost + s.lent,
        further_requests: Some(s.requests),
        further_worked: worked,
        ..Going::default()
    };
    if was_asked { out(tx, s) } else { Ok(()) }
}
fn out(tx: &mut Tx, s: &mut Session) -> Result<(), Fault> {
    s.circle.since = None;
    say(tx, s, &OutOfCircles { run: s.run.clone(), agent: s.agent.clone() })
}
fn say<E: EventType + Serialize>(tx: &mut Tx, s: &Session, e: &E) -> Result<(), Fault> {
    let Some(r) = tx.get::<Run>(&s.run)? else { return Ok(()) };
    tx.emit(&r.place, &run_subject(&s.run), e)
}
/// One thing that it did, as people call it.
fn in_words(v: &View, what: &Use) -> String {
    let op = what.input["operation"].as_str();
    match (what.name.as_str(), op) {
        ("use", Some(op)) => v.registry().ops.get(op).map_or_else(|| expr::cut(op, 80), |o| o.title.to_owned()),
        ("run", _) => {
            let command = what.input["command"].as_str().unwrap_or_default().trim();
            expr::cut(command.lines().next().unwrap_or_default(), 80)
        }
        (name, _) => match what.input["path"].as_str() {
            Some(path) => expr::cut(&format!("{name} {path}"), 80),
            None => name.to_owned(),
        },
    }
}

/// The one that gets nowhere in this run, if one does.
pub(crate) fn session(v: &View, r: &Run) -> Result<Option<Session>, Fault> {
    if r.state.is_final() {
        return Ok(None);
    }
    let all = v.list::<Session>(&(&r.id,), None, usize::MAX)?.items;
    Ok(all.into_iter().find(|s| s.phase != Phase::Ended && s.circle.since.is_some()))
}
/// A run that is paused costs nothing meanwhile, and says for itself what it waits for.
fn open(v: &View) -> Result<Vec<(Run, Session)>, Fault> {
    let mut all = Vec::new();
    for r in v.by::<Run>("open", &(), None, usize::MAX)?.items {
        if r.has_agent
            && r.state != RunState::Paused
            && let Some(s) = session(v, &r)?
        {
            all.push((r, s));
        }
    }
    Ok(all)
}
/// Who hears of it: those who have not heard of another one that began before and still goes on, because one
/// line tells of all.
pub fn asks_whom(v: &View, run: &str) -> Result<Vec<String>, Fault> {
    let all = open(v)?;
    let since = |r: &Run, s: &Session| (s.circle.since, r.id.clone());
    let Some((r, s)) = all.iter().find(|(r, _)| r.id == run) else { return Ok(Vec::new()) };
    let mut whom = at_limit::who_answers(v, run, &s.agent)?;
    for (other, its) in &all {
        if since(other, its) < since(r, s) && !whom.is_empty() {
            let others = at_limit::who_answers(v, &other.id, &its.agent)?;
            whom.retain(|m| !others.contains(m));
        }
    }
    Ok(whom)
}

/// A task in which an agent gets nowhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CirclingTask {
    pub run: String,
    pub agent: String,
    pub agent_name: String,
    /// What the task is called.
    pub name: String,
    /// What it is about, such as `ticket:k3f9`.
    pub about: Option<String>,
    /// How many of its steps were ones that it had done before, with the same result. 0 if that is not why.
    pub repeats: u32,
    /// What it repeats: operations by their names, and commands. Empty if you may not see what it does.
    pub what: Vec<String>,
    /// What it cost so far and what it may cost, in millionths of a dollar.
    pub cost: u64,
    pub limit: u64,
    /// The limit that it is nearer to, if that is how often it may ask its model or how long it may work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearest: Option<UsedOf>,
    /// How many parts of its plan are done, and how many it has. 0 if it made no plan, or you may not see it.
    pub done: u64,
    pub parts: u64,
    /// Since when no part of its plan got done, and what it cost since. Absent if that is not why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_further: Option<NoFurther>,
    /// The last thing it said. Absent if it said nothing, or you may not see what it does.
    pub said: Option<String>,
    /// It had read something from outside that nobody accepted, so what it said may come from there.
    pub untrusted: bool,
    pub since: u64,
    /// It is for you to decide. If not, whoever answers for it was asked.
    pub for_you: bool,
    /// Why it is for you although you do not answer for the agent, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NoFurther {
    pub since: u64,
    /// In millionths of a dollar.
    pub cost: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CirclingIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CirclingTasks {
    /// What goes on longest first.
    pub items: Vec<CirclingTask>,
}
operation!(Circling: CirclingIn => CirclingTasks, "agents.circling", "Agents that get nowhere", "Agents at work that do the same steps again and again with the same results, or use much of their money, requests or time while no part of their plan gets done, also after they were told: what each repeats, what it cost so far, and how far it is. Tell them what to do with `agents.tell_these`, or end them with `agents.end_tasks`.");
impl Query for Circling {
    fn run(v: &View, _: CirclingIn) -> Result<CirclingTasks, Fault> {
        Ok(CirclingTasks { items: known(v)? })
    }
}
/// Those that the actor can decide about.
pub fn known(v: &View) -> Result<Vec<CirclingTask>, Fault> {
    let all = v.as_system(WHY, open)?;
    let me = v.actor().member.clone();
    let (mut out, mut words_from_outside) = (Vec::new(), false);
    for (r, s) in all {
        if !at_limit::can(v, &r, &s)? {
            continue;
        }
        let Words { told, untrusted, said } = at_limit::words(v, &r, &s)?;
        words_from_outside |= untrusted && told;
        let agent_name = v.get::<Member>(&s.agent)?.map_or_else(String::new, |m| m.name);
        out.push(CirclingTask {
            name: at_limit::name_of(&r, &agent_name),
            about: at_limit::about(&r),
            repeats: s.circle.asked().unwrap_or(0),
            what: if told && s.circle.asked().is_some() { s.circle.what.clone() } else { vec![] },
            cost: s.cost + s.lent,
            limit: s.limit,
            // Its money says most of one that only repeats itself, if it costs any.
            nearest: match s.circle.still || s.cost + s.lent == 0 {
                true => at_limit::nearest(v.as_system(WHY, |v| at_limit::used(v, &r, &s))?),
                false => None,
            },
            done: if told { s.plan.iter().filter(|m| m.done).count() as u64 } else { 0 },
            parts: if told { s.plan.len() as u64 } else { 0 },
            no_further: s.circle.still.then(|| NoFurther {
                since: s.circle.further_at.unwrap_or(s.started_at),
                cost: (s.cost + s.lent).saturating_sub(s.circle.further_cost),
            }),
            said,
            untrusted,
            since: s.circle.since.unwrap_or(r.created_at),
            for_you: at_limit::who_answers(v, &r.id, &s.agent)?.contains(&me),
            because: at_limit::because(v, &r, &s.agent)?,
            run: r.id,
            agent: s.agent,
            agent_name,
        });
    }
    if words_from_outside {
        v.note_untrusted();
    }
    out.sort_by_key(|t| t.since);
    Ok(out)
}
