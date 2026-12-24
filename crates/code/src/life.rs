//! What happens to a repository as a whole: copies of it (CODE-7), who can see it (CODE-2), and
//! its name, its archive and its end (CODE-16).

use crate::accept::Accepted;
use crate::checks::CheckResult;
use crate::gate::{self, HEADS_AND_TAGS};
use crate::large::{FileLock, LargeFile};
use crate::mirror::Mirror;
use crate::model::*;
use crate::packs::{Packs, Reader, fault};
use crate::search;
use crate::secrets::Credential;
use crate::transfer::{MovedTo, Offer};
use ::rules::access::Visibility;
use kernel::access::Copy;
use kernel::record::index;
use kernel::trust::Untrusted;
use kernel::*;
use objects::{Object, Oid, Source, pack::refers_to};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;

/// That a repository began as a copy of another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Fork {
    pub repo: String,
    pub of: String,
    pub by: String,
}
impl Record for Fork {
    const TABLE: &'static str = "fork";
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
/// What a repository is a copy of, whether or not whoever asks can see that.
pub fn copied_from(v: &View, repo: &str) -> Result<Option<Fork>, Fault> {
    v.as_system("callers show it only to those who can see the original", |v| v.get::<Fork>(&repo.to_owned()))
}
/// How open something is. Greater is more open.
pub(crate) fn openness(v: Visibility) -> u8 {
    match v {
        Visibility::Sealed => 0,
        Visibility::Private => 1,
        Visibility::Organization => 2,
        Visibility::Public => 3,
    }
}
pub(crate) fn place(v: &View, repo: &str) -> Result<Place, Fault> {
    let found =
        v.as_system("what is decided with it is shown by the caller", |v| v.get::<Place>(&Scope::repo(repo).0))?;
    found.ok_or_else(|| Fault::not_found("such repository"))
}

/// Puts the code of one repository in another that was just made and has none.
pub(crate) fn copy(tx: &mut Tx, from: &Repo, to: &Repo) -> Result<(), Fault> {
    let (packs, refs, large) = (
        tx.list::<Pack>(&(&from.id,), None, usize::MAX)?.items,
        tx.list::<Ref>(&(&from.id,), None, usize::MAX)?.items,
        tx.list::<LargeFile>(&(&from.id,), None, usize::MAX)?.items,
    );
    let (by, now) = (tx.actor().author(), tx.now());
    let mut new = Vec::new();
    for r in refs.into_iter().filter(|r| HEADS_AND_TAGS.iter().any(|p| r.name.starts_with(p))) {
        let mut origin = tx.origin(&to.scope(), &[&r.target.to_string()], None)?;
        // Copying code is no reason to rely on it.
        if !tx.is_trusted(&from.scope(), &r.origin)? {
            origin.untrusted = origin.untrusted.or(r.origin.untrusted).or(Some(Untrusted::Author));
        }
        let id = Some(tx.new_id());
        new.push(Ref { repo: to.id.clone(), moved_by: by.clone(), moved_at: now, origin, id, ..r });
    }
    tx.as_system("whoever can read code can have a copy of it", |tx| {
        for p in packs {
            // Credentials are looked for again: what was allowed there was not allowed here.
            tx.put(&Pack { repo: to.id.clone(), looked: 0, ..p })?;
        }
        for r in &new {
            tx.put(r)?;
        }
        for l in large {
            tx.put(&LargeFile { repo: to.id.clone(), ..l })?;
        }
        Ok(())
    })?;
    search::soon(tx, to)
}

/// Everything a commit in one repository needs that another one does not have yet.
pub fn bring(from: &Reader, to: &Reader, tip: Oid) -> Result<Vec<Object>, Fault> {
    /// Little enough to hold in memory.
    const MOST: usize = 100_000;
    let (mut open, mut seen, mut out) = (vec![tip], BTreeSet::from([tip]), Vec::new());
    while let Some(id) = open.pop() {
        if to.kind(id)?.is_some() {
            continue;
        }
        let o = from.need(id).map_err(fault)?;
        open.extend(refers_to(&o).map_err(fault)?.into_iter().filter(|i| seen.insert(*i)));
        out.push(o);
        if out.len() > MOST {
            return Err(Fault::invalid(
                "This is more than 100,000 new files and commits. Fetch them with Git from one repository and push them to the other.",
            ));
        }
    }
    Ok(out)
}
/// Puts objects in a repository, for a move that comes next in the same operation.
pub(crate) fn store(tx: &mut Tx, repo: &Repo, made: &[Object]) -> Result<(), Fault> {
    if made.is_empty() {
        return Ok(());
    }
    crate::secrets::made(tx, repo, made)?;
    let pack = tx.service::<Arc<Packs>>()?.keep(&repo.id, made)?;
    tx.as_system("they belong to a move that is judged next", |tx| tx.put(&pack))
}

/// The objects of two repositories, for whoever can read both.
pub(crate) struct Both<'a>(pub &'a Reader, pub &'a Reader);
impl Source for Both<'_> {
    fn object(&self, id: Oid) -> objects::Result<Option<Object>> {
        Ok(match self.0.object(id)? {
            None => self.1.object(id)?,
            some => some,
        })
    }
}

