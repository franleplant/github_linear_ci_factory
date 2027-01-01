//! Work of agents that reached what one task may cost, how often it may ask a model, or how long it may take
//! (FAC-16). It waits for whoever answers for it, who sees
//! what was done for the money and gives more, or ends it. Giving more raises all that holds the task.

use crate::definition::Definition;
use crate::instead::{self, What};
use crate::ops;
use crate::work::{self, Entry, Part, Phase, Session};
use crate::{circles, definition, event, lacks, operation};
use kernel::*;
use rules::agents as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use workflows::engine;
use workflows::jumps;
use workflows::model::{Run, Workflow, run_subject};

const WHY: &str = "who may decide about it is checked by the caller";
/// How far back it is looked for the last thing that an agent said.
const BACK: u64 = 30;
/// The most that is shown of it.
const SAID: usize = 240;
const MINUTE: u64 = 60_000;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<GiveMore>().command::<EndTasks>().query::<AtLimit>().event::<ReachedLimit>().event::<GivenMore>()
}
event!(ReachedLimit "agent.at_limit" "An agent used up what one task may cost or how long it may take, and waits for someone who gives it more or ends it." { run: String, agent: String });
event!(GivenMore "agent.given_more" "Someone gave an agent more for one task." { run: String, agent: String });

/// What such a task is called where something is about its cost, as in the inbox.
pub fn subject(run: &str) -> String {
    format!("task_cost:{run}")
}
/// Whether it is this task that has nothing left, and not a budget that others share.
pub fn is_own(run: &Run) -> bool {
    kind(run).is_some()
}
fn kind(run: &Run) -> Option<LimitOf> {
    match run.is_short()?.0 {
        engine::TASK => Some(LimitOf::Money),
        engine::REQUESTS => Some(LimitOf::Requests),
        engine::TIME => Some(LimitOf::Time),
        s => (s == format!("run:{}", run.id)).then_some(LimitOf::Money),
    }
}

