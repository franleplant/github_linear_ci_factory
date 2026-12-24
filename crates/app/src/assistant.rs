//! How someone's own agent talks with them and has others work (FAC-31). See `assistants::Ways`.

use crate::bridges::mentions::{acting, progress};
use crate::objects::Product;
use ::assistants::{Assistant, Handed, Over, Said, Ways};
use agents::definition::{Definition, Limits, May};
use agents::ops::{Save, SaveIn};
use agents::own::{self, Task};
use agents::pause;
use agents::work;
use chat::answers;
use chat::channels::{OpenDirect, OpenDirectIn};
use chat::model::TaskState;
use kernel::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use workflows::definition::{EVERYWHERE, InputKind, inputs};
use workflows::engine::{self, Start, version};
use workflows::in_code::Repositories;
use workflows::model::{Cause, Run, RunState, StartedBy, Status, Workflow};

pub fn ways() -> Ways {
    Ways { create, remove, hold, wrote, told, say, who, give, over }
}

/// It can look at what the organization can read, and all it changes is in the conversation.
const TOOLS: [&str; 22] = [
    "assistant.*",
    "activity.list",
    "agents.list",
    "chat.post",
    "chat.read",
    "chat.search",
    "decisions.get",
    "decisions.list",
    "documents.get",
    "documents.list",
    "initiatives.get",
    "projects.get",
    "projects.list",
    "pulls.get",
    "pulls.list",
    "runs.get",
    "runs.list",
    "search.find",
    "tickets.get",
    "tickets.list",
    "workflows.get",
    "workflows.list",
];
const INSTRUCTIONS: &str = "You work for one person, across everything in Plumbline. You talk with them in a direct \
conversation that nobody else reads.\n\n\
- Answer questions yourself, from what you find with your tools. Name what you found, so that they can open it.\n\
- You change nothing yourself. When something has to be done, split it into parts, find the agent or workflow that \
does each best with agents.list and workflows.list, and give it that part with assistant.hand. If the person's message \
says it well enough, hand on that message word for word.\n\
- What you hand on is read by others. Put in only what they need for the work, and nothing else that the person told you.\n\
- The person may have to agree to the text first. Say what waits for them, and finish. You are told when the work is done, \
in a new task.\n\
- If they want to hear about something from now on, set a standing request with assistant.set_standing.\n\
- If you cannot settle something yourself, ask them, with what you would do and why.\n\
- Write short and plainly, and say whom you asked for what.";

fn create(tx: &mut Tx, name: &str, dollars: f64) -> Result<(String, String), Fault> {
    let d = Definition {
        name: name.to_owned(),
        about: "Works for one person".into(),
        tools: TOOLS.map(String::from).to_vec(),
        may: May { read: vec![Scope(EVERYWHERE.into())], ..May::default() },
        memory: true,
        limits: Limits { dollars_a_month: Some(dollars), ..Limits::default() },
        instructions: INSTRUCTIONS.into(),
        ..Definition::default()
    };
    let i = SaveIn { agent: None, text: None, definition: Some(d.clone()), sponsor: None };
    let agent = <Save as Command>::run(tx, i)?.agent.id;
    let c = <OpenDirect as Command>::run(tx, OpenDirectIn { members: vec![agent.clone()] })?;
    let at = Scope(format!("channel:{}", c.id));
    // The one place that it writes to is there only now.
    let mut d = d;
    d.may.write = vec![at.clone()];
    <Save as Command>::run(tx, SaveIn { agent: Some(agent.clone()), text: None, definition: Some(d), sponsor: None })?;
    Ok((agent, at.0))
}
fn remove(tx: &mut Tx, agent: &str) -> Result<(), Fault> {
    if tx.get::<Member>(&agent.to_owned())?.is_none_or(|m| !m.active) {
        return Ok(());
    }
    let why = Some("The person it worked for left, or let it go.".to_owned());
    let m = tx.get::<Member>(&agent.to_owned())?.ok_or_else(|| Fault::not_found("such agent"))?;
    ::access::members::remove(tx, m, why).map(drop)
}
fn hold(tx: &mut Tx, agent: &str, on: bool) -> Result<(), Fault> {
    const CAUSE: &str = "assistants";
    if on {
        pause::hold(tx, agent, CAUSE, "This organization does not let people have an agent of their own.", None)
    } else {
        pause::let_go(tx, agent, CAUSE)
    }
}

