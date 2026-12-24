//! Who can see a report: whoever wrote it, those who manage its repository, and those let in.

use crate::model::Report;
use kernel::access::{LetIn, Place};
use kernel::*;
use std::collections::BTreeMap;

/// The name says nothing about the report, because places are listed where people give access.
pub(crate) fn place_of(r: &Report) -> Place {
    Place { scope: r.scope(), name: format!("Private report {}", r.id), visibility: Visibility::Private }
}

/// Gives access to a report to exactly those who should have it now, and takes it from everyone else.
pub(crate) fn settle(tx: &mut Tx, r: &Report) -> Result<(), Fault> {
    tx.as_system("who sees a report follows from who manages its repository", |tx| {
        let place = r.scope();
        let mut wanted: BTreeMap<Subject, Level> = BTreeMap::new();
        let mut outside = Vec::new();
        // A repository that was deleted takes its reports with it, until it is restored. What is in
        // a place that nobody described is hidden, also from administrators.
        let there = tx.get::<Place>(&place.0)?;
        if tx.get::<Place>(&Scope::repo(&r.repo).0)?.is_none() {
            there.map_or(Ok(()), |p| tx.remove(&p))?;
        } else {
            if there.is_none() {
                tx.put(&place_of(r))?;
            }
            let managers = tx.list::<Grant>(&(&Scope::repo(&r.repo).0,), None, usize::MAX)?.items;
            let managers = managers.into_iter().filter(|g| g.level == Level::Manage);
            wanted.extend(managers.map(|g| (g.subject, Level::Manage)));
            let people = r.people.iter().map(|m| (m, Level::Write));
            for (m, level) in people.chain([(&r.by.member, Level::Read)]) {
                let who = tx.get::<Member>(m)?;
                if who.is_some_and(|w| w.role == Role::Outsider && w.active) {
                    outside.push(m.clone());
                }
                // It counts from the day on which they join.
                let has = wanted.entry(Subject::Member(m.clone())).or_insert(level);
                *has = level.max(*has);
            }
        }
        for l in tx.list::<LetIn>(&(&place.0,), None, usize::MAX)?.items {
            if !outside.contains(&l.member) {
                tx.remove(&l)?;
            }
        }
        for member in outside {
            tx.put(&LetIn { scope: place.clone(), member })?;
        }
        for g in tx.list::<Grant>(&(&place.0,), None, usize::MAX)?.items {
            match wanted.get(&g.subject) {
                Some(level) if *level == g.level => drop(wanted.remove(&g.subject)),
                Some(_) => {}
                None => tx.remove(&g)?,
            }
        }
        wanted.into_iter().try_for_each(|(subject, level)| tx.put(&Grant { scope: place.clone(), subject, level }))
    })
}

/// When someone starts or stops managing a repository, they see its reports, or no longer do.
pub(crate) fn react(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if !["access.given", "repository.deleted", "repository.restored"].contains(&e.kind.as_str()) {
        return Ok(());
    }
    let Some(repo) = e.scope.0.strip_prefix("repo:").map(str::to_owned) else { return Ok(()) };
    for closed in [false, true] {
        let all = tx.as_system("only who can see them changes", |tx| {
            tx.by::<Report>("repo", &(&repo, closed), None, usize::MAX)
        })?;
        all.items.iter().try_for_each(|r| settle(tx, r))?;
    }
    Ok(())
}
