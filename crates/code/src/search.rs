//! Finding things in all code someone can read (CODE-5).
//!
//! A worker keeps an index of each repository's default branch, a moment behind it. The index is
//! only a way to find files quickly: what is shown is read from the commit it was made from, and
//! only from repositories the reader can see. Without it nothing else stops (QUAL-4).

use crate::model::{HEADS, Repo, RepoName};
use crate::packs::{Reader, fault};
use ::search::{Builder, Doc, LARGEST, Named, Plan, Segment, is_text, merge};
use files::store::{Contents, Files};
use kernel::*;
use objects::{Mode, Oid, Source, diff, pack::Bytes};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::Arc;

/// Goes up when more is put in the index, so that everything is indexed again.
const VERSION: u64 = 1;

/// The index of a repository.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Indexed {
    pub repo: String,
    pub version: u64,
    /// What it was made from.
    pub commit: Oid,
    pub parts: Vec<PartOf>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartOf {
    /// Where it is in the file store.
    pub hash: String,
    pub files: u32,
    /// Files that changed or went since, by their number in it.
    pub gone: BTreeSet<u32>,
}
impl PartOf {
    fn left(&self) -> u32 {
        self.files.saturating_sub(self.gone.len() as u32)
    }
}
impl Record for Indexed {
    const TABLE: &'static str = "code_index";
    type Key = String;
    fn key(&self) -> String {
        self.repo.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
/// A repository whose default branch moved since it was indexed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct ToIndex {
    repo: String,
}
impl Record for ToIndex {
    const TABLE: &'static str = "code_to_index";
    type Key = String;
    fn key(&self) -> String {
        self.repo.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
/// Which version all of the organization's repositories were asked to be indexed with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Asked {
    version: u64,
}
impl Record for Asked {
    const TABLE: &'static str = "code_index_asked";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// Removes the index of a repository that is gone.
pub(crate) fn forget(tx: &mut Tx, repo: &str, _: usize) -> Result<usize, Fault> {
    let mut n = 0;
    if let Some(i) = tx.get::<Indexed>(&repo.to_owned())? {
        tx.remove(&i)?;
        n += 1;
    }
    if let Some(i) = tx.get::<ToIndex>(&repo.to_owned())? {
        tx.remove(&i)?;
        n += 1;
    }
    Ok(n)
}

/// Asks for a repository to be indexed, and for what it is made of and its map to be read, soon.
pub(crate) fn soon(tx: &mut Tx, repo: &Repo) -> Result<(), Fault> {
    let new = ToIndex { repo: repo.id.clone() };
    tx.as_system("the index follows the code", |tx| tx.put(&new))?;
    crate::parts::soon(tx, repo)?;
    crate::map::soon(tx, repo)
}

pub(crate) struct Stored(Arc<dyn Contents>);
impl Bytes for Stored {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        self.0.read_at(at, into)
    }
}
pub(crate) type Part = Segment<Stored>;
fn open(files: &Files, p: &PartOf) -> Result<Part, Fault> {
    Segment::open(Stored(files.open(&p.hash)?)).map_err(fault)
}

/// What is remembered about a definition, besides its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct About {
    pub kind: Defines,
    pub line: u32,
    pub inside: String,
}
/// What kind of thing a name stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Defines {
    Function,
    Method,
    Type,
    Interface,
    Alias,
    Module,
    Constant,
    Variable,
    Field,
    Macro,
    Theorem,
}
const KINDS: [(symbols::Kind, Defines); 11] = [
    (symbols::Kind::Function, Defines::Function),
    (symbols::Kind::Method, Defines::Method),
    (symbols::Kind::Type, Defines::Type),
    (symbols::Kind::Interface, Defines::Interface),
    (symbols::Kind::Alias, Defines::Alias),
    (symbols::Kind::Module, Defines::Module),
    (symbols::Kind::Constant, Defines::Constant),
    (symbols::Kind::Variable, Defines::Variable),
    (symbols::Kind::Field, Defines::Field),
    (symbols::Kind::Macro, Defines::Macro),
    (symbols::Kind::Theorem, Defines::Theorem),
];
fn names(path: &str, text: &[u8]) -> Vec<Named> {
    let text = String::from_utf8_lossy(text);
    let one = |s: symbols::Symbol| {
        let kind = KINDS.iter().position(|k| k.0 == s.kind).unwrap_or_default() as u8;
        let mut about = vec![kind];
        about.extend(s.line.to_le_bytes());
        about.extend(s.inside.join(".").bytes());
        Named { name: s.name, about }
    };
    symbols::symbols(path, &text).into_iter().map(one).collect()
}
pub(crate) fn about(n: &Named) -> Option<About> {
    let (kind, rest) = n.about.split_first()?;
    let (line, inside) = rest.split_first_chunk::<4>()?;
    let kind = KINDS.get(usize::from(*kind))?.1;
    Some(About { kind, line: u32::from_le_bytes(*line), inside: String::from_utf8_lossy(inside).into_owned() })
}

