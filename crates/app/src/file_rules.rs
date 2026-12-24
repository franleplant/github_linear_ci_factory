//! Rules that a repository keeps in files: who owns its code, and which of it is critical (FAC-28).
//!
//! They are changed like code, so nobody fills in a reason for them. What the pull request said is the
//! reason, and whoever accepted the change to the rules agreed to it. For what was pushed without one,
//! it is what the commit says. If that says nothing, whoever can change the rule is asked for a reason.

use ::pulls::Pull;
use code::critical::{self, MarkedPart};
use code::gate::{CRITICAL, OWNERS};
use code::model::{HEADS, Ref, Repo, RepoState};
use code::owners;
use code::packs::Reader;
use kernel::tx::Happened;
use kernel::*;
use objects::{Oid, Source, walk};
use rulebook::{About, Brought, Kind, Reads, Rule};
use serde_json::Value;
use std::collections::BTreeSet;

const OWNED: &str = "code_owners";
const MARKED: &str = "critical_code";
/// The most lines of a file that are read out.
const LINES: usize = 50;

pub const OWNERS_OF_CODE: Kind = Kind { name: OWNED, ops: &[], about, set, now, copy: None };
pub const CRITICAL_CODE: Kind = Kind { name: MARKED, ops: &[], about, set, now, copy: None };

fn about(_: &View, _: &str, _: &Value) -> Result<About, Fault> {
    Err(in_a_file())
}
fn set(_: &mut Tx, _: &str, _: Value) -> Result<String, Fault> {
    Err(in_a_file())
}
fn in_a_file() -> Fault {
    Fault::invalid("This rule is in a file of the repository. Propose a pull request that changes the file.")
}
fn now(v: &View, r: &Rule) -> Result<Reads, Fault> {
    let (Some(repo), Some((kind, _))) = (r.place.0.strip_prefix("repo:"), r.id.split_once(':')) else {
        return Ok(Reads::default());
    };
    let Some(repo) = v.get::<Repo>(&repo.to_owned())? else { return Ok(Reads::default()) };
    let Some(at) = tip(v, &repo)? else { return Ok(Reads::default()) };
    let s = Reader::open(v, &repo.id)?;
    let (title, file, mut says) = if kind == OWNED {
        let all = owners::read(v, &s, tree(&s, at)?)?;
        let mut says = Vec::new();
        for l in all.lines.iter().take(LINES) {
            says.push(owned(v, l)?);
        }
        (format!("Who owns the code of {}", repo.name), all.file.unwrap_or_default(), says)
    } else {
        let all = critical::read(&s, at)?.marks;
        (format!("Critical code of {}", repo.name), CRITICAL.to_owned(), all.iter().take(LINES).map(marked).collect())
    };
    if says.len() == LINES {
        says.push("There can be more in the file.".into());
    }
    Ok(Reads { title, says, address: format!("/code/{}/files/{file}", repo.name) })
}
fn owned(v: &View, l: &owners::Owned) -> Result<String, Fault> {
    let mut names = Vec::new();
    for o in &l.owners {
        names.push(match o {
            Subject::Member(m) => v.get::<Member>(m)?.map(|m| m.name),
            Subject::Team(t) => v.get::<Place>(&Scope::team(t).0)?.map(|p| p.name),
        });
    }
    let names: Vec<String> = names.into_iter().map(|n| n.unwrap_or_else(|| "someone you cannot see".into())).collect();
    Ok(if names.is_empty() {
        format!("Nobody owns {}.", l.pattern)
    } else {
        format!("{} is owned by {}.", l.pattern, names.join(", "))
    })
}
fn marked(m: &critical::CriticalMark) -> String {
    let what = match &m.part {
        MarkedPart::All => m.pattern.clone(),
        MarkedPart::Symbol(s) => format!("{s} in {}", m.pattern),
        MarkedPart::Lines { range, .. } => format!("Lines {} to {} of {}", range.from, range.to, m.pattern),
    };
    if m.reason.is_empty() {
        format!("{what} is critical.")
    } else {
        format!("{what} is critical: {}.", m.reason.trim_end_matches('.'))
    }
}

