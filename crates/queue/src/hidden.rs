//! How the fix of a vulnerability gets to its branch without anyone seeing it before (CODE-20).
//!
//! A private copy of a repository has queues of its own, which work like any other and are read only
//! by those who see the copy. While one of them has entries, an entry stands for all of it in the
//! queue of the original: it says only that something private is there. When that comes to the
//! front, nothing is tested behind it, and the copy's queue has its turn. What lands there lands in
//! the original in the same commit, exactly as it was tested.

use crate::line::{Working, add, drop_entry, entry, look_soon, note, removal, step};
use crate::model::*;
use code::Repo;
use code::fix;
use code::gate::{Merge, Move};
use kernel::record::index;
use kernel::*;
use rules::queue as rule;
use serde::{Deserialize, Serialize};

/// Which entry of the original's queue stands for a queue of a private copy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StandIn {
    /// The private copy.
    pub repo: String,
    pub branch: String,
    pub entry: String,
}
impl Record for StandIn {
    const TABLE: &'static str = "queue_stand_in";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.branch.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("entry", (&self.entry,))]
    }
}
const WHY: &str = "a private copy takes its turn in the original's queue, which says nothing about it";

fn stand_in(v: &View, l: &Line) -> Result<Option<StandIn>, Fault> {
    v.get::<StandIn>(&(l.repo.clone(), l.branch.clone()))
}
fn behind(v: &View, entry: &str) -> Result<Option<StandIn>, Fault> {
    Ok(v.as_system(WHY, |v| v.by::<StandIn>("entry", &(entry,), None, 1))?.items.into_iter().next())
}

/// Whether a queue may test and merge now. One of a private copy may while its entry is first in the
/// original's, with nothing being tested ahead of it.
pub(crate) fn has_turn(v: &View, w: &Working) -> Result<bool, Fault> {
    let Some(of) = fix::original(v, &w.repo.id)? else { return Ok(true) };
    v.as_system(WHY, |v| {
        let (Some(s), Some(there)) = (stand_in(v, &w.line)?, Working::load(v, &of.id, &w.line.branch)?) else {
            return Ok(false);
        };
        let free = there.groups.is_empty() && there.line.waiting.first() == Some(&s.entry);
        Ok(free && !there.line.is_paused(v.now()) && !there.line.is_frozen(v.now()))
    })
}
/// Has the queue of a private copy go on, because its entry came to the front.
pub(crate) fn take_turn(tx: &mut Tx, entry: &str) -> Result<(), Fault> {
    match behind(tx, entry)? {
        Some(s) => tx.as_system(WHY, |tx| look_soon(tx, &s.repo, &s.branch)),
        None => Ok(()),
    }
}

/// Keeps a place in the original's queue for as long as a private copy's has entries.
pub(crate) fn keep_place(tx: &mut Tx, l: &Line) -> Result<(), Fault> {
    let Some(of) = fix::original(tx, &l.repo)? else { return Ok(()) };
    let empty = l.groups.is_empty() && l.waiting.is_empty();
    tx.as_system(WHY, |tx| match stand_in(tx, l)? {
        None if !empty => {
            // Who asked for it would say too much.
            let nobody = Actor::member("", "system");
            let e = Entry { private: true, ..crate::line::new_entry(tx, &of.id, &l.branch, vec![], nobody, false) };
            tx.put(&StandIn { repo: l.repo.clone(), branch: l.branch.clone(), entry: e.id.clone() })?;
            add(tx, &of, e).map(drop)
        }
        Some(s) if empty => {
            tx.remove(&s)?;
            let e = entry(tx, &s.entry)?;
            drop_entry(tx, &e, removal(Cause::Changed, "What was private left the queue."))
        }
        _ => Ok(()),
    })
}
/// Someone took the entry out that stands for a private copy's queue, so everything in that leaves.
pub(crate) fn put_out(tx: &mut Tx, e: &Entry, why: &Removal) -> Result<(), Fault> {
    let Some(s) = behind(tx, &e.id)? else { return Ok(()) };
    tx.as_system(WHY, |tx| {
        tx.remove(&s)?;
        let Some(mut w) = Working::load(tx, &s.repo, &s.branch)? else { return Ok(()) };
        for id in w.order() {
            w.take_out(tx, &id, why.clone())?;
        }
        w.save(tx)
    })
}

/// Whether what a private copy tested can land in the original as well. Always so for others.
pub(crate) fn can_land(v: &View, w: &Working, t: &Test) -> Result<bool, Fault> {
    let Some(of) = fix::original(v, &w.repo.id)? else { return Ok(true) };
    Ok(has_turn(v, w)? && v.as_system(WHY, |v| fix::waits(v, &of, &t.branch, t.onto))?)
}
/// What landed in a private copy lands in the original, in this same commit.
pub(crate) fn land(tx: &mut Tx, copy: &Repo, t: &Test, to: &Move, merge: &Merge) -> Result<(), Fault> {
    let Some(of) = fix::original(tx, &copy.id)? else { return Ok(()) };
    tx.as_system(WHY, |tx| {
        for c in t.checks.iter().filter(|c| code::checks::unlabelled(&c.name).is_none()) {
            code::checks::report(tx, &of, t.tree, &c.name, true, &c.passed_in().unwrap_or_default())?;
        }
        fix::publish(tx, copy, &of, to, merge)?;
        let key = (copy.id.clone(), t.branch.clone());
        let Some(s) = tx.get::<StandIn>(&key)? else { return Ok(()) };
        tx.remove(&s)?;
        let mut e = entry(tx, &s.entry)?;
        for cause in [rule::Cause::Started, rule::Cause::Passed, rule::Cause::Merged] {
            step(&mut e, cause)?;
        }
        note(&mut e, tx, Step::Merged { commit: t.commit });
        (e.ended, e.commit) = (Some(tx.now()), Some(t.commit));
        tx.put(&e)?;
        let Some(mut line) = tx.get::<Line>(&(of.id.clone(), t.branch.clone()))? else { return Ok(()) };
        line.waiting.retain(|w| *w != e.id);
        tx.put(&line)?;
        let checks = t.checks.iter().map(|c| c.name.clone()).collect();
        let (repo, branch, entry) = (e.repo.clone(), e.branch.clone(), e.id.clone());
        let ev = Merged { repo, branch, entry, pulls: vec![], commit: t.commit, checks };
        tx.emit(&of.scope(), &e.subject(), &ev)?;
        look_soon(tx, &of.id, &t.branch)
    })
}
