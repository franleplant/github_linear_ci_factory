//! Copies of a repository on another Git host, kept in step in one direction (CODE-15).
//!
//! What is here never overwrites what someone did on the other side without us, nor the other way
//! round: each side's place for a branch is remembered, and a branch that is somewhere else is
//! left alone and reported.

use crate::gate::{self, Move, Through};
use crate::model::*;
use kernel::*;
use objects::Oid;
use objects::names::matches;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Which side decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// The other host decides, and what changes there is brought here.
    From,
    /// This repository decides, and what changes here is sent there.
    To,
}
impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Direction::From => "from",
            Direction::To => "to",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Mirror {
    pub repo: String,
    pub direction: Direction,
    /// An address that starts with `https://`, without a name or password in it.
    pub url: String,
    pub user: String,
    /// The password or token, which only the server that uses it can read.
    pub sealed: Option<String>,
    /// Patterns for the branches it is for. All branches, and tags as well, if empty.
    pub branches: Vec<String>,
    /// The two hosts are kept beside each other (ADM-7), with a mirror in each direction. The other
    /// one decides the branches and tags that began there, and this one those that began here.
    #[serde(default)]
    pub beside: bool,
    /// Where the commits of pull requests are there, such as `refs/pull/*/head`, if they are to come
    /// as well. They are kept under [`ARRIVED`].
    #[serde(default)]
    pub pulls: Option<String>,
    /// It works with their access, and stops when they lose it.
    pub set_by: kernel::Author,
    pub set_at: u64,
    /// Which of the times it was asked for counts. Earlier ones do nothing.
    pub turn: u64,
    /// Goes up when something changes here while it is waiting or at work.
    pub wanted: u64,
    /// Whether it is waiting or at work.
    pub busy: bool,
    pub tried_at: Option<u64>,
    pub good_at: Option<u64>,
    pub problem: Option<String>,
    /// How often it has failed since it last worked.
    pub failures: u32,
    /// Where each branch and tag was on the other side when it last worked.
    pub known: BTreeMap<String, Oid>,
}
impl Record for Mirror {
    const TABLE: &'static str = "mirror";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> (String, String) {
        (self.repo.clone(), self.direction.name().into())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
impl Mirror {
    /// Such as `github.com`.
    pub fn host(&self) -> &str {
        host(&self.url)
    }
    /// Whether it is for this branch or tag, given by its whole name.
    pub fn covers(&self, name: &str) -> bool {
        if self.number(name).is_some() {
            return true;
        }
        match name.strip_prefix(HEADS) {
            Some(b) => self.branches.is_empty() || self.branches.iter().any(|p| matches(p, b)),
            None => self.branches.is_empty() && name.starts_with(TAGS),
        }
    }
    /// Of a pull request there, if this is the name for its commits.
    pub fn number<'a>(&self, name: &'a str) -> Option<&'a str> {
        let (before, after) = self.pulls.as_ref()?.split_once('*')?;
        let n = name.strip_prefix(before)?.strip_suffix(after)?;
        (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then_some(n)
    }
    /// What a secret is sealed for. Kept anywhere else, it cannot be read.
    fn purpose(repo: &str, d: Direction, url: &str, user: &str) -> String {
        format!("mirror:{repo}:{}:{user}@{url}", d.name())
    }
}
/// Names for the commits of pull requests on another host.
pub const ARRIVED: &str = "refs/arrived/";
pub(crate) fn host(url: &str) -> &str {
    url.split('/').nth(2).unwrap_or(url)
}

/// Seals what has to be kept secret and read again.
pub trait Seal: Send + Sync {
    fn seal(&self, purpose: &str, secret: &str) -> Result<String, Fault>;
    fn open(&self, purpose: &str, sealed: &str) -> Result<String, Fault>;
}
/// What a server that keeps mirrors gives.
#[derive(Clone)]
pub struct Mirroring {
    pub seals: Arc<dyn Seal>,
    /// It runs on someone's own machine, where a mirror can be another program there.
    pub local: bool,
}

pub(crate) fn get(v: &View, repo: &str, d: Direction) -> Result<Option<Mirror>, Fault> {
    v.as_system("what is shown of it is chosen by the caller", |v| v.get(&(repo.to_owned(), d.name().to_owned())))
}

/// The host that decides what a branch or tag is, if that is not this one. Such a branch cannot
/// be protected here, and nobody changes it here.
pub fn decided_by(v: &View, repo: &str, name: &str) -> Result<Option<String>, Fault> {
    let Some(m) = get(v, repo, Direction::From)?.filter(|m| m.covers(name)) else { return Ok(None) };
    if m.known.contains_key(name) {
        return Ok(Some(m.host().into()));
    }
    if m.beside {
        return Ok(None);
    }
    // One that was here before stays as it is until the other host has taken it over.
    let here = v.as_system("whether it is there", |v| v.get::<Ref>(&(repo.to_owned(), name.to_owned())))?;
    Ok(here.is_none().then(|| m.host().into()))
}

