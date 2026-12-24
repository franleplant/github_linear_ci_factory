//! Handing a repository over to another organization (CODE-16).
//!
//! Organizations know nothing of each other, so nothing here asks one about the other. Whoever
//! manages the repository makes a one-time code and gives it to someone there. What that person
//! does with it is work between the two organizations, done by a worker: it closes the repository
//! where it was, and copies the code, which nobody can change any more. Each step can be done
//! again, so a server that stops in the middle loses nothing.
//!
//! What was discussed stays with those who discussed it: pull requests, tickets, and the members
//! that rules name are of the organization that was left.

use crate::gate::HEADS_AND_TAGS;
use crate::large::LargeFile;
use crate::model::*;
use crate::ops::repos::{forget_name, start_as};
use crate::releases::Release;
use crate::search;
use ::files::File;
use kernel::access::names::VisibilityName;
use kernel::record::index;
use kernel::trust::Untrusted;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How long a code can be used.
pub(crate) const LASTS: u64 = 7 * 24 * 3_600_000;

/// Someone who manages a repository is ready to give it away.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub repo: String,
    /// SHA-256 of the secret in the code.
    pub hash: String,
    pub by: Author,
    pub at: u64,
    pub until: u64,
    /// Who took it: the organization, and the repository it became there.
    pub taken: Option<(String, String)>,
    /// It was archived when it was taken, and is there as well.
    #[serde(default)]
    pub archived: bool,
}
impl Record for Offer {
    const TABLE: &'static str = "repo_offer";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.repo.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("hash", (&self.hash,))]
    }
}

