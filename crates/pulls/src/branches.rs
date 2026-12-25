//! What became of each branch of a repository. Agents make a branch for each change, so without this
//! nobody can tell the few that are still worked on from the many that are done.

use crate::model::*;
use crate::ops::seen;
use code::Repo;
use code::gate::{self, Move, Through};
use code::model::HEADS;
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub fn register(r: Registry) -> Registry {
    r.query::<Of>().put_again::<Pull>("finished pulls by branch", None).timer(CLEAR, clear)
}
const CLEAR: &str = "pulls.clear_branch";
const HOUR: u64 = 60 * 60 * 1000;

/// The pull request it was last proposed with: the one that is open, or else the newest.
fn last(v: &View, repo: &Repo, name: &str) -> Result<Option<Pull>, Fault> {
    let open = v.by::<Pull>("from", &(&repo.id, name), None, usize::MAX)?.items.pop();
    match open {
        Some(p) => Ok(Some(p)),
        None => Ok(v.by::<Pull>("was", &(&repo.id, name), None, 1)?.items.pop()),
    }
}
/// Whether it stays although all of it merged: rules protect it, or something open goes into it.
fn is_needed(v: &View, repo: &Repo, name: &str) -> Result<bool, Fault> {
    Ok(name == repo.default_branch
        || gate::is_protected(&gate::rules_for(v, repo, name)?)
        || !v.by::<Pull>("into", &(&repo.id, name), None, 1)?.items.is_empty())
}

/// One merged (as the system). Its branch goes right after this commit, once those that built on it
/// go elsewhere.
pub(crate) fn merged(tx: &mut Tx, p: &Pull) -> Result<(), Fault> {
    if tx.get::<Repo>(&p.from.repo)?.is_some_and(|r| r.delete_merged) {
        tx.at(CLEAR, &Scope::repo(&p.from.repo), json!({ "pull": p.id }), tx.now())?;
    }
    Ok(())
}
fn clear(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["pull"].as_u64().unwrap_or_default();
    let Some(p) = tx.get::<Pull>(&id)? else { return Ok(()) };
    let Some(repo) = tx.get::<Repo>(&p.from.repo)?.filter(|r| r.delete_merged) else { return Ok(()) };
    let name = format!("{HEADS}{}", p.from.branch);
    let there = gate::current(tx, &repo, &name)?.is_some_and(|r| r.target() == p.head);
    // Whatever was proposed from it since decides about it, and what was pushed since stays.
    if !there || last(tx, &repo, &p.from.branch)?.is_none_or(|l| l.id != p.id) {
        return Ok(());
    }
    if is_needed(tx, &repo, &p.from.branch)? {
        return tx.at(CLEAR, &repo.scope(), json!({ "pull": id }), tx.now() + HOUR).map(drop);
    }
    match gate::move_ref(tx, &repo, &Move { name, from: Some(p.head), to: None }, &Through::Push) {
        // Someone holds it, or the repository takes no changes. Then a person deletes it.
        Err(Fault::Refused(_)) => Ok(()),
        done => done,
    }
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
            let Some(last) = last(v, &repo, &name)? else { continue };
            let commit = r.target();
            let moved_on = last.state.is_finished() && last.head != commit;
            let done = last.state == State::Merged && !moved_on && !is_needed(v, &repo, &name)?;
            let last = seen(v, last)?.0;
            items.push(Proposed { name, commit, pull: last.id, title: last.title, state: last.state, moved_on, done });
        }
        Ok(Branches { items })
    }
}
