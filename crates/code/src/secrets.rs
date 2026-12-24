//! Credentials in a repository (CODE-13). What brings one is refused, and what is there already is
//! looked through by [`look_through`]. The credential itself is never kept, shown or logged.

use crate::model::{HEADS, Pack, Ref, Repo, SecretAllowed, SecretFound};
use crate::packs::{Packs, Reader, fault};
use ::secrets as forms;
use kernel::*;
use objects::{Kind, Object, Oid, Source, diff, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A credential in one of the objects of a repository.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct CredentialAt {
    /// The same wherever the same credential is.
    pub id: String,
    /// What it is, as in "an AWS access key".
    pub kind: String,
    /// The file, commit or tag it is in.
    pub object: Oid,
    pub line: u32,
}
/// A credential that is in a repository, or that may be brought to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Credential {
    pub repo: String,
    pub id: String,
    /// Where it was seen first. Absent if it was allowed before it came.
    pub seen: Option<CredentialAt>,
    /// Milliseconds since 1970.
    pub at: u64,
    pub allowed: Option<CredentialAllowed>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CredentialAllowed {
    pub by: Author,
    pub at: u64,
    /// Why it does no harm, such as that it was replaced.
    pub reason: String,
}
impl Record for Credential {
    const TABLE: &'static str = "secret_found";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// The largest file that is looked through. What people write by hand is far smaller.
pub const LARGEST: usize = 20 << 20;

/// The credentials in one object. Folders have none.
pub fn look(o: &Object) -> Vec<CredentialAt> {
    if o.kind == Kind::Tree || o.data.len() > LARGEST {
        return vec![];
    }
    let found = forms::find(&o.data);
    if found.is_empty() {
        return vec![];
    }
    let id = o.id();
    found.into_iter().map(|f| CredentialAt { id: f.id, kind: f.kind.into(), object: id, line: f.line }).collect()
}

fn saved(tx: &Tx, repo: &Repo, id: &str) -> Result<Option<Credential>, Fault> {
    tx.get(&(repo.id.clone(), id.to_owned()))
}

/// Refuses what was found unless someone allowed it. `tips` are the commits that bring it, to say
/// where it is.
pub(crate) fn check(
    tx: &mut Tx,
    repo: &Repo,
    found: &[CredentialAt],
    s: &impl Source,
    tips: &[Oid],
) -> Result<(), Fault> {
    let mut new: BTreeMap<&str, &CredentialAt> = BTreeMap::new();
    for f in found {
        match saved(tx, repo, &f.id)? {
            Some(known) if known.allowed.is_some() => {
                if known.seen.is_none() {
                    let now = Credential { seen: Some(f.clone()), at: tx.now(), ..known };
                    tx.as_system("notes where a credential is that someone allowed", |tx| tx.put(&now))?;
                }
            }
            _ => drop(new.entry(&f.id).or_insert(f)),
        }
    }
    if new.is_empty() {
        return Ok(());
    }
    // A project that comes from elsewhere can bring hundreds, such as the keys of its tests. One code
    // stands for exactly these, so whoever allows them says so once.
    let all_of_them = code_for(new.keys().copied());
    if new.len() > 1
        && let Some(Credential { allowed: Some(allowed), .. }) = saved(tx, repo, &all_of_them)?
    {
        return tx.as_system("someone who manages the repository allowed exactly these", |tx| {
            for f in new.into_values() {
                let id = f.id.clone();
                let allowed = Some(allowed.clone());
                tx.put(&Credential { repo: repo.id.clone(), id, seen: Some(f.clone()), at: tx.now(), allowed })?;
            }
            match saved(tx, repo, &all_of_them)? {
                Some(set) => tx.remove(&set),
                None => Ok(()),
            }
        });
    }
    let mut places = Vec::new();
    let first: Vec<&CredentialAt> = new.values().copied().take(10).collect();
    let whereabouts = place(tx, repo, s, tips, &first)?;
    for f in first {
        let at = whereabouts.get(&f.object).cloned().unwrap_or_default();
        places.push(json!({ "secret": f.id, "kind": f.kind, "line": f.line, "path": at.path, "commit": at.commit }));
    }
    let say = |p: &Value| {
        let at = match (p["path"].as_str(), p["commit"].as_str()) {
            (Some(path), _) => format!("{path}, line {}", p["line"]),
            (None, Some(c)) => format!("the message of commit {}", &c[..9.min(c.len())]),
            (None, None) => "a message".into(),
        };
        format!("{} in {at} ({})", p["kind"].as_str().unwrap_or_default(), p["secret"].as_str().unwrap_or_default())
    };
    let all: Vec<String> = places.iter().map(say).collect();
    let more = new.len().saturating_sub(places.len());
    let more = if more > 0 { format!(", and {more} more") } else { String::new() };
    let together = match new.len() {
        1 => String::new(),
        n => format!(" The code {all_of_them} allows all {n} of them at once."),
    };
    let text = format!(
        "This contains what looks like a credential: {}{more}. Nothing was saved. Take it out of every commit that has it, and replace it if anyone else may have seen it. If it does no harm, someone who manages the repository can allow it by the code in brackets, with a reason.{together}",
        all.join("; ")
    );
    Err(Fault::conflict(text)
        .with(json!({ "secrets": places, "how_many": new.len(), "all": (new.len() > 1).then_some(all_of_them) })))
}

/// Refuses objects made here that have a credential in them. Call it before they are kept.
pub fn made(tx: &mut Tx, repo: &Repo, objects: &[Object]) -> Result<(), Fault> {
    let found: Vec<CredentialAt> = objects.iter().flat_map(look).collect();
    if found.is_empty() {
        return Ok(());
    }
    check(tx, repo, &found, &repo.reader(tx)?, &[])
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Whereabouts {
    pub path: Option<String>,
    /// The commit that brought it.
    pub commit: Option<Oid>,
}
/// How many commits to look through for where something came from.
const FAR: usize = 20_000;
/// Finds the commits and paths that they came in with, by looking through what is new in `tips`, or
/// through all of their history when nothing is on a branch yet.
fn place(v: &View, repo: &Repo, s: &impl Source, tips: &[Oid], found: &[&CredentialAt]) -> Result<Origins, Fault> {
    let refs = v.as_system("only where its commits are is needed", |v| v.list::<Ref>(&(&repo.id,), None, 1000))?.items;
    let old: Vec<Oid> =
        refs.iter().filter(|r| r.name.starts_with(HEADS)).map(Ref::target).filter(|t| !tips.contains(t)).collect();
    let known: Vec<Oid> = old.into_iter().filter(|o| matches!(s.header(*o), Ok(Some(_)))).collect();
    brought(s, tips, &known, found.iter().map(|f| f.object).collect())
}
/// Where each object came in. One that was not found is not here.
pub(crate) type Origins = BTreeMap<Oid, Whereabouts>;
/// History is gone through once for all of them, because that is what takes long.
fn brought(s: &impl Source, tips: &[Oid], known: &[Oid], mut objects: BTreeSet<Oid>) -> Result<Origins, Fault> {
    let mut out = Origins::new();
    for o in &objects {
        if s.header(*o).map_err(fault)?.is_some_and(|h| h.0 == Kind::Commit) {
            out.insert(*o, Whereabouts { path: None, commit: Some(*o) });
        }
    }
    objects.retain(|o| !out.contains_key(o));
    if objects.is_empty() {
        return Ok(out);
    }
    let tips: Vec<Oid> = tips.iter().copied().filter(|t| matches!(s.header(*t), Ok(Some((Kind::Commit, _))))).collect();
    for (id, c) in walk::log(s, &tips, known, 0, FAR).map_err(fault)? {
        let before = c.parents.first().map(|p| s.commit(*p)).transpose().map_err(fault)?.map(|p| p.tree);
        for c in diff::trees(s, before, Some(c.tree)).map_err(fault)? {
            if let Some((_, o)) = c.after
                && objects.remove(&o)
            {
                out.insert(o, Whereabouts { path: Some(c.path), commit: Some(id) });
            }
        }
        if objects.is_empty() {
            break;
        }
    }
    Ok(out)
}
/// Where credentials that are in the repository came in, looking from its branches.
pub(crate) fn origins(v: &View, repo: &Repo, s: &Reader, objects: BTreeSet<Oid>) -> Result<Origins, Fault> {
    let refs = v.as_system("only where its commits are is needed", |v| v.list::<Ref>(&(&repo.id,), None, 1000))?.items;
    let tips: Vec<Oid> = refs.iter().map(Ref::target).collect();
    brought(s, &tips, &[], objects)
}
/// One code for exactly these credentials, in the form that each of them has.
fn code_for<'a>(ids: impl Iterator<Item = &'a str>) -> String {
    let all: Vec<&str> = ids.collect();
    kernel::log::sha256_hex(format!("all of {}", all.join(" ")).as_bytes())[..16].to_owned()
}

pub(crate) fn allow(tx: &mut Tx, repo: &Repo, id: &str, reason: &str) -> Result<Credential, Fault> {
    let was = saved(tx, repo, id)?;
    let allowed = Some(CredentialAllowed { by: tx.actor().author(), at: tx.now(), reason: reason.into() });
    let s = match was {
        Some(s) => Credential { allowed, ..s },
        None => Credential { repo: repo.id.clone(), id: id.into(), seen: None, at: tx.now(), allowed },
    };
    tx.put(&s)?;
    tx.emit(&repo.scope(), &repo.subject(), &SecretAllowed { repo: repo.id.clone(), secret: id.into() })?;
    Ok(s)
}

pub const WORKER: &str = "code.look_for_secrets";
fn waiting(v: &View) -> Result<Option<(Pack, Arc<Packs>)>, Fault> {
    for version in 0..forms::VERSION {
        if let Some(p) = v.by::<Pack>("looked", &(version,), None, 1)?.items.pop() {
            return Ok(Some((p, Arc::clone(v.service::<Arc<Packs>>()?))));
        }
    }
    Ok(None)
}
/// Looks through one pack that arrived without being looked through, or before a kind of
/// credential was known. Says whether there may be more to do.
pub fn look_through(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let next = |v: &View| v.as_system("what was not looked through yet, wherever it is", waiting);
    let me = Actor::nobody("system");
    let Some((pack, packs)) = engine.look(realm, me, now, next)?.0 else { return Ok(false) };
    let mut found: BTreeMap<String, CredentialAt> = BTreeMap::new();
    packs.each(&pack, |o| {
        for f in look(o) {
            found.entry(f.id.clone()).or_insert(f);
        }
    })?;
    let done = move |tx: &mut Tx| {
        // It may have been packed together with others in the meantime.
        let Some(p) = tx.get::<Pack>(&pack.key())? else { return Ok(Value::Null) };
        let Some(repo) = tx.get::<Repo>(&pack.repo)? else { return Ok(Value::Null) };
        for f in found.into_values() {
            match saved(tx, &repo, &f.id)? {
                Some(s) if s.seen.is_some() => {}
                Some(s) => tx.put(&Credential { seen: Some(f), at: tx.now(), ..s })?,
                None => {
                    let e = SecretFound { repo: repo.id.clone(), secret: f.id.clone(), kind: f.kind.clone() };
                    let id = f.id.clone();
                    tx.put(&Credential { repo: repo.id.clone(), id, seen: Some(f), at: tx.now(), allowed: None })?;
                    tx.emit(&repo.scope(), &repo.subject(), &e)?;
                }
            }
        }
        tx.put(&Pack { looked: forms::VERSION, ..p })?;
        Ok(Value::Null)
    };
    engine.system(realm, WORKER, now, done)?;
    Ok(true)
}
/// The version to save with a pack that was looked through as it came.
pub const LOOKED: u64 = forms::VERSION;
