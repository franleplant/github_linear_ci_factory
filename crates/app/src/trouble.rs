//! Where agents can get in each other's way (FAC-37). See `trouble::Watch`.

use crate::exchanges::{is_agent, line_text, said, source_text};
use crate::find;
use crate::objects::Product;
use ::chat::channels::{OpenDirect, OpenDirectIn};
use ::chat::messages::{Post, PostIn};
use ::chat::model::{Channel, Message};
use ::chat::spot;
use ::chat::text::references;
use ::exchanges::{Kind, Line, Talk};
use ::pulls::Pull;
use ::pulls::ops::{Close, Which};
use ::trouble::{Act, Did, KeptRule, Named, Piece, Trouble, TroubleKind, Watch};
use agents::ops::Agent;
use agents::work::Session;
use code::packs::Reader;
use evidence::change;
use kernel::tx::Happened;
use kernel::*;
use rulebook::{Kinds, Rule};
use serde_json::json;
use std::collections::BTreeSet;
use tickets::before::LeftIt;
use tickets::memory::{Fact, Retire, RetireIn};
use tickets::model::{Note, Pull as Closing, Ticket};
use workflows::model::{Money, Run, RunState};

/// The most pieces of one change, and changes for one ticket, that are looked at.
const MOST: usize = 200;

pub fn watch() -> Watch {
    Watch {
        wants,
        sees,
        text,
        named,
        open,
        in_hand,
        led,
        rules,
        cost,
        undone: crate::freedom::undone,
        close,
        tell,
        facts,
        retire,
    }
}

fn wants(_: &View, e: &Event) -> Result<bool, Fault> {
    Ok(matches!(
        e.kind.as_str(),
        "pull.created"
            | "pull.updated"
            | "pull.merged"
            | "run.finished"
            | "ticket.noted"
            | "ticket.released"
            | "ticket.hold_expired"
            | "memory.saved"
            | "message.posted"
    ))
}
fn sees(v: &View, h: &Happened) -> Result<Vec<Did>, Fault> {
    let e = &h.event;
    let pull = || v.get::<Pull>(&e.data["pull"].as_u64().unwrap_or_default());
    match e.kind.as_str() {
        "pull.merged" => {
            let Some(p) = pull()? else { return Ok(vec![]) };
            let act = merged(v, &p)?;
            Ok(did(v, &p, act)?.into_iter().collect())
        }
        "pull.created" | "pull.updated" => {
            let Some(p) = pull()?.filter(|p| !p.state.is_finished()) else { return Ok(vec![]) };
            let act = Act::Does { tickets: others(v, &p)? };
            Ok(did(v, &p, act)?.into_iter().collect())
        }
        "ticket.released" | "ticket.hold_expired" => Ok(left(v, h)?.into_iter().collect()),
        "run.finished" => ran(v, e.data["run"].as_str().unwrap_or_default()),
        _ => {
            let lines = said(v, h)?;
            if lines.is_empty() && e.kind == "message.posted" {
                return Ok(posted(v, e.data["message"].as_str().unwrap_or_default())?.into_iter().collect());
            }
            lines.into_iter().map(|l| wrote(v, l)).collect()
        }
    }
}