/// What one task may use only so much of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "AgentLimitOf")]
pub enum LimitOf {
    /// In millionths of a dollar.
    Money,
    /// How often it asked its model.
    Requests,
    /// In minutes at work.
    Time,
}
/// How much of a limit a task has used.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentUsedOf")]
pub struct UsedOf {
    pub of: LimitOf,
    pub used: u64,
    pub limit: u64,
}
impl UsedOf {
    /// Such as "160 of 200 requests to its model".
    pub fn in_words(&self) -> String {
        let (n, of) = (self.used, self.limit);
        match self.of {
            LimitOf::Money => format!("{} of {} spent", cents(n), cents(of)),
            LimitOf::Requests => format!("{n} of {of} requests to its model used"),
            LimitOf::Time => format!("{n} of {of} minutes used"),
        }
    }
}
/// What this task used so far of each of its limits, with the time in milliseconds.
pub(crate) fn used(v: &View, r: &Run, s: &Session) -> Result<[(u64, u64); 3], Fault> {
    let requests = s.definition(v)?.map_or(0, |d| s.may_ask(&d));
    let time = (r.worked_by(v.now()), r.limits.millis());
    Ok([(s.cost + s.lent, s.limit), (s.requests, requests), time])
}
/// The limit that it is nearest to, if that is not its money.
pub(crate) fn nearest(used: [(u64, u64); 3]) -> Option<UsedOf> {
    let share = |(n, of): (u64, u64)| u128::from(n) * 1_000_000 / u128::from(of.max(1));
    let [money, requests, time] = used;
    let (of, (n, limit)) = match () {
        () if share(money) >= share(requests).max(share(time)) => return None,
        () if share(requests) >= share(time) => (LimitOf::Requests, requests),
        () => (LimitOf::Time, (time.0 / MINUTE, time.1 / MINUTE)),
    };
    Some(UsedOf { of, used: n, limit })
}
/// A run that worked for as long as it may was paused by what limits runs, so it is said here.
pub(crate) fn on_run(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.data["state"] != "paused" {
        return Ok(());
    }
    let id = e.data["run"].as_str().unwrap_or_default().to_owned();
    let of = tx.get::<Run>(&id)?.and_then(|r| kind(&r));
    let Some(mut s) = session(tx, &id)?.filter(|_| of.is_some()) else { return Ok(()) };
    if s.program.as_mut().is_some_and(|p| std::mem::take(&mut p.stood)) {
        // Whoever decides was asked when it began to wait.
        work::add(tx, &mut s, Part::Note("Paused, because nobody gave it more in time. Its machine is gone.".into()))?;
        return work::save(tx, &s);
    }
    if s.program.is_none() && of != Some(LimitOf::Time) {
        return Ok(());
    }
    let text = match of {
        Some(LimitOf::Time) => "Paused, because it worked for as long as one task may.",
        _ => "Paused, because it used up what one task may.",
    };
    work::add(tx, &mut s, Part::Note(text.into()))?;
    work::save(tx, &s)?;
    reached(tx, &id, &s.agent)
}
/// The program of an agent waits on its machine for more.
pub(crate) fn on_stands(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let id = e.data["run"].as_str().unwrap_or_default().to_owned();
    // It may have been given more already.
    if tx.get::<Run>(&id)?.is_none_or(|r| r.is_short().is_none()) {
        return Ok(());
    }
    let Some(mut s) = session(tx, &id)? else { return Ok(()) };
    let text = "Its next question to its model waits, because it used up what it may. Its machine stays for now.";
    work::add(tx, &mut s, Part::Note(text.into()))?;
    if let Some(p) = &mut s.program {
        p.stood = true;
    }
    work::save(tx, &s)?;
    reached(tx, &id, &s.agent)
}
/// The run paused, because this session may not go on.
pub(crate) fn reached(tx: &mut Tx, run: &str, agent: &str) -> Result<(), Fault> {
    let Some(r) = tx.get::<Run>(&run.to_owned())?.filter(is_own) else { return Ok(()) };
    let e = ReachedLimit { run: r.id.clone(), agent: agent.to_owned() };
    tx.emit(&r.place, &run_subject(&r.id), &e)
}
/// Asks the agent once to say where it is while it still can, so that whoever decides whether it is worth
/// more reads that and not the last thing that it happened to say.
pub(crate) fn comes_near(tx: &mut Tx, s: &mut Session, d: &Definition) -> Result<(), Fault> {
    if s.sums_up.is_some() || s.folding || s.requests == 0 {
        return Ok(());
    }
    let Some(r) = tx.get::<Run>(&s.run)? else { return Ok(()) };
    let (helps, asks) = (r.within.is_some(), s.may_ask(d));
    let (worked, minutes) = (r.worked_by(tx.now()) / MINUTE, r.limits.millis() / MINUTE);
    // Its machine is paid from what the whole run may cost, so that can end first.
    let (all, left) = engine::own_money(tx, &r)?.filter(|(_, left)| *left < s.rest()).unwrap_or((s.limit, s.rest()));
    let what = if s.cost > 0 && rule::sums_up(all, left, work::next_costs(s)) {
        let machine = if s.on_machine { ", with what is kept for its machine" } else { "" };
        format!("This task may cost {}, and {} of that is spent{machine}.", cents(all), cents(all.saturating_sub(left)))
    } else if rule::sums_up(asks, asks.saturating_sub(s.requests), 1) {
        format!("In this task you may be asked for {asks} answers, and you gave {} of them.", s.requests)
    } else if is_task(tx, &r, &s.agent)? && rule::sums_up(minutes, minutes.saturating_sub(worked), 1) {
        format!("This task may take {minutes} minutes of work, and {worked} of them are over.")
    } else {
        return Ok(());
    };
    let then = if helps {
        "you stop, and whoever asked you for help gets only what you have by then"
    } else if s.program.is_some() {
        "your next question to your model waits until a person gives more. If nobody does within two hours, this \
         machine is gone with everything that is only on it"
    } else {
        "you stop, until a person gives more or ends this"
    };
    let text = format!(
        "{what} When that is used up, {then}. Begin your next answer with two or \
         three sentences for that reader: what you have, what is left, and what it takes to finish. Then do what \
         matters most first, and leave nothing that you made only on your machine."
    );
    s.sums_up = Some(s.entries);
    work::add(tx, s, Part::Told { by: None, text })
}
pub(crate) fn cents(millionths: u64) -> String {
    let cents = millionths / 10_000;
    if cents == 0 { "less than $0.01".into() } else { format!("${}.{:02}", cents / 100, cents % 100) }
}
/// The agent whose work it is: the one with the least left, if several work in the run.
pub(crate) fn session(v: &View, run: &str) -> Result<Option<Session>, Fault> {
    let all = v.list::<Session>(&(run,), None, usize::MAX)?.items;
    Ok(all.into_iter().filter(|s| s.phase != Phase::Ended && !s.rehearses).min_by_key(Session::rest))
}
/// An agent's own task is limited by the agent. A workflow has a limit of its own.
fn is_task(v: &View, r: &Run, agent: &str) -> Result<bool, Fault> {
    Ok(v.get::<Workflow>(&r.workflow)?.is_some_and(|w| w.of_agent.as_deref() == Some(agent)))
}