fn tip(v: &View, repo: &Repo) -> Result<Option<Oid>, Fault> {
    Ok(v.get::<Ref>(&(repo.id.clone(), format!("{HEADS}{}", repo.default_branch)))?.map(|r| r.target()))
}
fn tree(s: &Reader, commit: Oid) -> Result<Oid, Fault> {
    Ok(s.commit(commit).map_err(code::packs::fault)?.tree)
}
/// The contents of the file that counts, if there is one.
fn contents(s: &Reader, commit: Oid, kind: &str) -> Result<Option<Oid>, Fault> {
    let tree = tree(s, commit)?;
    let files: &[&str] = if kind == OWNED { &OWNERS } else { &[CRITICAL] };
    for f in files {
        if let Some(e) = walk::at_path(s, tree, f).map_err(code::packs::fault)? {
            return Ok(Some(e.id));
        }
    }
    Ok(None)
}

pub fn connect(r: Registry) -> Registry {
    r.follower("file_rules", wants, hear)
}
fn wants(_: &View, e: &Event) -> Result<bool, Fault> {
    Ok(e.kind == "branch.moved")
}
/// The default branch moved. Whatever it now says about owners and critical code holds from here on.
fn hear(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    let text = |k: &str| e.data[k].as_str().unwrap_or_default();
    let Some(repo) = tx.get::<Repo>(&text("repo").to_owned())?.filter(|r| r.state == RepoState::Active) else {
        return Ok(());
    };
    let Ok(to) = text("to").parse::<Oid>() else { return Ok(()) };
    if text("branch") != repo.default_branch {
        return Ok(());
    }
    let from = text("from").parse::<Oid>().ok();
    let s = Reader::open(tx, &repo.id)?;
    for kind in [OWNED, MARKED] {
        let was = from.map(|f| contents(&s, f, kind)).transpose()?.flatten();
        let is = contents(&s, to, kind)?;
        let id = format!("{kind}:{}", repo.id);
        if was == is && (is.is_none() || tx.get::<Rule>(&id)?.is_some()) {
            continue;
        }
        let (mut reason, mut by, mut agreed_by) = (None, h.actor.author(), None);
        if tx.get::<Member>(&by.member)?.is_some_and(|m| m.is_active_person()) {
            agreed_by = Some(by.member.clone());
        }
        if let Some(p) = came_with(tx, &s, (&repo, from, to), kind)? {
            let who = p.rules_accepted.as_ref().map(|a| a.by.member.clone());
            agreed_by = who.or(p.landed.as_ref().map(|l| l.by.member.clone()));
            reason = Some(if p.description.trim().is_empty() { p.title.clone() } else { p.description.clone() });
            by = p.author;
        } else {
            reason = Some(said_by_commit(&s, (from, to), kind)?);
        }
        let b = Brought { id, place: repo.scope(), removed: is.is_none(), reason, by, agreed_by };
        rulebook::brought(tx, b)?;
    }
    Ok(())
}
/// What the commit says that changed the file last, out of those that were pushed.
fn said_by_commit(s: &Reader, (from, to): (Option<Oid>, Oid), kind: &str) -> Result<String, Fault> {
    let is = contents(s, to, kind)?;
    let mut at = s.commit(to).map_err(code::packs::fault)?;
    for _ in 0..LINES {
        let Some(before) = at.parents.first().copied().filter(|p| Some(*p) != from) else { break };
        if contents(s, before, kind)? != is {
            break;
        }
        at = s.commit(before).map_err(code::packs::fault)?;
    }
    Ok(at.message)
}
/// The pull request that changed the file, out of those that landed with this move.
fn came_with(
    v: &View,
    s: &Reader,
    (repo, from, to): (&Repo, Option<Oid>, Oid),
    kind: &str,
) -> Result<Option<Pull>, Fault> {
    let mut seen = BTreeSet::new();
    let mut at = Some(to);
    // Several can land at once, one after the other on the branch.
    while let Some(commit) = at.filter(|c| Some(*c) != from && seen.insert(*c) && seen.len() <= LINES) {
        let landed = v.by::<Pull>("landed", &(&repo.id, &commit.to_string()), None, 1)?.items.pop();
        let Some(p) = landed else { return Ok(None) };
        let before = p.landed.as_ref().map(|l| l.before);
        if before.map(|b| contents(s, b, kind)).transpose()?.flatten() != contents(s, commit, kind)? {
            return Ok(Some(p));
        }
        at = before;
    }
    Ok(None)
}