/// What a pull request did, if an agent opened it, or worked on it if a person did.
fn did(v: &View, p: &Pull, act: Act) -> Result<Option<Did>, Fault> {
    let everyone =
        [(&p.author.member, &p.author.run)].into_iter().chain(p.contributors.iter().map(|c| (&c.member, &c.run)));
    for (who, run) in everyone {
        if is_agent(v, who)? {
            let (agent, run) = (who.clone(), run.clone());
            return Ok(Some(Did { agent, run, on: p.subject(), place: p.scope(), act }));
        }
    }
    Ok(None)
}
fn merged(v: &View, p: &Pull) -> Result<Act, Fault> {
    let into = format!("{}/{}", p.repo, p.into);
    let Some(l) = &p.landed else { return Ok(Act::Merged { into, pieces: vec![] }) };
    let files = change::files(&Reader::open(v, &p.repo)?, Some(l.before), l.commit).map_err(code::packs::fault)?;
    let mut pieces = Vec::new();
    for f in files.iter().filter(|f| f.read && !f.generated) {
        let (before, after) = (lines(f.before.as_deref()), lines(f.after.as_deref()));
        for h in &f.hunks {
            let a = before[h.before.start as usize..h.before.end as usize].concat();
            let b = after[h.after.start as usize..h.after.end as usize].concat();
            // Empty lines that come and go are nothing to look at.
            if a.trim() != b.trim() && pieces.len() < MOST {
                let hash = |t: &str| kernel::log::sha256_hex(t.as_bytes());
                pieces.push(Piece { path: f.path.clone(), before: hash(&a), after: hash(&b) });
            }
        }
    }
    Ok(Act::Merged { into, pieces })
}
fn lines(text: Option<&str>) -> Vec<&str> {
    text.unwrap_or_default().split_inclusive('\n').collect()
}
/// The tickets of a change, each with the open changes of other agents for it. Changes that build on
/// each other share the work.
fn others(v: &View, p: &Pull) -> Result<Vec<(String, Vec<Did>)>, Fault> {
    let mut all = Vec::new();
    for t in &p.closes {
        let mut same = Vec::new();
        for c in v.by::<Closing>("closes", &(t,), None, MOST)?.items {
            let Some(other) = c.id.parse().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else { continue };
            let is_stacked = other.after.contains(&p.id) || p.after.contains(&other.id);
            if other.id == p.id || other.state.is_finished() || is_stacked || other.author.member == p.author.member {
                continue;
            }
            same.extend(did(v, &other, Act::None)?);
        }
        all.push((format!("ticket:{t}"), same));
    }
    Ok(all)
}
fn ran(v: &View, run: &str) -> Result<Vec<Did>, Fault> {
    let Some(r) = v.get::<Run>(&run.to_owned())?.filter(|r| r.has_agent && !r.rehearsal) else { return Ok(vec![]) };
    let failed = match r.state {
        RunState::Failed => true,
        RunState::Succeeded => false,
        // Whoever stopped it knows why.
        _ => return Ok(vec![]),
    };
    let Some(s) = v.list::<Session>(&(run,), None, 1)?.items.pop() else { return Ok(vec![]) };
    let about = if r.about.is_empty() { format!("workflow:{}", r.workflow) } else { r.about };
    let (agent, on) = (s.agent, format!("run:{run}"));
    Ok(vec![Did { agent, run: Some(r.id), on, place: r.place, act: Act::Ran { about, failed } }])
}
/// That an agent had a ticket and left it unfinished, by itself. A ticket that has to wait for something is
/// rightly put down, and whoever takes one away from an agent knows why.
fn left(v: &View, h: &Happened) -> Result<Option<Did>, Fault> {
    let of = |name: &str| h.event.data[name].as_str().unwrap_or_default().to_owned();
    let (id, agent) = (of("ticket"), of("holder"));
    let by = &h.actor.member;
    let is_by_a_person = *by != agent && v.get::<Member>(by)?.is_some_and(|m| !m.is_agent());
    if is_by_a_person || !is_agent(v, &agent)? {
        return Ok(None);
    }
    let Some(t) = v.get::<Ticket>(&id)?.filter(|t| !t.category.is_closed() && !t.waiting) else { return Ok(None) };
    let subject = t.subject();
    let runs = agents::flags::runs_on(v, &subject, [])?;
    let sessions = v.by::<Session>("agent", &(&agent,), None, MOST)?.items;
    // One that gave up at once did nothing to it.
    let mut run = None;
    for s in sessions {
        if runs.contains(&s.run) || v.get::<Run>(&s.run)?.is_some_and(|r| r.about == subject) {
            run = Some(s.run);
            break;
        }
    }
    // Where it says how it left the work: in its latest note there, or at the end of its run.
    // The next one may have written there since, and this one in an earlier run.
    let notes = v.list::<Note>(&(&id,), None, MOST)?.items;
    let in_it = |n: &Note| n.author.run.is_none() || n.author.run == run;
    let own = |n: &Note| n.author.member == agent && n.seq <= h.seq && in_it(n);
    let note = notes.into_iter().find(own).map(|n| format!("note:{id}/{}", n.seq));
    let on = note.or_else(|| run.as_ref().map(|r| format!("reported:{r}"))).unwrap_or_else(|| subject.clone());
    Ok(Some(Did { agent, run, on, place: t.scope(), act: Act::Left { ticket: subject } }))
}
/// The agents that left a ticket unfinished one after the other, each once and the latest last, if they are several
/// and no person has said anything on it or changed what it asks for since. Each with what it said since then.
pub fn left_by(v: &View, ticket: &str) -> Result<Vec<LeftIt>, Fault> {
    let subject = format!("ticket:{ticket}");
    let mut all = ::trouble::left_by(v, &subject)?;
    if all.iter().all(|s| s.agent == all[0].agent) {
        return Ok(vec![]);
    }
    let said = v.list::<Message>(&(&subject,), None, usize::MAX)?.items;
    let said = said.into_iter().filter(|m| !m.automatic && !m.workflow).map(|m| m.at).max();
    let since = said.max(::tickets::wording::changed_by_a_person(v, ticket)?).unwrap_or_default();
    all.retain(|s| s.at > since);
    let mut last: Vec<::trouble::Sign> = Vec::new();
    for s in all {
        last.retain(|l| l.agent != s.agent);
        last.push(s);
    }
    if last.len() < 2 {
        return Ok(vec![]);
    }
    let of = |s: ::trouble::Sign| {
        let run = match s.run {
            Some(run) if v.may_know_run(&run)? => Some(run),
            _ => None,
        };
        Ok(LeftIt { why: said_when_leaving(v, &s.on, since)?, agent: s.agent, at: s.at, run })
    };
    last.into_iter().map(of).collect()
}
/// What stands in the note or at the end of the run. A note from before a person spoke is about what was then.
pub(crate) fn said_when_leaving(v: &View, on: &str, since: u64) -> Result<Option<String>, Fault> {
    let said = match on.strip_prefix("note:").and_then(|n| n.rsplit_once('/')) {
        Some((ticket, seq)) => {
            let key = seq.parse::<u64>().ok().map(|n| (ticket.to_owned(), u64::MAX - n));
            let note = key.map(|k| v.get::<Note>(&k)).transpose()?.flatten();
            note.filter(|n| n.at > since).and_then(crate::home::why_in)
        }
        None => text(v, on)?,
    };
    Ok(said.filter(|s| !s.trim().is_empty()).map(|s| crate::home::in_a_line(&s)))
}
fn wrote(v: &View, l: Line) -> Result<Did, Fault> {
    let (mut to, mut lines) = (None, Vec::new());
    if l.kind == Kind::Direct {
        let id = l.talk.trim_start_matches("channel:").to_owned();
        let mut agents = Vec::new();
        for m in v.get::<Channel>(&id)?.map(|c| c.between).unwrap_or_default() {
            if m != l.by.member && is_agent(v, &m)? {
                agents.push(m);
            }
        }
        to = agents.pop().filter(|_| agents.is_empty());
        lines = v
            .list::<Line>(&(&l.talk,), None, usize::MAX)?
            .items
            .into_iter()
            .map(|x| (x.at, x.source, x.by.member))
            .collect();
        // Whether the follower that keeps them has kept this one already is not known.
        if !lines.iter().any(|(_, s, _)| *s == l.source) {
            lines.push((l.at, l.source.clone(), l.by.member.clone()));
        }
    }
    let text = line_text(v, &l)?.unwrap_or_default();
    let lines = lines.into_iter().map(|(at, _, by)| (at, by)).collect();
    let act = Act::Said { talk: l.talk, text, to, lines };
    Ok(Did { agent: l.by.member, run: l.by.run, on: l.source, place: l.place, act })
}
/// A message that is not between agents alone: of an agent in a channel, or of a person anywhere.
fn posted(v: &View, id: &str) -> Result<Option<Did>, Fault> {
    let Some(m) = spot::message_by_id(v, id)?.filter(|m| m.repeats.is_none() && m.deleted_by.is_none()) else {
        return Ok(None);
    };
    let (on, by) = (m.subject(), m.author());
    let act = if is_agent(v, &m.by)? {
        let talk = match m.conversation.strip_prefix("thread:") {
            Some(root) => match spot::message_by_id(v, root)? {
                Some(root) => root.conversation,
                None => return Ok(None),
            },
            None => m.conversation,
        };
        Act::Wrote { talk, text: m.text }
    } else if m.automatic {
        // A program or a workflow wrote it in their name.
        return Ok(None);
    } else {
        Act::Directs { by: by.clone(), text: m.text }
    };
    Ok(Some(Did { agent: by.member, run: by.run, on, place: m.place, act }))
}
fn rules(v: &View) -> Result<Vec<String>, Fault> {
    let mut all = Vec::new();
    let kinds = v.service::<Kinds>()?;
    for r in v.list::<Rule>(&(), None, usize::MAX)?.items.iter().filter(|r| r.in_force().is_some()) {
        if let Some(kind) = kinds.0.iter().find(|k| r.id.split(':').next() == Some(k.name)) {
            let reads = (kind.now)(v, r)?;
            all.extend(reads.says.iter().map(|s| format!("{}. {s}", reads.title)));
        }
    }
    Ok(all)
}