/// Who decides about it: the people who answer for the agent, or for the workflow that it is a part of, or whom
/// they chose for that. Since a day after they were asked, also those who manage the organization.
pub fn who_answers(v: &View, run: &str, agent: &str) -> Result<Vec<String>, Fault> {
    v.as_system("only who answers for it, which everyone may know", |v| {
        let Some(r) = v.get::<Run>(&run.to_owned())? else { return Ok(Vec::new()) };
        let answers = direct(v, &r, agent)?;
        if answers.is_empty() {
            return Ok(v.who_manages(&r.place)?.into_iter().filter(|m| m.is_active_person()).map(|m| m.id).collect());
        }
        let mut asked = instead::asked(v, &answers, &r.place, Level::Write)?;
        if asked_at(v, &r)?.is_some_and(|at| instead::is_late(v, at)) {
            instead::others(v, &mut asked, &r.place, Level::Write)?;
        }
        Ok(asked)
    })
}
/// The people who answer for the agent, or for the workflow that it is a part of.
fn direct(v: &View, r: &Run, agent: &str) -> Result<Vec<String>, Fault> {
    v.as_system("only who answers for it, which everyone may know", |v| {
        if is_task(v, r, agent)? {
            return people(v, agent);
        }
        v.get::<Workflow>(&r.workflow)?.map_or(Ok(Vec::new()), |w| people(v, &w.owner))
    })
}
/// Since when it waits for them.
fn asked_at(v: &View, r: &Run) -> Result<Option<u64>, Fault> {
    if let Some((_, since, _)) = r.is_short().filter(|_| is_own(r)) {
        return Ok(Some(since));
    }
    v.as_system(WHY, |v| Ok(circles::session(v, r)?.and_then(|s| s.circle.since)))
}
/// Why it is for whoever asks, if they do not answer for it themselves.
pub(crate) fn because(v: &View, r: &Run, agent: &str) -> Result<Option<String>, Fault> {
    instead::because(v, &direct(v, r, agent)?, &r.place, Level::Write, asked_at(v, r)?)
}
/// Keeps for whoever answers for it what someone else decided.
pub(crate) fn settled(tx: &mut Tx, r: &Run, agent: &str, what: What) -> Result<(), Fault> {
    let whose = direct(tx, r, agent)?;
    instead::settled(tx, &whose, agent, Some(&r.id), what)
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
    let since = |r: &Run| (r.is_short().map(|(_, at, _)| at), r.id.clone());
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
        if is_own(&r)
            && let Some(s) = session(v, &r.id)?
        {
            all.push((r, s));
        }
    }
    Ok(all)
}
/// Only a person decides, as with every other budget that work counts against.
pub(crate) fn can(v: &View, r: &Run, s: &Session) -> Result<bool, Fault> {
    let level = v.level(&r.place)?;
    if level < Level::Read || !lacks::is_a_person(v)? {
        return Ok(false);
    }
    if instead::is_mine(v, &direct(v, r, &s.agent)?, &r.place, Level::Write)? {
        return Ok(true);
    }
    if is_task(v, r, &s.agent)? {
        return v.get::<Member>(&s.agent)?.map_or(Ok(false), |m| ops::may_change(v, &m));
    }
    Ok(level >= Level::Manage || jumps::answers(v, &format!("workflow:{}", r.workflow))?)
}

