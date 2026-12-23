//! Changes that take effect only once a person who manages the repository has accepted exactly
//! them (CODE-17, CODE-18), such as a workflow that wants more than it had.
//!
//! What is accepted is one file going from certain contents to certain others. The same contents
//! coming back later, after someone had replaced them, are a different change.

use crate::model::{ChangeAccepted, Repo};
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Accepted {
    pub repo: String,
    pub path: String,
    /// What the file holds before. Absent if there is none.
    pub from: Option<Oid>,
    /// And after. Absent if the change deletes it.
    pub to: Option<Oid>,
    pub by: String,
    /// Milliseconds since 1970.
    pub at: u64,
}
fn written(o: Option<Oid>) -> String {
    o.map(|o| o.to_string()).unwrap_or_default()
}
impl Record for Accepted {
    const TABLE: &'static str = "accepted_change";
    const WRITE: Level = Level::Manage;
    type Key = (String, String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.path.clone(), written(self.from), written(self.to))
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Who accepted that a file goes from these contents to those, if someone did.
pub fn accepted(
    v: &View,
    repo: &Repo,
    path: &str,
    from: Option<Oid>,
    to: Option<Oid>,
) -> Result<Option<Accepted>, Fault> {
    v.get(&(repo.id.clone(), path.to_owned(), written(from), written(to)))
}

pub(crate) fn accept(
    tx: &mut Tx,
    repo: &Repo,
    path: &str,
    from: Option<Oid>,
    to: Option<Oid>,
) -> Result<Accepted, Fault> {
    tx.allow(Action::AcceptRuleChange, &repo.scope())?;
    if let Some(a) = accepted(tx, repo, path, from, to)? {
        return Ok(a);
    }
    let a =
        Accepted { repo: repo.id.clone(), path: path.into(), from, to, by: tx.actor().member.clone(), at: tx.now() };
    tx.put(&a)?;
    tx.emit(&repo.scope(), &repo.subject(), &ChangeAccepted { repo: repo.id.clone(), from, to })?;
    Ok(a)
}
