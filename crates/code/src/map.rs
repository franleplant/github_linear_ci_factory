//! The map of a repository: its parts, what each uses, what changed there, and when a person last
//! looked (CODE-19).
//!
//! A worker reads the default branch, a moment behind it. Everything it writes down can be made
//! again from the code. What people did is noted as it happens ([`looked`]), by the folders of the
//! files they saw, so that it stays right when the parts change.

use crate::brought::Included;
use crate::model::{HEADS, PartDescribed, Repo};
use crate::packs::{Reader, fault};
use kernel::log::sha256_hex;
use kernel::*;
use objects::{Mode, Oid, Source, diff};
use outline::{Layout, words};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use symbols::Language;

/// Goes up when more is read, so that everything is read again.
const VERSION: u64 = 2;
const DAY: u64 = 24 * 60 * 60 * 1000;
/// How long changes are kept for the map, and how many are looked at the first time.
pub const KEPT: u64 = 90 * DAY;
const FIRST: usize = 1000;
/// Without someone looking for this long, and with this many changes since, a part stands out.
pub const LONG: u64 = 7 * DAY;
pub const OFTEN: usize = 5;
/// The most characters a description has.
pub(crate) const LONGEST: usize = 1000;

/// A part of a repository, as its default branch has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    /// Its folder. Empty for what is in no other part.
    pub path: String,
    pub package: Option<String>,
    pub files: usize,
    /// The same as long as nothing in it changed.
    pub print: String,
    pub words: Option<Words>,
    pub uses: Vec<Use>,
}
/// What a part says about itself, and where.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OwnWords")]
pub struct Words {
    pub text: String,
    pub path: String,
    pub line: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UseOfPart")]
pub struct Use {
    /// The folder of the part that is used.
    pub part: String,
    /// How many files name something from it. None, if only the file that describes the package
    /// says so.
    pub files: usize,
    /// One place that shows it.
    pub path: String,
    pub line: u32,
}
/// The map of one repository.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapOf {
    pub repo: String,
    pub version: u64,
    pub commit: Oid,
    /// The same as long as the parts and the names of packages are.
    shape: String,
    pub parts: Vec<Part>,
}
/// A file that names something that may be in another part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Naming {
    repo: String,
    path: String,
    /// What it names, with the line. Where that leads can change without the file changing.
    names: Vec<(String, u32)>,
}
/// A change that the default branch took.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Touch {
    pub repo: String,
    pub commit: Oid,
    /// Milliseconds since 1970, as the commit says.
    pub at: u64,
    pub parts: Vec<String>,
}
/// How someone looked at code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "HowLooked")]
pub enum How {
    /// Had a file open, or marked it as viewed.
    Read,
    /// Said something about a change to it.
    Reviewed,
    Approved,
}
/// The last time that a person looked at something in a folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Looked {
    repo: String,
    folder: String,
    how: How,
    at: u64,
    /// Nobody is named for having read something, because that is nobody else's business.
    by: Option<String>,
    /// The pull request it was about.
    subject: Option<String>,
}
/// Words about a part that someone, or a program, wrote for the map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Described {
    pub repo: String,
    pub part: String,
    pub text: String,
    pub origin: Origin,
    pub by: Author,
    /// Written by a person themselves, and by no program for them.
    pub by_person: bool,
    /// The model that wrote it, if one did.
    pub model: Option<String>,
    pub at: u64,
    /// The version of the code it was written for, and what was in the part then.
    pub commit: Oid,
    pub print: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct ToMap {
    repo: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Asked {
    version: u64,
}

macro_rules! records {
    ($($name:ident $table:literal ($s:ident) $key:ty = $of:expr;)*) => {$(
        impl Record for $name {
            const TABLE: &'static str = $table;
            type Key = $key;
            fn key(&self) -> Self::Key {
                let $s = self;
                $of
            }
            fn scope(&self) -> Scope {
                Scope::repo(&self.repo)
            }
        }
    )*};
}
/// A part that a model is asked to describe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asking {
    pub repo: String,
    pub part: String,
    pub id: String,
    pub by: Author,
    pub at: u64,
    /// The money set aside for it, as whoever set it aside wrote it down.
    pub held: Option<Value>,
    /// In words, why nothing came of it.
    pub problem: Option<String>,
}
records! {
    Asking "code_asking" (s) (String, String) = (s.repo.clone(), s.part.clone());
    MapOf "code_map" (s) String = s.repo.clone();
    ToMap "code_to_map" (s) String = s.repo.clone();
    Naming "code_naming" (s) (String, String) = (s.repo.clone(), s.path.clone());
    // The latest first.
    Touch "code_touch" (s) (String, u64, String) = (s.repo.clone(), u64::MAX - s.at, s.commit.to_string());
    Looked "code_looked" (s) (String, String, u64) = (s.repo.clone(), s.folder.clone(), s.how as u64);
}
impl Record for Described {
    const TABLE: &'static str = "code_described";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.part.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
impl Record for Asked {
    const TABLE: &'static str = "code_map_asked";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// Something a repository says always holds, for the parts it is about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "HoldsForPart")]
pub struct Holds {
    /// Such as `claim:k3f9`.
    pub claim: String,
    pub text: String,
    /// How well it is supported on the main branch, in a word.
    pub state: String,
    /// Whether what is known speaks for it. Absent if nothing speaks for or against.
    pub good: Option<bool>,
    /// What it is about. Everything, if empty.
    pub paths: Vec<String>,
}
/// A review that a person gave.
pub struct Seen {
    pub paths: Vec<String>,
    pub how: How,
    pub at: u64,
    pub by: String,
    pub subject: String,
}
/// What other areas know about a repository, connected in `crates/app`.
#[derive(Clone, Copy)]
pub struct Around {
    pub holds: fn(&View, &Repo) -> Result<Vec<Holds>, Fault>,
    /// What people reviewed before there was a map.
    pub seen: fn(&View, &Repo) -> Result<Vec<Seen>, Fault>,
    /// Why no model can describe parts, if that is so.
    pub no_model: fn(&View) -> Result<Option<String>, Fault>,
}
impl Default for Around {
    fn default() -> Self {
        Around {
            holds: |_, _| Ok(vec![]),
            seen: |_, _| Ok(vec![]),
            no_model: |_| Ok(Some("Nothing here can ask a model.".into())),
        }
    }
}

/// Asks for a repository to be read soon.
pub fn soon(tx: &mut Tx, repo: &Repo) -> Result<(), Fault> {
    let new = ToMap { repo: repo.id.clone() };
    tx.as_system("the map follows the code", |tx| tx.put(&new))
}
/// Removes some of what is known about a repository that is gone.
pub fn forget(tx: &mut Tx, repo: &str, most: usize) -> Result<usize, Fault> {
    fn some<R: Record>(tx: &mut Tx, repo: &str, left: &mut usize) -> Result<(), Fault> {
        for r in tx.list::<R>(&(repo,), None, *left)?.items {
            tx.remove(&r)?;
            *left -= 1;
        }
        Ok(())
    }
    let mut left = most;
    some::<Naming>(tx, repo, &mut left)?;
    some::<Touch>(tx, repo, &mut left)?;
    some::<Looked>(tx, repo, &mut left)?;
    some::<Described>(tx, repo, &mut left)?;
    some::<Asking>(tx, repo, &mut left)?;
    if let Some(m) = tx.get::<MapOf>(&repo.to_owned())? {
        tx.remove(&m)?;
    }
    if let Some(m) = tx.get::<ToMap>(&repo.to_owned())? {
        tx.remove(&m)?;
    }
    Ok(most - left)
}
pub(crate) fn is_waiting(v: &View, repo: &str) -> Result<bool, Fault> {
    let id = repo.to_owned();
    v.as_system("only whether there is", |v| Ok(v.get::<ToMap>(&id)?.is_some()))
}

/// The most folders that one look is noted for.
const FOLDERS: usize = 500;
/// Reading the same again within an hour says nothing new.
const AGAIN: u64 = 60 * 60 * 1000;
/// Whoever acts looked at these files. Does nothing unless it is a person themselves, because the
/// map says when people did.
pub fn looked<'a>(
    tx: &mut Tx,
    repo: &str,
    paths: impl IntoIterator<Item = &'a str>,
    how: How,
    subject: Option<&str>,
) -> Result<(), Fault> {
    if !tx.actor().is_on_screen() {
        return Ok(());
    }
    let (at, by) = (tx.now(), tx.actor().member.clone());
    tx.as_system("whoever may read code or review it is noted for the map", |tx| {
        note(tx, repo, paths, how, at, Some(by), subject)
    })
}
fn note<'a>(
    tx: &mut Tx,
    repo: &str,
    paths: impl IntoIterator<Item = &'a str>,
    how: How,
    at: u64,
    by: Option<String>,
    subject: Option<&str>,
) -> Result<(), Fault> {
    let folders: BTreeSet<&str> = paths.into_iter().map(|p| p.rsplit_once('/').map_or("", |p| p.0)).collect();
    for folder in folders.into_iter().take(FOLDERS) {
        let old = tx.get::<Looked>(&(repo.into(), folder.into(), how as u64))?;
        let wait = if how == How::Read { AGAIN } else { 0 };
        if old.is_some_and(|o| o.at + wait > at) {
            continue;
        }
        tx.put(&Looked {
            repo: repo.into(),
            folder: folder.into(),
            how,
            at,
            by: by.clone().filter(|_| how != How::Read),
            subject: subject.map(Into::into),
        })?;
    }
    Ok(())
}

