//! Looking at code: folders, files, commits, what changed, and who wrote a line (CODE-3, CODE-4).

use super::find;
use crate::brought::{self, Included};
use crate::gate::{self, current};
use crate::large::{self, Pointer};
use crate::model::*;
use crate::packs::{Reader, fault};
use crate::signing::{self, Signed};
use ::files::store::Contents;
use kernel::*;
use objects::{Kind, Mode, Oid, Source, blame, diff, object, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::sync::Arc;

/// Larger files are downloaded instead of shown.
const LARGEST_SHOWN: u64 = 2 << 20;
/// How far back a question about history looks before it says that it gave up.
const FAR: usize = 20_000;

/// The commit that a branch, a tag, or some digits of a commit stand for. The default branch if
/// nothing is given.
pub fn resolve(v: &View, repo: &Repo, s: &Reader, at: Option<&str>) -> Result<Oid, Fault> {
    let at = at.filter(|a| !a.is_empty()).unwrap_or(&repo.default_branch);
    let full =
        if at.starts_with("refs/") { vec![at.to_owned()] } else { vec![format!("{HEADS}{at}"), format!("{TAGS}{at}")] };
    for name in full {
        if let Some(r) = current(v, repo, &name)? {
            return peel(s, r.target());
        }
    }
    if at.len() >= 4 && at.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut found = Vec::new();
        for id in s.starting(&at.to_lowercase(), 20)? {
            if matches!(s.kind(id)?, Some(Kind::Commit | Kind::Tag)) {
                found.push(id);
            }
        }
        match found[..] {
            [id] => return peel(s, id),
            [_, _, ..] => return Err(Fault::invalid(format!("Several commits start with {at}. Give more of it."))),
            [] => {}
        }
    }
    if at == repo.default_branch {
        return Err(Fault::not_found("code in this repository yet"));
    }
    let shown: String = at.chars().take(200).collect();
    Err(Fault::refuse(
        kernel::op::RefusalCode::NotFound,
        format!(
            "There is no branch, tag or commit called {shown} here. If it is new, push it first, then do this again."
        ),
    ))
}
pub(crate) fn peel(s: &Reader, mut id: Oid) -> Result<Oid, Fault> {
    // Tags of tags are rare, and never this deep.
    for _ in 0..10 {
        match s.kind(id)? {
            Some(Kind::Commit) => return Ok(id),
            Some(Kind::Tag) => {
                let o = s.object(id).map_err(fault)?.ok_or_else(|| Fault::not_found("such commit"))?;
                id = o.tag().map_err(fault)?.target;
            }
            _ => break,
        }
    }
    Err(Fault::invalid("This tag does not point at a commit. Choose another one."))
}

