//! What one agent made and changed, and taking it back. See `fleet::take_back`.

use ::fleet::take_back::{How, MOST, Thing, Things, TookBack, Undoing};
use ::pulls::Pull;
use ::pulls::revert::{self, Back};
use kernel::*;
use std::collections::{BTreeMap, BTreeSet};
use tickets::documents::{self, Doc};
use tickets::memory::{self, Fact};
use tickets::model::{Category, Ticket};
use tickets::{versions, work};

/// How much of what it did is looked through.
const LOOK: usize = 2000;
const STEP: usize = 200;
const NOT_YOURS: &str = "You may not change this. Ask someone who may write there.";

pub fn undoing() -> Undoing {
    Undoing { made, undo }
}

/// What the log says that it did, by the kind of event.
#[derive(Default)]
struct Did {
    /// Objects by what happened to them, with when it last did.
    seen: BTreeMap<&'static str, BTreeMap<String, u64>>,
    messages: u64,
    more: bool,
}
const KINDS: [&str; 6] =
    ["ticket.created", "ticket.closed", "ticket.changed", "document.created", "document.changed", "memory.saved"];
impl Did {
    fn since(v: &View, agent: &str, since: u64) -> Result<Self, Fault> {
        let mut did = Did::default();
        let mut next = Some(v.position()? + 1);
        for _ in 0..LOOK / STEP {
            let Some(before) = next else { return Ok(did) };
            let (seen, earlier) = v.done_by(agent, before, STEP)?;
            for h in seen {
                if h.at < since {
                    return Ok(did);
                }
                did.messages += u64::from(h.event.kind == "message.posted");
                if let Some(kind) = KINDS.into_iter().find(|k| h.event.kind == *k) {
                    let id = h.event.subject.split_once(':').map_or("", |(_, id)| id).to_owned();
                    did.seen.entry(kind).or_default().entry(id).or_insert(h.at);
                }
            }
            next = earlier;
        }
        did.more = next.is_some();
        Ok(did)
    }
    fn of(&self, kind: &str) -> impl Iterator<Item = (&String, u64)> {
        self.seen.get(kind).into_iter().flatten().map(|(id, at)| (id, *at))
    }
    fn has(&self, kind: &str, id: &str) -> bool {
        self.seen.get(kind).is_some_and(|all| all.contains_key(id))
    }
}

fn thing(about: String, title: String, how: How, at: u64) -> Thing {
    Thing { about, title, how, at, cannot: None, built_on: vec![], with: None, taken_by: None, held_by: None }
}

fn made(v: &View, agent: &Member, since: u64) -> Result<Things, Fault> {
    let did = Did::since(v, &agent.id, since)?;
    let mut things = pulls(v, &agent.id, since)?;
    things.extend(tickets(v, &did)?);
    things.extend(papers(v, &did, &agent.id, since)?);
    things.sort_by(|a, b| (b.at, &a.about).cmp(&(a.at, &b.about)));
    Ok(Things { things, messages: did.messages, more: did.more })
}

