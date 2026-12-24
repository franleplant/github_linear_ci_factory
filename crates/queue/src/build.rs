//! Puts queued pull requests on top of a branch, one after the other, just as they will land.

use crate::model::*;
use crate::others::others;
use code::Repo;
use code::checks;
use code::gate;
use code::model::{Method, Rule};
use code::packs::fault;
use kernel::*;
use objects::object::Mode;
use objects::{Oid, Source, walk};
use pulls::Pull;
use pulls::change;
use pulls::ready::{self, Asking, Item, Standing, What};
use rules::queue as rule;
use std::collections::BTreeSet;

/// How many tests are named where all of them would be too many.
pub const NAMED: usize = 20;

/// The rules in force for a branch, without those that only report.
pub fn rules(v: &View, repo: &Repo, branch: &str) -> Result<Vec<Rule>, Fault> {
    let mut all = gate::rules_for(v, repo, branch)?;
    all.retain(|r| !r.rule.report_only);
    Ok(all)
}
pub fn required(rules: &[Rule]) -> Vec<String> {
    // What other services report has to be there too, under a name that says so (CI-19).
    let reported = |r: &Rule| r.rule.reported.iter().map(|c| checks::labelled(&c.check)).collect::<Vec<_>>();
    rules
        .iter()
        .flat_map(|r| [r.rule.checks.clone(), reported(r)].concat())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}
/// The checks a test still has to pass, with those that passed before on the same contents. Tries
/// count for as long as an entry is in line, so an entry that is tested again on contents it was
/// tested on before does not start over (MQ-5).
pub fn checks_for(v: &View, t: &Test, names: Vec<String>) -> Result<Vec<Check>, Fault> {
    let tree = t.tree.to_string();
    let earlier = v.by::<Test>("tree", &(&t.repo, &tree), None, usize::MAX)?.items;
    let same = |o: &&Test| o.id != t.id && o.asks == t.asks && o.entries.last() == t.entries.last();
    let last = earlier.iter().filter(same).max_by_key(|o| o.at);
    let mut out = Vec::new();
    for name in names {
        if checks::unlabelled(&name).is_some() {
            out.push(reported(v, t, name)?);
            continue;
        }
        let known = v.get::<checks::CheckResult>(&(t.repo.clone(), tree.clone(), name.clone()))?;
        let known = match known.filter(|k| k.passed) {
            Some(k) if judge(v, t, &name, &k.run, k.at)? == Pass::Counts => Some(k.run),
            _ => None,
        };
        let tries = last.and_then(|o| o.checks.iter().find(|c| c.name == name)).map(|c| c.tries.clone());
        let mut tries: Vec<Try> = tries.unwrap_or_default();
        for i in (0..tries.len()).rev() {
            if tries[i].passed && judge(v, t, &name, &tries[i].run, tries[i].at)? != Pass::Counts {
                tries.remove(i);
            }
        }
        out.push(Check {
            before: known,
            name,
            carried: tries.len() as u32,
            tries,
            over: false,
            redo: None,
            awaits: None,
        });
    }
    Ok(out)
}

/// A check that another service reports, as far as it has said something about these contents.
pub fn reported(v: &View, t: &Test, name: String) -> Result<Check, Fault> {
    let repo = v.get::<Repo>(&t.repo)?.ok_or_else(|| Fault::not_found("such repository"))?;
    let said = checks::said(v, &t.repo, t.tree, &rules(v, &repo, &t.branch)?, &name)?;
    let failed = said.contains(&Some(false));
    let tries = if failed {
        vec![Try { run: String::new(), passed: false, silent: false, untried: vec![], failing: vec![], at: v.now() }]
    } else {
        vec![]
    };
    let passed = !failed && !said.is_empty() && said.iter().all(|s| *s == Some(true));
    // It cannot be started again from here.
    Ok(Check { before: passed.then(String::new), name, carried: 0, tries, over: failed, redo: None, awaits: None })
}

