//! What a person writes where an agent works, and who of the agents there hears it (FAC-7, CHAT-8). An agent
//! at work reads what someone who may steer it writes on its ticket or under its run, unless they name somebody:
//! then it is for them. Nothing begins because of it. Naming an agent is in `mentions.rs`.

use crate::objects::Product;
use agents::own;
use agents::transcript::{heard, may_tell};
use agents::work::{Phase, Session};
use chat::answers::{self, Answering};
use chat::hears::Hears;
use chat::model::Message;
use chat::spot::message_by_id;
use kernel::{Actor, Event, Fault, Level, Record, Scope, Tx, View};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use tickets::given;
use tickets::model::Ticket;
use workflows::model::{Run, StepRun};

/// Rings right after a person wrote where an agent works.
pub const WRITTEN: &str = "chat.written_to_agents";

pub(super) struct AtWork {
    pub run: Run,
    pub session: Session,
}

/// The agents at work in a run, or only this one of them.
fn in_run(v: &View, run: &str, agent: Option<&str>, all: &mut Vec<AtWork>) -> Result<(), Fault> {
    let Some(r) = v.get::<Run>(&run.to_owned())?.filter(|r| !r.state.is_final() && !r.rehearsal) else {
        return Ok(());
    };
    let sessions = v.as_system("whether they are at work", |v| v.list::<Session>(&(run,), None, usize::MAX))?.items;
    for s in sessions {
        let known = all.iter().any(|a| (&a.session.run, a.session.at, a.session.item) == (&s.run, s.at, s.item));
        let over = s.phase == Phase::Ended || v.get::<StepRun>(&s.key())?.is_none_or(|x| x.state.is_over());
        if !known && !over && agent.is_none_or(|a| a == s.agent) {
            all.push(AtWork { run: r.clone(), session: s });
        }
    }
    Ok(())
}
/// Who works on what a conversation is about: the ticket that an agent was given or took, the run it works in,
/// or the pull request that it wrote in work that is not over.
pub(super) fn at_work(v: &View, conversation: &str) -> Result<Vec<AtWork>, Fault> {
    let mut all = Vec::new();
    match conversation.split_once(':') {
        Some(("run", id)) => in_run(v, id, None, &mut all)?,
        Some(("ticket", id)) => {
            if let Some(g) = given::of(v, id)?.filter(|g| g.ended.is_none())
                && let Some(run) = &g.run
            {
                in_run(v, run, Some(&g.agent), &mut all)?;
            }
            if let Some(h) = v.get::<Ticket>(&id.to_owned())?.map(|t| t.at(v.now())).and_then(|t| t.hold)
                && let Some(run) = &h.run
            {
                in_run(v, run, Some(&h.holder), &mut all)?;
            }
        }
        Some(("pull", id)) => {
            if let Some(p) = crate::objects::pull(v, id)?
                && let Some(run) = &p.author.run
            {
                in_run(v, run, Some(&p.author.member), &mut all)?;
            }
        }
        _ => {}
    }
    Ok(all)
}
/// Who of them is meant by what this member writes in a conversation without naming anybody.
fn meant(v: &View, conversation: &str, by: &str) -> Result<Vec<AtWork>, Fault> {
    let Some(root) = conversation.strip_prefix("thread:") else {
        // Comments on a pull request are for whoever reviews it, and may be about one line of many.
        return if conversation.starts_with("pull:") { Ok(Vec::new()) } else { at_work(v, conversation) };
    };
    let mut all = Vec::new();
    // Below what an agent answers them, they go on talking to it.
    for a in v.by::<Answering>("asked", &(conversation,), None, usize::MAX)?.items {
        if a.asked_by == by {
            in_run(v, &a.run, Some(&a.agent), &mut all)?;
        }
    }
    // The same below what it wrote by itself. What people write below each other is between them.
    if let Some(m) = message_by_id(v, root)?
        && let Some(run) = &m.run
    {
        in_run(v, run, Some(&m.by), &mut all)?;
    }
    Ok(all)
}