/// Its merged changes, the last one first.
fn merged(v: &View, agent: &str, since: u64) -> Result<Vec<Pull>, Fault> {
    let all = v.by::<Pull>("author", &(agent, true), None, LOOK)?.items;
    let mut all: Vec<_> = all.into_iter().filter(|p| p.landed.as_ref().is_some_and(|l| l.at >= since)).collect();
    all.sort_by_key(|p| std::cmp::Reverse((p.landed.as_ref().map(|l| l.at), p.id)));
    all.truncate(MOST);
    Ok(all)
}
fn pulls(v: &View, agent: &str, since: u64) -> Result<Vec<Thing>, Fault> {
    let mut out = Vec::new();
    let mut left = Vec::new();
    for p in merged(v, agent, since)? {
        let at = p.landed.as_ref().map_or(0, |l| l.at);
        let backs = crate::causes::reverts(v, p.id)?;
        if backs.iter().any(|r| r.landed.is_some()) {
            continue;
        }
        let Some(open) = backs.iter().find(|r| !r.state.is_finished()) else {
            left.push(p);
            continue;
        };
        out.push(Thing { taken_by: Some(open.subject()), ..thing(p.subject(), p.title, How::Revert, at) });
    }
    for (p, back) in left.iter().zip(revert::several(v, &left)?) {
        let at = p.landed.as_ref().map_or(0, |l| l.at);
        let mut t = thing(p.subject(), p.title.clone(), How::Revert, at);
        match back {
            Back::Gone => continue,
            Back::Alone => {}
            Back::After(q) => t.with = Some(format!("pull:{q}")),
            Back::BuiltOn(later) => {
                t.cannot =
                    Some("Later changes are on the same lines, so it has to be undone by hand or by an agent.".into());
                t.built_on = later.iter().map(Pull::subject).collect();
            }
        }
        if v.level(&p.scope())? < Level::Write {
            t.cannot = Some(NOT_YOURS.into());
        }
        out.push(t);
    }
    for p in v.by::<Pull>("author", &(agent, false), None, LOOK)?.items {
        if p.created_at < since {
            continue;
        }
        let mut t = thing(p.subject(), p.title.clone(), How::Close, p.created_at);
        t.cannot = (v.level(&p.scope())? < Level::Write).then(|| NOT_YOURS.into());
        out.push(t);
    }
    Ok(out)
}
fn tickets(v: &View, did: &Did) -> Result<Vec<Thing>, Fault> {
    let mut out = Vec::new();
    let mut add = |t: Ticket, how: How, at: u64| -> Result<(), Fault> {
        let level = v.level(&t.scope())?;
        let held = t.hold.is_some() && !t.category.is_closed();
        let mut x = thing(t.subject(), t.title.clone(), how, at);
        x.held_by = t.hold.as_ref().filter(|_| held).map(|h| h.holder.clone());
        x.cannot = if level < Level::Write || (held && how == How::Cancel && level < Level::Manage) {
            Some(NOT_YOURS.into())
        } else {
            (how == How::Look)
                .then(|| "What a ticket said before is not kept. Read it, and write what should stand there.".into())
        };
        out.push(x);
        Ok(())
    };
    for (id, at) in did.of("ticket.created") {
        if let Some(t) = v.get::<Ticket>(id)?.filter(|t| !t.category.is_closed()) {
            add(t, How::Cancel, at)?;
        }
    }
    for (id, at) in did.of("ticket.closed").filter(|(id, _)| !did.has("ticket.created", id)) {
        // Unless someone opened it since, and closed it again.
        if let Some(t) = v.get::<Ticket>(id)?.filter(|t| t.category.is_closed() && t.closed_at == Some(at)) {
            add(t, How::Reopen, at)?;
        }
    }
    for (id, at) in did.of("ticket.changed") {
        if did.has("ticket.created", id) || did.has("ticket.closed", id) {
            continue;
        }
        if let Some(t) = v.get::<Ticket>(id)?.filter(|t| t.category != Category::Cancelled) {
            add(t, How::Look, at)?;
        }
    }
    Ok(out)
}
/// Documents and facts.
fn papers(v: &View, did: &Did, agent: &str, since: u64) -> Result<Vec<Thing>, Fault> {
    let mut out = Vec::new();
    let mut add = |place: &Scope, mut t: Thing| -> Result<(), Fault> {
        if v.level(place)? < Level::Write {
            t.cannot = Some(NOT_YOURS.into());
        }
        out.push(t);
        Ok(())
    };
    for (id, at) in did.of("document.created") {
        if let Some(d) = v.get::<Doc>(id)?.filter(|d| d.archived_at.is_none()) {
            add(&d.place, thing(d.subject(), d.title.clone(), How::PutAway, at))?;
        }
    }
    for (id, at) in did.of("document.changed").filter(|(id, _)| !did.has("document.created", id)) {
        let Some(d) = v.get::<Doc>(id)?.filter(|d| d.archived_at.is_none()) else { continue };
        let Some(wrote) = versions::wrote(v, &d, agent, since)? else { continue };
        let mut t = thing(d.subject(), d.title.clone(), How::GoBack, at);
        if wrote.before.is_none() {
            t.cannot = Some("Others wrote in it since. Open it, and put back what is wrong.".into());
        }
        add(&d.place, t)?;
    }
    for (id, at) in did.of("memory.saved") {
        if let Some(f) = v.get::<Fact>(id)?.filter(|f| f.retired.is_none()) {
            add(&f.place, thing(f.subject(), f.text.clone(), How::Retire, at))?;
        }
    }
    Ok(out)
}

fn undo(tx: &mut Tx, agent: &Member, things: &[Thing], reason: &str, since: u64) -> Result<TookBack, Fault> {
    let chosen: BTreeSet<&str> = things.iter().map(|t| t.about.as_str()).collect();
    let mut changes = merged(tx, &agent.id, since)?;
    changes.retain(|p| chosen.contains(p.subject().as_str()));
    let new = revert::take_back(tx, &changes, reason)?;
    for t in things {
        let id = t.about.split_once(':').map_or("", |(_, id)| id).to_owned();
        let reason = reason.to_owned();
        match t.how {
            How::Revert | How::Look => {}
            How::Close => {
                let pull = id.parse().map_err(|_| Fault::not_found("such pull request"))?;
                ::pulls::ops::Close::run(tx, ::pulls::ops::Which { pull })?;
            }
            How::Cancel => drop(work::cancel(tx, work::CancelIn { ticket: id, reason, epoch: None })?),
            How::Reopen => {
                drop(work::reopen(tx, work::ReopenIn { ticket: id, why: Some(reason), same_agent: false })?);
            }
            How::GoBack => {
                let d = tx.get::<Doc>(&id)?.ok_or_else(|| Fault::not_found("such document"))?;
                if let Some(version) = versions::wrote(tx, &d, &agent.id, since)?.and_then(|w| w.before) {
                    versions::Restore::run(tx, versions::RestoreIn { document: id, version })?;
                }
            }
            How::PutAway => {
                documents::Archive::run(tx, documents::ArchiveIn { document: id, archived: true })?;
            }
            How::Retire => drop(memory::Retire::run(tx, memory::RetireIn { fact: id, reason })?),
        }
    }
    Ok(TookBack { done: (things.len() - changes.len()) as u64, pulls: new.iter().map(Pull::subject).collect() })
}