/// What a check that passed is worth to a test.
#[derive(Clone, Debug, PartialEq)]
pub enum Pass {
    Counts,
    /// The run was not told of everything that failed before, so another one is.
    Again,
    /// The run was told and did not try these, for this entry. Another would not either.
    Untried(String, Vec<String>),
    /// These failed again, though the check passed.
    Failed(Vec<String>),
    /// These are still being tried. It is known when the run has ended.
    Awaited,
}
/// Whatever failed before in the same workflow, for a pull request in the test, has to have passed
/// since that was queued (MQ-5).
pub fn judge(v: &View, t: &Test, check: &str, run: &str, at: u64) -> Result<Pass, Fault> {
    // Another service has no run here that could be told what failed before.
    if checks::unlabelled(check).is_some() {
        return Ok(Pass::Counts);
    }
    for id in &t.entries {
        let e = crate::line::entry(v, id)?;
        for q in &e.pulls {
            match (others(v)?.covers)(v, run, q.pull)? {
                Some(all) if !all || at < e.at => return Ok(Pass::Again),
                _ => {}
            }
        }
    }
    let mut all = Vec::new();
    for id in &t.entries {
        for q in &crate::line::entry(v, id)?.pulls {
            all.extend((others(v)?.repeated)(v, run, check, q.pull)?.into_iter().map(|(c, r)| (id, c.test, r)));
        }
    }
    let worth = rule::worth(&all.iter().map(|(.., r)| *r).collect::<Vec<_>>());
    let names = |of: Option<&String>| -> Vec<String> {
        let these = all.iter().filter(|(id, _, r)| *r == worth && of.is_none_or(|o| o == *id));
        these.map(|(_, name, _)| name.clone()).collect::<BTreeSet<_>>().into_iter().take(NAMED).collect()
    };
    Ok(match worth {
        rule::Repeat::Passed => Pass::Counts,
        rule::Repeat::Awaited => Pass::Awaited,
        rule::Repeat::FailedAgain => Pass::Failed(names(None)),
        rule::Repeat::LeftOut => {
            let first = all.iter().find(|(.., r)| *r == worth).map(|(id, ..)| (*id).clone()).unwrap_or_default();
            let left = names(Some(&first));
            Pass::Untried(first, left)
        }
    })
}
/// What a pull request changes by itself, on top of `below` (MQ-5).
pub fn own(v: &View, repo: &Repo, below: Oid, head: Oid) -> Result<String, Fault> {
    let s = repo.reader(v)?;
    let base = walk::merge_bases(&s, below, head).map_err(fault)?.first().copied();
    let base = base.map(|b| s.commit(b)).transpose().map_err(fault)?.map(|c| c.tree);
    let all = objects::diff::trees(&s, base, Some(s.commit(head).map_err(fault)?.tree)).map_err(fault)?;
    let text: Vec<String> = all.iter().map(|c| format!("{:?}{:?}", c.path, c.after)).collect();
    Ok(kernel::log::sha256_hex(text.join("\n").as_bytes())[..16].to_owned())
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

/// The workflow files that differ between two commits.
fn workflows(s: &impl Source, from: Option<Oid>, to: Oid) -> Result<BTreeSet<String>, Fault> {
    let folder = |c: Oid| -> Result<Option<Oid>, Fault> {
        let tree = s.commit(c).map_err(fault)?.tree;
        let found = walk::at_path(s, tree, gate::WORKFLOWS).map_err(fault)?;
        Ok(found.filter(|f| f.mode == Mode::Folder).map(|f| f.id))
    };
    let (old, new) = (from.map(folder).transpose()?.flatten(), folder(to)?);
    if old == new {
        return Ok(BTreeSet::new());
    }
    let all = objects::diff::trees(s, old, new).map_err(fault)?;
    Ok(all.into_iter().map(|c| format!("{}/{}", gate::WORKFLOWS, c.path)).collect())
}
/// The workflow files that count in a test of `commit` as they are there. The branch's own count
/// instead if any of the pull requests in it changes one and nobody accepted that (CODE-17).
pub fn redefined(v: &View, repo: &Repo, branch: &str, commit: Oid, pulls: &[u64]) -> Result<Vec<String>, Fault> {
    let s = repo.reader(v)?;
    let Some(tip) = change::tip(v, repo, branch)? else { return Ok(vec![]) };
    let mut all = workflows(&s, Some(tip), commit)?;
    for id in pulls {
        if all.is_empty() {
            break;
        }
        let p = pulls::model::get(v, *id)?;
        if p.rules_accepted.as_ref().is_none_or(|a| a.head != p.head) {
            let base = walk::merge_bases(&s, tip, p.head).map_err(fault)?.first().copied();
            for path in workflows(&s, base, p.head)? {
                all.remove(&path);
            }
        }
    }
    Ok(all.into_iter().collect())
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
        | What::Corrected
        | What::Approvals
        | What::Evidence
        | What::Rules
        | What::Untrusted
        | What::Policy
        | What::Flagged
        | What::Threads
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

fn asking(e: &Entry, tested: Option<Oid>) -> Asking {
    let waived_by = e.bypass.as_ref().map(|b| b.by.member.clone());
    Asking { waived_by, unattended: e.automatic, queue: true, tested }
}
/// What evidence is still missing about a combined version (MQ-2).
pub fn unproved(v: &View, t: &Test) -> Result<Vec<String>, Fault> {
    let mut all = Vec::new();
    for id in &t.entries {
        let e = crate::line::entry(v, id)?;
        let asking = asking(&e, Some(t.commit));
        for q in &e.pulls {
            let s = ready::standing(v, &as_queued(v, &e, q)?, &asking)?;
            all.extend(s.items.into_iter().filter(|i| i.what == What::Evidence).map(|i| i.text));
        }
    }
    all.dedup();
    Ok(all)
}

/// Confirms everything the policy asks apart from checks (MQ-7): what each pull request of an
/// entry has, or what is missing.
/// With `tested`, evidence has to be about that commit, unless it carries over (MQ-2).
pub fn confirm(v: &View, e: &Entry, tested: Option<Oid>) -> Result<Result<Vec<(Pull, Standing)>, String>, Fault> {
    let asking = asking(e, tested);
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