/// What the worker found, before it is kept.
struct Found {
    map: MapOf,
    naming: Vec<Naming>,
    /// Files that name nothing like that any more.
    gone: Vec<Naming>,
    touched: Vec<Touch>,
    /// What was known of earlier changes is about other parts.
    anew: bool,
}

fn files(s: &Reader, tree: Oid) -> Result<BTreeMap<String, Oid>, Fault> {
    let mut out = BTreeMap::new();
    let mut open = vec![(String::new(), tree)];
    while let Some((at, tree)) = open.pop() {
        for e in s.tree(tree).map_err(fault)? {
            let path = if at.is_empty() { e.text() } else { format!("{at}/{}", e.text()) };
            match e.mode {
                Mode::Folder => open.push((path, e.id)),
                Mode::File | Mode::Executable => drop(out.insert(path, e.id)),
                Mode::Link | Mode::Submodule => {}
            }
        }
    }
    Ok(out)
}
/// Text that is small enough to have been written by someone.
fn text(s: &Reader, id: Oid) -> Result<Option<String>, Fault> {
    let small = s.header(id).map_err(fault)?.is_some_and(|h| h.1 <= symbols::LARGEST as u64);
    Ok(if small { Some(String::from_utf8_lossy(&s.blob(id).map_err(fault)?).into_owned()) } else { None })
}

