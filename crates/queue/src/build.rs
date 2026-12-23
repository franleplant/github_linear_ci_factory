//! Puts queued pull requests on top of a branch, one after the other, just as they will land.

use crate::model::*;
use code::Repo;
use code::checks;
use code::gate;
use code::model::{Method, Rule};
use code::packs::fault;
use kernel::*;
use objects::{Oid, Source};
use pulls::Pull;
use pulls::change;
use pulls::ready::{self, Asking, Item, Standing, What};
use std::collections::BTreeSet;

/// The rules in force for a branch, without those that only report.
pub fn rules(v: &View, repo: &Repo, branch: &str) -> Result<Vec<Rule>, Fault> {
    let mut all = gate::rules_for(v, repo, branch)?;
    all.retain(|r| !r.rule.report_only);
    Ok(all)
}
pub fn required(rules: &[Rule]) -> Vec<String> {
    rules.iter().flat_map(|r| r.rule.checks.clone()).collect::<BTreeSet<_>>().into_iter().collect()
}
/// The checks a version still has to pass, with those it passed before.
pub fn checks_for(v: &View, repo: &Repo, tree: Oid, names: Vec<String>) -> Result<Vec<Check>, Fault> {
    let mut out = Vec::new();
    for name in names {
        let known = v.get::<checks::CheckResult>(&(repo.id.clone(), tree.to_string(), name.clone()))?;
        out.push(Check { before: known.filter(|k| k.passed).map(|k| k.run), name, tries: vec![], over: false });
    }
    Ok(out)
}

/// A queued pull request as it lands. All of a stack goes into the queue's branch, and what they
/// wait for within the stack comes with them.
pub fn as_queued(v: &View, e: &Entry, q: &Queued) -> Result<Pull, Fault> {
    let mut p = pulls::model::get(v, q.pull)?;
    p.into.clone_from(&e.branch);
    p.after.retain(|a| !e.has(*a));
    Ok(p)
}

/// Puts one entry on top of `onto`. Gives its parts, or why it does not fit.
pub fn put_on(
    tx: &mut Tx,
    repo: &Repo,
    method: Method,
    e: &Entry,
    mut onto: Oid,
) -> Result<Result<Vec<Part>, Trouble>, Fault> {
    let mut parts = Vec::new();
    let mut below = None;
    for q in &e.pulls {
        let p = Pull { head: q.head, ..as_queued(tx, e, q)? };
        let s = repo.reader(tx)?;
        let (trial, _) = change::together(&s, onto, q.head)?;
        let Some(tree) = trial.tree else { return Ok(Err(Trouble::Conflict { files: trial.conflicts })) };
        if tree == s.commit(onto).map_err(fault)?.tree {
            return Ok(Err(Trouble::NothingLeft));
        }
        let Some(l) = change::landing_from(tx, &s, &p, &trial, method, &e.by.member, below)? else {
            return Ok(Err(Trouble::Commits));
        };
        change::store(tx, repo, &l.made)?;
        parts.push(Part { entry: e.id.clone(), pull: q.pull, before: onto, commit: l.commit });
        onto = l.commit;
        below = Some(q.head);
    }
    Ok(Ok(parts))
}

/// Which of these pull requests change the same places as one entry.
pub fn at_odds(v: &View, repo: &Repo, e: &Entry, others: &[Queued]) -> Result<Vec<u64>, Fault> {
    let s = repo.reader(v)?;
    let mut out = Vec::new();
    for o in others {
        for q in &e.pulls {
            if !out.contains(&o.pull) && change::together(&s, o.head, q.head)?.0.tree.is_none() {
                out.push(o.pull);
            }
        }
    }
    Ok(out)
}

/// Whether something that a pull request still needs keeps it out of the queue. The queue itself
/// finds out what the combined version comes to.
pub fn keeps_out(i: &Item) -> bool {
    match i.what {
        What::Draft
        | What::BranchGone
        | What::ChangesRequested
        | What::Approvals
        | What::Evidence
        | What::Rules
        | What::Untrusted
        | What::Before => true,
        What::Conflicts
        | What::NothingToMerge
        | What::Commits
        | What::CheckFailed
        | What::CheckWaiting
        | What::LeftQueue
        | What::Queue => false,
    }
}

/// Confirms everything the policy asks apart from checks (MQ-7): what each pull request of an
/// entry has, or what is missing.
pub fn confirm(v: &View, e: &Entry) -> Result<Result<Vec<(Pull, Standing)>, String>, Fault> {
    let asking = Asking { waived_by: e.bypass.as_ref().map(|b| b.by.clone()), unattended: e.automatic, queue: true };
    if v.level_for(&e.by, &Scope::repo(&e.repo))? < Level::Write {
        return Ok(Err("Whoever queued it no longer has write access.".into()));
    }
    let (mut all, mut missing) = (Vec::new(), Vec::new());
    for q in &e.pulls {
        let p = as_queued(v, e, q)?;
        if p.head != q.head {
            return Ok(Err("It has new commits.".into()));
        }
        let s = ready::standing(v, &p, &asking)?;
        missing.extend(s.items.iter().filter(|i| keeps_out(i)).map(|i| i.text.clone()));
        all.push((p, s));
    }
    missing.dedup();
    Ok(if missing.is_empty() { Ok(all) } else { Err(missing.join(" ")) })
}
