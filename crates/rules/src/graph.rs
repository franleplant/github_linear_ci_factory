//! What a ticket waits on (G4, G5, TKT-5, TKT-7).
//!
//! It is not enough to refuse cycles among the links themselves. A child also waits on whatever
//! blocks its parent, so this set of links has no cycle and still can never be finished:
//!
//! ```text
//! P is the parent of C,  X blocks P,  C blocks X
//! C waits on X (through P), and X waits on C.
//! ```
//!
//! So each ticket is split into two moments. `Start` is when nothing blocks it or its ancestors,
//! `Finish` is when it is done. The waits between moments are:
//!
//! ```text
//! Finish(t) -> Start(t)
//! Start(t)  -> Finish(b)   for each b that blocks t
//! Start(t)  -> Start(p)    for the parent p of t
//! Finish(p) -> Finish(c)   for each child c of p
//! Finish(t) -> Finish(d)   when t is a duplicate of d
//! ```
//!
//! Waiting on a pull request is waiting on every ticket it closes, so the caller reports those as
//! blockers. Finished tickets keep their waits here, because they can be reopened. Waits on dates,
//! runs and decisions are not links and are not part of this.
//!
//! A new link is refused exactly when it would make a cycle among moments.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Moment<T> {
    Start(T),
    Finish(T),
}

impl<T> Moment<T> {
    pub fn ticket(&self) -> &T {
        match self {
            Moment::Start(t) | Moment::Finish(t) => t,
        }
    }
}

/// The links around tickets, supplied by the caller so that only the tickets visited are loaded.
pub trait Links<T> {
    type Error;
    fn blockers(&mut self, ticket: &T) -> Result<Vec<T>, Self::Error>;
    fn parent(&mut self, ticket: &T) -> Result<Option<T>, Self::Error>;
    fn children(&mut self, ticket: &T) -> Result<Vec<T>, Self::Error>;
    fn duplicate_of(&mut self, ticket: &T) -> Result<Option<T>, Self::Error>;
    /// Done, cancelled, or a duplicate of a finished ticket.
    fn is_finished(&mut self, ticket: &T) -> Result<bool, Self::Error>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewLink<T> {
    Blocks { blocker: T, blocked: T },
    Parent { parent: T, child: T },
    Duplicate { duplicate: T, original: T },
}

fn waits<T: Ord + Clone, L: Links<T>>(m: &Moment<T>, links: &mut L) -> Result<Vec<Moment<T>>, L::Error> {
    let mut out = Vec::new();
    match m {
        Moment::Finish(t) => {
            out.push(Moment::Start(t.clone()));
            out.extend(links.children(t)?.into_iter().map(Moment::Finish));
            out.extend(links.duplicate_of(t)?.map(Moment::Finish));
        }
        Moment::Start(t) => {
            out.extend(links.blockers(t)?.into_iter().map(Moment::Finish));
            out.extend(links.parent(t)?.map(Moment::Start));
        }
    }
    Ok(out)
}

/// The tickets on the way from one moment to another, if there is a way.
fn path<T: Ord + Clone, L: Links<T>>(
    from: Moment<T>,
    to: &Moment<T>,
    links: &mut L,
) -> Result<Option<Vec<T>>, L::Error> {
    let mut came_from: BTreeMap<Moment<T>, Option<Moment<T>>> = BTreeMap::new();
    came_from.insert(from.clone(), None);
    let mut todo = vec![from];
    while let Some(m) = todo.pop() {
        if m == *to {
            let mut tickets = vec![m.ticket().clone()];
            let mut at = &m;
            while let Some(Some(previous)) = came_from.get(at) {
                if tickets.last() != Some(previous.ticket()) {
                    tickets.push(previous.ticket().clone());
                }
                at = previous;
            }
            tickets.reverse();
            return Ok(Some(tickets));
        }
        for next in waits(&m, links)? {
            if !came_from.contains_key(&next) {
                came_from.insert(next.clone(), Some(m.clone()));
                todo.push(next);
            }
        }
    }
    Ok(None)
}

/// The cycle a new link would create, as the tickets along it, or `None` if it is safe to add.
pub fn cycle<T: Ord + Clone, L: Links<T>>(link: &NewLink<T>, links: &mut L) -> Result<Option<Vec<T>>, L::Error> {
    use Moment::{Finish, Start};
    match link {
        NewLink::Blocks { blocker, blocked } => path(Finish(blocker.clone()), &Start(blocked.clone()), links),
        NewLink::Duplicate { duplicate, original } => path(Finish(original.clone()), &Finish(duplicate.clone()), links),
        NewLink::Parent { parent, child } => {
            // Two waits are added at once: Start(child) -> Start(parent) and
            // Finish(parent) -> Finish(child). A cycle uses one of them, or both.
            if let Some(p) = path(Start(parent.clone()), &Start(child.clone()), links)? {
                return Ok(Some(p));
            }
            if let Some(p) = path(Finish(child.clone()), &Finish(parent.clone()), links)? {
                return Ok(Some(p));
            }
            let up = path(Start(parent.clone()), &Finish(parent.clone()), links)?;
            let down = path(Finish(child.clone()), &Start(child.clone()), links)?;
            Ok(match (up, down) {
                (Some(mut up), Some(down)) => {
                    up.extend(down);
                    up.dedup();
                    Some(up)
                }
                _ => None,
            })
        }
    }
}

/// Every unfinished ticket that `ticket` waits on directly: its own blockers, the blockers of its
/// ancestors, its children, and what it duplicates. The ticket can be started exactly when this is empty.
pub fn waiting_on<T: Ord + Clone, L: Links<T>>(ticket: &T, links: &mut L) -> Result<BTreeSet<T>, L::Error> {
    let mut found = BTreeSet::new();
    let mut own = links.children(ticket)?;
    own.extend(links.duplicate_of(ticket)?);
    for t in own {
        if !links.is_finished(&t)? {
            found.insert(t);
        }
    }
    let mut seen = BTreeSet::new();
    let mut at = Some(ticket.clone());
    while let Some(t) = at {
        if !seen.insert(t.clone()) {
            break;
        }
        for blocker in links.blockers(&t)? {
            if !links.is_finished(&blocker)? {
                found.insert(blocker);
            }
        }
        at = links.parent(&t)?;
    }
    Ok(found)
}
