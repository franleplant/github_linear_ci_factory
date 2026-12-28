//! Releases (CODE-12): a tag with notes, files to download, and what went into it.

use crate::brought::{self, Included, Merge};
use crate::gate::{self, Move, Through, current};
use crate::model::{Pack, ReleaseChanged, ReleasePublished, Repo, TAGS};
use crate::ops::releases::{ReleasedPlace, ReleasedWith};
use crate::packs::{Packs, Reader, fault};
use crate::{commits, signing};
use ::files as kept;
use kernel::record::index;
use kernel::*;
use objects::{Commit, Kind, Object, Oid, Tag, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Release {
    pub id: String,
    pub repo: String,
    pub tag: String,
    pub title: String,
    /// Markdown.
    pub notes: String,
    pub files: Vec<kept::File>,
    /// Try it before others rely on it.
    pub early: bool,
    /// The commit it is made of. Absent for a draft whose tag does not exist yet.
    pub commit: Option<Oid>,
    /// The release that it says what changed since.
    pub since: Option<String>,
    /// The merged pull requests in it, as they were when it was published. For a draft, what it
    /// would have now.
    pub pulls: Vec<Included>,
    /// How many commits in it came without a pull request.
    #[serde(default)]
    pub others: u64,
    pub made_by: Author,
    /// Milliseconds since 1970.
    pub made_at: u64,
    /// Absent for a draft, which only those who can write see.
    pub published_at: Option<u64>,
    pub origin: Origin,
}
impl Record for Release {
    const TABLE: &'static str = "release";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let brings = self.pulls.iter().map(|p| index("brings", (&p.subject, self.made_at)));
        std::iter::once(index("tag", (&self.repo, &self.tag))).chain(brings).collect()
    }
}

/// More history than this is not looked at for one release.
const MOST: usize = 5000;

pub(crate) struct Contents {
    pub pulls: Vec<Included>,
    /// Commits that came in without a pull request, newest first.
    pub others: Vec<(Oid, Commit)>,
}
/// What is in `to` and not in `since`.
pub(crate) fn contents(v: &View, repo: &Repo, s: &Reader, to: Oid, since: Option<Oid>) -> Result<Contents, Fault> {
    let old: Vec<Oid> = since.into_iter().collect();
    let new = walk::log(s, &[to], &old, 0, MOST).map_err(fault)?;
    let ids: Vec<Oid> = new.iter().map(|(id, _)| *id).collect();
    let by = brought::of(v, repo, &ids)?;
    // Newest first, as the commits are, and each once.
    let mut listed = BTreeSet::new();
    let pulls = ids.iter().filter_map(|id| by.get(&id.to_string())).filter(|i| listed.insert(i.subject.clone()));
    let mut pulls: Vec<Included> = pulls.cloned().collect();
    crate::notes::sort(&mut pulls);
    let others = new.into_iter().filter(|(id, c)| !by.contains_key(&id.to_string()) && c.parents.len() < 2).collect();
    Ok(Contents { pulls, others })
}

/// Removes some of a repository's releases, with their files. Says how many.
pub(crate) fn forget(tx: &mut Tx, repo: &str, most: usize) -> Result<usize, Fault> {
    let all = tx.list::<Release>(&(repo,), None, most)?.items;
    for r in &all {
        for f in &r.files {
            kept::remove(tx, &f.id)?;
        }
        tx.remove(r)?;
    }
    Ok(all.len())
}