/// Where a repository went. Whoever could read it here is sent on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MovedTo {
    pub repo: String,
    /// The organization, as it is in addresses.
    pub org: String,
    /// Its name there when it arrived. It goes on leading there after another change of name.
    pub name: String,
    /// Milliseconds since 1970.
    pub at: u64,
}
impl Record for MovedTo {
    const TABLE: &'static str = "repo_moved";
    type Key = String;
    fn key(&self) -> String {
        self.repo.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
pub fn moved(v: &View, repo: &Repo) -> Result<Option<MovedTo>, Fault> {
    if repo.state == RepoState::Moved { v.get::<MovedTo>(&repo.id) } else { Ok(None) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ArrivalState")]
pub enum State {
    /// The code is being copied.
    OnItsWay,
    Arrived,
    /// The code was wrong, too old, or used before.
    Refused,
}

/// A repository that someone takes over from another organization.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Arrival {
    /// The repository it becomes.
    pub repo: String,
    pub name: String,
    /// The organization it comes from.
    pub from: String,
    #[schemars(skip)]
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hash: String,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    pub state: State,
}
impl Record for Arrival {
    const TABLE: &'static str = "repo_arrival";
    type Key = String;
    fn key(&self) -> String {
        self.repo.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.by.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let open = (self.state == State::OnItsWay).then(|| index("open", (&self.repo,)));
        open.into_iter().chain([index("by", (&self.by.member, u64::MAX - self.at))]).collect()
    }
}

pub const WORKER: &str = "code.transfer";
/// How many records are copied in one commit.
const PART: usize = 500;

/// Brings over one repository. Says whether there may be more to do.
pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let next = |v: &View| v.as_system("it is work nobody sees", |v| v.by::<Arrival>("open", &(), None, 1));
    let Some(a) = engine.look(realm, Actor::nobody("system"), now, next)?.0.items.pop() else { return Ok(false) };
    let left = if engine.realms()?.contains(&a.from) { close(engine, &a, realm, now)? } else { None };
    let Some((from, archived)) = left else {
        engine.system(realm, WORKER, now, move |tx| {
            forget_name(tx, &a.repo)?;
            finish(tx, a, State::Refused)
        })?;
        return Ok(true);
    };
    // Nobody changes it any more, so it can be read in parts.
    parts::<Ref>(engine, &a, &from, realm, now, |tx, a, r| {
        let mut origin = tx.origin(&Scope::repo(&a.repo), &[&r.target.to_string()], None)?;
        origin.untrusted = r.origin.untrusted;
        if HEADS_AND_TAGS.iter().any(|p| r.name.starts_with(p)) {
            let id = Some(tx.new_id());
            tx.put(&Ref { repo: a.repo.clone(), moved_by: a.by.clone(), origin, id, ..r })?;
        }
        Ok(())
    })?;
    parts::<LargeFile>(engine, &a, &from, realm, now, |tx, a, l| {
        tx.put(&LargeFile { repo: a.repo.clone(), added_by: a.by.member.clone(), ..l })
    })?;
    let rest = |v: &View| {
        v.as_system("who may have it was decided", |v| {
            let of = (&from.id,);
            let releases = v.list::<Release>(&of, None, usize::MAX)?.items;
            let mut files = Vec::new();
            for f in releases.iter().flat_map(|r| &r.files) {
                files.extend(v.get::<File>(&f.id)?);
            }
            Ok(Rest {
                packs: v.list::<Pack>(&of, None, usize::MAX)?.items,
                rules: v.list::<Rule>(&of, None, usize::MAX)?.items,
                releases,
                files,
            })
        })
    };
    let rest = engine.look(&a.from, Actor::nobody("system"), now, rest)?.0;
    engine.system(realm, WORKER, now, move |tx| arrive(tx, a, &from, archived, rest))?;
    Ok(true)
}

/// Closes the repository where it was, if the code is good. Asked again by the same arrival, it
/// answers the same.
fn close(engine: &Engine, a: &Arrival, realm: &str, now: u64) -> Result<Option<(Repo, bool)>, Fault> {
    let (a, realm) = (a.clone(), realm.to_owned());
    let done = engine.system(&a.from.clone(), WORKER, now, move |tx| {
        let Some(o) = tx.by::<Offer>("hash", &(&a.hash,), None, 1)?.items.pop() else { return Ok(Value::Null) };
        let Some(r) = tx.get::<Repo>(&o.repo)? else { return Ok(Value::Null) };
        let me = (realm.clone(), a.repo.clone());
        if o.taken.as_ref() == Some(&me) {
            return Ok(serde_json::to_value((r, o.archived))?);
        }
        let still = tx.level_for(&Actor::member(&o.by.member, "system"), &r.scope())? >= Level::Manage;
        if o.taken.is_some() || o.until <= tx.now() || !r.is_here() || !still {
            return Ok(Value::Null);
        }
        let archived = r.state == RepoState::Archived;
        tx.put(&Offer { taken: Some(me), archived, ..o })?;
        tx.put(&MovedTo { repo: r.id.clone(), org: realm.clone(), name: a.name.clone(), at: tx.now() })?;
        let r = Repo { state: RepoState::Moved, ..r };
        tx.put(&r)?;
        // Searches here do not find it any more.
        search::soon(tx, &r)?;
        tx.emit(&r.scope(), &r.subject(), &RepoMoved { repo: r.id.clone(), org: realm })?;
        Ok(serde_json::to_value((r, archived))?)
    })?;
    Ok(serde_json::from_value(done.output)?)
}

/// Copies every record of a kind. Doing it again changes nothing.
fn parts<R: Record + Send + 'static>(
    engine: &Engine,
    a: &Arrival,
    from: &Repo,
    realm: &str,
    now: u64,
    one: fn(&mut Tx, &Arrival, R) -> Result<(), Fault>,
) -> Result<(), Fault> {
    let mut after: Option<String> = None;
    loop {
        let page = |v: &View| {
            v.as_system("who may have it was decided", |v| v.list::<R>(&(&from.id,), after.as_deref(), PART))
        };
        let page = engine.look(&a.from, Actor::nobody("system"), now, page)?.0;
        let a = a.clone();
        engine.system(realm, WORKER, now, move |tx| {
            page.items.into_iter().try_for_each(|r| one(tx, &a, r))?;
            Ok(Value::Null)
        })?;
        after = page.next;
        if after.is_none() {
            return Ok(());
        }
    }
}

struct Rest {
    packs: Vec<Pack>,
    rules: Vec<Rule>,
    releases: Vec<Release>,
    files: Vec<File>,
}
/// Everything but the refs and large files, in one step: from here on the repository is there.
fn arrive(tx: &mut Tx, a: Arrival, from: &Repo, archived: bool, rest: Rest) -> Result<Value, Fault> {
    let me = tx.get::<Member>(&a.by.member)?.ok_or_else(|| Fault::Broken("whoever took it over is gone".into()))?;
    for p in rest.packs {
        // What was allowed there was not allowed here, so credentials are looked for again.
        tx.put(&Pack { repo: a.repo.clone(), looked: 0, ..p })?;
    }
    for r in rest.rules.into_iter().filter(|r| !r.removed) {
        let r = Rule {
            id: tx.new_id(),
            repo: a.repo.clone(),
            version: 1,
            rule: without_people(r.rule),
            set_by: a.by.clone(),
            set_at: tx.now(),
            removed: false,
        };
        tx.put(&RuleVersion(r.clone()))?;
        tx.put(&r)?;
    }
    let mut files = std::collections::BTreeMap::new();
    for f in rest.files {
        let new = File { id: tx.new_id(), place: Scope::repo(&a.repo), by: a.by.clone(), ..f.clone() };
        tx.put(&new)?;
        files.insert(f.id, new);
    }
    for r in rest.releases {
        let origin = Origin { hash: r.origin.hash.clone(), untrusted: r.origin.untrusted.or(Some(Untrusted::Author)) };
        let id = tx.new_id();
        tx.put(&Release {
            id,
            repo: a.repo.clone(),
            files: r.files.iter().filter_map(|f| files.get(&f.id).cloned()).collect(),
            // They are about pull requests and releases that stay behind.
            pulls: vec![],
            since: None,
            made_by: a.by.clone(),
            origin,
            ..r
        })?;
    }
    let state = if archived { RepoState::Archived } else { RepoState::Active };
    // Nobody but the new owner sees it until they decide who should.
    let r = start_as(tx, &a.repo, &me, &a.name, &from.description, VisibilityName::Private, &from.default_branch)?;
    let r = Repo { state, ..r };
    tx.put(&r)?;
    // What follows a default branch has to look at this one.
    tx.emit(&r.scope(), &r.subject(), &Changed { repo: r.id.clone() })?;
    search::soon(tx, &r)?;
    finish(tx, a, State::Arrived)
}
fn finish(tx: &mut Tx, a: Arrival, state: State) -> Result<Value, Fault> {
    let e = RepoArrived { repo: a.repo.clone(), arrived: state == State::Arrived };
    tx.emit(&a.scope(), &a.scope().0, &e)?;
    tx.put(&Arrival { state, hash: String::new(), ..a })?;
    Ok(Value::Null)
}
/// Members and teams of one organization mean nothing in another. Whoever is left out can do less
/// and not more.
fn without_people(mut r: BranchRule) -> BranchRule {
    if matches!(r.push, MayPush::Only(_)) {
        r.push = MayPush::Managers;
    }
    r.bypass.clear();
    r
}
