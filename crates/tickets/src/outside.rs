//! What other areas tell tickets, in the same commit as what happened there. `crates/app` calls
//! these from its reactions, so a merge and the ticket it finishes cannot disagree.
//!
//! Call them as the system: the person who merged may not be able to see every ticket it affects.

use crate::life;
use crate::links::{On, Stored, check, ripple};
use crate::model::*;
use kernel::*;
use rules::graph::{self, Change, Item};
use std::collections::BTreeSet;

/// A pull request is new, or something about it changed. `opened_by` is set when it has just been
/// opened for review, or marked ready for it, by someone who can write to the repository. Refused
/// if its links would make work wait on itself (TKT-7).
pub fn pull_changed(tx: &mut Tx, mut new: Pull, opened_by: Option<&Actor>) -> Result<(), Fault> {
    let old = tx.get::<Pull>(&new.id)?;
    let links = |p: &Pull| if p.counts { p.closes.clone() } else { Vec::new() };
    let was = old.as_ref().map(links).unwrap_or_default();
    let is = links(&new);

    for ticket in &is {
        if tx.get::<Ticket>(ticket)?.is_none() {
            return Err(Fault::not_found("such ticket"));
        }
    }
    tx.put(&new)?;
    if is != was || old.as_ref().is_none_or(|o| o.after != new.after) {
        check(tx, &Change::Pull { pull: new.id.clone() })?;
    }

    let on_others = new.in_review() && !new.needs_work;
    let since = old.as_ref().and_then(|o| o.waiting_since);
    new.waiting_since = on_others.then(|| since.unwrap_or(tx.now()));
    let given_back = since.is_some() && !on_others;
    new.given_back_at = given_back.then(|| tx.now()).or(old.as_ref().and_then(|o| o.given_back_at));
    new.merged = match new.state {
        PullState::Merged => old.as_ref().and_then(|o| o.merged).or(Some(tx.seq())),
        _ => None,
    };
    tx.put(&new)?;

    for id in was.iter().chain(&is).collect::<BTreeSet<_>>() {
        if let Some(t) = tx.get::<Ticket>(id)? {
            // One that no longer closes it has nothing left to wait for here.
            let waiting_since = new.waiting_since.filter(|_| is.contains(id));
            crate::targets::review(tx, &t, &Pull { waiting_since, ..new.clone() })?;
        }
    }
    let supplied = on_others && old.as_ref().is_some_and(|o| o.in_review() && o.needs_work);
    let touched: BTreeSet<&String> = was.iter().chain(&is).collect();
    for id in touched {
        if let Some(who) = opened_by.filter(|_| new.in_review() && is.contains(id))
            && let Some(t) = tx.get::<Ticket>(id)?
            && tx.level_for(who, &t.scope())? >= Level::Write
        {
            life::opened_for_review(tx, id, &who.member)?;
        }
        if life::settle(tx, id, supplied && is.contains(id))? {
            ripple(tx, On::Ticket(id.clone()))?;
        }
    }
    let merged = |p: &Pull| p.state == PullState::Merged;
    if merged(&new) != old.as_ref().is_some_and(merged) {
        ripple(tx, On::Outside(OutsideKind::PullRequest, new.id))?;
    }
    Ok(())
}

/// What a pull request waits on through the tickets it closes: whatever holds them up, apart from
/// each other (TKT-7).
pub fn holds_up(v: &View, pull: &str) -> Result<BTreeSet<On>, Fault> {
    let own = v.get::<Pull>(&pull.to_owned())?.filter(|p| p.counts).map(|p| p.closes).unwrap_or_default();
    let mut all = BTreeSet::new();
    for t in &own {
        let waits = graph::waiting_on(t, &mut Stored(v))?.into_iter().map(|w| w.on);
        all.extend(waits.filter_map(|on| match on {
            Item::Ticket(t) if own.contains(&t) => None,
            Item::Ticket(t) => Some(On::Ticket(t)),
            Item::Pull(p) => Some(On::Outside(OutsideKind::PullRequest, p)),
        }));
    }
    Ok(all)
}

/// A merged pull request was reverted, so what it closed is open again (PLAN-10).
pub fn pull_reverted(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let Some(pull) = tx.get::<Pull>(&id.to_owned())?.filter(|p| p.counts) else { return Ok(()) };
    for t in &pull.closes {
        if let Some(t) = tx.get::<Ticket>(t)?.filter(|t| t.category == Category::Done)
            && crate::flow::Flow::of(tx, &t.team)?.reopen_on_revert
        {
            let why = format!("Pull request {}, which completed it, was reverted.", pull.id);
            life::reopen(tx, t, Some(why))?;
        }
    }
    Ok(())
}

/// A run or decision that tickets may wait on is new, or has changed.
pub fn changed(tx: &mut Tx, mut new: Outside) -> Result<(), Fault> {
    let old = tx.get::<Outside>(&new.key())?;
    new.began_at = old.as_ref().map_or(Some(tx.now()), |o| o.began_at);
    new.replaced_by = old.as_ref().and_then(|o| o.replaced_by.clone());
    let old = old.filter(|o| o.finished);
    let was = old.is_some();
    new.finished_at = new.finished.then(|| old.and_then(|o| o.finished_at).unwrap_or(tx.now()));
    tx.put(&new)?;
    if was == new.finished { Ok(()) } else { ripple(tx, On::Outside(new.kind, new.id)) }
}

/// A new decision takes the place of an earlier one. If nobody made that, whatever waited on it waits on this.
pub fn replaced(tx: &mut Tx, on: OutsideKind, old: &str, new: &str) -> Result<(), Fault> {
    let Some(o) = tx.get::<Outside>(&(on.name().into(), old.to_owned()))? else { return Ok(()) };
    let finished = o.finished;
    tx.put(&Outside { replaced_by: Some(new.to_owned()), ..o })?;
    if finished {
        return Ok(());
    }
    let waiting = tx.by::<Await>("on", &(on.name(), old), None, usize::MAX)?.items;
    for a in waiting {
        tx.remove(&a)?;
        tx.put(&Await { id: new.to_owned(), ..a })?;
    }
    Ok(())
}

/// What a repository tells whoever works in it was added or changed on its main branch.
pub fn guidance_changed(tx: &mut Tx, new: &crate::context::Guidance) -> Result<(), Fault> {
    tx.put(new)
}
pub fn guidance_removed(tx: &mut Tx, repository: &str, path: &str) -> Result<(), Fault> {
    match tx.get::<crate::context::Guidance>(&(Scope::repo(repository).0, path.to_owned()))? {
        Some(g) => tx.remove(&g),
        None => Ok(()),
    }
}

/// The evidence for an acceptance criterion changed (TKT-3).
pub fn support_changed(
    tx: &mut Tx,
    ticket: &str,
    criterion: &str,
    supported: bool,
    accepted: bool,
) -> Result<(), Fault> {
    let Some(mut t) = tx.get::<Ticket>(&ticket.to_owned())? else { return Ok(()) };
    let Some(c) = t.criteria.iter_mut().find(|c| c.id == criterion) else { return Ok(()) };
    if (c.supported, c.accepted) == (supported, accepted) {
        return Ok(());
    }
    (c.supported, c.accepted) = (supported, accepted);
    tx.put(&t)?;
    let e = said::SupportChanged { ticket: t.id.clone(), criterion: criterion.into(), supported, accepted };
    tx.emit(&t.scope(), &t.subject(), &e)?;
    if life::settle(tx, &t.id, false)? { ripple(tx, On::Ticket(t.id)) } else { Ok(()) }
}