fn draw(s: &Reader, repo: &str, tip: Oid, old: Option<MapOf>, known: Vec<Naming>, now: u64) -> Result<Found, Fault> {
    let tree = |c: Oid| Ok::<_, Fault>(s.commit(c).map_err(fault)?.tree);
    let files = files(s, tree(tip)?)?;
    let mut manifests = BTreeMap::new();
    for (path, id) in files.iter().filter(|(p, _)| outline::layout::is_wanted(p)) {
        if let Some(t) = text(s, *id)? {
            manifests.insert(path.clone(), t);
        }
    }
    let layout = Layout::new(files.keys().cloned().collect(), &manifests);
    let packages: Vec<_> = layout.parts.iter().map(|p| (&p.path, &p.package)).collect();
    let shape = sha256_hex(&serde_json::to_vec(&packages)?);
    let old = old.filter(|o| o.version == VERSION);
    let same = old.as_ref().filter(|o| o.shape == shape);

    // What each file names. Only those that changed are read, if the parts are the same.
    let mut naming: BTreeMap<String, Naming> = known.into_iter().map(|n| (n.path.clone(), n)).collect();
    let before = same.map(|o| tree(o.commit)).transpose()?;
    let changes = match before {
        Some(b) => diff::trees(s, Some(b), Some(tree(tip)?)).map_err(fault)?.into_iter().map(|c| c.path).collect(),
        None => naming.keys().chain(files.keys()).cloned().collect::<BTreeSet<String>>(),
    };
    let (mut new, mut gone) = (Vec::new(), Vec::new());
    for path in changes {
        let mut names = Vec::new();
        if let Some(id) = files.get(&path).filter(|_| Language::of(&path).is_some()) {
            let all = text(s, *id)?.map(|t| symbols::imports(&path, &t)).unwrap_or_default().into_iter();
            names.extend(all.filter(|i| layout.may_lead(&path, &i.name)).map(|i| (i.name, i.line)));
        }
        let was = naming.remove(&path);
        if names.is_empty() {
            gone.extend(was);
            continue;
        }
        let n = Naming { repo: repo.into(), path: path.clone(), names };
        if was.as_ref() != Some(&n) {
            new.push(n.clone());
        }
        naming.insert(path, n);
    }

    let mut uses: BTreeMap<(&str, &str), Use> = BTreeMap::new();
    for n in naming.values() {
        let own = layout.part_of(&n.path);
        let mut met = BTreeSet::from([own]);
        for (name, line) in &n.names {
            let Some(there) = layout.leads_to(&n.path, name) else { continue };
            let part = layout.part_of(&there);
            if met.insert(part) {
                let new = || Use { part: part.into(), files: 0, path: n.path.clone(), line: *line };
                uses.entry((own, part)).or_insert_with(new).files += 1;
            }
        }
    }
    for p in &layout.parts {
        for (part, (path, line)) in &p.declared {
            let one = Use { part: part.clone(), files: 0, path: path.clone(), line: *line };
            uses.entry((&p.path, part)).or_insert(one);
        }
    }
    let mut prints: BTreeMap<&str, String> = BTreeMap::new();
    for (path, id) in &files {
        *prints.entry(layout.part_of(path)).or_default() += &format!("{path}\0{id}\n");
    }
    let mut parts = Vec::new();
    for p in &layout.parts {
        parts.push(Part {
            print: sha256_hex(prints.get(p.path.as_str()).map(String::as_bytes).unwrap_or_default()),
            words: own_words(s, &files, &p.path)?,
            uses: uses.range((p.path.as_str(), "")..).take_while(|u| u.0.0 == p.path).map(|u| u.1.clone()).collect(),
            path: p.path.clone(),
            package: p.package.clone(),
            files: p.files,
        });
    }
    let since = same.map(|o| o.commit);
    let (touched, whole) = history(s, repo, tip, since, &layout, now)?;
    let map = MapOf { repo: repo.into(), version: VERSION, commit: tip, shape, parts };
    Ok(Found { map, naming: new, gone, touched, anew: whole })
}

