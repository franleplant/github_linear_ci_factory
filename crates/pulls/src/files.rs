//! The changed files of a pull request, in the order in which they are worth reading (PR-10), and
//! what changed since a reviewer looked (PR-5).

use crate::change;
use crate::model::*;
use code::critical::{self, CriticalCode};
use code::gate;
use code::ops::browse::{self, FileChange, FileDiff};
use code::packs::{Reader, fault};
use kernel::*;
use objects::merge::{self, With};
use objects::names::matches;
use objects::walk;
use objects::{Mode, Oid, Source, diff};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;

pub fn register(r: Registry) -> Registry {
    r.query::<Changes>().query::<Diff>()
}

/// What a file is for, those worth reading first at the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    /// It decides how changes are judged: owners, critical paths, workflows.
    Rules,
    Code,
    Settings,
    Test,
    Docs,
    /// A program wrote it, so what matters is what it was made from.
    Generated,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Changed {
    #[serde(flatten)]
    pub file: FileChange,
    pub kind: FileKind,
    /// What it changes of the code that the target branch marks as critical, with the reasons.
    pub critical: Vec<Touched>,
}
/// Critical code that a change adds to, alters or takes away.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TouchedCode")]
pub struct Touched {
    #[serde(flatten)]
    pub code: CriticalCode,
    /// Nothing is left of it, so its lines are those of the earlier version.
    pub gone: bool,
}
/// Lines that were taken out in one place and put in at another, apart from their indentation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MovedLines")]
pub struct Moved {
    pub from: String,
    /// The first line as it was, counted from 1.
    pub from_line: u32,
    pub to: String,
    /// The first line as it is now, counted from 1.
    pub to_line: u32,
    pub lines: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChangesIn {
    pub pull: u64,
    /// Only what changed after this version, such as the one that a review was about.
    #[serde(default)]
    pub since: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChangesOut {
    /// The last commit of the pull request.
    pub head: Oid,
    /// The commit on the target branch that the files are compared with. With `since`, the last
    /// commit of that version.
    pub from: Option<Oid>,
    /// Most worth reading first: critical code, then by what a file is for.
    pub files: Vec<Changed>,
    /// How many files changed in all, if not all are listed.
    pub total: usize,
    pub moved: Vec<Moved>,
    /// With `since`: what came from the target branch meanwhile could not be told apart in these
    /// files, so some of it may be shown too.
    pub mixed: Vec<String>,
}
operation!(Changes: ChangesIn => ChangesOut, "pulls.changes", "Changed files", "The files a pull request changes, most worth reading first, or only what changed since one of its versions.");
impl Query for Changes {
    fn run(v: &View, i: ChangesIn) -> Result<ChangesOut, Fault> {
        let p = get(v, i.pull)?;
        let s = change::repo(v, &p.repo)?.reader(v)?;
        let c = compared(v, &s, &p, i.since)?;
        let all = browse::changes(&c.s, c.before, c.after)?;
        let marks = Marks::of(&c.s, c.after)?;
        let mut critical = touched(v, &s, &p, &c)?;
        let mut files = Vec::new();
        for (n, file) in all.files.into_iter().enumerate() {
            let kind = marks.kind(&c.s, &file, n < 500)?;
            let critical = critical.remove(&file.path).unwrap_or_default();
            files.push(Changed { file, kind, critical });
        }
        let moved = moved(&c.s, &files)?;
        let size = |f: &FileChange| f.lines_added.unwrap_or(0) + f.lines_removed.unwrap_or(0);
        files.sort_by(|a, b| {
            let first = |f: &Changed| (f.critical.is_empty(), f.kind);
            (first(a), size(&b.file), &a.file.path).cmp(&(first(b), size(&a.file), &b.file.path))
        });
        Ok(ChangesOut { head: p.head, from: c.from, files, total: all.total, moved, mixed: c.mixed })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullDiffIn")]
pub struct DiffIn {
    pub pull: u64,
    /// Only what changed after this version.
    #[serde(default)]
    pub since: Option<u64>,
    /// Where the file is now, or was if it is gone.
    pub path: String,
    /// How many lines to show around each change. 3 if left out.
    #[serde(default)]
    pub around: Option<u32>,
    /// Do not show lines where only spaces changed.
    #[serde(default)]
    pub ignore_space: bool,
}
operation!(Diff: DiffIn => FileDiff, "pulls.diff", "Changed lines", "The lines of one file that a pull request changes, or only what changed since one of its versions.");
impl Query for Diff {
    fn run(v: &View, i: DiffIn) -> Result<FileDiff, Fault> {
        let p = get(v, i.pull)?;
        let s = change::repo(v, &p.repo)?.reader(v)?;
        let c = compared(v, &s, &p, i.since)?;
        browse::file_diff(&c.s, c.before, c.after, &i.path, i.around.unwrap_or(3), i.ignore_space)
    }
}

/// Two folders to compare, one of which may be made up for that.
struct Compared<'a> {
    s: With<'a, Reader>,
    from: Option<Oid>,
    before: Option<Oid>,
    after: Oid,
    mixed: Vec<String>,
}
fn compared<'a>(v: &View, s: &'a Reader, p: &Pull, since: Option<u64>) -> Result<Compared<'a>, Fault> {
    let tree = |c: Oid| Ok::<_, Fault>(s.commit(c).map_err(fault)?.tree);
    let after = tree(p.head)?;
    let base = base(v, s, p)?;
    let with = With::over(s);
    let Some(number) = since else {
        return Ok(Compared { s: with, from: base, before: base.map(tree).transpose()?, after, mixed: vec![] });
    };
    let then = v.get::<Version>(&(p.id, number))?.ok_or_else(|| Fault::not_found("version with that number"))?;
    let was = tree(then.head)?;
    // What the target branch brought in meanwhile is not the author's, so the earlier version is
    // compared as if it had been made on the later base.
    let (mut before, mut mixed) = (was, Vec::new());
    if let (Some(old), Some(new)) = (then.base, base)
        && old != new
    {
        let m = merge::trees(s, tree(old)?, was, tree(new)?).map_err(fault)?;
        for o in m.made {
            with.make(o);
        }
        (before, mixed) = (m.tree, m.conflicts.into_iter().map(|c| c.path).collect());
    }
    Ok(Compared { s: with, from: Some(then.head), before: Some(before), after, mixed })
}
/// The critical code among these changes, by file. The target branch says what is critical, so a
/// change cannot hide that by taking a mark away (CODE-17).
fn touched(v: &View, s: &Reader, p: &Pull, c: &Compared) -> Result<BTreeMap<String, Vec<Touched>>, Fault> {
    let mut out: BTreeMap<String, Vec<Touched>> = BTreeMap::new();
    let Some(onto) = onto(v, p)? else { return Ok(out) };
    let marked = critical::read(s, onto)?;
    if marked.marks.is_empty() {
        return Ok(out);
    }
    let changes = diff::trees(&c.s, c.before, Some(c.after)).map_err(fault)?;
    for x in changes {
        let found = marked.touched(&c.s, std::slice::from_ref(&x))?;
        if found.is_empty() {
            continue;
        }
        let left = match x.after {
            Some((Mode::File | Mode::Executable, id)) => marked.places(&c.s, &x.path, &c.s.blob(id).map_err(fault)?)?,
            // It is there, and can only be marked as a whole.
            Some(_) => found.clone(),
            None => vec![],
        };
        let all = found.into_iter().map(|code| Touched { gone: !left.contains(&code), code });
        out.insert(x.path, all.collect());
    }
    Ok(out)
}
/// Where the target branch is. After the pull request merged, where it was before that.
pub(crate) fn onto(v: &View, p: &Pull) -> Result<Option<Oid>, Fault> {
    match &p.landed {
        Some(l) => Ok(Some(l.before)),
        None => change::tip(v, &change::repo(v, &p.repo)?, &p.into),
    }
}
/// Where the pull request left its target branch. After it merged, as the branch was before that.
pub(crate) fn base(v: &View, s: &Reader, p: &Pull) -> Result<Option<Oid>, Fault> {
    match onto(v, p)? {
        Some(onto) => Ok(walk::merge_bases(s, onto, p.head).map_err(fault)?.first().copied()),
        None => Ok(v.get::<Version>(&(p.id, p.versions))?.and_then(|x| x.base)),
    }
}

/// What the repository itself says about which files programs wrote.
/// How much there is to read between two commits. Nothing if they have nothing in common.
pub(crate) fn size(s: &impl Source, base: Option<Oid>, head: Oid) -> Result<Option<Size>, Fault> {
    let Some(base) = base else { return Ok(None) };
    let tree = |c| s.commit(c).map(|c| c.tree).map_err(fault);
    let (before, after) = (tree(base)?, tree(head)?);
    let all = browse::changes(s, Some(before), after)?;
    let marks = Marks::of(s, after)?;
    let mut size = Size { files: all.total as u32, ..Size::default() };
    for f in &all.files {
        let (Some(added), Some(removed)) = (f.lines_added, f.lines_removed) else { continue };
        if marks.kind(s, f, true)? != FileKind::Generated {
            size.added += added;
            size.removed += removed;
        }
    }
    Ok(Some(size))
}

struct Marks(Vec<(String, bool)>);
impl Marks {
    fn of(s: &impl Source, tree: Oid) -> Result<Self, Fault> {
        let Some(e) = walk::at_path(s, tree, ".gitattributes").map_err(fault)? else { return Ok(Marks(vec![])) };
        let text = s.blob(e.id).map_err(fault)?;
        let mut all = Vec::new();
        for l in String::from_utf8_lossy(&text).lines().filter(|l| !l.starts_with('#')) {
            let mut words = l.split_whitespace();
            let Some(pattern) = words.next() else { continue };
            for w in words {
                let on = match w {
                    "linguist-generated" | "linguist-generated=true" => true,
                    "-linguist-generated" | "linguist-generated=false" => false,
                    _ => continue,
                };
                // Without a slash it is about the name, wherever the file is.
                let pattern = match pattern.strip_prefix('/') {
                    Some(p) => p.to_owned(),
                    None if pattern.contains('/') => pattern.to_owned(),
                    None => format!("**/{pattern}"),
                };
                all.push((pattern, on));
            }
        }
        Ok(Marks(all))
    }
    fn kind(&self, s: &impl Source, f: &FileChange, look: bool) -> Result<FileKind, Fault> {
        let named = self.0.iter().rev().find(|(p, _)| matches(p, &f.path)).map(|m| m.1);
        let by_path = kind_of(&f.path);
        if by_path == FileKind::Rules || named == Some(false) {
            return Ok(if by_path == FileKind::Generated { FileKind::Code } else { by_path });
        }
        let written = named == Some(true) || (look && f.lines_added.is_some() && says_generated(s, f)?);
        Ok(if written { FileKind::Generated } else { by_path })
    }
}
/// Programs that write code usually say so in the first lines.
fn says_generated(s: &impl Source, f: &FileChange) -> Result<bool, Fault> {
    let Some(id) = f.id_after.or(f.id_before) else { return Ok(false) };
    if s.header(id).map_err(fault)?.is_none_or(|h| h.0 != objects::Kind::Blob) {
        return Ok(false);
    }
    let text = s.blob(id).map_err(fault)?;
    let head = String::from_utf8_lossy(&text[..text.len().min(1000)]).to_lowercase();
    // Put together here, so that this file does not look like one.
    let marker = concat!("@", "generated");
    Ok(head.lines().take(5).any(|l| {
        l.contains(marker) || (l.contains("generated") && (l.contains("do not edit") || l.contains("don't edit")))
    }))
}
/// What a file is for, as far as its path tells.
pub fn kind_of(path: &str) -> FileKind {
    if gate::OWNERS.contains(&path) || path == gate::CRITICAL || path.starts_with(&format!("{}/", gate::WORKFLOWS)) {
        return FileKind::Rules;
    }
    let low = path.to_lowercase();
    let mut folders: Vec<&str> = low.split('/').collect();
    let name = folders.pop().unwrap_or_default();
    let stem = name.split('.').next().unwrap_or_default();
    let ends = |all: &[&str]| all.iter().any(|e| name.ends_with(e));
    let inside = |all: &[&str]| folders.iter().any(|f| all.contains(f));
    const LOCKS: [&str; 10] = [
        "cargo.lock",
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "poetry.lock",
        "uv.lock",
        "go.sum",
        "gemfile.lock",
        "composer.lock",
        "flake.lock",
    ];
    if LOCKS.contains(&name)
        || inside(&["node_modules", "vendor", "dist", "__snapshots__", "__generated__", "generated"])
        || ends(&[".min.js", ".min.css", ".snap", ".pb.go", "_pb2.py", ".map"])
        || name.contains(".gen.")
        || name.contains(".generated.")
    {
        return FileKind::Generated;
    }
    if inside(&["test", "tests", "spec", "e2e", "__tests__", "testdata", "fixtures"])
        || name.contains(".test.")
        || name.contains(".spec.")
        || stem.ends_with("_test")
        || stem.starts_with("test_")
    {
        return FileKind::Test;
    }
    if ends(&[".md", ".mdx", ".rst", ".adoc", ".txt"]) || inside(&["docs", "doc"]) || stem == "license" {
        return FileKind::Docs;
    }
    if ends(&[".toml", ".yaml", ".yml", ".json", ".ini", ".cfg", ".conf", ".env", ".nix", ".properties"])
        || name.starts_with('.')
        || ["dockerfile", "makefile", "justfile"].contains(&name)
    {
        return FileKind::Settings;
    }
    FileKind::Code
}

/// One side of a file: its lines without their indentation, and which of them changed.
struct Lines {
    path: String,
    lines: Vec<String>,
    changed: Vec<Range<u32>>,
}
fn moved(s: &impl Source, files: &[Changed]) -> Result<Vec<Moved>, Fault> {
    /// More than anyone reads, and still quick to work out.
    const LINES: u32 = 50_000;
    let (mut gone, mut new) = (Vec::new(), Vec::new());
    let mut looked = 0;
    for c in files.iter().filter(|c| c.kind != FileKind::Generated) {
        let (Some(a), Some(r)) = (c.file.lines_added, c.file.lines_removed) else { continue };
        looked += a + r;
        if looked > LINES {
            break;
        }
        let text = |id: Option<Oid>| -> Result<Vec<u8>, Fault> {
            match id {
                Some(id) if s.header(id).map_err(fault)?.is_some_and(|h| h.0 == objects::Kind::Blob) => {
                    s.blob(id).map_err(fault)
                }
                _ => Ok(Vec::new()),
            }
        };
        let (before, after) = (text(c.file.id_before)?, text(c.file.id_after)?);
        let hunks = diff::lines(&before, &after);
        let bare = |t: &[u8]| String::from_utf8_lossy(t).lines().map(|l| l.trim().to_owned()).collect::<Vec<_>>();
        gone.push(Lines {
            path: c.file.moved_from.clone().unwrap_or_else(|| c.file.path.clone()),
            lines: bare(&before),
            changed: hunks.iter().map(|h| h.before.clone()).collect(),
        });
        new.push(Lines {
            path: c.file.path.clone(),
            lines: bare(&after),
            changed: hunks.into_iter().map(|h| h.after).collect(),
        });
    }
    Ok(pair(&gone, &new))
}
/// Finds runs of removed lines among the added ones, longest first from each place, each used once.
fn pair(gone: &[Lines], new: &[Lines]) -> Vec<Moved> {
    /// A line that is in more places than this, such as a lone brace, says nothing about a move.
    const COMMON: usize = 20;
    let mut places: BTreeMap<&str, Vec<(usize, usize, usize)>> = BTreeMap::new();
    for (f, g) in gone.iter().enumerate() {
        for r in &g.changed {
            for n in r.start as usize..(r.end as usize).min(g.lines.len()) {
                if !g.lines[n].is_empty() {
                    places.entry(&g.lines[n]).or_default().push((f, n, r.end as usize));
                }
            }
        }
    }
    let mut used = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for a in new {
        for r in &a.changed {
            let (mut n, end) = (r.start as usize, (r.end as usize).min(a.lines.len()));
            while n < end {
                let from = places.get(a.lines[n].as_str()).filter(|p| p.len() <= COMMON);
                let best = from
                    .into_iter()
                    .flatten()
                    .filter(|(f, at, _)| !used.contains(&(*f, *at)))
                    .map(|&(f, at, until)| {
                        let old = &gone[f].lines[at..until.min(gone[f].lines.len())];
                        let same = old.iter().zip(&a.lines[n..end]).take_while(|(x, y)| x == y).count();
                        (same, f, at)
                    })
                    // The first of the longest ones.
                    .max_by_key(|&(same, f, at)| (same, std::cmp::Reverse((f, at))));
                let Some((same, f, at)) = best else {
                    n += 1;
                    continue;
                };
                let run = &a.lines[n..n + same];
                let letters: usize = run.iter().map(|l| l.chars().filter(|c| c.is_alphanumeric()).count()).sum();
                if run.iter().filter(|l| !l.is_empty()).count() < 3 || letters < 30 {
                    n += 1;
                    continue;
                }
                used.extend((at..at + same).map(|x| (f, x)));
                out.push(Moved {
                    from: gone[f].path.clone(),
                    from_line: at as u32 + 1,
                    to: a.path.clone(),
                    to_line: n as u32 + 1,
                    lines: same as u32,
                });
                n += same;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn paths_say_what_files_are_for() {
        use FileKind::*;
        for (path, kind) in [
            (".forge/owners", Rules),
            (".forge/workflows/check.yaml", Rules),
            ("src/main.rs", Code),
            ("web/e2e/x.ts", Test),
            ("src/a_test.go", Test),
            ("README.md", Docs),
            ("web/tsconfig.json", Settings),
            ("Cargo.lock", Generated),
            ("web/src/api/ops.gen.ts", Generated),
        ] {
            assert_eq!(kind_of(path), kind, "{path}");
        }
    }
    fn side(path: &str, lines: &[String]) -> Lines {
        let end = lines.len() as u32;
        Lines { path: path.into(), lines: lines.to_vec(), changed: std::iter::once(0..end).collect() }
    }
    proptest! {
        /// What is called moved is the same on both sides, lies in changed lines, and no line that
        /// was taken out is said to be in two places.
        #[test]
        fn moved_lines_are_the_same_lines(
            a in prop::collection::vec("[a-c]{12}|", 0..30),
            b in prop::collection::vec("[a-c]{12}|", 0..30),
            cut in 0_usize..30,
        ) {
            // Some of what was removed comes back in the middle of something else.
            let mut now = b;
            let from = cut.min(a.len());
            let at = now.len() / 2;
            now.splice(at..at, a[from..].iter().cloned());
            let found = pair(&[side("a", &a)], &[side("b", &now)]);
            let mut seen = std::collections::BTreeSet::new();
            for m in &found {
                for n in 0..m.lines {
                    let (x, y) = ((m.from_line + n - 1) as usize, (m.to_line + n - 1) as usize);
                    prop_assert_eq!(&a[x], &now[y]);
                    prop_assert!(seen.insert(x));
                }
            }
            let whole = a[from..].iter().filter(|l| !l.is_empty()).count();
            if whole >= 3 {
                let lines: u32 = found.iter().map(|m| m.lines).sum();
                prop_assert!(lines >= 3, "nothing found of {} lines", whole);
            }
        }
    }
}
