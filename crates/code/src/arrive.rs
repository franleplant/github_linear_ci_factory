//! Repositories that come from another service (ADM-4). Git brings the commits, as it does for a
//! mirror, and here is what else a repository has: its releases, and where its pull requests are.
//! Call all of this as the system.

use crate::mirror::{self, Direction, NewMirror};
use crate::model::{MirrorSet, MirrorStopped, Repo, RepoName};
use crate::ops::{self, repos};
use crate::releases::{self, Release};
use kernel::access::names::VisibilityName;
use kernel::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arriving {
    pub name: String,
    pub description: String,
}
pub fn now(v: &View, id: &str) -> Result<Option<Arriving>, Fault> {
    let r = v.get::<Repo>(&id.to_owned())?.filter(Repo::is_here);
    Ok(r.map(|r| Arriving { name: r.name, description: r.description }))
}
/// Starts an empty repository that `me` manages, or brings what is said about one up to date. It
/// is closed to those who were not invited if it is there.
pub fn save(tx: &mut Tx, id: Option<&str>, me: &str, private: bool, a: Arriving) -> Result<String, Fault> {
    let description: String = a.description.chars().take(500).collect();
    if let Some(id) = id {
        let mut r = ops::to_change(tx, id, Level::Manage)?;
        r.name = repos::give_name(tx, &r.id, &a.name)?;
        r.description = description;
        tx.put(&r)?;
        return Ok(r.id);
    }
    let me = tx.get::<Member>(&me.to_owned())?.ok_or_else(|| Fault::not_found("member who imports"))?;
    let seen = if private { VisibilityName::Private } else { VisibilityName::Organization };
    Ok(repos::start(tx, &me, &free(tx, &a.name)?, &description, seen, "main")?.id)
}

/// The name, or one like it if another repository has or had it.
fn free(tx: &Tx, name: &str) -> Result<String, Fault> {
    let mut one = name.to_owned();
    for n in 2..100 {
        let key = one.to_lowercase();
        let had = tx.get::<RepoName>(&key)?;
        if had.is_none() && !tx.is_taken::<Repo>(&key)? {
            break;
        }
        one = format!("{name}-{n}");
    }
    Ok(one)
}