/// Who and when, as the commit says. Anyone can write anything here.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct Person {
    pub name: String,
    pub email: String,
    /// Milliseconds since 1970.
    pub at: i64,
}
impl From<object::Person> for Person {
    fn from(p: object::Person) -> Self {
        Person { name: p.name, email: p.email, at: p.at.saturating_mul(1000) }
    }
}
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct CommitView {
    pub id: Oid,
    /// The first line of its message.
    pub title: String,
    /// The rest of its message.
    pub body: String,
    pub author: Person,
    /// Who put it where it is, if it was not the author.
    pub committer: Option<Person>,
    pub parents: Vec<Oid>,
}
impl CommitView {
    pub fn new(id: Oid, c: object::Commit) -> Self {
        let title = c.title().to_owned();
        let body = c.message.trim_start().split_once('\n').map_or("", |(_, b)| b).trim().to_owned();
        let same = (&c.author.name, &c.author.email) == (&c.committer.name, &c.committer.email);
        CommitView {
            id,
            title,
            body,
            author: c.author.into(),
            committer: (!same).then(|| c.committer.into()),
            parents: c.parents,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Folder,
    File,
    /// A file that can be run.
    Program,
    /// A name for another path.
    Link,
    /// A commit of another repository.
    Submodule,
}
impl From<Mode> for What {
    fn from(m: Mode) -> Self {
        match m {
            Mode::Folder => What::Folder,
            Mode::File => What::File,
            Mode::Executable => What::Program,
            Mode::Link => What::Link,
            Mode::Submodule => What::Submodule,
        }
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AtPath {
    pub repo: String,
    /// A branch, a tag or a commit. The default branch if left out.
    #[serde(default)]
    pub at: Option<String>,
    /// From the top of the repository, such as `src/main.rs`. The top itself if left out.
    #[serde(default)]
    pub path: String,
}
struct Opened {
    repo: Repo,
    s: Reader,
    commit: Oid,
    tree: Oid,
}
fn open(v: &View, repo: &str, at: Option<&str>) -> Result<Opened, Fault> {
    let repo = find(v, repo)?;
    let s = repo.reader(v)?;
    let commit = resolve(v, &repo, &s, at)?;
    let tree = s.commit(commit).map_err(fault)?.tree;
    Ok(Opened { repo, s, commit, tree })
}
fn no_path() -> Fault {
    Fault::not_found("such file or folder at this commit")
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Item {
    pub name: String,
    pub what: What,
    pub id: Oid,
    /// The commit that last changed it. Absent if that was too long ago to look for.
    pub changed: Option<Oid>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FolderView {
    /// The commit this is from. Use it to come back to exactly this.
    pub commit: Oid,
    /// Folders first, then by name.
    pub items: Vec<Item>,
    /// The commits that `changed` names.
    pub commits: BTreeMap<String, CommitView>,
    /// The path of the file that introduces this folder, if it has one.
    pub readme: Option<String>,
}
operation!(Folder: AtPath => FolderView, "code.folder", "Folder", "What is in a folder at a branch, tag or commit, and which commit last changed each thing.");
impl Query for Folder {
    fn run(v: &View, i: AtPath) -> Result<FolderView, Fault> {
        let o = open(v, &i.repo, i.at.as_deref())?;
        let here = walk::at_path(&o.s, o.tree, &i.path).map_err(fault)?.ok_or_else(no_path)?;
        if here.mode != Mode::Folder {
            return Err(Fault::invalid("This is a file. Read it with code.file."));
        }
        let mut entries = o.s.tree(here.id).map_err(fault)?;
        entries.sort_by_key(|e| (e.mode != Mode::Folder, e.name.clone()));
        let changed = walk::last_changes(&o.s, o.commit, &i.path, 1000).map_err(fault)?;
        let mut commits = BTreeMap::new();
        for id in changed.values() {
            if let Entry::Vacant(e) = commits.entry(id.to_string()) {
                e.insert(CommitView::new(*id, o.s.commit(*id).map_err(fault)?));
            }
        }
        let is_readme = |e: &&objects::Entry| {
            let n = e.text().to_lowercase();
            e.mode != Mode::Folder && (n == "readme" || n.starts_with("readme."))
        };
        // Markdown before anything else, if there are several.
        let readme = entries.iter().filter(is_readme).max_by_key(|e| e.text().to_lowercase().ends_with(".md"));
        let folder = i.path.trim_matches('/');
        let inside = |n: String| if folder.is_empty() { n } else { format!("{folder}/{n}") };
        Ok(FolderView {
            commit: o.commit,
            readme: readme.map(|e| inside(e.text())),
            items: entries
                .iter()
                .map(|e| Item { name: e.text(), what: e.mode.into(), id: e.id, changed: changed.get(&e.name).copied() })
                .collect(),
            commits,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FileView {
    /// The commit this is from. Use it to come back to exactly this.
    pub commit: Oid,
    pub path: String,
    pub what: What,
    /// The same for the same contents, wherever they are.
    pub id: Oid,
    /// In bytes.
    pub size: u64,
    /// What a browser would call it, such as `image/png`.
    pub media: String,
    /// Absent if it is not text or too large to show. It can be downloaded either way.
    pub text: Option<String>,
    /// It is kept with Git LFS, and all this is about its real contents. False if those were never
    /// uploaded, so there is only a pointer to them.
    pub large: Option<bool>,
}
operation!(File: AtPath => FileView, "code.file", "File", "One file at a branch, tag or commit, with its text.");
impl Query for File {
    fn run(v: &View, i: AtPath) -> Result<FileView, Fault> {
        let o = open(v, &i.repo, i.at.as_deref())?;
        let e = walk::at_path(&o.s, o.tree, &i.path).map_err(fault)?.ok_or_else(no_path)?;
        let mut view = FileView {
            commit: o.commit,
            path: i.path.trim_matches('/').to_owned(),
            what: e.mode.into(),
            id: e.id,
            size: 0,
            media: String::new(),
            text: None,
            large: None,
        };
        match e.mode {
            Mode::Folder => return Err(Fault::invalid("This is a folder. List it with code.folder.")),
            Mode::Submodule => return Ok(view),
            _ => {}
        }
        view.size = size(&o.s, e.id)?;
        if view.size > LARGEST_SHOWN {
            view.media = "application/octet-stream".into();
            return Ok(view);
        }
        let mut data = o.s.blob(e.id).map_err(fault)?;
        if let Some(p) = Pointer::read(&data) {
            let contents = large::find(v, &o.repo, &p)?;
            view.large = Some(contents.is_some());
            if let Some(c) = contents {
                view.size = p.size;
                let whole = p.size <= LARGEST_SHOWN;
                data = vec![0; if whole { p.size as usize } else { files::media::LOOK }];
                let n = c.read_at(0, &mut data).map_err(|e| Fault::Broken(e.to_string()))?;
                data.truncate(n);
                if !whole {
                    view.media = media(&view.path, &data).into();
                    return Ok(view);
                }
            }
        }
        view.media = media(&view.path, &data).into();
        // Files in an old encoding are still text. What cannot be read shows as such.
        view.text = (!diff::is_binary(&data)).then(|| String::from_utf8_lossy(&data).into_owned());
        Ok(view)
    }
}
fn size(s: &impl Source, id: Oid) -> Result<u64, Fault> {
    let h = s.header(id).map_err(fault)?;
    Ok(h.ok_or_else(|| Fault::Broken(format!("{id} is missing")))?.1)
}
/// What a file is, from its contents. SVG is text, so only its name and beginning tell.
fn media(path: &str, data: &[u8]) -> &'static str {
    let head = &data[..data.len().min(files::media::LOOK)];
    let svg = path.to_lowercase().ends_with(".svg") && head.windows(4).any(|w| w == b"<svg");
    if svg { "image/svg+xml" } else { files::media::of(head) }
}
/// A file's bytes, for the server to send.
pub struct Raw {
    pub id: Oid,
    pub name: String,
    pub media: &'static str,
    pub data: Vec<u8>,
    /// What the file points to, if it is kept with Git LFS. Send that in place of the data.
    pub large: Option<Arc<dyn Contents>>,
}
pub fn raw(v: &View, repo: &str, at: &str, path: &str) -> Result<Raw, Fault> {
    let o = open(v, repo, Some(at))?;
    let e = walk::at_path(&o.s, o.tree, path).map_err(fault)?.ok_or_else(no_path)?;
    if matches!(e.mode, Mode::Folder | Mode::Submodule) {
        return Err(Fault::invalid("Only files can be downloaded."));
    }
    let data = o.s.blob(e.id).map_err(fault)?;
    let large = match Pointer::read(&data) {
        Some(p) => large::find(v, &o.repo, &p)?,
        None => None,
    };
    let mut head = vec![0; files::media::LOOK];
    let media = match &large {
        Some(c) => {
            let n = c.read_at(0, &mut head).map_err(|e| Fault::Broken(e.to_string()))?;
            media(path, &head[..n])
        }
        None => media(path, &data),
    };
    Ok(Raw { id: e.id, name: e.text(), media, data, large })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FilesView {
    pub commit: Oid,
    pub paths: Vec<String>,
    /// There are more files than this.
    pub more: bool,
}
operation!(AllFiles: AtPath => FilesView, "code.files", "All files", "The paths of all files under a folder at a branch, tag or commit.");
impl Query for AllFiles {
    fn run(v: &View, i: AtPath) -> Result<FilesView, Fault> {
        const MANY: usize = 50_000;
        let o = open(v, &i.repo, i.at.as_deref())?;
        let top = walk::at_path(&o.s, o.tree, &i.path).map_err(fault)?.filter(|e| e.mode == Mode::Folder);
        let mut paths = Vec::new();
        let mut open = vec![(i.path.trim_matches('/').to_owned(), top.ok_or_else(no_path)?.id)];
        while let Some((at, tree)) = open.pop() {
            for e in o.s.tree(tree).map_err(fault)? {
                let path = if at.is_empty() { e.text() } else { format!("{at}/{}", e.text()) };
                match e.mode {
                    Mode::Folder => open.push((path, e.id)),
                    Mode::Submodule => {}
                    _ => paths.push(path),
                }
            }
            if paths.len() > MANY {
                break;
            }
        }
        paths.sort();
        let more = paths.len() > MANY;
        paths.truncate(MANY);
        Ok(FilesView { commit: o.commit, paths, more })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HistoryIn {
    pub repo: String,
    /// A branch, a tag or a commit. The default branch if left out.
    #[serde(default)]
    pub at: Option<String>,
    /// Only commits that changed this file or folder.
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HistoryView {
    pub items: Vec<CommitView>,
    pub next: Option<String>,
    /// The search stopped before the beginning of history, so older commits may be missing.
    pub gave_up: bool,
    /// The file came from another path in the last of these commits. Its history goes on there.
    pub moved_from: Option<MovedFrom>,
}
/// Where the earlier history of a file is.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MovedFrom {
    pub path: String,
    /// The commit to look from.
    pub at: Oid,
}
/// Where a file was before a commit that added it here.
fn came_from(s: &Reader, path: &str, by: &object::Commit) -> Result<Option<MovedFrom>, Fault> {
    let Some(at) = by.parents.first().copied() else { return Ok(None) };
    let before = s.commit(at).map_err(fault)?.tree;
    let path = path.trim_matches('/');
    let mut part = diff::trees(s, Some(before), Some(by.tree)).map_err(fault)?;
    part.retain(|c| c.after.is_none() || (c.path == path && c.before.is_none()));
    if !part.iter().any(|c| c.path == path && c.after.is_some()) {
        return Ok(None);
    }
    let found = diff::with_moves(s, part).map_err(fault)?.into_iter().find(|c| c.path == path);
    Ok(found.and_then(|c| c.moved_from).map(|path| MovedFrom { path, at }))
}
operation!(Commits: HistoryIn => HistoryView, "code.commits", "Commits", "The commits that led to a branch, tag or commit, newest first. With a path, only those that changed it, and where the file was before if it has moved.");
impl Query for Commits {
    fn run(v: &View, i: HistoryIn) -> Result<HistoryView, Fault> {
        const MANY: usize = 50;
        // A place in the list is the commit it started from and how many came before, so that new
        // commits do not shift it.
        let bad = || Fault::invalid("after has to be what an earlier page gave as next.");
        let (at, skip) = match &i.after {
            Some(a) => {
                let (at, n) = a.split_once('+').ok_or_else(bad)?;
                (Some(at.to_owned()), n.parse::<usize>().map_err(|_| bad())?)
            }
            None => (i.at, 0),
        };
        let o = open(v, &i.repo, at.as_deref())?;
        let (mut found, gave_up) = if i.path.trim_matches('/').is_empty() {
            (walk::log(&o.s, &[o.commit], &[], skip, MANY + 1).map_err(fault)?, false)
        } else {
            let t = walk::touching(&o.s, o.commit, &i.path, skip, MANY + 1, FAR).map_err(fault)?;
            (t.commits, t.gave_up)
        };
        let next = (found.len() > MANY).then(|| format!("{}+{}", o.commit, skip + MANY));
        found.truncate(MANY);
        let moved_from = match found.last() {
            Some((_, first)) if next.is_none() && !gave_up && !i.path.is_empty() => came_from(&o.s, &i.path, first)?,
            _ => None,
        };
        let items = found.into_iter().map(|(id, c)| CommitView::new(id, c)).collect();
        Ok(HistoryView { items, next, gave_up, moved_from })
    }
}

/// A file that differs between two versions.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct FileChange {
    pub path: String,
    /// Where it was, if it moved.
    pub moved_from: Option<String>,
    /// Absent if the file is new.
    pub before: Option<What>,
    /// Absent if the file is gone.
    pub after: Option<What>,
    /// The same for the same contents, wherever they are. Absent like `before` and `after`.
    pub id_before: Option<Oid>,
    pub id_after: Option<Oid>,
    /// Absent if it is not text, or there were too many files to count.
    pub lines_added: Option<u32>,
    pub lines_removed: Option<u32>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Changes {
    pub files: Vec<FileChange>,
    /// How many files changed in all, if not all are listed.
    pub total: usize,
}
/// Which files differ between two trees, with moves, and by how many lines.
pub fn changes(s: &impl Source, before: Option<Oid>, after: Oid) -> Result<Changes, Fault> {
    const LISTED: usize = 3000;
    const COUNTED: usize = 500;
    let all = diff::trees(s, before, Some(after)).and_then(|c| diff::with_moves(s, c)).map_err(fault)?;
    let total = all.len();
    let mut files = Vec::new();
    for (n, c) in all.into_iter().take(LISTED).enumerate() {
        let counts = if n < COUNTED { count(s, &c)? } else { None };
        files.push(FileChange {
            path: c.path,
            moved_from: c.moved_from,
            id_before: c.before.map(|w| w.1),
            id_after: c.after.map(|w| w.1),
            before: c.before.map(|w| w.0.into()),
            after: c.after.map(|w| w.0.into()),
            lines_added: counts.map(|c| c.0),
            lines_removed: counts.map(|c| c.1),
        });
    }
    Ok(Changes { files, total })
}
type Both = (Vec<u8>, Vec<u8>);
/// Both versions of a file as text, or nothing if one is not text or too large.
fn both(s: &impl Source, c: &diff::Change) -> Result<Option<Both>, Fault> {
    let text = |w: Option<(Mode, Oid)>| -> Result<Option<Vec<u8>>, Fault> {
        match w {
            None => Ok(Some(Vec::new())),
            Some((Mode::Submodule, id)) => Ok(Some(format!("Submodule at {id}\n").into_bytes())),
            Some((_, id)) if size(s, id)? > LARGEST_SHOWN => Ok(None),
            Some((_, id)) => Ok(Some(s.blob(id).map_err(fault)?).filter(|b| !diff::is_binary(b))),
        }
    };
    Ok(text(c.before)?.zip(text(c.after)?))
}
fn count(s: &impl Source, c: &diff::Change) -> Result<Option<(u32, u32)>, Fault> {
    Ok(both(s, c)?.map(|(a, b)| {
        let hunks = diff::lines(&a, &b);
        (
            hunks.iter().map(|h| h.after.end - h.after.start).sum(),
            hunks.iter().map(|h| h.before.end - h.before.start).sum(),
        )
    }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichCommit {
    pub repo: String,
    /// The commit, or enough of its first digits. A branch or tag also works.
    pub commit: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OneCommit {
    #[serde(flatten)]
    pub commit: CommitView,
    pub signed: Signed,
    /// Against its first parent.
    pub changes: Changes,
    /// Branches that are exactly here now.
    pub branches: Vec<String>,
    /// The pull request that brought it, with its tickets.
    pub brought: Option<Included>,
}
operation!(Commit: WhichCommit => OneCommit, "code.commit", "Commit", "One commit: its message, who wrote it, who signed it, and which files it changed.");
impl Query for Commit {
    fn run(v: &View, i: WhichCommit) -> Result<OneCommit, Fault> {
        let o = open(v, &i.repo, Some(&i.commit))?;
        let object = o.s.need(o.commit).map_err(fault)?;
        let signed = signing::signed(v, &object)?;
        let c = object.commit().map_err(fault)?;
        let before = c.parents.first().map(|p| o.s.commit(*p)).transpose().map_err(fault)?.map(|p| p.tree);
        let changes = changes(&o.s, before, c.tree)?;
        let refs = gate::names(v, &o.repo, |r| r.target() == o.commit)?;
        let here = refs.iter().filter_map(|r| r.branch().map(str::to_owned));
        let brought = brought::of(v, &o.repo, &[o.commit])?.into_values().next();
        let commit = CommitView::new(o.commit, c);
        Ok(OneCommit { commit, signed, changes, branches: here.collect(), brought })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Between {
    pub repo: String,
    /// The older side: a branch, a tag or a commit. The default branch if left out.
    #[serde(default)]
    pub from: Option<String>,
    /// The newer side.
    pub to: String,
    /// Compare the two as they are. Otherwise only what `to` added since they parted is shown, as
    /// in a pull request.
    #[serde(default)]
    pub directly: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Comparison {
    pub from: Oid,
    pub to: Oid,
    /// Where the two parted. Absent if they have nothing in common.
    pub parted: Option<Oid>,
    /// Commits that only `to` has, newest first, up to 250.
    pub commits: Vec<CommitView>,
    /// How many commits only `to` has. Counted up to 10,000.
    pub ahead: usize,
    /// How many commits only `from` has. Counted up to 10,000.
    pub behind: usize,
    pub changes: Changes,
}
fn sides(v: &View, i: &Between) -> Result<(Opened, Oid, Option<Oid>), Fault> {
    let o = open(v, &i.repo, Some(&i.to))?;
    let from = resolve(v, &o.repo, &o.s, i.from.as_deref())?;
    let parted = walk::merge_bases(&o.s, from, o.commit).map_err(fault)?.first().copied();
    Ok((o, from, parted))
}
/// The tree that `to` is compared with.
fn older(o: &Opened, i: &Between, from: Oid, parted: Option<Oid>) -> Result<Option<Oid>, Fault> {
    let at = if i.directly { Some(from) } else { parted };
    Ok(at.map(|c| o.s.commit(c)).transpose().map_err(fault)?.map(|c| c.tree))
}
operation!(Compare: Between => Comparison, "code.compare", "Compare", "What one branch, tag or commit has that another does not: commits, and the files that differ.");
impl Query for Compare {
    fn run(v: &View, i: Between) -> Result<Comparison, Fault> {
        const MANY: usize = 10_000;
        let (o, from, parted) = sides(v, &i)?;
        let new = walk::log(&o.s, &[o.commit], &[from], 0, MANY).map_err(fault)?;
        let behind = walk::log(&o.s, &[from], &[o.commit], 0, MANY).map_err(fault)?.len();
        let ahead = new.len();
        Ok(Comparison {
            from,
            to: o.commit,
            parted,
            ahead,
            behind,
            changes: changes(&o.s, older(&o, &i, from, parted)?, o.tree)?,
            commits: new.into_iter().take(250).map(|(id, c)| CommitView::new(id, c)).collect(),
        })
    }
}

/// A line in a comparison. It has a number on each side it is on.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Line {
    /// Counted from 1.
    pub before: Option<u32>,
    pub after: Option<u32>,
    pub text: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FileDiff {
    pub path: String,
    pub moved_from: Option<String>,
    /// Groups of lines that changed, each with some around it. Absent if the file is not text or
    /// too large.
    pub parts: Option<Vec<Vec<Line>>>,
    /// Not all changed lines are here.
    pub cut: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DiffIn {
    #[serde(flatten)]
    pub between: Between,
    /// Where the file is in `to`, or was if it is gone.
    pub path: String,
    /// How many lines to show around each change. 3 if left out.
    #[serde(default)]
    pub around: Option<u32>,
    /// Do not show lines where only spaces changed.
    #[serde(default)]
    pub ignore_space: bool,
}
operation!(Diff: DiffIn => FileDiff, "code.diff", "Changed lines", "The lines of one file that differ between two branches, tags or commits.");
impl Query for Diff {
    fn run(v: &View, i: DiffIn) -> Result<FileDiff, Fault> {
        let (o, from, parted) = sides(v, &i.between)?;
        let before = older(&o, &i.between, from, parted)?;
        file_diff(&o.s, before, o.tree, &i.path, i.around.unwrap_or(3), i.ignore_space)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CommitDiffIn {
    #[serde(flatten)]
    pub commit: WhichCommit,
    /// Where the file is after the commit, or was if it is gone.
    pub path: String,
    /// How many lines to show around each change. 3 if left out.
    #[serde(default)]
    pub around: Option<u32>,
    /// Do not show lines where only spaces changed.
    #[serde(default)]
    pub ignore_space: bool,
}
operation!(CommitDiff: CommitDiffIn => FileDiff, "code.commit_diff", "Lines changed by a commit", "The lines of one file that a commit changed, against its first parent.");
impl Query for CommitDiff {
    fn run(v: &View, i: CommitDiffIn) -> Result<FileDiff, Fault> {
        let o = open(v, &i.commit.repo, Some(&i.commit.commit))?;
        let c = o.s.commit(o.commit).map_err(fault)?;
        let before = c.parents.first().map(|p| o.s.commit(*p)).transpose().map_err(fault)?.map(|p| p.tree);
        file_diff(&o.s, before, o.tree, &i.path, i.around.unwrap_or(3), i.ignore_space)
    }
}
/// The changed lines of one file between two trees.
pub fn file_diff(
    s: &impl Source,
    before: Option<Oid>,
    after: Oid,
    path: &str,
    around: u32,
    ignore_space: bool,
) -> Result<FileDiff, Fault> {
    let all = diff::trees(s, before, Some(after)).map_err(fault)?;
    let part: Vec<_> = all.into_iter().filter(|c| c.after.is_none() || c.path == path).collect();
    // If the file itself is gone it may have moved, but then it was not asked for by this name.
    let found = match part.iter().find(|c| c.path == path && c.after.is_none()) {
        Some(c) => Some(c.clone()),
        None => diff::with_moves(s, part).map_err(fault)?.into_iter().find(|c| c.path == path),
    };
    let c = found.ok_or_else(|| Fault::not_found("change to such a file"))?;
    let text = both(s, &c)?;
    let (parts, cut) = match text {
        Some((a, b)) => {
            let (p, cut) = parts(&a, &b, around, ignore_space);
            (Some(p), cut)
        }
        None => (None, false),
    };
    Ok(FileDiff { path: c.path, moved_from: c.moved_from, parts, cut })
}

/// Groups changes that are close together, with lines around them.
fn parts(a: &[u8], b: &[u8], around: u32, ignore_space: bool) -> (Vec<Vec<Line>>, bool) {
    const MOST: usize = 20_000;
    let rows = |t: &[u8]| -> Vec<String> {
        t.split_inclusive(|b| *b == b'\n')
            .map(|l| String::from_utf8_lossy(l.strip_suffix(b"\n").unwrap_or(l)).trim_end_matches('\r').to_owned())
            .collect()
    };
    let hunks = if ignore_space { diff::lines_ignoring_space(a, b) } else { diff::lines(a, b) };
    let (old, new) = (rows(a), rows(b));
    let line = |rows: &[String], n: u32| rows.get(n as usize).cloned().unwrap_or_default();
    let end = u32::try_from(new.len()).unwrap_or(u32::MAX);
    let mut out: Vec<Vec<Line>> = Vec::new();
    let mut total = 0;
    // Where the last group ended, on both sides.
    let (mut was, mut now) = (0, 0);
    for (n, h) in hunks.iter().enumerate() {
        if total > MOST {
            return (out, true);
        }
        let start = h.after.start.saturating_sub(around).max(now);
        if start > now || n == 0 {
            (was, now) = (h.before.start - (h.after.start - start), start);
            out.push(Vec::new());
        }
        let Some(group) = out.last_mut() else { break };
        let had = group.len();
        let same = |was: &mut u32, now: &mut u32, until: u32, group: &mut Vec<Line>| {
            while *now < until {
                group.push(Line { before: Some(*was + 1), after: Some(*now + 1), text: line(&new, *now) });
                (*was, *now) = (*was + 1, *now + 1);
            }
        };
        same(&mut was, &mut now, h.after.start, group);
        group.extend(h.before.clone().map(|n| Line { before: Some(n + 1), after: None, text: line(&old, n) }));
        group.extend(h.after.clone().map(|n| Line { before: None, after: Some(n + 1), text: line(&new, n) }));
        (was, now) = (h.before.end, h.after.end);
        let next = hunks.get(n + 1).map_or(end, |h| h.after.start);
        same(&mut was, &mut now, h.after.end.saturating_add(around).min(next), group);
        total += group.len() - had;
    }
    (out, false)
}

/// Lines next to each other that came from the same commit.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Piece {
    /// The first of them, counted from 1.
    pub line: u32,
    pub count: u32,
    /// Absent if they are older than the search went.
    pub commit: Option<Oid>,
    /// What the file was called then, and where the first of the lines was in it.
    pub path: String,
    pub line_then: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BlameView {
    pub commit: Oid,
    pub pieces: Vec<Piece>,
    pub commits: BTreeMap<String, CommitView>,
    /// The pull requests that brought them, with their tickets, by commit.
    pub brought: BTreeMap<String, Included>,
}
operation!(Blame: AtPath => BlameView, "code.blame", "Who wrote each line", "For each line of a file, the commit that wrote it, also where the file has moved since.");
impl Query for Blame {
    fn run(v: &View, i: AtPath) -> Result<BlameView, Fault> {
        let o = open(v, &i.repo, i.at.as_deref())?;
        let path = i.path.trim_matches('/');
        let e = walk::at_path(&o.s, o.tree, path).map_err(fault)?.ok_or_else(no_path)?;
        if e.mode == Mode::Submodule || e.mode == Mode::Folder || size(&o.s, e.id)? > LARGEST_SHOWN {
            return Err(Fault::invalid("Only text files that are not too large to show have this."));
        }
        let pieces = blame::blame(&o.s, o.commit, path, FAR).map_err(fault)?.ok_or_else(no_path)?;
        let mut commits = BTreeMap::new();
        let ids: Vec<Oid> = blame::commits(&pieces).into_iter().collect();
        let brought = brought::of(v, &o.repo, &ids)?;
        for id in ids {
            commits.insert(id.to_string(), CommitView::new(id, o.s.commit(id).map_err(fault)?));
        }
        let piece = |p: blame::Piece| Piece {
            line: p.start + 1,
            count: p.count,
            commit: p.commit,
            path: p.path,
            line_then: p.line + 1,
        };
        Ok(BlameView { commit: o.commit, pieces: pieces.into_iter().map(piece).collect(), commits, brought })
    }
}

/// Names of branches and tags for choosing one, those that fit best first.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Named {
    pub branches: Vec<String>,
    pub tags: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NamedIn {
    pub repo: String,
    /// Part of the name.
    #[serde(default)]
    pub text: String,
}
operation!(FindRef: NamedIn => Named, "code.find_version", "Find a branch or tag", "Branches and tags whose names contain some text, up to 50 of each.");
impl Query for FindRef {
    fn run(v: &View, i: NamedIn) -> Result<Named, Fault> {
        let repo = find(v, &i.repo)?;
        let text = i.text.to_lowercase();
        let all = gate::names(v, &repo, |r| r.name().to_lowercase().contains(&text))?;
        let pick = |name: fn(&Ref) -> Option<&str>| {
            let mut out: Vec<String> = all.iter().filter_map(name).map(str::to_owned).collect();
            out.retain(|n| n.to_lowercase().contains(&text));
            out.sort_by_key(|n| (*n != repo.default_branch, !n.to_lowercase().starts_with(&text), n.clone()));
            out.truncate(50);
            out
        };
        Ok(Named { branches: pick(Ref::branch), tags: pick(Ref::tag) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comparison_shows_each_change_once_with_lines_around_it() {
        let a: String = (1..=30).map(|n| format!("{n}\n")).collect();
        let b = a.replace("5\n6\n", "5\nnew\n6\n").replace("20\n", "").replace("22\n", "twenty-two\n");
        let (parts, cut) = parts(a.as_bytes(), b.as_bytes(), 2, false);
        assert!(!cut);
        let show = |p: &Vec<Line>| {
            p.iter()
                .map(|l| {
                    let sign = match (l.before, l.after) {
                        (Some(_), Some(_)) => ' ',
                        (Some(_), None) => '-',
                        _ => '+',
                    };
                    format!("{sign}{}", l.text)
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        let shown: Vec<String> = parts.iter().map(show).collect();
        assert_eq!(shown, [" 4, 5,+new, 6, 7".to_owned(), " 18, 19,-20, 21,-22,+twenty-two, 23, 24".to_owned()]);
        // Numbers are those of each side.
        for l in parts.iter().flatten() {
            let at = |t: &str, n: Option<u32>| n.map(|n| t.lines().nth(n as usize - 1).unwrap_or("").to_owned());
            assert!(at(&a, l.before).is_none_or(|t| t == l.text) && at(&b, l.after).is_none_or(|t| t == l.text));
        }
    }
}