/// How much text and how many files one part begins with.
const FULL: usize = 32 << 20;
const MANY: usize = 20_000;
/// Parts larger than this are left as they are.
const LARGE: u32 = 100_000;

/// How many files that changed are looked for one by one, and not among all.
const FEW: usize = 50;
/// How many files' entries are read at once.
pub(crate) const TOGETHER: usize = 256;

fn keep(files: &Files, b: Builder) -> Result<PartOf, Fault> {
    let count = b.count() as u32;
    let hash = files.put(&mut b.finish().as_slice())?.hash;
    Ok(PartOf { hash, files: count, gone: BTreeSet::new() })
}

/// The index of `commit`, made from that of an earlier one.
fn follow(files: &Files, s: &Reader, repo: &str, old: Option<Indexed>, commit: Oid) -> Result<Indexed, Fault> {
    let tree = |c: Oid| Ok::<_, Fault>(s.commit(c).map_err(fault)?.tree);
    let old = old.filter(|o| o.version == VERSION);
    let before = old.as_ref().map(|o| tree(o.commit)).transpose()?;
    let mut parts = old.map(|o| o.parts).unwrap_or_default();
    let changes = diff::trees(s, before, Some(tree(commit)?)).map_err(fault)?;
    let gone: BTreeSet<&str> = changes.iter().filter(|c| c.before.is_some()).map(|c| c.path.as_str()).collect();
    if !gone.is_empty() {
        for p in &mut parts {
            let part = open(files, p)?;
            let mut may = BTreeSet::new();
            if gone.len() > FEW {
                may.extend(0..part.count());
            } else {
                for path in &gone {
                    may.extend(part.matching(&Plan::path(path)).map_err(fault)?);
                }
            }
            let may: Vec<u32> = may.into_iter().collect();
            for some in may.chunks(TOGETHER) {
                let docs = some.iter().zip(part.some(some).map_err(fault)?);
                p.gone.extend(docs.filter(|(_, d)| gone.contains(d.path.as_str())).map(|(n, _)| *n));
            }
        }
    }
    let mut new = Builder::default();
    for c in &changes {
        let Some((Mode::File | Mode::Executable, id)) = c.after else { continue };
        let small = s.header(id).map_err(fault)?.is_some_and(|h| h.1 <= LARGEST as u64);
        let data = if small { s.blob(id).map_err(fault)? } else { vec![] };
        let text = small && is_text(&data);
        let found = if text { names(&c.path, &data) } else { vec![] };
        new.add(&c.path, id, text.then_some(data.as_slice()), found);
        if new.size >= FULL || new.count() >= MANY {
            parts.push(keep(files, std::mem::take(&mut new))?);
        }
    }
    if new.count() > 0 {
        parts.push(keep(files, new)?);
    }
    tidy(files, &mut parts)?;
    Ok(Indexed { repo: repo.into(), version: VERSION, commit, parts })
}
/// Puts small parts together, so that there are few, and leaves out what is gone.
fn tidy(files: &Files, parts: &mut Vec<PartOf>) -> Result<(), Fault> {
    parts.retain(|p| p.left() > 0);
    parts.sort_by_key(|p| std::cmp::Reverse(p.left()));
    loop {
        let two = match parts.as_slice() {
            // The last part never is more than half of the one before it, so there are few.
            [.., a, b] if b.left() * 2 > a.left() && a.left() + b.left() <= LARGE => 2,
            _ => 0,
        };
        let worn = parts.iter().position(|p| p.gone.len() as u32 > p.left());
        let together: Vec<PartOf> = match (two, worn) {
            (2, _) => parts.split_off(parts.len() - 2),
            (_, Some(i)) => vec![parts.remove(i)],
            _ => return Ok(()),
        };
        let open: Vec<Part> = together.iter().map(|p| open(files, p)).collect::<Result<_, _>>()?;
        let mut numbers = vec![BTreeMap::new(); open.len()];
        for (i, s) in open.iter().enumerate() {
            for (n, d) in (0_u32..).zip(s.docs().map_err(fault)?) {
                if !together[i].gone.contains(&n) {
                    numbers[i].insert(d.path, n);
                }
            }
        }
        let refs: Vec<&Part> = open.iter().collect();
        let data = merge(&refs, |i, d| numbers[i].contains_key(&d.path)).map_err(fault)?;
        let count = numbers.iter().map(BTreeMap::len).sum::<usize>() as u32;
        let hash = files.put(&mut data.as_slice())?.hash;
        parts.push(PartOf { hash, files: count, gone: BTreeSet::new() });
        parts.sort_by_key(|p| std::cmp::Reverse(p.left()));
    }
}