pub fn posted(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let text = |name: &str| e.data[name].as_str().unwrap_or_default();
    let conversation = text("conversation");
    if e.data["automatic"] == true || !["ticket:", "run:", "thread:"].iter().any(|k| conversation.starts_with(k)) {
        return Ok(());
    }
    if !meant(tx, conversation, text("by"))?.is_empty() {
        // In a commit of its own, so that writing does not wait for it (QUAL-4).
        tx.at(WRITTEN, &e.scope, json!({ "message": text("message") }), tx.now())?;
    }
    Ok(())
}
pub fn hear(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["message"].as_str().unwrap_or_default();
    let Some(m) = message_by_id(tx, id)?.filter(|m| m.deleted_by.is_none() && m.run.is_none()) else {
        return Ok(());
    };
    // Whoever is named is meant.
    if !chat::text::references::<Product>(&m.text).mentions.is_empty() {
        return Ok(());
    }
    for a in meant(tx, &m.conversation, &m.by)? {
        tell(tx, &a, &m)?;
    }
    Ok(())
}
/// Whether an agent at work may read what is written in a place, and whoever writes there may steer it.
fn listens(v: &View, a: &AtWork, by: &Actor, place: &Scope) -> Result<bool, Fault> {
    let reads = v.level_for(&Actor::member(&a.session.agent, "system"), place)? >= Level::Read;
    Ok(reads && may_tell(v, by, &a.run, &a.session)?)
}
/// Tells an agent at work what this message says, if whoever wrote it may, and if the agent may read it.
/// Whether it hears it.
pub(super) fn tell(tx: &mut Tx, a: &AtWork, m: &Message) -> Result<bool, Fault> {
    if !listens(tx, a, &answers::writer(tx, m)?, &m.place)? {
        return Ok(false);
    }
    let said = format!("{}\n\nThis was written in {}.", answers::said(tx, m)?, m.conversation);
    if !own::tell_one(tx, a.session.clone(), m.author(), &said, m.origin.untrusted.is_some())? {
        return Ok(false);
    }
    tx.has_read(&a.run.id, &m.place)?;
    Ok(true)
}

/// Who reads what the actor writes here, for the line below the box.
pub fn who(v: &View, conversation: &str, place: &Scope) -> Result<Vec<Hears>, Fault> {
    let me = v.actor().member.clone();
    // What programs write reaches it only if it names it.
    let typed = v.actor().run.is_none() && v.actor().client.is_none() && v.actor().route == "web";
    let writer = Actor { caps: v.actor().caps.clone(), ..Actor::member(&me, "system") };
    let mut all = Vec::new();
    for a in meant(v, conversation, &me)? {
        let s = &a.session;
        if !v.may_know_run(&a.run.id)? {
            continue;
        }
        all.push(Hears {
            agent: s.agent.clone(),
            run: a.run.id.clone(),
            at_work: true,
            reads: typed && listens(v, &a, &writer, place)?,
            unread: s.told.iter().filter(|t| t.by.member == me).count() as u64,
            read_at: heard(v, s)?.filter(|h| h.by.member == me).map(|h| h.at),
        });
    }
    if all.is_empty() {
        for (agent, run) in done(v, conversation)? {
            if v.may_know_run(&run)? {
                all.push(Hears { agent, run, at_work: false, reads: false, unread: 0, read_at: None });
            }
        }
    }
    Ok(all)
}
/// The agents whose work here is over, for whoever may think that they still listen.
fn done(v: &View, conversation: &str) -> Result<BTreeSet<(String, String)>, Fault> {
    Ok(match conversation.split_once(':') {
        Some(("run", id)) => v
            .as_system("only which agents worked in it", |v| v.list::<Session>(&(id,), None, usize::MAX))?
            .items
            .into_iter()
            .map(|s| (s.agent, s.run))
            .collect(),
        Some(("ticket", id)) => {
            let last = given::of(v, id)?.filter(|g| g.ended.is_some());
            last.and_then(|g| g.run.map(|run| (g.agent, run))).into_iter().collect()
        }
        _ => BTreeSet::new(),
    })
}
