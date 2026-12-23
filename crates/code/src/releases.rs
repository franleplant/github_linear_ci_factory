//! Releases (CODE-12): a tag with notes, files to download, and what went into it.

use crate::brought::{self, Included};
use crate::gate::{self, Move, Through, current};
use crate::model::{Pack, ReleaseChanged, ReleasePublished, Repo, TAGS};
use crate::packs::{Packs, Reader, fault};
use crate::{commits, signing};
use ::files as kept;
use kernel::record::index;
use kernel::*;
use objects::{Commit, Kind, Object, Oid, Tag, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt::Write;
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
    /// The merged pull requests in it, as they were when it was published.
    pub pulls: Vec<Included>,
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
    let pulls = pulls.cloned().collect();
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
/// The last published release that this commit has everything of.
pub(crate) fn before(v: &View, repo: &Repo, s: &Reader, to: Oid, not: &str) -> Result<Option<Release>, Fault> {
    for r in all(v, repo)?.into_iter().filter(|r| r.published_at.is_some() && r.tag != not) {
        if let Some(c) = r.commit
            && c != to
            && walk::is_ancestor(s, c, to).map_err(fault)?
        {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

/// A first version of the notes, to be edited by whoever publishes.
pub(crate) fn notes(c: &Contents) -> String {
    let mut out = String::new();
    // What people wrote must not turn into markup of its own.
    let plain = |t: &str| {
        t.replace(['\\', '`', '*', '_', '[', ']', '<', '>', '|'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
    };
    if !c.pulls.is_empty() {
        out.push_str("## What changed\n\n");
        for p in &c.pulls {
            let _ = write!(out, "- {} ({}", plain(&p.title), p.subject);
            for t in &p.tickets {
                let _ = write!(out, ", {t}");
            }
            out.push_str(")\n");
        }
        out.push('\n');
    }
    if !c.others.is_empty() {
        out.push_str(if c.pulls.is_empty() { "## What changed\n\n" } else { "## Without a pull request\n\n" });
        for (id, c) in c.others.iter().take(200) {
            let _ = writeln!(out, "- {} ({})", plain(c.title()), id.short());
        }
        if c.others.len() > 200 {
            let _ = writeln!(out, "- and {} more", c.others.len() - 200);
        }
    }
    out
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
    let last = before(tx, repo, &s, commit, &r.tag)?;
    let old = last.as_ref().and_then(|l| l.commit);
    // All of them are kept, and each reader is shown what they may see.
    r.pulls = tx.as_system("shown filtered", |tx| Ok(contents(tx, repo, &s, commit, old)?.pulls))?;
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
