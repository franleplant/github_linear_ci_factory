//! Taking back what a pull request did (PR-16).

use crate::change;
use crate::model::*;
use crate::ops::{CreateIn, Detail, open, show};
use code::gate::{self, Move, Through};
use code::model::HEADS;
use code::packs::fault;
use kernel::*;
use objects::{Commit, Object, Oid, Source, merge};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub fn register(r: Registry) -> Registry {
    r.command::<Revert>()
}

operation!(Revert: RevertIn => Detail, "pulls.revert", "Revert", "Opens a pull request that takes back what a merged one did, and nothing that came after it. Say why.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RevertIn {
    pub pull: u64,
    /// Why it has to go. The new pull request says so.
    pub reason: String,
}
impl Command for Revert {
    fn run(tx: &mut Tx, i: RevertIn) -> Result<Detail, Fault> {
        let p = get(tx, i.pull)?;
        tx.require(&p.scope(), Level::Write)?;
        let Some(landed) = p.landed.clone() else {
            return Err(Fault::conflict("Only a merged pull request can be reverted. Close this one instead."));
        };
        if i.reason.trim().is_empty() {
            return Err(Fault::invalid("Say why it has to go. Whoever reviews it needs to know."));
        }
        let repo = change::repo(tx, &p.repo)?;
        let onto = change::tip(tx, &repo, &p.into)?;
        let onto = onto.ok_or_else(|| Fault::not_found("branch it was merged into any more"))?;
        let s = repo.reader(tx)?;
        let tree = |c: Oid| s.commit(c).map(|c| c.tree).map_err(fault);
        // From what it left to what was there before, applied to what is there now.
        let now = tree(onto)?;
        let m = merge::trees(&s, tree(landed.commit)?, now, tree(landed.before)?).map_err(fault)?;
        if !m.conflicts.is_empty() {
            let files: Vec<String> = m.conflicts.into_iter().map(|c| c.path).collect();
            let text = "Later changes build on the same lines, so it cannot be taken back by itself. Revert those first, or make the change by hand or with an agent.";
            return Err(Fault::conflict(text).with(json!({ "conflicts": files })));
        }
        if m.tree == now {
            return Err(Fault::conflict(format!("Nothing of it is left on {}. It was taken back already.", p.into)));
        }
        // Words that nobody trusted yet do not become the actor's own by being repeated.
        let title = if tx.is_trusted(&p.scope(), &p.origin)? {
            format!("Revert: {}", p.title).chars().take(300).collect()
        } else {
            format!("Revert pull request {}", p.id)
        };
        let me = change::person(tx, &tx.actor().member)?;
        let c = Object::from_commit(&Commit {
            tree: m.tree,
            parents: vec![onto],
            author: me.clone(),
            committer: me,
            signature: None,
            message: format!("{title}\n\nThis takes back pull request {}.\n\n{}\n", p.id, i.reason.trim()),
        });
        let to = c.id();
        let mut made = m.made;
        made.push(c);
        change::store(tx, &repo, &made)?;
        let mut branch = format!("revert-{}", p.id);
        let mut n = 1;
        while change::tip(tx, &repo, &branch)?.is_some() {
            n += 1;
            branch = format!("revert-{}-{n}", p.id);
        }
        let to = Move { name: format!("{HEADS}{branch}"), from: None, to: Some(to) };
        gate::move_ref(tx, &repo, &to, &Through::Push)?;
        let new = CreateIn {
            repo: repo.id,
            branch,
            from_repo: None,
            into: Some(p.into.clone()),
            title,
            description: i.reason,
            closes: vec![],
            after: vec![],
            draft: false,
        };
        let new = open(tx, new, Some(p.id))?;
        show(tx, new)
    }
}