pub const WORKER: &str = "code.index";
/// Brings the index of one repository up to date. Says whether there may be more to do.
pub fn index(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let next = |v: &View| {
        v.as_system("the index covers all code, and each reader is shown only theirs", |v| {
            let Some(next) = v.list::<ToIndex>(&(), None, 1)?.items.pop() else {
                let asked = v.get::<Asked>(&())?.map_or(0, |a| a.version);
                return Ok(Err(asked < VERSION));
            };
            let repo = v.get::<Repo>(&next.repo)?.filter(Repo::is_here);
            let Some(repo) = repo else { return Ok(Ok((next.repo, None))) };
            let tip = crate::gate::current(v, &repo, &format!("{HEADS}{}", repo.default_branch))?.map(|r| r.target());
            let old = v.get::<Indexed>(&repo.id)?;
            let files = v.service::<Files>()?.clone();
            let s = repo.reader(v)?;
            Ok(Ok((next.repo, tip.map(|t| (t, old, files, s)))))
        })
    };
    let (repo, found) = match engine.look(realm, Actor::nobody("system"), now, next)?.0 {
        Ok(f) => f,
        Err(false) => return Ok(false),
        Err(true) => {
            engine.system(realm, WORKER, now, |tx| {
                for r in tx.list::<Repo>(&(), None, usize::MAX)?.items {
                    soon(tx, &r)?;
                }
                tx.put(&Asked { version: VERSION })?;
                Ok(Value::Null)
            })?;
            return Ok(true);
        }
    };
    let new = match found {
        Some((tip, old, files, s)) => Some(follow(&files, &s, &repo, old, tip)?),
        None => None,
    };
    engine.system(realm, WORKER, now, move |tx| {
        let still = match (tx.get::<Repo>(&repo)?, &new) {
            (Some(r), Some(n)) => {
                let tip = crate::gate::current(tx, &r, &format!("{HEADS}{}", r.default_branch))?;
                tip.is_some_and(|t| t.target() != n.commit)
            }
            _ => false,
        };
        match new {
            Some(n) => tx.put(&n)?,
            None => {
                if let Some(old) = tx.get::<Indexed>(&repo)? {
                    tx.remove(&old)?;
                }
            }
        }
        if !still && let Some(done) = tx.get::<ToIndex>(&repo)? {
            tx.remove(&done)?;
        }
        Ok(Value::Null)
    })?;
    Ok(true)
}

/// A repository to look in, with its index.
pub(crate) struct Place {
    pub repo: Repo,
    pub index: Indexed,
    parts: Vec<Part>,
    pub reader: Option<Reader>,
}
impl Place {
    pub fn open(v: &View, repo: Repo) -> Result<Option<Self>, Fault> {
        let Some(index) = v.get::<Indexed>(&repo.id)?.filter(|i| i.version == VERSION) else { return Ok(None) };
        let files = v.service::<Files>()?;
        let parts = index.parts.iter().map(|p| open(files, p)).collect::<Result<_, _>>()?;
        Ok(Some(Place { repo, index, parts, reader: None }))
    }
    pub fn parts(&self) -> impl Iterator<Item = (usize, &Part, &BTreeSet<u32>)> {
        self.parts.iter().zip(&self.index.parts).enumerate().map(|(i, (s, p))| (i, s, &p.gone))
    }
    pub fn doc(&self, part: usize, n: u32) -> Result<Doc, Fault> {
        let p = self.parts.get(part).ok_or_else(|| Fault::Broken("no such part of the index".into()))?;
        p.doc(n).map_err(fault)
    }
    pub fn some(&self, part: usize, all: &[u32]) -> Result<Vec<Doc>, Fault> {
        self.parts.get(part).map_or(Ok(vec![]), |p| p.some(all).map_err(fault))
    }
    pub fn text(&mut self, v: &View, d: &Doc) -> Result<Vec<u8>, Fault> {
        if self.reader.is_none() {
            self.reader = Some(self.repo.reader(v)?);
        }
        let r = self.reader.as_ref().ok_or_else(|| Fault::Broken("no reader".into()))?;
        r.blob(d.id).map_err(fault)
    }
}

/// Repositories someone can see, by name.
pub(crate) fn visible(v: &View, called: &[String]) -> Result<Vec<Repo>, Fault> {
    let mut out = Vec::new();
    for n in v.list::<RepoName>(&(), None, usize::MAX)?.items {
        let r = v.get::<Repo>(&n.repo)?.filter(|r| r.is_here() && r.name.to_lowercase() == n.name);
        let wanted = |r: &Repo| called.iter().any(|c| r.id == *c || r.name.to_lowercase().contains(&c.to_lowercase()));
        out.extend(r.filter(|r| called.is_empty() || wanted(r)));
    }
    Ok(out)
}
