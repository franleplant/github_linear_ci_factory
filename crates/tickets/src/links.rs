//! What tickets wait on, and what follows when that changes (G4, G5, TKT-5 to TKT-7, TKT-10).

use crate::life;
use crate::model::*;
use kernel::*;
use rules::graph::{self, Change, Closed, Item, Links};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeSet, VecDeque};

const ALL: usize = usize::MAX;

/// The links as stored. Use inside `as_system` when deciding readiness: a ticket waits on work
/// the reader cannot see too, and what is shown to them is filtered afterwards.
pub struct Stored<'a, 'b>(pub &'a View<'b>);
impl Links<String> for Stored<'_, '_> {
    type Error = Fault;
    fn blockers(&mut self, t: &String) -> Result<Vec<String>, Fault> {
        Ok(self.0.list::<Block>(&(t,), None, ALL)?.items.into_iter().map(|b| b.blocker).collect())
    }
    fn parent(&mut self, t: &String) -> Result<Option<String>, Fault> {
        Ok(self.0.get::<Ticket>(t)?.and_then(|t| t.parent))
    }
    fn children(&mut self, t: &String) -> Result<Vec<String>, Fault> {
        Ok(self.0.by::<Ticket>("parent", &(t,), None, ALL)?.items.into_iter().map(|t| t.id).collect())
    }
    fn duplicate_of(&mut self, t: &String) -> Result<Option<String>, Fault> {
        Ok(self.0.get::<Ticket>(t)?.and_then(|t| t.duplicate_of))
    }
    fn closed(&mut self, t: &String) -> Result<Closed, Fault> {
        Ok(match self.0.get::<Ticket>(t)?.map(|t| t.category) {
            // Something that is gone holds nothing up.
            None | Some(Category::Done | Category::Cancelled) => Closed::Yes,
            Some(Category::Duplicate) => Closed::AsDuplicate,
            Some(_) => Closed::No,
        })
    }
    fn awaits(&mut self, t: &String) -> Result<Vec<String>, Fault> {
        let all = self.0.list::<Await>(&(t, OutsideKind::PullRequest.name()), None, ALL)?.items;
        Ok(all.into_iter().map(|a| a.id).collect())
    }
    fn closers(&mut self, t: &String) -> Result<Vec<String>, Fault> {
        Ok(closers(self.0, t)?.into_iter().map(|p| p.id).collect())
    }
    fn closes(&mut self, p: &String) -> Result<Vec<String>, Fault> {
        Ok(self.0.get::<Pull>(p)?.filter(|p| p.counts).map(|p| p.closes).unwrap_or_default())
    }
    fn after(&mut self, p: &String) -> Result<Vec<String>, Fault> {
        Ok(self.0.get::<Pull>(p)?.map(|p| p.after).unwrap_or_default())
    }
    fn is_merged(&mut self, p: &String) -> Result<bool, Fault> {
        Ok(self.0.get::<Pull>(p)?.is_some_and(|p| p.state == PullState::Merged))
    }
}

/// The pull requests that close a ticket and count.
pub fn closers(v: &View, t: &String) -> Result<Vec<Pull>, Fault> {
    Ok(v.by::<Pull>("closes", &(t,), None, ALL)?.items.into_iter().filter(|p| p.counts).collect())
}

/// One thing a ticket waits on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum On {
    Ticket(String),
    Outside(OutsideKind, String),
}

/// Everything unfinished that a ticket waits on directly, with the ticket each wait comes from: the
/// ticket itself or a parent. Call as the system.
pub fn waits(v: &View, id: &String) -> Result<BTreeSet<(On, String)>, Fault> {
    let mut found: BTreeSet<(On, String)> = graph::waiting_on(id, &mut Stored(v))?
        .into_iter()
        .map(|w| match w.on {
            Item::Ticket(t) => (On::Ticket(t), w.from),
            Item::Pull(p) => (On::Outside(OutsideKind::PullRequest, p), w.from),
        })
        .collect();
    for from in graph::lineage(id, &mut Stored(v))? {
        for a in v.list::<Await>(&(&from,), None, ALL)?.items {
            if a.on == OutsideKind::PullRequest {
                continue;
            }
            let over = v.get::<Outside>(&(a.on.name().into(), a.id.clone()))?.is_some_and(|o| o.finished);
            if !over {
                found.insert((On::Outside(a.on, a.id), from.clone()));
            }
        }
    }
    Ok(found)
}

