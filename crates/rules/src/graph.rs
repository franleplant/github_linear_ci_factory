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
//! Pull requests take part (TKT-7, MQ-8). A ticket waits to finish on every pull request that
//! closes it, and to start on those it or an ancestor was told to wait on. A pull request waits on
//! those it comes after, and on whatever the tickets it closes wait on, apart from those tickets
//! themselves. Reported by an outsider, a pull request counts only once someone accepted the link,
//! so the caller leaves the others out.
//!
//! Finished tickets keep their waits here, because they can be reopened. Waits on dates, runs and
//! decisions are not links and are not part of this.
//!
//! A change is refused exactly when it would make a cycle among moments. `spec/lean` proves that
//! without one, something can always be done next.

use std::collections::{BTreeMap, BTreeSet};

/// Something that finishes, and that others can wait on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Item<T> {
    Ticket(T),
    Pull(T),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Moment<T> {
    Start(T),
    Finish(T),
    Merge(T),
}
impl<T: Clone> Moment<T> {
    fn item(&self) -> Item<T> {
        match self {
            Moment::Start(t) | Moment::Finish(t) => Item::Ticket(t.clone()),
            Moment::Merge(p) => Item::Pull(p.clone()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    No,
    Yes,
    /// Finished when the ticket it duplicates is.
    AsDuplicate,
}

/// The links around tickets and pull requests, supplied by the caller so that only those visited
/// are loaded.
pub trait Links<T> {
    type Error;
    fn blockers(&mut self, ticket: &T) -> Result<Vec<T>, Self::Error>;
    fn parent(&mut self, ticket: &T) -> Result<Option<T>, Self::Error>;
    fn children(&mut self, ticket: &T) -> Result<Vec<T>, Self::Error>;
    fn duplicate_of(&mut self, ticket: &T) -> Result<Option<T>, Self::Error>;
    fn closed(&mut self, ticket: &T) -> Result<Closed, Self::Error>;
    /// Pull requests this ticket was told to wait on (TKT-6).
    fn awaits(&mut self, ticket: &T) -> Result<Vec<T>, Self::Error>;
    /// Pull requests that close this ticket.
    fn closers(&mut self, ticket: &T) -> Result<Vec<T>, Self::Error>;
    /// Tickets this pull request closes.
    fn closes(&mut self, pull: &T) -> Result<Vec<T>, Self::Error>;
    /// Pull requests this one comes after, including those below it in a stack.
    fn after(&mut self, pull: &T) -> Result<Vec<T>, Self::Error>;
    fn is_merged(&mut self, pull: &T) -> Result<bool, Self::Error>;
}

/// A change to the links.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change<T> {
    Blocks {
        blocker: T,
        blocked: T,
    },
    Parent {
        parent: T,
        child: T,
    },
    Duplicate {
        duplicate: T,
        original: T,
    },
    Awaits {
        ticket: T,
        pull: T,
    },
    /// The pull request already has its new links: what it closes and what it comes after. Taking
    /// away a ticket it closes can make a circle too, because it does wait on tickets it no longer
    /// closes.
    Pull {
        pull: T,
    },
}

/// The links as they would be after a change.
struct Changed<'a, T, L> {
    links: &'a mut L,
    change: &'a Change<T>,
}
impl<T: Ord + Clone, L: Links<T>> Changed<'_, T, L> {
    fn blockers(&mut self, t: &T) -> Result<Vec<T>, L::Error> {
        let mut all = self.links.blockers(t)?;
        if let Change::Blocks { blocker, blocked } = self.change
            && blocked == t
        {
            all.push(blocker.clone());
        }
        Ok(all)
    }
    fn parent(&mut self, t: &T) -> Result<Option<T>, L::Error> {
        match self.change {
            Change::Parent { parent, child } if child == t => Ok(Some(parent.clone())),
            _ => self.links.parent(t),
        }
    }
    fn children(&mut self, t: &T) -> Result<Vec<T>, L::Error> {
        let mut all = self.links.children(t)?;
        if let Change::Parent { parent, child } = self.change
            && parent == t
        {
            all.push(child.clone());
        }
        Ok(all)
    }
    fn duplicate_of(&mut self, t: &T) -> Result<Option<T>, L::Error> {
        match self.change {
            Change::Duplicate { duplicate, original } if duplicate == t => Ok(Some(original.clone())),
            _ => self.links.duplicate_of(t),
        }
    }
    fn awaits(&mut self, t: &T) -> Result<Vec<T>, L::Error> {
        let mut all = self.links.awaits(t)?;
        if let Change::Awaits { ticket, pull } = self.change
            && ticket == t
        {
            all.push(pull.clone());
        }
        Ok(all)
    }
    fn waits(&mut self, m: &Moment<T>) -> Result<Vec<Moment<T>>, L::Error> {
        let mut out = Vec::new();
        match m {
            Moment::Finish(t) => {
                out.push(Moment::Start(t.clone()));
                out.extend(self.children(t)?.into_iter().map(Moment::Finish));
                out.extend(self.duplicate_of(t)?.map(Moment::Finish));
                out.extend(self.links.closers(t)?.into_iter().map(Moment::Merge));
            }
            Moment::Start(t) => {
                out.extend(self.blockers(t)?.into_iter().map(Moment::Finish));
                out.extend(self.awaits(t)?.into_iter().map(Moment::Merge));
                out.extend(self.parent(t)?.map(Moment::Start));
            }
            Moment::Merge(p) => {
                out.extend(self.links.after(p)?.into_iter().map(Moment::Merge));
                let own: BTreeSet<T> = self.links.closes(p)?.into_iter().collect();
                let mut tickets = Vec::new();
                for t in &own {
                    tickets.extend(self.children(t)?);
                    tickets.extend(self.duplicate_of(t)?);
                    // Up through the parents, stopping if a change under test made them a circle.
                    let mut seen = BTreeSet::new();
                    let mut at = Some(t.clone());
                    while let Some(a) = at.filter(|a| seen.insert(a.clone())) {
                        tickets.extend(self.blockers(&a)?);
                        out.extend(self.awaits(&a)?.into_iter().map(Moment::Merge));
                        at = self.parent(&a)?;
                    }
                }
                out.extend(tickets.into_iter().filter(|t| !own.contains(t)).map(Moment::Finish));
            }
        }
        Ok(out)
    }