pub(crate) const WORK: &str = "code.mirror";
const MINUTE: u64 = 60_000;
/// How often the other host is asked whether something changed.
const EVERY: u64 = 5 * MINUTE;
/// So that several pushes in a row are sent at once.
const TOGETHER: u64 = 2_000;

pub(crate) fn soon(tx: &mut Tx, m: &mut Mirror, wait: u64) -> Result<(), Fault> {
    m.turn += 1;
    m.busy = true;
    let work = json!({ "repo": m.repo, "direction": m.direction, "turn": m.turn });
    tx.effect(WORK, &m.scope(), work, tx.now() + wait)?;
    let m = m.clone();
    tx.as_system("its state is not theirs to change", |tx| tx.put(&m))
}
/// A branch or tag moved here.
pub(crate) fn moved(tx: &mut Tx, repo: &str, name: &str) -> Result<(), Fault> {
    let Some(mut m) = get(tx, repo, Direction::To)?.filter(|m| m.covers(name)) else { return Ok(()) };
    if m.beside && decided_by(tx, repo, name)?.is_some() {
        return Ok(());
    }
    if m.busy {
        m.wanted += 1;
        return tx.as_system("its state is not theirs to change", |tx| tx.put(&m));
    }
    soon(tx, &mut m, TOGETHER)
}

/// One time that a mirror is brought in step, for the server that does it.
#[derive(Clone)]
pub struct Job {
    pub repo: Repo,
    pub mirror: Mirror,
    /// What to sign in with there.
    pub secret: Option<String>,
    /// What the mirror in the other direction is for, when both are kept beside each other, and
    /// where that was there.
    pub other: BTreeMap<String, Oid>,
}
/// What to do, or why it cannot be done. Nothing if it is not wanted any more.
pub fn job(v: &View, payload: &Value) -> Result<Option<Result<Job, String>>, Fault> {
    let direction: Direction = serde_json::from_value(payload["direction"].clone())?;
    let repo = payload["repo"].as_str().unwrap_or_default().to_owned();
    let Some(mirror) = get(v, &repo, direction)?.filter(|m| payload["turn"] == m.turn) else { return Ok(None) };
    let found = v.as_system("it works for whoever set it up", |v| v.get::<Repo>(&repo))?;
    let Some(repo) = found.filter(|r| r.state == RepoState::Active) else {
        return Ok(Some(Err("This repository is archived or deleted.".into())));
    };
    if v.level_for(&Actor::member(&mirror.set_by.member, "mirror"), &repo.scope())? < Level::Manage {
        let why = "Whoever set this up no longer manages this repository. Someone who does has to set it up again.";
        return Ok(Some(Err(why.into())));
    }
    let from = if mirror.beside { get(v, &repo.id, Direction::From)? } else { None };
    if direction == Direction::To && from.is_some_and(|f| f.good_at.is_none()) {
        // Nobody knows yet what began there.
        return Ok(None);
    }
    let secret = match &mirror.sealed {
        Some(s) => {
            let purpose = Mirror::purpose(&mirror.repo, direction, &mirror.url, &mirror.user);
            Some(v.service::<Mirroring>()?.seals.open(&purpose, s)?)
        }
        None => None,
    };
    let back = if direction == Direction::From { Direction::To } else { Direction::From };
    let other = get(v, &repo.id, back)?.filter(|o| o.beside && mirror.beside).map(|o| o.known).unwrap_or_default();
    Ok(Some(Ok(Job { repo, mirror, secret, other })))
}

