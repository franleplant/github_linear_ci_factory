//! What became of each branch of a repository. Agents make a branch for each change, so without this
//! nobody can tell the few that are still worked on from the many that are done.

use crate::model::*;
use crate::ops::seen;
use code::gate;
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub fn register(r: Registry) -> Registry {
    r.query::<Of>().put_again::<Pull>("finished pulls by branch", None)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OfIn {
    pub repo: String,
}
/// The pull request that a branch was last proposed with.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProposedBranch")]
pub struct Proposed {
    pub name: String,
    /// Where the branch is.
    pub commit: Oid,
    pub pull: u64,
    pub title: String,
    pub state: State,
    /// The branch moved after that pull request was finished, so there may be more to propose.
    pub moved_on: bool,
    /// All that is on the branch has merged, and nothing open builds on it. It can be deleted.
    pub done: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Branches {
    /// By name. A branch that you see no pull request of is not here.
    pub items: Vec<Proposed>,
}
operation!(Of: OfIn => Branches, "pulls.branches", "What became of branches", "Which pull request each branch of a repository was last proposed with, and which branches are done: all that is on them has merged, and nothing open builds on them.");
impl Query for Of {
    fn run(v: &View, i: OfIn) -> Result<Branches, Fault> {
        let repo = code::ops::find(v, &i.repo)?;
        let mut items = Vec::new();
        for r in gate::names(v, &repo, |r| r.branch().is_some())? {
            let name = r.branch().unwrap_or_default().to_owned();
            if name == repo.default_branch {
                continue;
            }
            let from = (&repo.id, &name);
            let mut open = v.by::<Pull>("from", &from, None, usize::MAX)?.items;
            let last = match open.pop() {
                Some(p) => p,
                None => match v.by::<Pull>("was", &from, None, 1)?.items.pop() {
                    Some(p) => p,
                    None => continue,
                },
            };
            let commit = r.target();
            let moved_on = last.state.is_finished() && last.head != commit;
            let done = last.state == State::Merged
                && !moved_on
                && v.by::<Pull>("into", &from, None, 1)?.items.is_empty()
                && !gate::is_protected(&gate::rules_for(v, &repo, &name)?);
            let last = seen(v, last)?.0;
            items.push(Proposed { name, commit, pull: last.id, title: last.title, state: last.state, moved_on, done });
        }
        Ok(Branches { items })
    }
}