fn own_words(s: &Reader, files: &BTreeMap<String, Oid>, part: &str) -> Result<Option<Words>, Fault> {
    let start = if part.is_empty() { String::new() } else { format!("{part}/") };
    let inside = files.range(start.clone()..).take_while(|f| f.0.starts_with(&start));
    // Every file is within the whole repository, and only a few deep in it can introduce it.
    let mut may: Vec<_> = inside.filter_map(|(p, id)| Some((words::introduces(&p[start.len()..])?, p, id))).collect();
    may.sort();
    for (_, path, id) in may {
        if let Some(w) = text(s, *id)?.and_then(|t| words::of(path, &t)) {
            return Ok(Some(Words { text: w.text, path: path.clone(), line: w.line }));
        }
    }
    Ok(None)
}

/// The changes that the branch took since a commit, each with the parts it touched. If that commit
/// is not behind it any more, those of the last months, and `true`.
fn history(
    s: &Reader,
    repo: &str,
    tip: Oid,
    since: Option<Oid>,
    layout: &Layout,
    now: u64,
) -> Result<(Vec<Touch>, bool), Fault> {
    let mut out = Vec::new();
    let mut next = Some(tip);
    let mut met = false;
    while let Some(id) = next.filter(|_| out.len() < FIRST) {
        if Some(id) == since {
            met = true;
            break;
        }
        let c = s.commit(id).map_err(fault)?;
        // Clocks can be wrong, and nothing changed in the future.
        let at = u64::try_from(c.committer.at.saturating_mul(1000)).unwrap_or(0).min(now);
        if at + KEPT < now {
            break;
        }
        let before = c.parents.first().map(|p| Ok::<_, Fault>(s.commit(*p).map_err(fault)?.tree)).transpose()?;
        let changes = diff::trees(s, before, Some(c.tree)).map_err(fault)?;
        let parts: BTreeSet<&str> = changes.iter().map(|c| layout.part_of(&c.path)).collect();
        let parts = parts.into_iter().map(Into::into).collect();
        out.push(Touch { repo: repo.into(), commit: id, at, parts });
        next = c.parents.first().copied();
    }
    Ok((out, !met))
}