/// What came of it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Outcome {
    /// In plain words, and what to do about it.
    pub problem: Option<String>,
    /// Where branches and tags are on the other side now, for a mirror to there.
    pub known: BTreeMap<String, Oid>,
    /// `wanted` when it began.
    pub wanted: u64,
}
pub(crate) fn done(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let direction: Direction = serde_json::from_value(payload["direction"].clone())?;
    let repo = payload["repo"].as_str().unwrap_or_default().to_owned();
    let Some(mut m) = get(tx, &repo, direction)?.filter(|m| payload["turn"] == m.turn) else { return Ok(()) };
    let o: Outcome = serde_json::from_value(result.clone())?;
    let first = m.good_at.is_none();
    m.tried_at = Some(tx.now());
    // What came from there was remembered at once, with the branches it moved.
    if direction == Direction::To {
        m.known = o.known;
    }
    m.busy = false;
    let before = m.failures;
    match o.problem {
        None => (m.problem, m.failures, m.good_at) = (None, 0, m.tried_at),
        some => (m.problem, m.failures) = (some, before.saturating_add(1)),
    }
    if m.beside
        && first
        && m.good_at.is_some()
        && direction == Direction::From
        && let Some(mut to) = get(tx, &repo, Direction::To)?
    {
        soon(tx, &mut to, 0)?;
    }
    if (before == 0) != (m.failures == 0) {
        let e = MirrorState { repo: repo.clone(), direction, works: m.failures == 0 };
        tx.emit(&m.scope(), &format!("repo:{repo}"), &e)?;
    }
    // Sooner at first, and then every quarter of an hour.
    let again = MINUTE << m.failures.clamp(1, 5).saturating_sub(1);
    match (m.failures, direction) {
        (1.., _) => soon(tx, &mut m, again.min(15 * MINUTE)),
        (0, Direction::From) => {
            let every = if m.beside { MINUTE } else { EVERY };
            soon(tx, &mut m, every)
        }
        (0, Direction::To) if m.wanted != o.wanted => soon(tx, &mut m, TOGETHER),
        (0, Direction::To) => tx.put(&m),
    }
}

/// Puts what the other host has here. For the server, which has checked the objects, as whoever
/// set up the mirror. Gives what it could not move, and why.
pub fn arrived(tx: &mut Tx, job: &Job, pack: Option<Pack>, moves: &[Move]) -> Result<Vec<(String, String)>, Fault> {
    let id = &job.repo.id;
    let mut repo = crate::ops::to_change(tx, id, Level::Manage)?;
    let still = get(tx, id, Direction::From)?.filter(|m| m.turn == job.mirror.turn);
    let mut mirror = still
        .ok_or_else(|| Fault::conflict("This mirror was changed meanwhile. Look at it again, and then decide."))?;
    if let Some(p) = pack {
        tx.as_system("the objects of commits that are moved to next", |tx| tx.put(&p))?;
    }
    crate::ops::push::first_branch(tx, &mut repo, moves)?;
    let mut left = Vec::new();
    let mut sent = get(tx, id, Direction::To)?.filter(|m| m.beside && mirror.beside);
    tx.from_outside(|tx| {
        for m in moves {
            let moved = match mirror.number(&m.name) {
                Some(n) => gate::keep(tx, &repo, &format!("{ARRIVED}{n}"), m.to),
                None => gate::move_ref(tx, &repo, m, &Through::Outside),
            };
            match moved {
                Ok(()) => {
                    let known = match &mut sent {
                        // It began here, and someone went on with it there.
                        Some(s) if s.known.contains_key(&m.name) => &mut s.known,
                        _ => &mut mirror.known,
                    };
                    match m.to {
                        Some(to) => known.insert(m.name.clone(), to),
                        None => known.remove(&m.name),
                    };
                }
                Err(Fault::Refused(r)) => left.push((m.name.clone(), r.message)),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    })?;
    tx.put(&mirror)?;
    if let Some(s) = sent {
        tx.put(&s)?;
    }
    Ok(left)
}

/// For setting one up.
pub(crate) fn set(tx: &mut Tx, repo: &Repo, by: kernel::Author, new: NewMirror) -> Result<Mirror, Fault> {
    let NewMirror { direction, url, user, secret, branches, pulls, beside } = new;
    let old = get(tx, &repo.id, direction)?;
    let same = old.as_ref().filter(|o| o.url == url && o.user == user);
    let purpose = Mirror::purpose(&repo.id, direction, &url, &user);
    let sealed = match secret {
        Some(s) => Some(tx.service::<Mirroring>()?.seals.seal(&purpose, &s)?),
        // Never sent to an address it was not given for.
        None => same.and_then(|o| o.sealed.clone()),
    };
    let mut m = Mirror {
        repo: repo.id.clone(),
        direction,
        sealed,
        branches,
        beside,
        pulls,
        set_by: by,
        set_at: tx.now(),
        turn: old.as_ref().map_or(0, |o| o.turn),
        wanted: 0,
        busy: false,
        tried_at: None,
        good_at: same.and_then(|o| o.good_at),
        problem: None,
        failures: 0,
        // Another host knows nothing of where things were on the first.
        known: old.filter(|o| o.url == url).map(|o| o.known).unwrap_or_default(),
        url,
        user,
    };
    let at = m.clone();
    m.known.retain(|name, _| at.covers(name));
    soon(tx, &mut m, 0)?;
    Ok(m)
}
pub(crate) struct NewMirror {
    pub direction: Direction,
    pub url: String,
    pub user: String,
    pub secret: Option<String>,
    pub branches: Vec<String>,
    pub pulls: Option<String>,
    pub beside: bool,
}