/// The unfinished tickets that a ticket waits on, also those that the reader cannot see. Show no
/// more of those than how many there are.
pub fn unfinished(v: &View, id: &String) -> Result<Vec<String>, Fault> {
    let all = v.as_system("a ticket also waits on work the reader cannot see", |v| waits(v, id))?;
    let mut all: Vec<String> = all
        .into_iter()
        .filter_map(|(on, _)| match on {
            On::Ticket(t) => Some(t),
            On::Outside(..) => None,
        })
        .collect();
    all.dedup();
    Ok(all)
}

/// Refuses a change that would make a circle of waits, showing the part of it the actor can see.
pub fn check(tx: &mut Tx, change: &Change<String>) -> Result<(), Fault> {
    let circle = tx.as_system("a circle through places the actor cannot see is still a circle", |tx| {
        graph::cycle(change, &mut Stored(tx))
    })?;
    let Some(circle) = circle else { return Ok(()) };
    let mut seen = Vec::new();
    for item in circle {
        // Say that something is in the way without saying what, where it is private.
        seen.push(match item {
            Item::Ticket(t) => tx.get::<Ticket>(&t)?.map(|t| json!({ "ticket": t.id, "title": t.title })),
            Item::Pull(p) => tx.get::<Pull>(&p)?.map(|p| json!({ "pull_request": p.id, "title": p.title })),
        });
    }
    Err(Fault::conflict("This would make work wait on itself in a circle, so none of it could start. Remove one of the links in the circle first.")
        .with(json!({ "cycle": seen })))
}

/// A ticket and everything below it.
pub(crate) fn family(v: &View, id: &str) -> Result<Vec<String>, Fault> {
    let mut all = vec![id.to_owned()];
    let mut i = 0;
    while i < all.len() {
        let children = Stored(v).children(&all[i])?;
        all.extend(children);
        i += 1;
    }
    Ok(all)
}

/// Works out again whether these tickets, and those below them, wait on anything, and then what
/// follows from that, for as long as something does. Call after any change to links or dates.
pub fn refresh(tx: &mut Tx, ids: &[&str]) -> Result<(), Fault> {
    tx.as_system("what others wait on changed", |tx| {
        let mut all = BTreeSet::new();
        for id in ids {
            all.extend(family(tx, id)?);
        }
        let mut finished = VecDeque::new();
        for id in all {
            if look_again(tx, &id)? {
                finished.push_back(On::Ticket(id));
            }
        }
        spread(tx, finished)
    })
}
/// The same, after something finished or was opened again.
pub fn ripple(tx: &mut Tx, changed: On) -> Result<(), Fault> {
    tx.as_system("what others wait on changed", |tx| spread(tx, VecDeque::from([changed])))
}

fn spread(tx: &mut Tx, mut changed: VecDeque<On>) -> Result<(), Fault> {
    while let Some(on) = changed.pop_front() {
        let mut roots = Vec::new();
        let mut waiting = BTreeSet::new();
        match &on {
            On::Ticket(id) => {
                let blocked = tx.by::<Block>("blocker", &(id,), None, ALL)?.items;
                roots.extend(blocked.into_iter().map(|b| b.blocked));
                let Some(t) = tx.get::<Ticket>(id)? else { continue };
                if t.category == Category::Cancelled {
                    for other in &roots {
                        if let Some(o) = tx.get::<Ticket>(other)?.filter(|o| !o.category.is_closed()) {
                            let e = said::BlockerCancelled { ticket: o.id.clone(), other: id.clone() };
                            tx.emit(&o.scope(), &o.subject(), &e)?;
                        }
                    }
                }
                waiting.extend(t.parent);
                for d in tx.by::<Ticket>("duplicate", &(id,), None, ALL)?.items {
                    waiting.insert(d.id.clone());
                    // It finishes, or is unfinished again, together with this one (TKT-5).
                    if d.category == Category::Duplicate {
                        changed.push_back(On::Ticket(d.id));
                    }
                }
            }
            On::Outside(kind, id) => {
                roots.extend(tx.by::<Await>("on", &(kind.name(), id), None, ALL)?.items.into_iter().map(|a| a.ticket));
            }
        }
        for r in roots {
            waiting.extend(family(tx, &r)?);
        }
        for id in waiting {
            if look_again(tx, &id)? {
                changed.push_back(On::Ticket(id));
            }
        }
    }
    Ok(())
}