pub const READER: &str = "code.map";
/// How many records are written at once, so that nobody waits long.
const TOGETHER: usize = 2000;
/// Brings the map of one repository up to date. Says whether there may be more to do.
pub fn read(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let next = |v: &View| {
        v.as_system("all code is read, and each reader is shown only theirs", |v| {
            let Some(next) = v.list::<ToMap>(&(), None, 1)?.items.pop() else {
                return Ok(Err(v.get::<Asked>(&())?.map_or(0, |a| a.version) < VERSION));
            };
            let repo = v.get::<Repo>(&next.repo)?.filter(Repo::is_here);
            let Some(repo) = repo else { return Ok(Ok((next.repo, None))) };
            let name = format!("{HEADS}{}", repo.default_branch);
            let Some(tip) = crate::gate::current(v, &repo, &name)?.map(|r| r.target()) else {
                return Ok(Ok((next.repo, None)));
            };
            let old = v.get::<MapOf>(&repo.id)?;
            let known = v.list::<Naming>(&(&repo.id,), None, usize::MAX)?.items;
            let seen = if old.is_none() { (v.service::<Around>()?.seen)(v, &repo)? } else { vec![] };
            let s = repo.reader(v)?;
            Ok(Ok((next.repo, Some((tip, old, known, seen, s)))))
        })
    };
    let (repo, found) = match engine.look(realm, Actor::nobody("system"), now, next)?.0 {
        Ok(f) => f,
        Err(false) => return Ok(false),
        Err(true) => {
            engine.system(realm, READER, now, |tx| {
                for r in tx.list::<Repo>(&(), None, usize::MAX)?.items {
                    soon(tx, &r)?;
                }
                tx.put(&Asked { version: VERSION })?;
                Ok(Value::Null)
            })?;
            return Ok(true);
        }
    };
    let Some((tip, old, known, seen, s)) = found else {
        // Nothing is in it. What people did there is still known, should it get code again.
        engine.system(realm, READER, now, move |tx| {
            if let Some(m) = tx.get::<MapOf>(&repo)? {
                tx.remove(&m)?;
            }
            if let Some(done) = tx.get::<ToMap>(&repo)? {
                tx.remove(&done)?;
            }
            Ok(Value::Null)
        })?;
        return Ok(true);
    };
    let Found { map, naming, gone, touched, anew } = draw(&s, &repo, tip, old, known, now)?;
    // Until the map itself is kept, all of this is done again from where it was.
    let mut naming = naming.into_iter().peekable();
    while naming.peek().is_some() {
        let some: Vec<Naming> = naming.by_ref().take(TOGETHER).collect();
        engine.system(realm, READER, now, move |tx| {
            some.iter().try_for_each(|n| tx.put(n))?;
            Ok(Value::Null)
        })?;
    }
    engine.system(realm, READER, now, move |tx| {
        // Deleted for good in the meantime.
        let Some(r) = tx.get::<Repo>(&repo)? else { return Ok(Value::Null) };
        for n in &gone {
            tx.remove(n)?;
        }
        for t in tx.list::<Touch>(&(&repo,), None, usize::MAX)?.items {
            if anew || t.at + KEPT < now {
                tx.remove(&t)?;
            }
        }
        touched.iter().try_for_each(|t| tx.put(t))?;
        for s in seen {
            note(tx, &repo, s.paths.iter().map(String::as_str), s.how, s.at, Some(s.by), Some(&s.subject))?;
        }
        tx.put(&map)?;
        let now = crate::gate::current(tx, &r, &format!("{HEADS}{}", r.default_branch))?;
        if now.is_none_or(|n| n.target() == map.commit)
            && let Some(done) = tx.get::<ToMap>(&repo)?
        {
            tx.remove(&done)?;
        }
        Ok(Value::Null)
    })?;
    Ok(true)
}

