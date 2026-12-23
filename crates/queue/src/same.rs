//! Pull requests with the same contents. Opening another one does not lose the failing cases that
//! were recorded for the first (MQ-5).

use crate::build;
use kernel::*;
use pulls::Pull;
use pulls::change;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A pull request has, or had, these contents of its own on the way to a branch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Had {
    pub repo: String,
    pub branch: String,
    /// As in [`crate::model::Queued`].
    pub own: String,
    pub pull: u64,
}
impl Record for Had {
    const TABLE: &'static str = "queue_had";
    type Key = (String, String, String, u64);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.branch.clone(), self.own.clone(), self.pull)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
/// A pull request takes over what fails for an earlier one, whatever its contents are later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TakesOver {
    pub repo: String,
    pub pull: u64,
    pub from: u64,
}
impl Record for TakesOver {
    const TABLE: &'static str = "queue_takes_over";
    type Key = (u64, u64);
    fn key(&self) -> Self::Key {
        (self.pull, self.from)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Keeps in mind what a pull request contains now, and which others had that before it.
pub(crate) fn note(tx: &mut Tx, p: &Pull) -> Result<(), Fault> {
    let repo = change::repo(tx, &p.repo)?;
    let Some(onto) = change::tip(tx, &repo, &p.into)? else { return Ok(()) };
    let own = build::own(tx, &repo, onto, p.head)?;
    let had = Had { repo: p.repo.clone(), branch: p.into.clone(), own, pull: p.id };
    if tx.get::<Had>(&had.key())?.is_some() {
        return Ok(());
    }
    for o in tx.list::<Had>(&(&had.repo, &had.branch, &had.own), None, usize::MAX)?.items {
        tx.put(&TakesOver { repo: p.repo.clone(), pull: p.id, from: o.pull })?;
    }
    tx.put(&had)
}

/// A pull request, and all those whose failing cases it took over.
pub fn with_earlier(v: &View, pull: u64) -> Result<BTreeSet<u64>, Fault> {
    let (mut all, mut open) = (BTreeSet::new(), vec![pull]);
    while let Some(p) = open.pop() {
        if all.insert(p) {
            open.extend(v.list::<TakesOver>(&(p,), None, usize::MAX)?.items.into_iter().map(|t| t.from));
        }
    }
    Ok(all)
}
