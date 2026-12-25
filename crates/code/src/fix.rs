//! A private copy of a repository, in which a vulnerability is fixed before anyone else knows of it
//! (CODE-20).
//!
//! The copy follows the original: a branch that both have is always where it is there. So nothing
//! but [`publish`] moves such a branch from here, and what is published was judged by the rules of
//! the original on exactly what was there. Who can see the copy is decided by whoever asks for it.

use crate::gate::{self, Merge, Move, Through, current};
use crate::large::{LargeFile, Pointer};
use crate::life::{bring, copy, store};
use crate::model::*;
use crate::ops::repos::give_name;
use ::rules::access::Visibility;
use kernel::record::index;
use kernel::*;
use objects::Kind;
use objects::Oid;
use serde::{Deserialize, Serialize};

/// That a repository is a private copy of another, for a fix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FixCopy {
    pub repo: String,
    pub of: String,
}
impl Record for FixCopy {
    const TABLE: &'static str = "fix_copy";
    type Key = String;
    fn key(&self) -> String {
        self.repo.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("of", (&self.of,))]
    }
}
const WHY: &str = "a private copy and its original are kept together, and only those who see it are told";

/// What this is a private copy of. Nothing for every other repository.
pub fn original(v: &View, repo: &str) -> Result<Option<Repo>, Fault> {
    v.as_system(WHY, |v| match v.get::<FixCopy>(&repo.to_owned())? {
        Some(f) => v.get::<Repo>(&f.of),
        None => Ok(None),
    })
}
/// The private copies of a repository.
pub fn copies(v: &View, repo: &str) -> Result<Vec<String>, Fault> {
    let all = v.as_system(WHY, |v| v.by::<FixCopy>("of", &(repo,), None, usize::MAX))?;
    Ok(all.items.into_iter().map(|f| f.repo).collect())
}
/// Whether someone can write where the code of this repository goes in the end. Being asked to help
/// with a fix is no reason to decide what is on a branch of the original.
pub fn may_write(v: &View, who: &Actor, repo: &str) -> Result<bool, Fault> {
    let there = original(v, repo)?.map(|o| v.level_for(who, &o.scope())).transpose()?;
    Ok(v.level_for(who, &Scope::repo(repo))? >= Level::Write && there.is_none_or(|l| l >= Level::Write))
}
/// That the actor may decide what is on the branches of this repository, and of its original.
pub fn require_write(v: &View, repo: &str) -> Result<(), Fault> {
    v.require(&Scope::repo(repo), Level::Write)?;
    match original(v, repo)? {
        Some(o) if v.level(&o.scope())? < Level::Write => Err(Fault::refuse(
            op::RefusalCode::Forbidden,
            "You can work on this fix, but not decide that it merges. Ask someone who can write in the repository it is for.",
        )),
        _ => Ok(()),
    }
}
pub(crate) fn no_copy(v: &View, repo: &str) -> Result<(), Fault> {
    match original(v, repo)? {
        None => Ok(()),
        Some(_) => Err(Fault::conflict(
            "This is a private copy in which a vulnerability is fixed, so it stays where it is and as private as it is.",
        )),
    }
}

/// Makes a private copy with all branches and tags. Nobody has access to it yet.
pub fn begin(tx: &mut Tx, of: &Repo) -> Result<Repo, Fault> {
    let id = tx.new_id();
    let r = tx.as_system(WHY, |tx| {
        // Names are seen where access is given, so this one does not say what it is a copy of.
        let name = give_name(tx, &id, &format!("private-fix-{id}"))?;
        let scope = Scope::repo(&id);
        tx.put_new_place(&Place { scope, name: name.clone(), visibility: Visibility::Private })?;
        let r = Repo {
            id: id.clone(),
            name,
            description: String::new(),
            default_branch: of.default_branch.clone(),
            state: RepoState::Active,
            created_by: tx.actor().author(),
            created_at: tx.now(),
            delete_merged: false,
        };
        tx.put(&r)?;
        tx.put(&FixCopy { repo: id.clone(), of: of.id.clone() })?;
        copy(tx, of, &r)?;
        Ok(r)
    })?;
    tx.emit(&r.scope(), &r.subject(), &Created { repo: id })?;
    // The workflows are read from there.
    if let Some(main) = tx.as_system(WHY, |tx| current(tx, &r, &format!("{HEADS}{}", r.default_branch)))? {
        gate::began(tx, &r, &main)?;
    }
    Ok(r)
}

