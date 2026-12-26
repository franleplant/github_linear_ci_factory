//! Taking back what a pull request did (PR-16).

use crate::change;
use crate::model::*;
use crate::ops::{CreateIn, Detail, open, show};
use code::gate::{self, Move, Through};
use code::model::HEADS;
use code::packs::fault;
use kernel::*;
use objects::{Oid, Source, merge, walk};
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
    /// Tickets that taking it back finishes, such as the one that says what is wrong.
    #[serde(default)]
    pub closes: Vec<String>,
}
/// How many merged pull requests of a repository are looked through for those that came later.
const LOOK_BACK: usize = 300;

/// Those that merged into the same branch after this one and changed any of these files, the last one
/// first, as far as the reader may see them. Not those that take it back.
pub fn later(v: &View, p: &Pull, paths: &[String]) -> Result<Vec<Pull>, Fault> {
    let Some(mine) = &p.landed else { return Ok(vec![]) };
    if paths.is_empty() {
        return Ok(vec![]);
    }
    let s = change::repo(v, &p.repo)?.reader(v)?;
    let mut found: Vec<(u64, Pull)> = Vec::new();
    for l in v.by::<Pull>("repo", &(&p.repo, true), None, LOOK_BACK)?.items {
        let Some(at) = l.landed.as_ref().filter(|x| x.at >= mine.at) else { continue };
        if l.id == p.id || l.into != p.into || l.reverts == Some(p.id) {
            continue;
        }
        if change::changed(&s, Some(at.before), at.commit)?.iter().any(|c| paths.contains(c)) {
            found.push((at.at, l));
        }
    }
    found.sort_by_key(|(at, l)| (u64::MAX - at, u64::MAX - l.id));
    Ok(found.into_iter().map(|(_, l)| l).collect())
}

/// Whether an open pull request was begun from a branch that had this merged one already.
pub fn has_in_it(v: &View, open: &Pull, merged: &Pull) -> Result<bool, Fault> {
    let Some(landed) = &merged.landed else { return Ok(false) };
    if open.state.is_finished() || open.repo != merged.repo || open.reverts == Some(merged.id) {
        return Ok(false);
    }
    walk::is_ancestor(&change::repo(v, &open.repo)?.reader(v)?, landed.commit, open.head).map_err(fault)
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
            let on_it: Vec<String> = later(tx, &p, &files)?.iter().map(|l| format!("#{}", l.id)).collect();
            let text = if on_it.is_empty() {
                "Later changes build on the same lines, so it cannot be taken back by itself. Make the change by hand or with an agent.".into()
            } else {
                format!(
                    "Later changes build on the same lines, so it cannot be taken back by itself. Revert {} first, the last one before the others, or make the change by hand or with an agent.",
                    on_it.join(", ")
                )
            };
            return Err(Fault::conflict(text).with(json!({ "conflicts": files, "later": on_it })));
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
        let message = format!("{title}\n\nThis takes back pull request {}.\n\n{}", p.id, i.reason.trim());
        let c = change::commit(tx, m.tree, vec![onto], me, &message)?;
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
            closes: i.closes,
            after: vec![],
            draft: false,
            unsure: None,
            template: None,
        };
        let new = open(tx, new, Some(p.id))?;
        show(tx, new)
    }
}