/// A task of an agent that waits because it used up what it may.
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
    /// It cost less than it may, and the rest went to its machine, or to other steps of its run.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rest_elsewhere: bool,
    /// The limit that it reached, if that is not what it may cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reached: Option<UsedOf>,
    /// What `agents.give_more` gives if you name no amount. In millionths of a dollar, or in requests or minutes
    /// if `reached` is about that.
    pub more: u64,
    /// How many parts of its plan are done, and how many it has. 0 if it made no plan, or you may not see it.
    pub done: u64,
    pub parts: u64,
    /// The last thing it said. Absent if it said nothing, or you may not see what it does.
    pub said: Option<String>,
    /// It had read something from outside that nobody accepted, so what it said may come from there.
    pub untrusted: bool,
    /// How many of its last steps it had done before, with the same result, if it goes in circles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats: Option<u32>,
    pub since: u64,
    /// When it ends by itself if nobody decides.
    pub until: u64,
    /// Until when its machine is kept with all that is on it, if it works in a program of its own. If it is given
    /// more by then, that goes on where it is. Later it begins again on a new machine, with what was pushed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_until: Option<u64>,
    /// It works in a program of its own, and its machine is gone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub begins_again: bool,
    /// It is for you to decide. If not, whoever answers for it was asked.
    pub for_you: bool,
    /// Why it is for you although you do not answer for the agent, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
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
operation!(AtLimit: AtLimitIn => TasksAtLimit, "agents.at_limit", "Tasks at their limit", "Tasks of agents that cost all that they may, asked their model as often as they may, or worked as long as they may, and wait for you: what each cost, how far it is, and what it said last.");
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
        let Words { told, untrusted, said } = words(v, &r, &s)?;
        words_from_outside |= untrusted && told;
        let agent_name = v.get::<Member>(&s.agent)?.map_or_else(String::new, |m| m.name);
        let done = s.plan.iter().filter(|m| m.done).count() as u64;
        let (_, since, until) = r.is_short().unwrap_or(("", r.created_at, 0));
        out.push(TaskAtLimit {
            name: name_of(&r, &agent_name),
            about: about(&r),
            cost: s.cost + s.lent,
            limit: s.limit,
            rest_elsewhere: r.is_short().is_some_and(|(short, ..)| short.starts_with("run:")),
            reached: match kind(&r) {
                None | Some(LimitOf::Money) => None,
                Some(LimitOf::Requests) => Some(UsedOf {
                    of: LimitOf::Requests,
                    used: s.requests,
                    limit: v.as_system(WHY, |v| Ok(used(v, &r, &s)?[1].1))?,
                }),
                Some(LimitOf::Time) => {
                    let of = r.limits.millis() / MINUTE;
                    Some(UsedOf { of: LimitOf::Time, used: of, limit: of })
                }
            },
            more: v.as_system(WHY, |v| more(v, &r, &s))?,
            done: if told { done } else { 0 },
            parts: if told { s.plan.len() as u64 } else { 0 },
            said,
            untrusted,
            repeats: s.circle.asked(),
            since,
            until,
            kept_until: r.stands.as_ref().map(|s| s.until),
            begins_again: r.stands.is_none() && s.program.is_some() && s.errand.is_some(),
            for_you: who_answers(v, &r.id, &s.agent)?.contains(&me),
            because: because(v, &r, &s.agent)?,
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
/// What a task is called beside the name of its agent.
pub(crate) fn name_of(r: &Run, agent: &str) -> String {
    r.name.strip_prefix(&format!("{agent}: ")).unwrap_or(&r.name).to_owned()
}
pub(crate) fn about(r: &Run) -> Option<String> {
    r.cause.event["subject"].as_str().filter(|s| !s.is_empty()).map(Into::into)
}
/// What the actor may know of what an agent does.
pub(crate) struct Words {
    /// They may see what it does.
    pub told: bool,
    /// It had read something from outside that nobody accepted.
    pub untrusted: bool,
    pub said: Option<String>,
}
/// Where the actor is a run, it has read all that this one has. Whoever shows it notes what is untrusted.
pub(crate) fn words(v: &View, r: &Run, s: &Session) -> Result<Words, Fault> {
    let told = v.allow(Action::ViewTranscript, &r.place).is_ok() && v.may_know_run(&r.id)?;
    let said = if told { v.as_system(WHY, |v| last(v, s))? } else { None };
    if told {
        for place in v.read_by_run(&r.id)? {
            v.note_read(&place)?;
        }
    }
    Ok(Words { told, untrusted: v.is_untrusted_run(&r.id)?, said })
}
/// What it said when it was asked to say where it is, or else the last thing.
fn last(v: &View, s: &Session) -> Result<Option<String>, Fault> {
    let asked = s.sums_up.map_or(0..0, |n| n..s.entries.min(n + 4));
    for n in asked.chain((s.entries.saturating_sub(BACK)..s.entries).rev()) {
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
fn more(v: &View, r: &Run, s: &Session) -> Result<u64, Fault> {
    Ok(match kind(r) {
        Some(LimitOf::Requests) => s.definition(v)?.map_or(1, |d| d.limits.requests()).max(1),
        // The limit of the workflow behind the task, which nobody gave more yet.
        Some(LimitOf::Time) => workflows::definition::Limits::default().millis() / MINUTE,
        _ => more_money(v, r, s)?,
    })
}
fn more_money(v: &View, r: &Run, s: &Session) -> Result<u64, Fault> {
    let first = s.limit.saturating_sub(s.given);
    // Whole cents, because that is what people read.
    let needs = needs(v, r, s)?.div_ceil(10_000) * 10_000;
    Ok(first.max(needs).max(1))
}
/// The least that lets it do its next step, which can need a machine first.
fn needs(v: &View, r: &Run, s: &Session) -> Result<u64, Fault> {
    let next = work::next_costs(s);
    let machine = match s.machine_costs {
        Some(costs) => (costs + next).saturating_sub(engine::left(v, r, &[])?),
        None => 0,
    };
    Ok(next.saturating_sub(s.rest()).max(machine))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GiveMoreIn {
    /// The runs, as `agents.at_limit` shows them.
    pub runs: Vec<String>,
    /// How much more each may cost. As much as it had in the beginning if left out. Leave it out for tasks that
    /// need more requests or time, and each gets as much of that as it had in the beginning.
    #[serde(default)]
    pub dollars: Option<f64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DecidedTasks {
    pub runs: Vec<String>,
}
operation!(GiveMore: GiveMoreIn => DecidedTasks, "agents.give_more", "Give more", "Lets agents go on with tasks that used up what they may: money, requests to their model, or time. Each goes on where it stopped, and only this task gets more. The budgets of the agent, team and organization still hold.");
impl Command for GiveMore {
    fn run(tx: &mut Tx, i: GiveMoreIn) -> Result<DecidedTasks, Fault> {
        if i.dollars.is_some_and(|d| !(d > 0.0 && d <= 1e6)) {
            return Err(Fault::invalid("Give more than nothing, and at most 1,000,000 dollars."));
        }
        let mut runs = Vec::new();
        for (r, mut s) in named(tx, &i.runs, false)? {
            let of = kind(&r).unwrap_or(LimitOf::Money);
            if of != LimitOf::Money {
                if i.dollars.is_some() {
                    return Err(Fault::invalid(format!(
                        "{} has money left, and needs more {}. Leave out `dollars`, and it gets as much as it had in \
                         the beginning.",
                        r.name,
                        if of == LimitOf::Time { "time" } else { "requests to its model" }
                    )));
                }
                tx.as_system("whether they may was decided above", |tx| goes_on(tx, &r, s.clone(), of))?;
                settled(tx, &r, &s.agent, What::GaveMore)?;
                runs.push(r.id);
                continue;
            }
            let (all, needs) = tx.as_system(WHY, |v| Ok((more_money(v, &r, &s)?, needs(v, &r, &s)?)))?;
            let more = i.dollars.map_or(all, definition::millionths);
            if more < needs {
                #[allow(clippy::cast_precision_loss)]
                let cents = needs.div_ceil(10_000) as f64 / 100.0;
                return Err(Fault::invalid(format!(
                    "That is not enough for the next step of {}, which can cost ${cents:.2}. Give at least that.",
                    r.name
                )));
            }
            s.sums_up = None;
            (s.limit, s.given) = (s.limit.saturating_add(more), s.given.saturating_add(more));
            let e = GivenMore { run: r.id.clone(), agent: s.agent.clone() };
            tx.as_system("whether they may was decided above", |tx| {
                circles::told(tx, &mut s)?;
                tx.put(&s)?;
                tx.emit(&r.place, &run_subject(&r.id), &e)?;
                engine::give_more(tx, &r, more, s.rest())
            })?;
            settled(tx, &r, &s.agent, What::GaveMore)?;
            runs.push(r.id);
        }
        Ok(DecidedTasks { runs })
    }
}
/// It gets as many requests or as much time as it had in the beginning.
fn goes_on(tx: &mut Tx, r: &Run, mut s: Session, of: LimitOf) -> Result<(), Fault> {
    let more = more(tx, r, &s)?;
    s.sums_up = None;
    circles::told(tx, &mut s)?;
    if of == LimitOf::Requests {
        s.more_requests = s.more_requests.saturating_add(more);
    }
    tx.put(&s)?;
    tx.emit(&r.place, &run_subject(&r.id), &GivenMore { run: r.id.clone(), agent: s.agent.clone() })?;
    match of {
        LimitOf::Time => engine::more_time(tx, r, more),
        _ => engine::give_more(tx, r, 0, s.rest()),
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EndTasksIn {
    /// The runs, as `agents.at_limit` or `agents.circling` shows them.
    pub runs: Vec<String>,
}
operation!(EndTasks: EndTasksIn => DecidedTasks, "agents.end_tasks", "End these tasks", "Ends tasks that used up what they may, or that get nowhere. What the agents did stays, and their tickets are free for others.");
impl Command for EndTasks {
    fn run(tx: &mut Tx, i: EndTasksIn) -> Result<DecidedTasks, Fault> {
        let mut runs = Vec::new();
        for (r, s) in named(tx, &i.runs, true)? {
            let why = match kind(&r) {
                Some(LimitOf::Money) => "It cost all that it may, and was not given more.",
                Some(LimitOf::Requests) => "It asked its model as often as it may, and was not given more.",
                Some(LimitOf::Time) => "It worked for as long as it may, and was not given more time.",
                None => "It got nowhere, so it was ended.",
            };
            tx.as_system("whether they may was decided above", |tx| engine::stop(tx, &r.id, why))?;
            settled(tx, &r, &s.agent, What::Ended)?;
            runs.push(r.id);
        }
        Ok(DecidedTasks { runs })
    }
}
/// Those that wait for more, and also those that get nowhere if `circling`.
fn named(tx: &mut Tx, ids: &[String], circling: bool) -> Result<Vec<(Run, Session)>, Fault> {
    if ids.is_empty() || ids.len() > 100 {
        return Err(Fault::invalid("Name between 1 and 100 of them."));
    }
    let mut all = Vec::new();
    for id in ids.iter().collect::<BTreeSet<_>>() {
        let none = || {
            let what = if circling { "waits for more or gets nowhere" } else { "waits for more" };
            Fault::not_found(&format!("such task that {what}. Someone may have decided already, so look again"))
        };
        let r = tx.get::<Run>(id)?.ok_or_else(none)?;
        let s = tx.as_system(WHY, |v| match is_own(&r) {
            true => session(v, id),
            false if circling => circles::session(v, &r),
            false => Ok(None),
        })?;
        let s = s.ok_or_else(none)?;
        if !can(tx, &r, &s)? {
            return Err(Fault::refuse(
                op::RefusalCode::Forbidden,
                "Only a person who answers for this work can decide about it. They were asked in their inbox.",
            ));
        }
        all.push((r, s));
    }
    Ok(all)
}