fn text(v: &View, source: &str) -> Result<Option<String>, Fault> {
    let known = v.as_system("where it is. The text is read as whoever asks", |v| {
        Ok(v.by::<Line>("source", &(source,), None, 1)?.items.pop())
    })?;
    match known {
        Some(l) if v.level(&l.place)? >= Level::Read => line_text(v, &l),
        None => match source.strip_prefix("message:").map(|id| spot::message_by_id(v, id)).transpose()?.flatten() {
            Some(m) if v.level(&m.place)? >= Level::Read && m.deleted_by.is_none() && spot::is_kept(v, &m)? => {
                Ok(Some(m.text))
            }
            // Read as whoever asks, wherever it is.
            _ => source_text(v, source),
        },
        _ => Ok(None),
    }
}
fn named(v: &View, sentence: &str) -> Result<Named, Fault> {
    let refs = references::<Product>(sentence);
    let mut found = Named::default();
    for name in &refs.mentions {
        let all = match name.strip_prefix("member:") {
            Some(id) => v.get::<Member>(&id.to_owned())?.into_iter().collect(),
            None => v.by::<Member>("handle", &(name,), None, 2)?.items,
        };
        if let [m] = all.as_slice()
            && m.is_agent()
        {
            found.agents.push(m.id.clone());
        }
    }
    for o in refs.objects {
        if !open(v, &o)? {
            found.gone.push(o);
        }
    }
    Ok(found)
}
fn open(v: &View, object: &str) -> Result<bool, Fault> {
    Ok((find::sources().thing)(v, object)?.is_some_and(|t| t.is_open() != Some(false)))
}
/// Whether a person has this ticket now.
fn in_hand(v: &View, object: &str) -> Result<bool, Fault> {
    let id = object.trim_start_matches("ticket:").to_owned();
    let who = v.get::<Ticket>(&id)?.and_then(|t| t.assignee);
    Ok(who.map(|m| v.get::<Member>(&m)).transpose()?.flatten().is_some_and(|m| !m.is_agent()))
}
fn led(v: &View, talk: &str) -> Result<bool, Fault> {
    Ok(v.get::<Talk>(&talk.to_owned())?.is_some_and(|t| t.led.is_some()))
}
fn cost(v: &View, agents: &BTreeSet<String>, since: u64) -> Result<Option<u64>, Fault> {
    let mut runs = BTreeSet::new();
    for a in agents {
        if v.get::<Agent>(a)?.is_none() {
            return Ok(None);
        }
        for s in v.by::<Session>("agent", &(a,), None, MOST)?.items {
            // One that began earlier and was still at work counts.
            let r = v.get::<Run>(&s.run)?;
            if r.is_none_or(|r| r.ended_at.is_some_and(|at| at < since)) {
                break;
            }
            runs.insert(s.run);
        }
    }
    let mut sum = 0;
    for r in runs {
        sum += v.get::<Money>(&format!("run:{r}"))?.map_or(0, |m| m.spent);
    }
    Ok(Some(sum))
}
fn facts(v: &View) -> Result<Vec<KeptRule>, Fault> {
    const LOOK: usize = 2000;
    let mut all = Vec::new();
    for f in v.list::<Fact>(&(), None, LOOK)?.items {
        if f.retired.is_some() || f.word.is_some() || !is_agent(v, &f.by.member)? || !f.readable(v)? {
            continue;
        }
        let can_retire = v.level(&f.place)? >= Level::Write;
        all.push(KeptRule { fact: f.id, place: f.place, text: f.text, by: f.by, at: f.confirmed_at, can_retire });
    }
    Ok(all)
}
fn retire(tx: &mut Tx, fact: &str, why: &str) -> Result<(), Fault> {
    <Retire as Command>::run(tx, RetireIn { fact: fact.into(), reason: why.chars().take(500).collect() }).map(drop)
}
fn close(tx: &mut Tx, pull: &str) -> Result<(), Fault> {
    let pull = pull.trim_start_matches("pull:").parse().map_err(|_| Fault::not_found("such pull request"))?;
    <Close as Command>::run(tx, Which { pull }).map(drop)
}
/// What people settled or changed for an agent and it has yet to hear, at the start of its task.
pub fn settled(tx: &mut Tx, agent: &str) -> Result<Vec<String>, Fault> {
    let all = ::trouble::untold(tx, agent)?;
    for x in &all {
        ::trouble::note_heard(tx, agent, &x.trouble)?;
    }
    let changed = tickets::direction::untold(tx, agent)?;
    for x in &changed {
        tickets::direction::note_heard(tx, agent, &x.direction)?;
    }
    let settled = all.into_iter().map(|x| format!("{} {}", x.about, x.say));
    Ok(settled.chain(changed.into_iter().map(|x| x.say)).collect())
}
fn tell(tx: &mut Tx, t: &Trouble, say: &str) -> Result<(), Fault> {
    let conversation = if t.kind == TroubleKind::PassedOn {
        // On the ticket, for whoever takes it next.
        t.about.clone()
    } else {
        let members = t.agents.iter().cloned().collect();
        format!("channel:{}", <OpenDirect as Command>::run(tx, OpenDirectIn { members })?.id)
    };
    let post = json!({ "conversation": conversation, "text": say });
    let post: PostIn = serde_json::from_value(post).map_err(|e| Fault::invalid(e.to_string()))?;
    <Post<Product> as Command>::run(tx, post).map(drop)
}