/// Published releases, newest first, then drafts for those who can write.
pub(crate) fn all(v: &View, repo: &Repo) -> Result<Vec<Release>, Fault> {
    let mut all = v.list::<Release>(&(&repo.id,), None, 1000)?.items;
    let writes = v.level(&repo.scope())? >= Level::Write;
    all.retain(|r| r.published_at.is_some() || writes);
    all.sort_by_key(|r| (r.published_at.is_some(), std::cmp::Reverse(r.published_at.unwrap_or(r.made_at))));
    Ok(all)
}
/// The published ones of a repository, newest first. None if the reader cannot see it.
pub fn published(v: &View, repo: &str) -> Result<Vec<Release>, Fault> {
    let Some(repo) = v.get::<Repo>(&repo.to_owned())? else { return Ok(Vec::new()) };
    let mut all = all(v, &repo)?;
    all.retain(|r| r.published_at.is_some());
    Ok(all)
}
/// The last published release that this commit has everything of. One for everyone says what is new
/// since the last one for everyone, so for that early versions do not count. With a tag, one of this very commit does not count either: both
/// say the same. Without one, there is nothing new since.
pub(crate) fn before(
    v: &View,
    repo: &Repo,
    s: &Reader,
    to: Oid,
    not: &str,
    early: bool,
) -> Result<Option<Release>, Fault> {
    let counts = |r: &Release| r.published_at.is_some() && r.tag != not && (early || !r.early);
    for r in all(v, repo)?.into_iter().filter(counts) {
        if let Some(c) = r.commit
            && (c != to || not.is_empty())
            && walk::is_ancestor(s, c, to).map_err(fault)?
        {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

pub(crate) fn tagged(v: &View, repo: &Repo, s: &Reader, tag: &str) -> Result<Option<Oid>, Fault> {
    let r = current(v, repo, &format!("{TAGS}{tag}"))?;
    r.map(|r| crate::ops::browse::peel(s, r.target())).transpose()
}

/// Makes the tag of a release, signed, with its title.
fn make_tag(tx: &mut Tx, repo: &Repo, name: &str, title: &str, at: Oid) -> Result<(), Fault> {
    let tagger = Some(commits::actor(tx, tx.now())?);
    let message = title.trim_end().to_owned() + "\n";
    let mut t = Tag { target: at, kind: Kind::Commit, name: name.into(), tagger, message, signature: None };
    t.signature = signing::sign(tx, &Object::from_tag(&t).data)?;
    let o = Object::from_tag(&t);
    let id = o.id();
    crate::secrets::made(tx, repo, std::slice::from_ref(&o))?;
    let pack = tx.service::<Arc<Packs>>()?.keep(&repo.id, &[o])?;
    tx.put(&Pack { looked: crate::secrets::LOOKED, ..pack })?;
    gate::move_ref(tx, repo, &Move { name: format!("{TAGS}{name}"), from: None, to: Some(id) }, &Through::Push)
}

/// Makes a draft into a release that everyone who can read the repository sees. `at` is where to
/// put the tag if there is none yet.
pub(crate) fn publish(tx: &mut Tx, repo: &Repo, mut r: Release, at: Option<Oid>) -> Result<Release, Fault> {
    let s = repo.reader(tx)?;
    let commit = match (tagged(tx, repo, &s, &r.tag)?, at) {
        (Some(c), None) => c,
        (Some(c), Some(a)) if a == c => c,
        (Some(_), Some(_)) => {
            return Err(Fault::conflict(format!(
                "{} is another commit already. Choose another tag, or leave out where it is.",
                r.tag
            )));
        }
        (None, at) => {
            let at = at.ok_or_else(|| {
                Fault::invalid(format!("There is no tag {}. Say which branch or commit to release.", r.tag))
            })?;
            make_tag(tx, repo, &r.tag, &r.title, at)?;
            at
        }
    };
    let last = before(tx, repo, &s, commit, &r.tag, r.early)?;
    let old = last.as_ref().and_then(|l| l.commit);
    // All of them are kept, and each reader is shown what they may see.
    let c = tx.as_system("shown filtered", |tx| contents(tx, repo, &s, commit, old))?;
    (r.pulls, r.others) = (c.pulls, c.others.len() as u64);
    r.since = last.map(|l| l.id);
    r.commit = Some(commit);
    r.published_at = Some(tx.now());
    tx.put(&r)?;
    let e = ReleasePublished { repo: repo.id.clone(), release: r.id.clone(), tag: r.tag.clone(), commit };
    tx.emit(&repo.scope(), &subject(&r), &e)?;
    Ok(r)
}
pub(crate) fn save(tx: &mut Tx, r: &Release) -> Result<(), Fault> {
    tx.put(r)?;
    let e = ReleaseChanged { repo: r.repo.clone(), release: r.id.clone() };
    tx.emit(&r.scope(), &subject(r), &e)
}
pub fn subject(r: &Release) -> String {
    format!("release:{}/{}", r.repo, r.id)
}

/// Whether anyone can have what merged, by the versions of the repositories it merged into. Those
/// without a release are left out: there it is there for everyone once it is merged.
pub fn with(v: &View, about: &str) -> Result<Vec<ReleasedPlace>, Fault> {
    let mut places: Vec<ReleasedPlace> = Vec::new();
    for Merge { repo, commit } in (v.service::<brought::Merged>()?.landed)(v, about)? {
        let Some(repo) = v.get::<Repo>(&repo)? else { continue };
        let mut all = all(v, &repo)?;
        all.retain(|r| r.published_at.is_some());
        let (Some(last), Ok(commit)) = (all.first(), commit.parse::<Oid>()) else { continue };
        let last = last.clone();
        let by = v.get::<brought::Brought>(&(repo.id.clone(), commit.to_string()))?.map(|b| b.by);
        let has = |r: &Release| by.as_ref().is_some_and(|by| r.pulls.iter().any(|p| p.subject == *by));
        let mut found: Vec<Release> = all.into_iter().filter(has).collect();
        if found.is_empty() {
            // Releases that were brought from elsewhere do not say what is in them.
            let s = repo.reader(v)?;
            if let Some(c) = last.commit
                && walk::is_ancestor(&s, commit, c).map_err(fault)?
            {
                found.push(last);
            }
        }
        let first = found.into_iter().min_by_key(|r| (r.early, r.published_at));
        let release = first.map(|r| ReleasedWith {
            at: r.published_at.unwrap_or(r.made_at),
            id: r.id,
            tag: r.tag,
            title: r.title,
            early: r.early,
        });
        // Of several pull requests in one repository, the one that is furthest behind counts.
        let behind = |p: &ReleasedPlace| p.release.as_ref().map_or((true, true, u64::MAX), |r| (false, r.early, r.at));
        let new = ReleasedPlace { repo: repo.id, release };
        match places.iter_mut().find(|p| p.repo == new.repo) {
            Some(old) if behind(&new) > behind(old) => *old = new,
            Some(_) => {}
            None => places.push(new),
        }
    }
    Ok(places)
}
