//! Which change brought a commit to a branch, so that a line of code leads to the reasons for it
//! (CODE-4).

use crate::model::Repo;
use crate::packs::fault;
use kernel::*;
use objects::{Oid, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A merged pull request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Included {
    /// Such as `pull:12`. Its page has the evidence for it.
    pub subject: String,
    pub title: String,
    pub by: kernel::Author,
    /// The tickets it finished, such as `ticket:k3f9`.
    pub tickets: Vec<String>,
}

/// What the area of pull requests knows, connected in `crates/app`.
#[derive(Clone, Copy)]
pub struct Merged {
    /// What `pull:12` is, if the reader may know of it.
    pub about: fn(&View, &str) -> Result<Option<Included>, Fault>,
}
impl Default for Merged {
    fn default() -> Self {
        Merged { about: |_, _| Ok(None) }
    }
}

/// A commit that a pull request brought.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brought {
    pub repo: String,
    pub commit: Oid,
    /// Such as `pull:12`.
    pub by: String,
}
impl Record for Brought {
    const TABLE: &'static str = "code_brought";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.commit.to_string())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// More commits than this are not noted for one change.
const MOST: usize = 5000;

/// Notes that a change moved a branch between these commits. A commit that came with an earlier
/// change stays with that one.
pub fn note(tx: &mut Tx, repo: &Repo, before: Oid, after: Oid, by: &str) -> Result<(), Fault> {
    let s = repo.reader(tx)?;
    let new = walk::log(&s, &[after], &[before], 0, MOST).map_err(fault)?;
    tx.as_system("follows from a merge that was allowed", |tx| {
        for (commit, _) in new {
            if tx.get::<Brought>(&(repo.id.clone(), commit.to_string()))?.is_none() {
                tx.put(&Brought { repo: repo.id.clone(), commit, by: by.into() })?;
            }
        }
        Ok(())
    })
}

/// What brought these commits, by commit, with only what the reader may see.
pub(crate) fn of(v: &View, repo: &Repo, commits: &[Oid]) -> Result<BTreeMap<String, Included>, Fault> {
    let about = v.service::<Merged>()?.about;
    let mut known: BTreeMap<String, Option<Included>> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for c in commits {
        let Some(b) = v.get::<Brought>(&(repo.id.clone(), c.to_string()))? else { continue };
        if !known.contains_key(&b.by) {
            let found = about(v, &b.by)?.map(|i| seen(v, i)).transpose()?;
            known.insert(b.by.clone(), found);
        }
        if let Some(Some(i)) = known.get(&b.by) {
            out.insert(c.to_string(), i.clone());
        }
    }
    Ok(out)
}

/// Leaves out tickets that the reader may not know about.
pub(crate) fn seen(v: &View, mut i: Included) -> Result<Included, Fault> {
    let mut tickets = Vec::new();
    for t in std::mem::take(&mut i.tickets) {
        if v.place_of(&t)?.is_some() {
            tickets.push(t);
        }
    }
    i.tickets = tickets;
    Ok(i)
}