/// Asks for a description. `crates/app` has a model write it.
pub const DESCRIBE: &str = "code.describe";
pub(crate) fn ask(tx: &mut Tx, repo: &Repo, part: &str) -> Result<(), Fault> {
    let new = Asking {
        repo: repo.id.clone(),
        part: part.into(),
        id: tx.new_id(),
        by: tx.actor().author(),
        at: tx.now(),
        held: None,
        problem: None,
    };
    tx.effect(DESCRIBE, &repo.scope(), json!({ "repo": repo.id, "part": part, "id": new.id }), tx.now())?;
    tx.put(&new)
}
/// What a wish for a description is about, unless it was answered or asked again since.
pub fn asked(v: &View, wish: &Value) -> Result<Option<Asking>, Fault> {
    let text = |k: &str| wish[k].as_str().unwrap_or_default().to_owned();
    let found = v.get::<Asking>(&(text("repo"), text("part")))?;
    Ok(found.filter(|a| wish["id"] == a.id && a.problem.is_none()))
}
pub fn hold(tx: &mut Tx, a: &Asking, held: Value) -> Result<(), Fault> {
    tx.put(&Asking { held: Some(held), ..a.clone() })
}
/// What a model gets to see of a part.
pub struct Shown {
    pub repo: String,
    pub part: Part,
    pub commit: Oid,
    pub text: String,
}
/// The code of a part in few letters: what it says about itself, the names of its files, and what
/// they define.
pub fn to_describe(v: &View, repo: &str, part: &str, most: usize) -> Result<Option<Shown>, Fault> {
    const FILES: usize = 60;
    let Some(r) = v.get::<Repo>(&repo.to_owned())?.filter(Repo::is_here) else { return Ok(None) };
    let Some(m) = v.get::<MapOf>(&r.id)? else { return Ok(None) };
    let Some(p) = m.parts.iter().find(|p| p.path == part).cloned() else { return Ok(None) };
    let s = r.reader(v)?;
    let all = files(&s, s.commit(m.commit).map_err(fault)?.tree)?;
    let own =
        all.iter().filter(|(path, _)| outline::layout::part_of(m.parts.iter().map(|p| p.path.as_str()), path) == part);
    let mut own: Vec<(&String, &Oid)> = own.collect();
    // Those that introduce it, then those with something defined in them, closest to the top.
    let inside = |path: &str| path[part.len()..].trim_start_matches('/').to_owned();
    own.sort_by_key(|(path, _)| {
        (
            words::introduces(&inside(path)).unwrap_or(usize::MAX),
            Language::of(path).is_none(),
            path.matches('/').count(),
            *path,
        )
    });
    let mut out = String::new();
    if let Some(w) = &p.words {
        out.push_str(&format!("It says about itself, in {}: {}\n", w.path, w.text));
    }
    let uses: Vec<&str> = p.uses.iter().map(|u| u.part.as_str()).collect();
    out.push_str(&format!("It has {} files and uses these other parts: {}\n", p.files, uses.join(", ")));
    for (path, id) in own.into_iter().take(FILES) {
        out.push_str(&format!("\n{path}\n"));
        let Some(t) = text(&s, *id)? else { continue };
        if words::introduces(&inside(path)).is_some() {
            out.extend(t.chars().take(1500));
            out.push('\n');
        }
        for d in symbols::symbols(path, &t).iter().filter(|d| d.inside.len() < 2).take(40) {
            out.push_str(&format!("  {}\n", d.full()));
        }
        if out.len() > most {
            break;
        }
    }
    let text = out.chars().take(most).collect();
    Ok(Some(Shown { repo: r.name, part: p, commit: m.commit, text }))
}
/// Keeps what a model wrote, for the code it was shown. A person who wrote something in the
/// meantime has the last word.
pub fn described(tx: &mut Tx, a: &Asking, said: &str, model: &str, p: &Part, commit: Oid) -> Result<(), Fault> {
    let scope = Scope::repo(&a.repo);
    if !tx.get::<Described>(&(a.repo.clone(), a.part.clone()))?.is_some_and(|d| d.by_person) {
        let text: String = said.chars().take(LONGEST).collect();
        let origin = tx.origin(&scope, &[&text], None)?;
        tx.put(&Described {
            repo: a.repo.clone(),
            part: a.part.clone(),
            text,
            origin,
            by: a.by.clone(),
            by_person: false,
            model: Some(model.into()),
            at: tx.now(),
            commit,
            print: p.print.clone(),
        })?;
        let e = PartDescribed { repo: a.repo.clone(), by_person: false };
        tx.emit(&scope, &format!("repo:{}", a.repo), &e)?;
    }
    tx.remove(a)
}
pub fn not_described(tx: &mut Tx, a: Asking, why: String) -> Result<(), Fault> {
    tx.put(&Asking { held: None, problem: Some(why), ..a })
}