/// Where the commits come from.
pub struct Source {
    pub url: String,
    pub user: String,
    pub secret: Option<String>,
    /// Where the commits of pull requests are there, such as `refs/pull/*/head`.
    pub pulls: String,
}
/// Whether the commits are here.
#[derive(Debug, PartialEq, Eq)]
pub enum Fetched {
    Yes,
    /// Not yet, and what is in the way, if anything is.
    No(Option<String>),
}
/// Brings what is there now, as a mirror of it, and says whether it is here. `since` is when that
/// was first asked for. `me` has to go on managing the repository.
pub fn fetch(tx: &mut Tx, repo: &str, me: &str, since: u64, from: Source) -> Result<Fetched, Fault> {
    let r = ops::to_change(tx, repo, Level::Manage)?;
    match mirror::get(tx, repo, Direction::From)? {
        // It looks by itself, and at once if that is needed now.
        Some(mut m) if m.beside => {
            if m.good_at.is_some_and(|at| at >= since) {
                return Ok(Fetched::Yes);
            }
            if m.wanted != since {
                m.wanted = since;
                mirror::soon(tx, &mut m, 0)?;
            }
            Ok(Fetched::No(m.problem))
        }
        Some(m) if m.good_at.is_some_and(|at| at >= since) => Ok(Fetched::Yes),
        Some(m) if m.set_at >= since => Ok(Fetched::No(m.problem)),
        _ => {
            let Source { url, user, secret, pulls } = from;
            let new = NewMirror {
                direction: Direction::From,
                url,
                user,
                secret,
                branches: vec![],
                pulls: Some(pulls),
                beside: false,
            };
            mirror::set(tx, &r, kernel::Actor::member(me, "import").author(), new)?;
            Ok(Fetched::No(None))
        }
    }
}
/// Keeps a repository beside the one there (ADM-7): what began there is decided there, and what
/// begins here is sent there.
pub fn beside(tx: &mut Tx, repo: &str, me: &str, from: Source) -> Result<(), Fault> {
    let r = ops::to_change(tx, repo, Level::Manage)?;
    let Source { url, user, secret, pulls } = from;
    for direction in [Direction::From, Direction::To] {
        let pulls = (direction == Direction::From).then(|| pulls.clone());
        let new = NewMirror {
            direction,
            url: url.clone(),
            user: user.clone(),
            secret: secret.clone(),
            branches: vec![],
            pulls,
            beside: true,
        };
        mirror::set(tx, &r, kernel::Actor::member(me, "import").author(), new)?;
        tx.emit(&r.scope(), &r.subject(), &MirrorSet { repo: r.id.clone(), direction })?;
    }
    Ok(())
}
/// Whether the other host has a branch that began here, as it is here now.
pub fn is_there(v: &View, repo: &str, branch: &str, head: objects::Oid) -> Result<bool, Fault> {
    let m = mirror::get(v, repo, Direction::To)?.filter(|m| m.beside);
    Ok(m.is_some_and(|m| m.known.get(&format!("{}{branch}", crate::model::HEADS)) == Some(&head)))
}
/// The branches are this repository's own from now on.
pub fn stop(tx: &mut Tx, repo: &str) -> Result<(), Fault> {
    for direction in [Direction::To, Direction::From] {
        end(tx, repo, direction)?;
    }
    Ok(())
}
fn end(tx: &mut Tx, repo: &str, direction: Direction) -> Result<(), Fault> {
    let Some(m) = mirror::get(tx, repo, direction)?.filter(|m| m.beside || direction == Direction::From) else {
        return Ok(());
    };
    tx.remove(&m)?;
    let e = MirrorStopped { repo: m.repo.clone(), direction };
    tx.emit(&m.scope(), &format!("repo:{}", m.repo), &e)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrivingRelease {
    pub by: String,
    pub repo: String,
    pub tag: String,
    pub title: String,
    pub notes: String,
    pub early: bool,
    pub published_at: Option<u64>,
    /// The name and the SHA-256 of each.
    pub files: Vec<(String, String)>,
}
pub fn release(v: &View, repo: &str, id: &str) -> Result<Option<ArrivingRelease>, Fault> {
    let r = v.get::<Release>(&(repo.to_owned(), id.to_owned()))?;
    Ok(r.map(|r| ArrivingRelease {
        by: r.made_by.member,
        repo: r.repo,
        tag: r.tag,
        title: r.title,
        notes: r.notes,
        early: r.early,
        published_at: r.published_at,
        files: r.files.into_iter().map(|f| (f.name, f.hash)).collect(),
    }))
}
/// `kept` finds the contents of a file by their hash.
pub fn save_release(
    tx: &mut Tx,
    id: Option<&str>,
    by: Author,
    at: u64,
    a: ArrivingRelease,
    kept: &dyn Fn(&str) -> Option<::files::store::Kept>,
) -> Result<String, Fault> {
    let repo = ops::to_change(tx, &a.repo, Level::Write)?;
    let old = id.map(|id| tx.get::<Release>(&(repo.id.clone(), id.to_owned()))).transpose()?.flatten();
    let s = repo.reader(tx)?;
    let commit = releases::tagged(tx, &repo, &s, &a.tag)?;
    if commit.is_none() && a.published_at.is_some() {
        return Err(Fault::conflict(format!("There is no tag {} in the repository.", a.tag)));
    }
    let origin = tx.origin(&repo.scope(), &[&a.title, &a.notes], old.as_ref().map(|o| &o.origin))?;
    let mut had = old.as_ref().map(|o| o.files.clone()).unwrap_or_default();
    let mut files = Vec::new();
    for (name, hash) in &a.files {
        if let Some(i) = had.iter().position(|f| f.hash == *hash && f.name == *name) {
            files.push(had.remove(i));
        } else if let Some(k) = kept(hash) {
            files.push(::files::arrive(tx, name, &k, &repo.scope(), &by.member, at)?);
        }
    }
    for f in had {
        ::files::remove(tx, &f.id)?;
    }
    let (mut since, mut pulls, mut others) =
        old.as_ref().map(|o| (o.since.clone(), o.pulls.clone(), o.others)).unwrap_or_default();
    if let (Some(c), Some(_)) = (commit, a.published_at)
        && old.as_ref().is_none_or(|o| o.commit != commit)
    {
        let last = releases::before(tx, &repo, &s, c, &a.tag, a.early)?;
        let c = releases::contents(tx, &repo, &s, c, last.as_ref().and_then(|l| l.commit))?;
        (pulls, others) = (c.pulls, c.others.len() as u64);
        since = last.map(|l| l.id);
    }
    let r = Release {
        id: old.as_ref().map_or_else(|| tx.new_id(), |o| o.id.clone()),
        repo: repo.id.clone(),
        tag: a.tag,
        title: a.title,
        notes: a.notes,
        files,
        early: a.early,
        commit,
        since,
        pulls,
        others,
        made_by: by,
        made_at: at,
        published_at: a.published_at,
        origin,
    };
    if old.as_ref() != Some(&r) {
        // Not as one that was published now, which would set off what waits for that.
        releases::save(tx, &r)?;
    }
    Ok(r.id)
}