fn wrote(v: &View, a: &Assistant, text: &str) -> Result<bool, Fault> {
    answers::wrote(v, &a.conversation, &a.member, text)
}
fn told(v: &View, a: &Assistant, run: &str) -> Result<bool, Fault> {
    answers::wrote_in(v, &a.conversation, run)
}
fn cause(tx: &Tx, a: &str, subject: String, place: &Scope) -> Cause {
    let event =
        json!({ "kind": "assigned", "subject": subject, "place": place, "data": {}, "at": tx.now(), "actor": a });
    let author = Some(Author { member: a.to_owned(), client: None, run: None });
    Cause { by: StartedBy::Event, event, author, run: None, repeats: None, replays: None }
}
fn say(tx: &mut Tx, a: &Assistant, s: Said) -> Result<Result<String, String>, Fault> {
    let untrusted = s.from.as_ref().map_or(Ok(false), |r| tx.is_untrusted_run(r))?;
    let start = Start {
        asked_by: Some(a.member.clone()),
        audience: Some(a.place()),
        untrusted,
        ..Start::new(cause(tx, &a.member, String::new(), &a.place()))
    };
    let task = Task { agent: a.agent.clone(), place: a.place(), text: s.text, information: s.information, start };
    let run = match own::start(tx, task)? {
        Ok(run) => run.id,
        Err(why) => return Ok(Err(why)),
    };
    tx.has_read(&run, &a.place())?;
    if let Some(from) = &s.from {
        tx.has_read_all(&run, from)?;
    }
    if !s.quietly
        && let Some((who, _)) = acting(tx, &run)?
    {
        let p = progress(TaskState::Working, "Reading what came back");
        answers::begin_in::<Product>(tx, &who, &a.conversation, &a.member, "Something came back.".into(), p)?;
    }
    Ok(Ok(run))
}

fn who(v: &View, name: &str) -> Result<Option<(String, String)>, Fault> {
    let (kind, id) = name.split_once(':').unwrap_or(("", name));
    if kind != "workflow"
        && let Some((m, _)) = work::agent(v, id)?
        && m.active
    {
        return Ok(Some((format!("agent:{}", m.id), m.name)));
    }
    let Some(w) = workflow(v, id)?.filter(|_| kind != "agent") else { return Ok(None) };
    Ok(Some((format!("workflow:{}", w.id), w.name)))
}
fn workflow(v: &View, name: &str) -> Result<Option<Workflow>, Fault> {
    if let Some(w) = v.get::<Workflow>(&name.to_owned())? {
        return Ok(Some(w).filter(|w| w.of_agent.is_none()));
    }
    let all = v.list::<Workflow>(&(), None, usize::MAX)?.items;
    let mut fits = all.into_iter().filter(|w| w.of_agent.is_none() && w.name.trim().eq_ignore_ascii_case(name.trim()));
    // Two of the same name have to be told apart by identifier.
    Ok(fits.next().filter(|_| fits.next().is_none()))
}
fn give(tx: &mut Tx, h: &Handed) -> Result<Result<String, String>, Fault> {
    let start = Start { asked_by: Some(h.member.clone()), ..Start::new(cause(tx, &h.member, String::new(), &h.place)) };
    let (kind, id) = h.to.split_once(':').unwrap_or_default();
    if kind == "agent" {
        let (place, text) = (h.place.clone(), h.text.clone());
        let task = Task { agent: id.into(), place, text, information: vec![], start };
        return Ok(own::start(tx, task)?.map(|r| r.id));
    }
    let Some(w) = tx.get::<Workflow>(&id.to_owned())? else { return Ok(Err("This workflow is gone.".into())) };
    let d = version(tx, &w.id, w.version)?.definition;
    if w.status != Status::On || !d.on.iter().any(|t| t.by_hand) {
        return Ok(Err(format!("{} is not on, or cannot be started by hand.", w.name)));
    }
    if w.place != h.place {
        return Ok(Err(format!("{} works for {}. Name that place.", w.name, w.place.0)));
    }
    // The words go where the workflow takes text. If it takes none, it would not know what to do.
    let Some(takes) = d.inputs.iter().find(|i| i.kind == InputKind::Text) else {
        return Ok(Err(format!("{} takes no text, so it cannot be told what to do.", w.name)));
    };
    let given = BTreeMap::from([(takes.name.clone(), Value::from(h.text.clone()))]);
    let inputs = match inputs(&d, &given) {
        Ok(all) => all,
        Err(why) => return Ok(Err(why)),
    };
    let contents = match w.place.0.strip_prefix("repo:") {
        Some(repo) => Repositories::newest(tx, repo)?,
        None => None,
    };
    Ok(engine::start(tx, &w, w.version, Start { inputs, contents, ..start })?.map(|r| r.id).map_err(|(_, why)| why))
}
fn over(v: &View, run: &str) -> Result<Option<Over>, Fault> {
    let Some(r) = v.get::<Run>(&run.to_owned())?.filter(|r| r.state.is_final()) else { return Ok(None) };
    let done = r.state == RunState::Succeeded;
    let text = if done { r.output.to_string() } else { r.note };
    Ok(Some(Over { done, text }))
}