/// The last time a person did something in a part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "LastLook")]
pub struct Look {
    pub how: How,
    /// Milliseconds since 1970.
    pub at: u64,
    /// Who it was. Absent for reading, which nobody is named for.
    pub by: Option<String>,
    /// The pull request it was about, such as `pull:12`.
    pub subject: Option<String>,
}
/// By part, the last time for each way of looking.
pub(crate) fn looks(v: &View, repo: &str, parts: &[Part]) -> Result<BTreeMap<String, BTreeMap<How, Look>>, Fault> {
    let mut out: BTreeMap<String, BTreeMap<How, Look>> = BTreeMap::new();
    for l in v.list::<Looked>(&(repo,), None, usize::MAX)?.items {
        let part = outline::layout::part_of(parts.iter().map(|p| p.path.as_str()), &l.folder);
        let known = out.entry(part.to_owned()).or_default();
        if known.get(&l.how).is_none_or(|k| k.at < l.at) {
            known.insert(l.how, Look { how: l.how, at: l.at, by: l.by, subject: l.subject });
        }
    }
    Ok(out)
}
/// How many changes nobody looked at, if there are enough of them and it has been long enough to
/// say so. `changes` are the times of all changes, and `begun` is when there was something to see.
pub(crate) fn unseen(changes: impl Iterator<Item = u64>, last: Option<u64>, begun: u64, now: u64) -> Option<usize> {
    let since = changes.filter(|c| last.is_none_or(|l| *c > l)).count();
    (since >= OFTEN && last.unwrap_or(begun) + LONG <= now).then_some(since)
}
/// Whether something said to be about `paths` is about this part, or about something in it.
pub(crate) fn is_about(paths: &[String], parts: &[Part], part: &str) -> bool {
    paths.iter().any(|p| {
        // What comes before the first folder with a sign for "any" in it.
        let head = match p.find(['*', '?', '[', '{']) {
            Some(i) => p[..i].rsplit_once('/').map_or("", |h| h.0),
            None => p.trim_end_matches('/'),
        };
        let of = outline::layout::part_of(parts.iter().map(|p| p.path.as_str()), head);
        of == part || (!head.is_empty() && outline::layout::is_in(part, head))
    })
}

/// A commit in the list of what changed.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChangeOfPart")]
pub struct Changed {
    pub commit: Oid,
    pub title: String,
    pub at: u64,
    /// The pull request that brought it.
    pub brought: Option<Included>,
}