    /// A circle that can be reached from `from`, as the moments along it.
    fn circle(&mut self, from: Vec<Moment<T>>) -> Result<Option<Vec<Moment<T>>>, L::Error> {
        // True while a moment is on the way being followed, false once nothing below it is a circle.
        let mut known: BTreeMap<Moment<T>, bool> = BTreeMap::new();
        for first in from {
            if known.contains_key(&first) {
                continue;
            }
            known.insert(first.clone(), true);
            let next = self.waits(&first)?;
            let mut way = vec![(first, next)];
            while let Some((_, todo)) = way.last_mut() {
                match todo.pop() {
                    Some(m) => match known.get(&m) {
                        Some(true) => {
                            let on: Vec<Moment<T>> = way.into_iter().map(|(m, _)| m).collect();
                            let start = on.iter().position(|x| *x == m).unwrap_or(0);
                            return Ok(Some(on[start..].to_vec()));
                        }
                        Some(false) => {}
                        None => {
                            known.insert(m.clone(), true);
                            let next = self.waits(&m)?;
                            way.push((m, next));
                        }
                    },
                    None => {
                        if let Some((m, _)) = way.pop() {
                            known.insert(m, false);
                        }
                    }
                }
            }
        }
        Ok(None)
    }
}

/// The circle a change would create, as what is along it, or `None` if it is safe to make.
///
/// There was none before, so a new one uses a new wait. It is enough to look from where each new
/// wait leads, which is why the starting points below differ.
pub fn cycle<T: Ord + Clone, L: Links<T>>(change: &Change<T>, links: &mut L) -> Result<Option<Vec<Item<T>>>, L::Error> {
    use Moment::{Finish, Merge, Start};
    let from = match change {
        Change::Blocks { blocker, .. } => vec![Finish(blocker.clone())],
        Change::Parent { parent, child } => vec![Start(parent.clone()), Finish(child.clone())],
        Change::Duplicate { original, .. } => vec![Finish(original.clone())],
        Change::Awaits { pull, .. } | Change::Pull { pull } => vec![Merge(pull.clone())],
    };
    let found = Changed { links, change }.circle(from)?;
    Ok(found.map(|moments| {
        let mut items: Vec<Item<T>> = moments.iter().map(Moment::item).collect();
        items.dedup();
        if items.len() > 1 && items.first() == items.last() {
            items.pop();
        }
        items
    }))
}

/// Whether a ticket counts as finished for those that wait on it.
pub fn is_finished<T: Ord + Clone, L: Links<T>>(ticket: &T, links: &mut L) -> Result<bool, L::Error> {
    let mut seen = BTreeSet::new();
    let mut at = ticket.clone();
    loop {
        match links.closed(&at)? {
            Closed::Yes => return Ok(true),
            Closed::No => return Ok(false),
            Closed::AsDuplicate => match links.duplicate_of(&at)? {
                Some(original) if seen.insert(at) => at = original,
                _ => return Ok(false),
            },
        }
    }
}

/// A ticket and its parents at every level, nearest first.
pub fn lineage<T: Ord + Clone, L: Links<T>>(ticket: &T, links: &mut L) -> Result<Vec<T>, L::Error> {
    let mut seen = BTreeSet::new();
    let mut line = Vec::new();
    let mut at = Some(ticket.clone());
    while let Some(t) = at.filter(|t| seen.insert(t.clone())) {
        at = links.parent(&t)?;
        line.push(t);
    }
    Ok(line)
}

/// One thing a ticket waits on, and the ticket the wait comes from: itself, or a parent.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wait<T> {
    pub on: Item<T>,
    pub from: T,
}

/// Every unfinished ticket and unmerged pull request that `ticket` waits on directly: its children,
/// what it duplicates, and what blocks it or its parents. As far as links go, it can be started
/// exactly when this is empty.
pub fn waiting_on<T: Ord + Clone, L: Links<T>>(ticket: &T, links: &mut L) -> Result<BTreeSet<Wait<T>>, L::Error> {
    let mut all = Vec::new();
    let mut own = links.children(ticket)?;
    own.extend(links.duplicate_of(ticket)?);
    all.extend(own.into_iter().map(|t| Wait { on: Item::Ticket(t), from: ticket.clone() }));
    for from in lineage(ticket, links)? {
        let tickets = links.blockers(&from)?.into_iter().map(Item::Ticket);
        let pulls = links.awaits(&from)?.into_iter().map(Item::Pull);
        all.extend(tickets.chain(pulls).map(|on| Wait { on, from: from.clone() }));
    }
    let mut left = BTreeSet::new();
    for w in all {
        let over = match &w.on {
            Item::Ticket(t) => is_finished(t, links)?,
            Item::Pull(p) => links.is_merged(p)?,
        };
        if !over {
            left.insert(w);
        }
    }
    Ok(left)
}
