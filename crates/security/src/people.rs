//! Who can see a report: whoever wrote it, those who manage its repository, and those let in.

use crate::model::{FixMerged, Fixed, Report};
use code::Repo;
use code::model::RepoState;
use kernel::access::{LetIn, Place};
use kernel::*;
use std::collections::BTreeMap;

/// The name says nothing about the report, because places are listed where people give access.
pub(crate) fn place_of(r: &Report) -> Place {
    Place { scope: r.scope(), name: format!("Private report {}", r.id), visibility: Visibility::Private }
}

/// Gives access to a report and its fix to exactly those who should have it now, and takes it from
/// everyone else.
pub(crate) fn settle(tx: &mut Tx, r: &Report) -> Result<(), Fault> {
    tx.as_system("who sees a report follows from who manages its repository", |tx| {
        // A repository that was deleted takes its reports with it, until it is restored. What is in
        // a place that nobody described is hidden, also from administrators.
        let about = tx.get::<Place>(&Scope::repo(&r.repo).0)?;
        let mut sees: BTreeMap<Subject, Level> = BTreeMap::new();
        if about.is_some() {
            let managers = tx.list::<Grant>(&(&Scope::repo(&r.repo).0,), None, usize::MAX)?.items;
            let managers = managers.into_iter().filter(|g| g.level == Level::Manage);
            sees.extend(managers.map(|g| (g.subject, Level::Manage)));
        }
        let let_in = r.people.iter().map(|m| (m, Level::Write));
        let reporter = (&r.by.member, Level::Read);
        only(tx, about.is_some().then(|| place_of(r)), &r.scope(), sees.clone(), let_in.clone().chain([reporter]))?;

        // One that was deleted by itself stays so.
        let Some(copy) = r.fix.as_ref() else { return Ok(()) };
        let Some(copy) = tx.get::<Repo>(copy)?.filter(|c| !matches!(c.state, RepoState::Deleted)) else {
            return Ok(());
        };
        let scope = copy.scope();
        let place =
            about.as_ref().map(|_| Place { scope: scope.clone(), name: copy.name, visibility: Visibility::Private });
        // To have reported something in private code is no reason to go on reading that code.
        let reporter = about.is_some_and(|p| p.visibility == Visibility::Public).then_some(reporter);
        only(tx, place, &scope, sees, let_in.chain(reporter))
    })
}
/// Gives a place to these and nobody else. Without one, it is hidden from everyone.
fn only<'a>(
    tx: &mut Tx,
    place: Option<Place>,
    scope: &Scope,
    mut wanted: BTreeMap<Subject, Level>,
    people: impl Iterator<Item = (&'a String, Level)>,
) -> Result<(), Fault> {
    let mut outside = Vec::new();
    let there = tx.get::<Place>(&scope.0)?;
    if let Some(place) = place {
        if there.is_none() {
            tx.put(&place)?;
        }
        for (m, level) in people {
            let who = tx.get::<Member>(m)?;
            if who.is_some_and(|w| w.role == Role::Outsider && w.active) {
                outside.push(m.clone());
            }
            // It counts from the day on which they join.
            let has = wanted.entry(Subject::Member(m.clone())).or_insert(level);
            *has = level.max(*has);
        }
    } else if let Some(there) = there {
        tx.remove(&there)?;
    }
    for l in tx.list::<LetIn>(&(&scope.0,), None, usize::MAX)?.items {
        if !outside.contains(&l.member) {
            tx.remove(&l)?;
        }
    }
    for member in outside {
        tx.put(&LetIn { scope: scope.clone(), member })?;
    }
    for g in tx.list::<Grant>(&(&scope.0,), None, usize::MAX)?.items {
        match wanted.get(&g.subject) {
            Some(level) if *level == g.level => drop(wanted.remove(&g.subject)),
            Some(_) => {}
            None => tx.remove(&g)?,
        }
    }
    wanted.into_iter().try_for_each(|(subject, level)| tx.put(&Grant { scope: scope.clone(), subject, level }))
}

/// The report whose fix is made in this repository.
pub fn fixed_in(v: &View, repo: &str) -> Result<Option<Report>, Fault> {
    let found =
        v.as_system("the caller sees the copy, or is told nothing", |v| v.by::<Report>("fix", &(repo,), None, 1))?;
    Ok(found.items.into_iter().next())
}

/// When someone starts or stops managing a repository, they see its reports, or no longer do. And
/// what merges in the private copy of a repository is fixed.
pub(crate) fn react(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let Some(repo) = e.scope.0.strip_prefix("repo:").map(str::to_owned) else { return Ok(()) };
    match e.kind.as_str() {
        "pull.merged" => return merged(tx, &repo, e),
        "access.given" | "repository.deleted" | "repository.restored" | "repository.visibility_changed" => {}
        _ => return Ok(()),
    }
    for closed in [false, true] {
        let all = tx.as_system("only who can see them changes", |tx| {
            tx.by::<Report>("repo", &(&repo, closed), None, usize::MAX)
        })?;
        all.items.iter().try_for_each(|r| settle(tx, r))?;
    }
    fixed_in(tx, &repo)?.map_or(Ok(()), |r| settle(tx, &r))
}
fn merged(tx: &mut Tx, copy: &str, e: &Event) -> Result<(), Fault> {
    let Some(of) = code::fix::original(tx, copy)? else { return Ok(()) };
    let Some(mut r) = fixed_in(tx, copy)? else { return Ok(()) };
    let text = |k: &str| e.data[k].as_str().unwrap_or_default().to_owned();
    let (branch, commit) = (text("into"), text("commit"));
    // A branch that only the copy has is a step on the way.
    let public = tx.as_system("whether it is a branch of the original too", |tx| {
        code::gate::current(tx, &of, &format!("{}{branch}", code::model::HEADS))
    })?;
    if public.is_none() {
        return Ok(());
    }
    r.fixed.retain(|f| f.branch != branch);
    r.fixed.push(Fixed { branch: branch.clone(), commit: commit.clone(), at: tx.now() });
    tx.as_system("what merged is what decides", |tx| tx.put(&r))?;
    let main = branch == of.default_branch;
    tx.emit(&r.scope(), &r.subject(), &FixMerged { report: r.id.clone(), branch, commit })?;
    if main { crate::advisories::with_the_fix(tx, r) } else { Ok(()) }
}
