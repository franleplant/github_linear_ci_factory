//! Mentioning an agent starts its work, or tells it more if it is still at it. It answers in the
//! thread, with one message that changes, and sees only what everyone who reads that may see
//! (CHAT-8).

use super::hears;
use crate::objects::Product;
use agents::ops::Agent;
use agents::own::{self, Task};
use agents::transcript::may_tell;
use agents::work::{Outcome, Session};
use chat::answers::{self, Asked};
use chat::messages::{self, New};
use chat::model::{Message, MessageProgress, TaskState};
use chat::spot::message_by_id;
use kernel::{Actor, Author, Event, Fault, Level, Member, Tx, View};
use serde_json::{Value, json};
use workflows::definition::Kind;
use workflows::engine::{Doing, Start, version};
use workflows::expr::cut;
use workflows::model::{Cause, Run, RunState, StartedBy, run_subject};
use workflows::triggers::{listening, seen};

/// Rings right after a message mentioned an agent.
pub const MENTIONED: &str = "chat.agent_mentioned";

/// In a commit of its own, so that writing a message does not wait for it (QUAL-4).
pub fn mentioned(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    for agent in e.data["by_name"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if tx.is_taken::<Agent>(&agent.to_owned())? && !is_taken_care_of(tx, e, agent)? {
            let what = json!({ "agent": agent, "message": e.data["message"], "event": seen(tx, e) });
            tx.at(MENTIONED, &e.scope, what, tx.now())?;
        }
    }
    Ok(())
}
/// Whether a workflow says what happens here when this agent is mentioned or asked.
pub(super) fn is_taken_care_of(v: &View, e: &Event, agent: &str) -> Result<bool, Fault> {
    for w in listening(v, &e.kind, &e.scope)? {
        let d = version(v, &w.id, w.version)?.definition;
        if d.steps.iter().any(|s| s.kind() == Kind::Agent && s.agent.as_ref().is_some_and(|a| a.agent == agent)) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn progress(state: TaskState, note: &str) -> MessageProgress {
    MessageProgress { state, note: cut(note, 200) }
}

pub fn begin(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let text = |name: &str| payload[name].as_str().unwrap_or_default().to_owned();
    let Some(a) = answers::asked(tx, &text("message"))? else { return Ok(()) };
    let Some(agent) = tx.get::<Member>(&text("agent"))?.filter(|m| m.active) else { return Ok(()) };
    if let Some(at_it) = answers::under_way(tx, &a.conversation, &agent.id, &a.by)?
        && may_add(tx, &a, &at_it.run)?
        && own::tell(tx, &at_it.run, by(&a), &answers::said(tx, &a.message)?, a.message.origin.untrusted.is_some())?
    {
        let Some((who, _)) = acting(tx, &at_it.run)? else { return Ok(()) };
        let p = progress(TaskState::Working, "Reading what you added");
        return answers::go_on::<Product>(tx, &who, &at_it, None, p);
    }
    if goes_on_with(tx, &a, &agent)? {
        return Ok(());
    }
    answers::let_in(tx, &agent, &a.message.place)?;
    let started = match start(tx, &a, &agent, payload["event"].clone())? {
        Ok(run) => acting(tx, &run.id)?.map(|(who, _)| who).ok_or_else(String::new),
        Err(why) => Err(why),
    };
    let done = match started {
        Ok(who) => {
            let p = progress(TaskState::Working, "Reading what you wrote");
            answers::begin::<Product>(tx, &who, &a, "I am on it.".into(), p)
        }
        Err(why) => {
            let who = Actor { asked_by: Some(a.by.clone()), ..Actor::member(&agent.id, "run") };
            answers::begin::<Product>(tx, &who, &a, why, progress(TaskState::Failed, "Did not start"))
        }
    };
    match done {
        // It cannot write here, such as after the conversation was closed. Then nobody waits.
        Err(Fault::Refused(_)) => Ok(()),
        done => done,
    }
}

/// Whether what was written may be added to the work it asks about. Whoever asked for that work may, but not through
/// a program that may not steer agents.
fn may_add(v: &View, a: &Asked, run: &str) -> Result<bool, Fault> {
    let who = answers::writer(v, &a.message)?;
    if who.caps.is_empty() {
        return Ok(true);
    }
    let Some(s) = v.as_system("whether they may steer it", |v| v.get::<Session>(&(run.to_owned(), 0, 0)))? else {
        return Ok(false);
    };
    may_tell(v, &who, &Doing::load(v, run)?.run, &s)
}
/// If it is at work on what the conversation is about, whoever may steer it means that work, and no second one
/// begins beside it. Whether that is so.
fn goes_on_with(tx: &mut Tx, a: &Asked, agent: &Member) -> Result<bool, Fault> {
    let m = &a.message;
    let about = about(tx, m)?;
    let Some(at_it) = hears::at_work(tx, &about)?.into_iter().find(|w| w.session.agent == agent.id) else {
        return Ok(false);
    };
    // What runs do is decided by their workflows. They do not steer each other.
    if m.run.is_some() || !hears::tell(tx, &at_it, m)? {
        return Ok(false);
    }
    let doing = Doing::load(tx, &at_it.run.id)?;
    let who = speaker(&doing, &agent.id);
    let answers_already = tx.get::<answers::Answering>(&at_it.run.id)?.is_some();
    let said = "I am at work on this, and read it before I go on.";
    let done = if answers_already || doing.workflow.of_agent.as_ref() != Some(&agent.id) {
        let text = format!("{said} What comes of it is in {}.", run_subject(&at_it.run.id));
        let new = New { text, quietly: true, ..New::default() };
        messages::post::<Product>(tx, &who, &a.conversation, new).map(|_| ())
    } else {
        answers::begin::<Product>(tx, &who, a, said.into(), progress(TaskState::Working, "Reading what you added"))
    };
    match done {
        Err(Fault::Refused(_)) => Ok(true),
        done => done.map(|()| true),
    }
}
/// What a message is about, also if it is below another.
fn about(v: &View, m: &Message) -> Result<String, Fault> {
    let root = m.conversation.strip_prefix("thread:").map(|root| message_by_id(v, root)).transpose()?.flatten();
    Ok(root.map_or_else(|| m.conversation.clone(), |r| r.conversation))
}

/// Whoever is behind the message, and the program or run that wrote it.
fn by(a: &Asked) -> Author {
    Author { member: a.by.clone(), ..a.message.author() }
}
fn start(tx: &mut Tx, a: &Asked, agent: &Member, event: Value) -> Result<Result<Run, String>, Fault> {
    let m = &a.message;
    // Reading is enough to comment on something, but work costs money.
    let who = Actor { member: a.by.clone(), ..answers::writer(tx, m)? };
    if tx.level_for(&who, &m.place)? < Level::Write {
        return Ok(Err("I only take on work from people who can change things here.".into()));
    }
    let parent = m.run.as_ref().map(|r| tx.get::<Run>(r)).transpose()?.flatten();
    let cause =
        Cause { by: StartedBy::Event, event, author: Some(by(a)), run: m.run.clone(), repeats: None, replays: None };
    let mut text = format!(
        "You were mentioned in {}, in a message to you:\n\n{}\n\nDo what it asks. Your report is shown there as your \
         answer, to everyone who reads the conversation, so write it to them. You do not have to post it yourself.",
        m.conversation,
        answers::said(tx, m)?,
    );
    let about = about(tx, m)?;
    if hears::at_work(tx, &about)?.iter().any(|w| w.session.agent == agent.id) {
        text += &format!(
            "\n\nYou are at work on {about} already, in another task that whoever wrote this may not steer. Do not do \
             that work here as well. If they ask for a change to it, say that whoever gave you that task can tell you."
        );
    }
    let start = Start {
        asked_by: Some(a.by.clone()),
        audience: Some(m.place.clone()),
        untrusted: a.untrusted,
        parent,
        ..Start::new(cause)
    };
    let information = if a.before.is_empty() { Vec::new() } else { vec![a.before.join("\n\n")] };
    let done = own::start(tx, Task { agent: agent.id.clone(), place: m.place.clone(), text, information, start })?;
    if let Ok(run) = &done {
        // The conversation it was given.
        tx.has_read(&run.id, &m.place)?;
    }
    Ok(done)
}

/// Whoever the agent acts as in a run. Answering where it was asked is not an ability that it has
/// to be given.
pub(crate) fn acting(v: &View, run: &str) -> Result<Option<(Actor, Doing)>, Fault> {
    let doing = Doing::load(v, run)?;
    let Some(agent) = doing.workflow.of_agent.clone() else { return Ok(None) };
    Ok(Some((speaker(&doing, &agent), doing)))
}
fn speaker(doing: &Doing, agent: &str) -> Actor {
    Actor { caps: doing.whoever().caps, ..doing.agent(agent, kernel::Caps::only(Level::Manage)) }
}

/// A run went on or ended. If it answers someone, that shows.
pub fn worked(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    let Some(a) = tx.get::<answers::Answering>(&run.to_owned())? else { return Ok(()) };
    let Some((who, doing)) = acting(tx, run)? else { return Ok(()) };
    if !doing.run.state.is_final() {
        let plan = tx.get::<Session>(&(run.to_owned(), 0, 0))?.map(|s| s.plan).unwrap_or_default();
        let done = plan.iter().filter(|m| m.done).count();
        let note = match (doing.run.state, plan.iter().find(|m| !m.done)) {
            (RunState::Paused, _) => cut(&doing.run.note, 200),
            (_, Some(next)) => format!("{} ({done} of {})", next.text, plan.len()),
            // It has not said yet, or is about to answer.
            _ => return Ok(()),
        };
        return answers::go_on::<Product>(tx, &who, &a, None, progress(TaskState::Working, &note));
    }
    let o = doing.steps.first().and_then(|s| serde_json::from_value::<Outcome>(s.output.clone()).ok());
    let state = if doing.run.state == RunState::Succeeded { TaskState::Done } else { TaskState::Failed };
    let (text, note) = match (doing.run.state, o) {
        (RunState::Cancelled, _) => ("I was stopped before I was done.".into(), "Stopped"),
        (_, Some(o)) => (report(&o), if state == TaskState::Done { "Done" } else { "Could not do it" }),
        (_, None) => (format!("I could not do this. {}", doing.run.note), "Could not do it"),
    };
    // Checked for whatever a run saves, but this is saved for it.
    let text = match tx.may_send(&who, &a.place, true) {
        Err(Fault::Refused(_)) => "I have an answer, but it draws on something that not everyone here may see. Whoever may see it can read it in my run.".into(),
        done => done.map(|()| text)?,
    };
    answers::go_on::<Product>(tx, &who, &a, Some(cut(&text, 10_000)), progress(state, note))
}

fn report(o: &Outcome) -> String {
    let list = |title: &str, all: &[String]| match all {
        [] => String::new(),
        all => format!("\n\n{title}\n{}", all.iter().map(|x| format!("- {x}\n")).collect::<String>().trim_end()),
    };
    let text = o.summary.trim().to_owned();
    text + &list("Made or changed:", &o.produced)
        + &list("Not done:", &o.not_done)
        + &list("Took for granted:", &o.assumed)
        + &list("Please look at:", &o.attention)
}