/// What moved in a repository moves in its private copies.
pub(crate) fn follow(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let text = |k: &str| e.data[k].as_str().unwrap_or_default();
    let name = match e.kind.as_str() {
        BranchMoved::KIND | BranchDeleted::KIND => format!("{HEADS}{}", text("branch")),
        TagMoved::KIND | TagDeleted::KIND => format!("{TAGS}{}", text("tag")),
        _ => return Ok(()),
    };
    let all = copies(tx, text("repo"))?;
    if all.is_empty() {
        return Ok(());
    }
    tx.as_system(WHY, |tx| {
        let id = |k: &str| e.data[k].as_str().map(str::parse::<Oid>).transpose();
        let bad = |_| Fault::Broken("a branch moved to something that is no commit".into());
        let (from, to) = (id("from").map_err(bad)?, id("to").map_err(bad)?);
        let Some(of) = tx.get::<Repo>(&text("repo").to_owned())? else { return Ok(()) };
        for c in all {
            let Some(c) = tx.get::<Repo>(&c)?.filter(|c| c.state == RepoState::Active) else { continue };
            let now = current(tx, &c, &name)?.map(|r| r.target);
            // Someone made a branch of the same name for the fix, or the move came from there.
            if now != from || now == to {
                continue;
            }
            for p in tx.list::<Pack>(&(&of.id,), None, usize::MAX)?.items {
                if tx.get::<Pack>(&(c.id.clone(), p.hash.clone()))?.is_none() {
                    tx.put(&Pack { repo: c.id.clone(), ..p })?;
                }
            }
            let untrusted = current(tx, &of, &name)?.and_then(|r| r.origin.untrusted);
            gate::follow(tx, &c, &name, to, Merge { untrusted, ..Merge::default() })?;
        }
        Ok(())
    })
}

/// Whether a branch of the original is still where a fix was tested on top of it, and can be moved.
pub fn waits(v: &View, of: &Repo, branch: &str, onto: Oid) -> Result<bool, Fault> {
    let name = format!("{HEADS}{branch}");
    let there = current(v, of, &name)?.map(|r| r.target);
    Ok(of.state == RepoState::Active && there == Some(onto) && crate::mirror::decided_by(v, &of.id, &name)?.is_none())
}
/// Moves a branch of the original to a commit that a private copy has, which makes the fix public.
/// The caller has moved the same branch of the copy there, and the rules let it.
pub fn publish(tx: &mut Tx, from: &Repo, of: &Repo, m: &Move, through: &Merge) -> Result<(), Fault> {
    let Some(to) = m.to else { return Err(Fault::Broken("a fix deletes no branch".into())) };
    let made = bring(&from.reader(tx)?, &of.reader(tx)?, to)?;
    // Only what the published commits name. Other tries stay private.
    for p in made.iter().filter(|o| o.kind == Kind::Blob).filter_map(|o| Pointer::read(&o.data)) {
        if let Some(l) = tx.get::<LargeFile>(&(from.id.clone(), p.hash))? {
            tx.put(&LargeFile { repo: of.id.clone(), ..l })?;
        }
    }
    store(tx, of, &made)?;
    gate::move_ref(tx, of, m, &Through::Merge(through.clone())).map_err(|e| match e {
        // Its own copy was moved by the same rules a moment ago. Nothing of this may stay.
        Fault::Refused(r) => Fault::Broken(format!("a fix was refused after it had passed: {}", r.message)),
        e => e,
    })
}

/// Whether an event in a private copy only repeats what happens in the original, or would release
/// something.
pub fn is_echo(v: &View, place: &Scope, kind: &str, data: &serde_json::Value) -> Result<bool, Fault> {
    let Some(of) = place.0.strip_prefix("repo:").map(|r| original(v, r)).transpose()?.flatten() else {
        return Ok(false);
    };
    Ok(match kind {
        BranchMoved::KIND | BranchDeleted::KIND => {
            let name = format!("{HEADS}{}", data["branch"].as_str().unwrap_or_default());
            v.as_system(WHY, |v| current(v, &of, &name))?.is_some()
        }
        _ => ["tag.", "release.", "pull.merged", "queue.merged"].iter().any(|k| kind.starts_with(k)),
    })
}
