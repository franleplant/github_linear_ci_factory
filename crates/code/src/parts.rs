//! What a repository is made of, and which of it is known to be vulnerable (CODE-14).
//!
//! A worker reads the lock files of each default branch, a moment behind it. What is published
//! about the packages is kept by the server ([`Published`]) and compared here, so that no one
//! outside learns what an organization uses.

use crate::advice::{self, Advice};
use crate::model::{HEADS, PackagesChanged, Repo, VulnerabilitiesFound, VulnerabilitiesGone};
use crate::packs::fault;
use kernel::log::sha256_hex;
use kernel::*;
use objects::{Mode, Oid, Source, diff};
use packages::advisory::{Advisory, Severity};
use packages::locks::{self, Package};
use packages::{Ecosystem, version};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The packages that one file names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lock {
    pub repo: String,
    pub path: String,
    pub blob: Oid,
    pub packages: Vec<Used>,
    /// It is not as its tool writes it, or too large.
    pub unreadable: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Used {
    #[serde(flatten)]
    pub package: Package,
    /// Its license was asked for where it comes from.
    #[serde(default)]
    pub asked: bool,
}
impl Used {
    fn is_unlicensed(&self) -> bool {
        self.package.license.is_none() && self.package.public && !self.asked
    }
}
/// What was read of a repository.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MadeOf {
    pub repo: String,
    pub commit: Oid,
    /// Every file that names packages, also those that say the same as another.
    pub files: BTreeMap<String, Oid>,
    /// Which of the times that licenses were asked for counts.
    pub turn: u64,
}
/// A repository whose files that name packages may have changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct ToRead {
    repo: String,
}
/// A repository whose packages changed since they were compared with what is published.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ToCheck {
    pub(crate) repo: String,
    /// Its packages are the same, and something was published here.
    #[serde(default)]
    pub(crate) same: bool,
}
/// When what is published was last asked for, by ecosystem.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Advised {
    pub stands: Vec<Stand>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Stand {
    pub ecosystem: Ecosystem,
    /// Everything published until then is known. Milliseconds since 1970. Absent before the first
    /// time.
    pub at: Option<u64>,
    /// Why newer ones could not be fetched, if so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// A known vulnerability in a package that a repository uses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Vulnerability {
    pub repo: String,
    /// The first name it was published under, and a code for the package. It stays the same when the version changes.
    pub id: String,
    pub ecosystem: Ecosystem,
    pub package: String,
    /// Under which it was published, such as its CVE number.
    pub names: Vec<String>,
    /// The advisory of a repository here, by identifier, if that is where it was published.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advisory: Option<String>,
    pub summary: String,
    pub severity: Severity,
    /// When it was published, as in `2026-12-22T09:45:02Z`.
    pub published: String,
    pub uses: Vec<VulnerableUse>,
    pub found_at: u64,
    /// Since when no vulnerable version is used any more.
    pub gone_at: Option<u64>,
    pub dismissed: Option<DismissedAs>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct VulnerableUse {
    pub version: String,
    /// The nearest later version without it. Absent if there is none.
    pub fixed_in: Option<String>,
    /// The files that name it.
    pub files: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DismissedAs {
    pub by: Author,
    pub at: u64,
    /// Why it does no harm here.
    pub reason: String,
}

impl Record for Lock {
    const TABLE: &'static str = "code_lock";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.path.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
impl Record for Vulnerability {
    const TABLE: &'static str = "vulnerability";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
macro_rules! of_repo {
    ($($name:ident $table:literal)*) => {$(
        impl Record for $name {
            const TABLE: &'static str = $table;
            type Key = String;
            fn key(&self) -> String {
                self.repo.clone()
            }
            fn scope(&self) -> Scope {
                Scope::repo(&self.repo)
            }
        }
    )*};
}
of_repo! { MadeOf "code_made_of" ToRead "code_to_read" ToCheck "code_to_check" }
impl Record for Advised {
    const TABLE: &'static str = "advised";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// Asks for a repository to be read soon.
pub(crate) fn soon(tx: &mut Tx, repo: &Repo) -> Result<(), Fault> {
    let new = ToRead { repo: repo.id.clone() };
    tx.as_system("what is known follows the code", |tx| tx.put(&new))
}
/// Removes some of what is known about a repository that is gone.
pub(crate) fn forget(tx: &mut Tx, repo: &str, most: usize) -> Result<usize, Fault> {
    let id = repo.to_owned();
    let mut n = 0;
    for l in tx.list::<Lock>(&(repo,), None, most)?.items {
        tx.remove(&l)?;
        n += 1;
    }
    for l in tx.list::<Vulnerability>(&(repo,), None, most - n)?.items {
        tx.remove(&l)?;
        n += 1;
    }
    if let Some(r) = tx.get::<MadeOf>(&id)? {
        tx.remove(&r)?;
    }
    if let Some(r) = tx.get::<ToRead>(&id)? {
        tx.remove(&r)?;
    }
    if let Some(r) = tx.get::<ToCheck>(&id)? {
        tx.remove(&r)?;
    }
    Ok(n)
}

/// The largest file that is read, and the most files in one repository.
const LARGEST: u64 = 32 << 20;
const MOST: usize = 500;

pub const READER: &str = "code.read_packages";
/// Reads the files that changed in one repository. Says whether there may be more to do.
pub fn read(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let next = |v: &View| {
        v.as_system("all code is read, and each reader is shown only theirs", |v| {
            let Some(next) = v.list::<ToRead>(&(), None, 1)?.items.pop() else { return Ok(None) };
            let repo = v.get::<Repo>(&next.repo)?.filter(Repo::is_here);
            let Some(repo) = repo else { return Ok(Some((next.repo, None))) };
            let tip = tip(v, &repo)?;
            let old = v.get::<MadeOf>(&repo.id)?;
            let s = repo.reader(v)?;
            let known = v.list::<Lock>(&(&repo.id,), None, usize::MAX)?.items;
            Ok(Some((next.repo, tip.map(|t| (t, old, known, s)))))
        })
    };
    let me = Actor::nobody("system");
    let Some((repo, found)) = engine.look(realm, me, now, next)?.0 else { return Ok(false) };
    let Some((tip, old, known, s)) = found else {
        engine.system(realm, READER, now, move |tx| {
            forget(tx, &repo, usize::MAX)?;
            Ok(Value::Null)
        })?;
        return Ok(true);
    };
    let tree = |c: Oid| Ok::<_, Fault>(s.commit(c).map_err(fault)?.tree);
    let before = old.as_ref().map(|o| tree(o.commit)).transpose()?;
    let mut files = old.map(|o| o.files).unwrap_or_default();
    for c in diff::trees(&s, before, Some(tree(tip)?)).map_err(fault)? {
        if locks::is_known(&c.path) {
            match c.after {
                Some((Mode::File | Mode::Executable, id)) => files.insert(c.path, id),
                _ => files.remove(&c.path),
            };
        }
    }
    let known: BTreeMap<String, Lock> = known.into_iter().map(|l| (l.path.clone(), l)).collect();
    let mut new = Vec::new();
    for path in locks::choose(files.keys().map(String::as_str)).into_iter().take(MOST) {
        let blob = files[path];
        if let Some(l) = known.get(path).filter(|l| l.blob == blob) {
            new.push(l.clone());
            continue;
        }
        let small = s.header(blob).map_err(fault)?.is_some_and(|h| h.1 <= LARGEST);
        let text = if small { s.blob(blob).map_err(fault)? } else { vec![] };
        let found = if small { locks::read(path, &String::from_utf8_lossy(&text)) } else { None };
        let unreadable = found.is_none();
        let packages = found.unwrap_or_default().into_iter().map(|package| Used { package, asked: false });
        new.push(Lock { repo: repo.clone(), path: path.into(), blob, packages: packages.collect(), unreadable });
    }
    keep_licenses(&known, &mut new);
    engine.system(realm, READER, now, move |tx| {
        // Deleted for good in the meantime.
        let Some(r) = tx.get::<Repo>(&repo)? else { return Ok(Value::Null) };
        let turn = tx.get::<MadeOf>(&repo)?.map_or(0, |m| m.turn);
        let mut changed = false;
        for old in known.values().filter(|k| !new.iter().any(|n| n.path == k.path)) {
            changed = true;
            tx.remove(old)?;
        }
        for l in new.iter().filter(|l| known.get(&l.path) != Some(l)) {
            changed = true;
            tx.put(l)?;
        }
        let mut made = MadeOf { repo: repo.clone(), commit: tip, files, turn };
        if changed {
            tx.put(&ToCheck { repo: repo.clone(), same: false })?;
            if new.iter().flat_map(|l| &l.packages).any(Used::is_unlicensed) {
                ask(tx, &mut made, &BTreeSet::new(), 0, 0)?;
            }
        }
        tx.put(&made)?;
        if self::tip(tx, &r)? == Some(tip)
            && let Some(done) = tx.get::<ToRead>(&repo)?
        {
            tx.remove(&done)?;
        }
        Ok(Value::Null)
    })?;
    Ok(true)
}
fn tip(v: &View, repo: &Repo) -> Result<Option<Oid>, Fault> {
    let name = format!("{HEADS}{}", repo.default_branch);
    Ok(crate::gate::current(v, repo, &name)?.map(|r| r.target()))
}
/// A version of a package keeps its license, so nobody is asked again.
fn keep_licenses(known: &BTreeMap<String, Lock>, new: &mut [Lock]) {
    let all = known.values().flat_map(|l| &l.packages).filter(|u| u.asked);
    let known: BTreeMap<_, _> = all.map(|u| (key(&u.package), u.package.license.clone())).collect();
    for u in new.iter_mut().flat_map(|l| &mut l.packages).filter(|u| u.is_unlicensed()) {
        if let Some(license) = known.get(&key(&u.package)) {
            u.package.license.clone_from(license);
            u.asked = true;
        }
    }
}
type Key = (Ecosystem, String, String);
fn key(p: &Package) -> Key {
    (p.ecosystem, p.name.clone(), p.version.clone())
}

/// What is published about packages, as far as this server knows.
pub trait Published: Send + Sync {
    /// Goes up whenever something new is known.
    fn stamp(&self) -> u64;
    /// How far each of these is known. Those that nobody asked for before are fetched soon.
    fn stands(&self, of: &BTreeSet<Ecosystem>) -> Vec<Stand>;
    fn about(&self, e: Ecosystem, package: &str) -> Result<Vec<Advisory>, Fault>;
}
/// The same problem can be published several times, under names that lead to each other.
fn same_problem(all: Vec<(Advisory, VulnerableUse)>) -> Vec<(Vec<Advisory>, Vec<VulnerableUse>)> {
    let mut out: Vec<(BTreeSet<String>, Vec<Advisory>, Vec<VulnerableUse>)> = Vec::new();
    for (a, used) in all {
        let mut names: BTreeSet<String> = a.aliases.iter().cloned().collect();
        names.insert(a.id.clone());
        let mut advisories = vec![a];
        let mut uses = vec![used];
        // This one may bring together several that did not know of each other.
        let (same, others): (Vec<_>, Vec<_>) = out.into_iter().partition(|o| !o.0.is_disjoint(&names));
        out = others;
        for s in same {
            names.extend(s.0);
            advisories.extend(s.1);
            uses.extend(s.2);
        }
        out.push((names, advisories, uses));
    }
    out.into_iter().map(|(_, a, u)| (a, u)).collect()
}
/// What is known to be vulnerable among these packages. Without when it was found, and by the
/// first of its names.
fn compare(repo: &str, all: &[Lock], own: &[Advice], known: &dyn Published) -> Result<Vec<Vulnerability>, Fault> {
    let mut used: BTreeMap<(Ecosystem, &str), BTreeMap<&str, BTreeSet<&str>>> = BTreeMap::new();
    for l in all {
        for u in &l.packages {
            let p = &u.package;
            let versions = used.entry((p.ecosystem, &p.name)).or_default();
            versions.entry(&p.version).or_default().insert(&l.path);
        }
    }
    let mut out = Vec::new();
    for ((e, name), versions) in used {
        let mut found = Vec::new();
        for a in known.about(e, name)?.into_iter().chain(own.iter().flat_map(|a| a.about(e, name))) {
            for (v, files) in versions.iter().filter(|(v, _)| a.is_about(e, v)) {
                let files = files.iter().map(|&f| f.to_owned()).collect();
                let fixed_in = a.fixed_in(e, v).map(str::to_owned);
                found.push((a.clone(), VulnerableUse { version: (*v).to_owned(), fixed_in, files }));
            }
        }
        for (mut advisories, uses) in same_problem(found) {
            // Those from GitHub are the ones most tools name.
            advisories.sort_by_key(|a| (!a.id.starts_with("GHSA-"), a.id.clone()));
            advisories.dedup_by(|a, b| a.id == b.id);
            let Some(first) = advisories.first() else { continue };
            let names: BTreeSet<&String> = advisories.iter().flat_map(|a| a.aliases.iter().chain([&a.id])).collect();
            let summary = advisories.iter().map(|a| &a.summary).find(|s| !s.is_empty()).unwrap_or(&first.summary);
            let mut by_version: BTreeMap<String, VulnerableUse> = BTreeMap::new();
            for u in uses {
                let at = by_version.entry(u.version.clone()).or_insert_with(|| u.clone());
                // Fixed only where each of them says so.
                at.fixed_in = match (at.fixed_in.take(), u.fixed_in) {
                    (Some(a), Some(b)) if version::compare(e, &a, &b) == Some(std::cmp::Ordering::Less) => Some(b),
                    (a, b) => a.or(b),
                };
            }
            out.push(Vulnerability {
                repo: repo.into(),
                id: format!("{}.{}", first.id, &sha256_hex(format!("{} {name}", e.name()).as_bytes())[..8]),
                ecosystem: e,
                package: name.into(),
                names: names.into_iter().cloned().collect(),
                advisory: advisories.iter().find_map(|a| advice::id_in(&a.id)).map(str::to_owned),
                summary: summary.clone(),
                severity: advisories.iter().map(|a| a.severity).max().unwrap_or(Severity::Unknown),
                published: advisories.iter().map(|a| a.published.clone()).min().unwrap_or_default(),
                uses: by_version.into_values().collect(),
                found_at: 0,
                gone_at: None,
                dismissed: None,
            });
        }
    }
    Ok(out)
}
/// What has to change in what is saved, given what is known now.
fn differences(
    mut new: Vec<Vulnerability>,
    saved: &[Vulnerability],
    not_yet: &BTreeSet<Ecosystem>,
    now: u64,
) -> Vec<Vulnerability> {
    let mut out = Vec::new();
    for s in saved {
        let same = |n: &Vulnerability| {
            n.ecosystem == s.ecosystem && n.package == s.package && n.names.iter().any(|x| s.names.contains(x))
        };
        match new.iter().position(same) {
            Some(i) => {
                let n = new.swap_remove(i);
                let (id, dismissed) = (s.id.clone(), s.dismissed.clone());
                // One that comes back is news again.
                let found_at = if s.gone_at.is_some() { now } else { s.found_at };
                let n = Vulnerability { id, dismissed, found_at, ..n };
                if n != *s {
                    out.push(n);
                }
            }
            // Before anything is known, nothing is said to be gone.
            None if s.gone_at.is_none() && (s.advisory.is_some() || !not_yet.contains(&s.ecosystem)) => {
                out.push(Vulnerability { gone_at: Some(now), ..s.clone() })
            }
            None => {}
        }
    }
    out.extend(new.into_iter().map(|n| Vulnerability { found_at: now, ..n }));
    out
}

/// What this server compared already.
#[derive(Default)]
pub struct Compared(BTreeMap<String, u64>);

pub const CHECK: &str = "code.check_packages";
/// Compares one repository whose packages changed, or all of them after something new was
/// published. Says whether there may be more to do.
pub fn check(
    engine: &Engine,
    realm: &str,
    now: u64,
    known: &dyn Published,
    done: &mut Compared,
) -> Result<bool, Fault> {
    let look = |v: &View| {
        v.as_system("all of them are compared, and each reader is shown only theirs", |v| {
            Ok(v.list::<ToCheck>(&(), None, 1)?.items.pop())
        })
    };
    let me = || Actor::nobody("system");
    if let Some(next) = engine.look(realm, me(), now, look)?.0 {
        check_one(engine, realm, now, known, &next.repo, Some(next.same))?;
        return Ok(true);
    }
    let stamp = known.stamp();
    if done.0.get(realm) == Some(&stamp) {
        return Ok(false);
    }
    let all = engine.look(realm, me(), now, |v| {
        v.as_system("all of them are compared", |v| {
            let all = v.list::<MadeOf>(&(), None, usize::MAX)?.items.into_iter();
            let all = all.filter(|m| !m.files.is_empty());
            Ok((all.collect::<Vec<_>>(), v.get::<Advised>(&())?.unwrap_or_default()))
        })
    })?;
    let (repos, was) = all.0;
    let mut used = BTreeSet::new();
    for r in repos {
        used.extend(check_one(engine, realm, now, known, &r.repo, None)?);
    }
    let stands = known.stands(&used);
    if stands != was.stands {
        engine.system(realm, CHECK, now, move |tx| {
            tx.put(&Advised { stands })?;
            Ok(Value::Null)
        })?;
    }
    done.0.insert(realm.into(), stamp);
    Ok(true)
}
/// Gives the ecosystems its packages come from.
fn check_one(
    engine: &Engine,
    realm: &str,
    now: u64,
    known: &dyn Published,
    repo: &str,
    asked: Option<bool>,
) -> Result<BTreeSet<Ecosystem>, Fault> {
    let read = |v: &View| {
        let all = |v: &View| {
            let saved = v.list::<Vulnerability>(&(repo,), None, usize::MAX)?.items;
            let own = v.list::<Advice>(&(), None, usize::MAX)?.items;
            Ok((v.list::<Lock>(&(repo,), None, usize::MAX)?.items, saved, own))
        };
        v.as_system("each reader is shown only theirs", all)
    };
    let (locks, saved, own) = engine.look(realm, Actor::nobody("system"), now, read)?.0;
    let used: BTreeSet<Ecosystem> = locks.iter().flat_map(|l| &l.packages).map(|u| u.package.ecosystem).collect();
    let not_yet: BTreeSet<Ecosystem> =
        known.stands(&used).into_iter().filter(|s| s.at.is_none()).map(|s| s.ecosystem).collect();
    let change = differences(compare(repo, &locks, &own, known)?, &saved, &not_yet, now);
    if change.is_empty() && asked.is_none() {
        return Ok(used);
    }
    let repo = repo.to_owned();
    engine.system(realm, CHECK, now, move |tx| {
        let Some(r) = tx.get::<Repo>(&repo)? else { return Ok(Value::Null) };
        // They changed again while this was compared.
        if tx.list::<Lock>(&(&repo,), None, usize::MAX)?.items.iter().map(|l| &l.blob).ne(locks.iter().map(|l| &l.blob))
        {
            return Ok(Value::Null);
        }
        let (mut news, mut gone) = (0, 0);
        for mut n in change {
            // Someone may have dismissed it in the meantime.
            if let Some(s) = tx.get::<Vulnerability>(&n.key())? {
                n.dismissed = s.dismissed;
            }
            news += u64::from(n.found_at == tx.now() && n.gone_at.is_none() && n.dismissed.is_none());
            gone += u64::from(n.gone_at.is_some());
            tx.put(&n)?;
        }
        if gone > 0 {
            tx.emit(&r.scope(), &r.subject(), &VulnerabilitiesGone { repo: repo.clone(), count: gone })?;
        }
        if news > 0 {
            tx.emit(&r.scope(), &r.subject(), &VulnerabilitiesFound { repo: repo.clone(), count: news })?;
        }
        if let Some(done) = tx.get::<ToCheck>(&repo)?.filter(|t| asked == Some(t.same)) {
            tx.remove(&done)?;
            if done.same {
                return Ok(Value::Null);
            }
            tx.emit(&r.scope(), &r.subject(), &PackagesChanged { repo: repo.clone() })?;
        }
        Ok(Value::Null)
    })?;
    Ok(used)
}
/// Whether something changed that was not compared yet.
pub(crate) fn is_waiting(v: &View, repo: &str) -> Result<bool, Fault> {
    let id = repo.to_owned();
    v.as_system("only whether there is", |v| Ok(v.get::<ToRead>(&id)?.is_some() || v.get::<ToCheck>(&id)?.is_some()))
}

/// The effect that asks for licenses where the packages come from.
pub const LICENSES: &str = "code.licenses";
/// How many are asked for in one go.
const SOME: usize = 100;
fn ask(tx: &mut Tx, m: &mut MadeOf, not: &BTreeSet<Ecosystem>, tries: u32, wait: u64) -> Result<(), Fault> {
    m.turn += 1;
    let work = json!({ "repo": m.repo, "turn": m.turn, "tries": tries, "not": not });
    tx.effect(LICENSES, &m.scope(), work, tx.now() + wait)?;
    Ok(())
}
/// The packages whose license the server should ask for.
pub fn unlicensed(v: &View, payload: &Value) -> Result<Vec<Key>, Fault> {
    let repo = payload["repo"].as_str().unwrap_or_default();
    v.as_system("only the server that asks sees them", |v| {
        if v.get::<MadeOf>(&repo.to_owned())?.is_none_or(|m| payload["turn"] != m.turn) {
            return Ok(vec![]);
        }
        let not: BTreeSet<Ecosystem> = serde_json::from_value(payload["not"].clone())?;
        let locks = v.list::<Lock>(&(repo,), None, usize::MAX)?.items;
        let all = locks.iter().flat_map(|l| &l.packages).filter(|u| u.is_unlicensed()).map(|u| key(&u.package));
        let all = all.filter(|k| !not.contains(&k.0));
        Ok(all.collect::<BTreeSet<Key>>().into_iter().take(SOME).collect())
    })
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Licenses {
    /// Nothing where the package does not say.
    pub found: Vec<(Key, Option<String>)>,
    /// Where these come from did not answer.
    pub failed: BTreeSet<Ecosystem>,
}
pub(crate) fn licensed(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let repo = payload["repo"].as_str().unwrap_or_default().to_owned();
    let Some(mut made) = tx.get::<MadeOf>(&repo)?.filter(|m| payload["turn"] == m.turn) else { return Ok(()) };
    let r: Licenses = serde_json::from_value(result.clone())?;
    let found: BTreeMap<Key, Option<String>> = r.found.into_iter().collect();
    let mut not: BTreeSet<Ecosystem> = serde_json::from_value(payload["not"].clone())?;
    not.extend(r.failed);
    // Whether some are left where it answers, and where it does not.
    let (mut more, mut stuck) = (false, false);
    for mut l in tx.list::<Lock>(&(&repo,), None, usize::MAX)?.items {
        let mut changed = false;
        for u in l.packages.iter_mut().filter(|u| u.is_unlicensed()) {
            if let Some(license) = found.get(&key(&u.package)) {
                u.package.license.clone_from(license);
                u.asked = true;
                changed = true;
            } else {
                *(if not.contains(&u.package.ecosystem) { &mut stuck } else { &mut more }) = true;
            }
        }
        if changed {
            tx.put(&l)?;
        }
    }
    let tries = payload["tries"].as_u64().unwrap_or_default() as u32;
    match (more, stuck) {
        (true, _) => ask(tx, &mut made, &not, tries, 0)?,
        // After an hour, two, four and eight. After that when the files change.
        (false, true) if tries < 4 => ask(tx, &mut made, &BTreeSet::new(), tries + 1, 3_600_000 << tries)?,
        _ => return Ok(()),
    }
    tx.put(&made)
}