/// Brings `waiting` and `later` up to date. True if the ticket then completed by itself.
fn look_again(tx: &mut Tx, id: &String) -> Result<bool, Fault> {
    let Some(mut t) = tx.get::<Ticket>(id)? else { return Ok(false) };
    let waiting = !waits(tx, id)?.is_empty();
    let mut later = 0;
    for a in graph::lineage(id, &mut Stored(tx))? {
        later = later.max(tx.get::<Ticket>(&a)?.and_then(|a| a.put_off).unwrap_or(0));
    }
    if later <= tx.now() {
        later = 0;
    }
    if (waiting, later) == (t.waiting, t.later) {
        return Ok(false);
    }
    let (was_waiting, was_later) = (t.waiting, t.later);
    (t.waiting, t.later) = (waiting, later);
    tx.put(&t)?;
    if later > 0 && later != was_later {
        tx.at("tickets.date", &t.scope(), json!({ "ticket": t.id }), later)?;
    }
    let now = t.clone().at(tx.now());
    if waiting
        && !was_waiting
        && let Some(h) = &now.hold
    {
        let e = said::MustWait { ticket: t.id.clone(), holder: h.holder.clone() };
        tx.emit(&t.scope(), &t.subject(), &e)?;
    }
    if now.is_ready(tx.now()) {
        tx.emit(&t.scope(), &t.subject(), &said::Ready { ticket: t.id.clone() })?;
    }
    if was_waiting && !waiting { life::settle(tx, id, false) } else { Ok(false) }
}

/// Rings when a ticket was put off until now.
pub fn date_came(tx: &mut Tx, payload: &serde_json::Value) -> Result<(), Fault> {
    match payload["ticket"].as_str() {
        Some(id) => refresh(tx, &[id]),
        None => Ok(()),
    }
}

/// A wait, as shown to someone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Shown {
    /// `ticket`, `pull_request`, `run`, or `decision`.
    pub kind: String,
    pub id: String,
    pub title: String,
    /// The parent that the wait comes from, if it is not the ticket's own.
    pub through: Option<String>,
}
/// The waits the reader can see, and how many they cannot.
pub fn show(v: &View, of: &str, all: impl IntoIterator<Item = (On, String)>) -> Result<(Vec<Shown>, usize), Fault> {
    let (mut seen, mut hidden) = (Vec::new(), 0);
    for (on, from) in all {
        let found = match &on {
            On::Ticket(t) => v.get::<Ticket>(t)?.map(|t| ("ticket", t.id, t.title)),
            On::Outside(OutsideKind::PullRequest, p) => v.get::<Pull>(p)?.map(|p| ("pull_request", p.id, p.title)),
            On::Outside(k, id) => v.get::<Outside>(&(k.name().into(), id.clone()))?.map(|o| (k.name(), o.id, o.name)),
        };
        match found {
            Some((kind, id, title)) => {
                // The parent can be private too.
                let through = if from == of { None } else { v.get::<Ticket>(&from)?.map(|t| t.id) };
                seen.push(Shown { kind: kind.into(), id, title, through });
            }
            None => hidden += 1,
        }
    }
    Ok((seen, hidden))
}

/// The open tickets that wait on this one directly, with their parts, and its parent. Call as the system.
pub fn waits_on_it(v: &View, id: &str) -> Result<Vec<Ticket>, Fault> {
    let id = id.to_owned();
    let mut ids: BTreeSet<String> = v.get::<Ticket>(&id)?.and_then(|t| t.parent).into_iter().collect();
    for b in v.by::<Block>("blocker", &(&id,), None, ALL)?.items {
        ids.extend(family(v, &b.blocked)?);
    }
    let all = ids.iter().map(|id| v.get::<Ticket>(id)).collect::<Result<Vec<_>, _>>()?;
    Ok(all.into_iter().flatten().filter(|t| !t.category.is_closed()).collect())
}

/// What is at the bottom of everything a ticket waits on: work that itself waits on nothing.
pub fn roots(v: &View, id: &str) -> Result<BTreeSet<(On, String)>, Fault> {
    const FAR: usize = 2000;
    let mut found = BTreeSet::new();
    let mut seen = BTreeSet::from([id.to_owned()]);
    let mut todo = vec![id.to_owned()];
    while let Some(t) = todo.pop().filter(|_| seen.len() < FAR) {
        let below = waits(v, &t)?;
        if below.is_empty() && t != id {
            found.insert((On::Ticket(t), id.to_owned()));
            continue;
        }
        for (on, _) in below {
            match on {
                On::Ticket(u) => {
                    if seen.insert(u.clone()) {
                        todo.push(u);
                    }
                }
                outside => {
                    found.insert((outside, id.to_owned()));
                }
            }
        }
    }
    Ok(found)
}