/// A deleted repository, with what it takes to bring it back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Deleted {
    pub repo: String,
    pub name: String,
    #[serde(with = "kernel::access::names::visibility")]
    pub visibility: Visibility,
    pub grants: Vec<Grant>,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    /// When it goes for good.
    pub until: u64,
}
impl Record for Deleted {
    const TABLE: &'static str = "deleted_repo";
    type Key = String;
    fn key(&self) -> String {
        self.repo.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
pub(crate) const PURGE: &str = "code.purge";
const KEPT: u64 = 30 * 24 * 3_600_000;

/// Takes a repository away from everyone, with everything about it, and keeps it for 30 days.
pub(crate) fn delete(tx: &mut Tx, repo: Repo) -> Result<Deleted, Fault> {
    let (scope, subject) = (repo.scope(), repo.subject());
    let place = place(tx, &repo.id)?;
    let e = RepoDeleted { repo: repo.id.clone() };
    // Before nobody can see it any more, so that whoever follows it hears of this.
    tx.emit(&scope, &subject, &e)?;
    let d = tx.as_system("whoever manages it decided so", |tx| {
        let grants = tx.list::<Grant>(&(&scope.0,), None, usize::MAX)?.items;
        let d = Deleted {
            repo: repo.id.clone(),
            name: repo.name.clone(),
            visibility: place.visibility,
            grants,
            by: tx.actor().author(),
            at: tx.now(),
            until: tx.now() + KEPT,
        };
        for g in &d.grants {
            tx.remove(g)?;
        }
        // Without it, the place is closed to everyone, and so is all that is in it.
        tx.remove(&place)?;
        tx.put(&d)?;
        tx.put(&Repo { state: RepoState::Deleted, ..repo })?;
        Ok(d)
    })?;
    tx.at(PURGE, &scope, json!({ "repo": d.repo, "at": d.at }), d.until)?;
    Ok(d)
}
/// Whether the actor could manage a repository before it was deleted.
pub(crate) fn managed(v: &View, d: &Deleted) -> Result<bool, Fault> {
    if v.level(&Scope::org())? >= Level::Manage {
        return Ok(true);
    }
    let me = v.actor().member.clone();
    if me.is_empty() {
        return Ok(false);
    }
    // The limits of a token hold here too.
    if v.level(&Scope::member(&me))? < Level::Write {
        return Ok(false);
    }
    let subjects: Vec<Subject> =
        d.grants.iter().filter(|g| g.level >= Level::Manage).map(|g| g.subject.clone()).collect();
    gate::includes(v, &subjects, &me)
}
pub(crate) fn restore(tx: &mut Tx, d: Deleted) -> Result<Repo, Fault> {
    let r = tx.as_system("checked by the caller", |tx| {
        let r = tx.get::<Repo>(&d.repo)?.ok_or_else(|| Fault::not_found("such repository"))?;
        let away = tx.get::<MovedTo>(&r.id)?.is_some();
        let r = Repo { state: if away { RepoState::Moved } else { RepoState::Active }, ..r };
        tx.put(&r)?;
        tx.put(&Place { scope: r.scope(), name: r.name.clone(), visibility: d.visibility })?;
        for g in &d.grants {
            tx.put(g)?;
        }
        tx.remove(&d)?;
        Ok(r)
    })?;
    tx.emit(&r.scope(), &r.subject(), &RepoRestored { repo: r.id.clone() })?;
    search::soon(tx, &r)?;
    Ok(r)
}

/// Removes some of the records of a kind that belong to a repository. Says how many.
fn clear<R: Record>(tx: &mut Tx, repo: &str, most: usize) -> Result<usize, Fault> {
    let all = tx.list::<R>(&(repo,), None, most)?.items;
    for r in &all {
        tx.remove(r)?;
    }
    Ok(all.len())
}
type Step = fn(&mut Tx, &str, usize) -> Result<usize, Fault>;
/// When the 30 days are over. A little at a time, so that nobody has to wait for it.
pub(crate) fn purge(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    const MOST: usize = 2000;
    let id = payload["repo"].as_str().unwrap_or_default().to_owned();
    let Some(d) = tx.get::<Deleted>(&id)?.filter(|d| json!(d.at) == payload["at"]) else { return Ok(()) };
    let steps: [Step; 19] = [
        crate::advice::forget,
        clear::<Pack>,
        clear::<Ref>,
        clear::<Rule>,
        clear::<RuleVersion>,
        clear::<Trial>,
        crate::releases::forget,
        clear::<LargeFile>,
        clear::<FileLock>,
        clear::<Accepted>,
        clear::<crate::brought::Brought>,
        clear::<CheckResult>,
        clear::<Credential>,
        search::forget,
        crate::parts::forget,
        crate::map::forget,
        crate::packs::forget,
        clear::<Mirror>,
        clear::<Fork>,
    ];
    let mut left = MOST;
    for step in steps {
        left -= step(tx, &id, left)?.min(left);
        if left == 0 {
            tx.at(PURGE, &Scope::repo(&id), payload.clone(), tx.now())?;
            return Ok(());
        }
    }
    for n in tx.by::<RepoName>("repo", &(&id,), None, usize::MAX)?.items {
        tx.remove(&n)?;
    }
    if let Some(c) = tx.get::<Copy>(&Scope::repo(&id).0)? {
        tx.remove(&c)?;
    }
    if let Some(r) = tx.get::<Repo>(&id)? {
        tx.remove(&r)?;
    }
    if let Some(f) = tx.get::<crate::fix::FixCopy>(&id)? {
        tx.remove(&f)?;
    }
    if let Some(m) = tx.get::<MovedTo>(&id)? {
        tx.remove(&m)?;
    }
    if let Some(o) = tx.get::<Offer>(&id)? {
        tx.remove(&o)?;
    }
    // Nobody could see its private copies any more.
    for c in crate::fix::copies(tx, &id)? {
        if let Some(mut r) = tx.get::<Repo>(&c)? {
            r.state = RepoState::Deleted;
            let (by, at) = (tx.actor().author(), tx.now());
            let (repo, name) = (r.id.clone(), r.name.clone());
            tx.put(&r)?;
            tx.put(&Deleted { repo, name, visibility: Visibility::Private, grants: vec![], by, at, until: at })?;
            tx.at(PURGE, &Scope::repo(&c), json!({ "repo": c, "at": at }), at)?;
        }
    }
    tx.remove(&d)
}
