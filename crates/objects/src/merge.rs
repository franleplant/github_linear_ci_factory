//! Putting two lines of work together: the contents a merge would have, or exactly what stops it.
//!
//! What both sides leave alone stays, what one side changes is taken, and where both change the
//! same lines nothing is guessed. A file one side moved keeps the other side's changes. Unlike Git,
//! a new file is not moved along when the other side renamed the folder it is in.

use crate::diff::{self, Hunk};
use crate::{Commit, Entry, Kind, Mode, Object, Oid, Person, Result, Source, walk};
use std::cell::RefCell;
use std::collections::BTreeMap;

pub type What = (Mode, Oid);

/// Part of a file that both sides had to do with, in the order of the lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// Settled: neither changed it, only one did, or both did the same.
    Settled(Vec<u8>),
    /// Each made something else of the same lines.
    Open { base: Vec<u8>, ours: Vec<u8>, theirs: Vec<u8> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Both changed the same lines, or both added the file.
    Lines,
    /// Both changed it, and it is not text, or is too large to compare.
    NotText,
    /// Our side deleted what theirs changed or moved.
    DeletedByUs,
    DeletedByThem,
    /// Each moved it somewhere else.
    MovedApart,
    /// A file would be where something else is.
    InTheWay,
    /// Each turned it into something else, such as a link or a submodule.
    Kind,
}

/// Something a person or agent has to decide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// Where it would be in the result.
    pub path: String,
    pub why: Why,
    pub base: Option<What>,
    pub ours: Option<What>,
    pub theirs: Option<What>,
    /// The file piece by piece, if it is about lines. For [`Why::Kind`], what its lines come to when
    /// only whether it can be run is in question. For [`Why::InTheWay`], both files, if they are text.
    pub parts: Vec<Part>,
    /// Where our side and theirs have it, if one of them moved it.
    pub moved: Option<[String; 2]>,
}

#[derive(Clone, Debug)]
pub struct Merged {
    /// The folder with everything in it. Where there are conflicts, it has our side of them.
    pub tree: Oid,
    /// None of them, if the two go together.
    pub conflicts: Vec<Conflict>,
    /// What had to be made for this and is not in the repository yet.
    pub made: Vec<Object>,
}

/// Merges the lines of a file. All settled, if the two go together.
pub fn lines(base: &[u8], ours: &[u8], theirs: &[u8]) -> Vec<Part> {
    let split = |t: &[u8]| t.split_inclusive(|b| *b == b'\n').map(<[u8]>::to_vec).collect::<Vec<_>>();
    let (b, o, t) = (split(base), split(ours), split(theirs));
    let (mut left, mut right) =
        (diff::lines(base, ours).into_iter().peekable(), diff::lines(base, theirs).into_iter().peekable());
    let mut out: Vec<Part> = Vec::new();
    let settle = |out: &mut Vec<Part>, text: Vec<u8>| match out.last_mut() {
        _ if text.is_empty() => {}
        Some(Part::Settled(s)) => s.extend(text),
        _ => out.push(Part::Settled(text)),
    };
    let text = |all: &[Vec<u8>], from: u32, to: u32| all[from as usize..to as usize].concat();
    // How far each version has been dealt with.
    let (mut at, mut at_o, mut at_t) = (0u32, 0u32, 0u32);
    loop {
        let next = |h: Option<&Hunk>| h.map(|h| h.before.start);
        let Some(start) = next(left.peek()).into_iter().chain(next(right.peek())).min() else { break };
        settle(&mut out, text(&b, at, start));
        (at_o, at_t) = (at_o + (start - at), at_t + (start - at));
        // Everything that overlaps or touches belongs together. Lines next to each other are taken
        // for one change, as Git does, because each was written without seeing the other.
        let mut end = start;
        let (mut last_o, mut last_t) = (None::<Hunk>, None::<Hunk>);
        loop {
            let found = if let Some(h) = left.next_if(|h| h.before.start <= end) {
                last_o.insert(h)
            } else if let Some(h) = right.next_if(|h| h.before.start <= end) {
                last_t.insert(h)
            } else {
                break;
            };
            end = end.max(found.before.end);
        }
        let reach = |last: &Option<Hunk>, at: u32| match last {
            Some(h) => h.after.end + (end - h.before.end),
            None => at + (end - start),
        };
        let (end_o, end_t) = (reach(&last_o, at_o), reach(&last_t, at_t));
        let (mine, yours, was) = (text(&o, at_o, end_o), text(&t, at_t, end_t), text(&b, start, end));
        if mine == yours || last_t.is_none() {
            settle(&mut out, mine);
        } else if last_o.is_none() {
            settle(&mut out, yours);
        } else {
            out.push(Part::Open { base: was, ours: mine, theirs: yours });
        }
        (at, at_o, at_t) = (end, end_o, end_t);
    }
    settle(&mut out, b[at as usize..].concat());
    out
}
/// The text of a file with nothing open in it.
pub fn settled(parts: &[Part]) -> Option<Vec<u8>> {
    let mut all = Vec::new();
    for p in parts {
        let Part::Settled(s) = p else { return None };
        all.extend(s);
    }
    Some(all)
}
/// The text with both sides of what is open, marked as Git marks it. `width` is how long the marks
/// are, usually 7.
pub fn marked(parts: &[Part], ours: &str, theirs: &str, width: usize) -> Vec<u8> {
    let mut all = Vec::new();
    let mark = |with: &str| with.repeat(width);
    let line = |all: &mut Vec<u8>, l: String| {
        if all.last().is_some_and(|b| *b != b'\n') {
            all.push(b'\n');
        }
        all.extend(l.into_bytes());
    };
    for p in parts {
        match p {
            Part::Settled(s) => all.extend(s),
            Part::Open { ours: o, theirs: t, .. } => {
                line(&mut all, format!("{} {ours}\n", mark("<")));
                all.extend(o);
                line(&mut all, mark("=") + "\n");
                all.extend(t);
                line(&mut all, format!("{} {theirs}\n", mark(">")));
            }
        }
    }
    all
}

/// A source with objects that are not stored yet on top of it.
pub struct With<'a, S: ?Sized> {
    under: &'a S,
    made: RefCell<BTreeMap<Oid, Object>>,
}
impl<S: Source + ?Sized> Source for With<'_, S> {
    fn object(&self, id: Oid) -> Result<Option<Object>> {
        if let Some(o) = self.made.borrow().get(&id) {
            return Ok(Some(o.clone()));
        }
        self.under.object(id)
    }
    fn header(&self, id: Oid) -> Result<Option<(Kind, u64)>> {
        if let Some(o) = self.made.borrow().get(&id) {
            return Ok(Some((o.kind, o.data.len() as u64)));
        }
        self.under.header(id)
    }
}
impl<'a, S: Source + ?Sized> With<'a, S> {
    pub fn over(under: &'a S) -> Self {
        With { under, made: RefCell::default() }
    }
    pub fn make(&self, o: Object) -> Oid {
        let id = o.id();
        self.made.borrow_mut().insert(id, o);
        id
    }
    pub fn made(self) -> Vec<Object> {
        self.made.into_inner().into_values().collect()
    }
}

type Path = Vec<u8>;
fn named(p: &[u8]) -> String {
    String::from_utf8_lossy(p).into_owned()
}
fn under(folder: &[u8], name: &[u8]) -> Path {
    if folder.is_empty() { name.to_vec() } else { [folder, b"/", name].concat() }
}

/// What each version has at one path.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Three {
    base: Option<What>,
    ours: Option<What>,
    theirs: Option<What>,
}

/// Goes down where the versions differ. Collects what to change in our side, and what the
/// contents of one path alone do not settle.
fn descend(
    s: &impl Source,
    at: &Path,
    folders: [Option<Oid>; 3],
    take: &mut BTreeMap<Path, Option<What>>,
    open: &mut BTreeMap<Path, Three>,
) -> Result<()> {
    let mut names: BTreeMap<Vec<u8>, [Option<What>; 3]> = BTreeMap::new();
    for (n, f) in folders.into_iter().enumerate() {
        for e in f.map(|f| s.tree(f)).transpose()?.unwrap_or_default() {
            names.entry(e.name).or_default()[n] = Some((e.mode, e.id));
        }
    }
    let folder = |w: Option<What>| w.filter(|w| w.0 == Mode::Folder).map(|w| w.1);
    let file = |w: Option<What>| w.filter(|w| w.0 != Mode::Folder);
    for (name, [base, ours, theirs]) in names {
        // Two folders that are the same may both lack a file that one side moved out of them.
        if base == theirs || (ours == theirs && ours.is_some() && folder(base).is_none()) {
            continue;
        }
        let path = under(at, &name);
        if [base, ours, theirs].iter().any(|w| folder(*w).is_some()) {
            descend(s, &path, [folder(base), folder(ours), folder(theirs)], take, open)?;
        }
        let f = Three { base: file(base), ours: file(ours), theirs: file(theirs) };
        if f.base == f.theirs || (f.ours == f.theirs && f.ours.is_some()) {
            continue;
        }
        if f.base == f.ours {
            take.insert(path, f.theirs);
        } else {
            open.insert(path, f);
        }
    }
    Ok(())
}

/// Where files went that are gone, by where they were.
type Moves = BTreeMap<Path, (Path, What)>;
fn moves(s: &impl Source, base: Oid, side: Oid) -> Result<Moves> {
    let all = diff::with_moves(s, diff::trees(s, Some(base), Some(side))?)?;
    // A name that is not text reads the same as others like it, so it is not followed.
    let sure = |p: String| (!p.contains('\u{fffd}')).then(|| p.into_bytes());
    Ok(all.into_iter().filter_map(|c| Some((sure(c.moved_from?)?, (sure(c.path)?, c.after?)))).collect())
}

/// Files larger than this are taken whole or not at all.
const LARGEST: u64 = 8 << 20;

/// Merges two versions of one file that both changed.
fn file<S: Source + ?Sized>(s: &With<S>, path: &Path, f: Three) -> Result<std::result::Result<What, Conflict>> {
    let refuse = |why: Why, parts: Vec<Part>| {
        Ok(Err(Conflict { path: named(path), why, base: f.base, ours: f.ours, theirs: f.theirs, parts, moved: None }))
    };
    let (Some(o), Some(t)) = (f.ours, f.theirs) else {
        return refuse(if f.ours.is_none() { Why::DeletedByUs } else { Why::DeletedByThem }, vec![]);
    };
    if o == t || f.base == Some(t) {
        return Ok(Ok(o));
    }
    if f.base == Some(o) {
        return Ok(Ok(t));
    }
    let plain = |w: What| matches!(w.0, Mode::File | Mode::Executable);
    if !plain(o) || !plain(t) {
        return refuse(Why::Kind, vec![]);
    }
    let base = f.base.filter(|b| plain(*b));
    let was = base.map(|b| b.0);
    let mode = if o.0 == t.0 || Some(t.0) == was {
        Some(o.0)
    } else if Some(o.0) == was {
        Some(t.0)
    } else {
        None
    };
    // Whether it can be run may be open while its lines are not.
    let whole = |id: Oid| match mode {
        Some(m) => Ok(Ok((m, id))),
        None => refuse(Why::Kind, vec![Part::Settled(s.blob(id)?)]),
    };
    if o.1 == t.1 || base.is_some_and(|b| b.1 == t.1) {
        return whole(o.1);
    }
    if base.is_some_and(|b| b.1 == o.1) {
        return whole(t.1);
    }
    let mut texts = [Vec::new(), Vec::new(), Vec::new()];
    for (text, id) in texts.iter_mut().zip([base.map(|b| b.1), Some(o.1), Some(t.1)]) {
        let Some(id) = id else { continue };
        if s.header(id)?.is_none_or(|(_, size)| size > LARGEST) {
            return refuse(Why::NotText, vec![]);
        }
        *text = s.blob(id)?;
        if diff::is_binary(text) {
            return refuse(Why::NotText, vec![]);
        }
    }
    let parts = lines(&texts[0], &texts[1], &texts[2]);
    match (settled(&parts), mode) {
        (Some(text), Some(mode)) => Ok(Ok((mode, s.make(Object::new(Kind::Blob, text))))),
        (Some(text), None) => refuse(Why::Kind, vec![Part::Settled(text)]),
        (None, Some(_)) => refuse(Why::Lines, parts),
        (None, None) => refuse(Why::Kind, parts),
    }
}

fn folders<S: Source + ?Sized>(s: &With<S>, base: Oid, ours: Oid, theirs: Oid) -> Result<(Oid, Vec<Conflict>)> {
    let (mut take, mut open) = (BTreeMap::new(), BTreeMap::new());
    descend(s, &Vec::new(), [Some(base), Some(ours), Some(theirs)], &mut take, &mut open)?;
    let mut conflicts = Vec::new();

    // A file that is gone on one side, and not simply left alone on the other, may have moved.
    let gone = |f: &Three| f.base.is_some() && (f.ours.is_none() || f.theirs.is_none());
    if open.values().any(gone) {
        let (us, them) = (moves(s, base, ours)?, moves(s, base, theirs)?);
        let from: Vec<Path> = open.iter().filter(|(_, f)| gone(f)).map(|(p, _)| p.clone()).collect();
        for from in from {
            let (o, t) = (us.get(&from), them.get(&from));
            let Some(f) = open.get(&from).copied().filter(|_| o.is_some() || t.is_some()) else { continue };
            open.remove(&from);
            let now = Three { base: f.base, ours: o.map(|m| m.1).or(f.ours), theirs: t.map(|m| m.1).or(f.theirs) };
            let refuse = |path: &Path, why| {
                let Three { base, ours, theirs } = now;
                let at = |m: Option<&(Path, What)>| named(m.map_or(&from, |m| &m.0));
                Conflict { path: named(path), why, base, ours, theirs, parts: vec![], moved: Some([at(o), at(t)]) }
            };
            let to = match (o, t) {
                (Some((a, _)), Some((b, _))) if a != b => {
                    conflicts.push(refuse(a, Why::MovedApart));
                    continue;
                }
                (Some((a, _)), _) => a.clone(),
                (_, Some((b, _))) => b.clone(),
                (None, None) => continue,
            };
            // Where only one side moved it to, the other may have put something else. Or it moved the
            // file too and then made a new one in its old place, which Git drops without a word. Here
            // someone is asked.
            let differs = open.remove(&to).is_some();
            let there = |t: Oid| Ok::<_, crate::Damaged>(walk::at_path(s, t, &named(&to))?.map(|e| (e.mode, e.id)));
            let other = match (o, t) {
                (None, _) => there(ours)?,
                (_, None) => there(theirs)?,
                _ => None,
            };
            let merged = file(s, &to, now)?;
            if let Some(other) = other.filter(|w| differs || merged != Ok(*w)) {
                let moved = merged.ok().or(if o.is_none() { now.theirs } else { now.ours });
                let (ours, theirs) = if o.is_none() { (Some(other), moved) } else { (moved, Some(other)) };
                let both = match file(s, &to, Three { base: None, ours, theirs })? {
                    Ok((_, id)) => vec![Part::Settled(s.blob(id)?)],
                    Err(c) => c.parts,
                };
                conflicts.push(Conflict { ours, theirs, parts: both, moved: None, ..refuse(&to, Why::InTheWay) });
                continue;
            }
            take.insert(from.clone(), None);
            match merged {
                Ok(w) => drop(take.insert(to, Some(w))),
                Err(c) => conflicts.push(Conflict { moved: refuse(&from, c.why).moved, ..c }),
            }
        }
    }
    for (path, f) in open {
        // Both are rid of it.
        if f.ours.is_none() && f.theirs.is_none() {
            continue;
        }
        match file(s, &path, f)? {
            Ok(w) => drop(take.insert(path, Some(w))),
            Err(c) => conflicts.push(c),
        }
    }
    take.retain(|p, _| !conflicts.iter().any(|c| c.path.as_bytes() == p));
    let (tree, in_the_way) = write(s, ours, take)?;
    for path in in_the_way {
        let at = |t: Oid| Ok::<_, crate::Damaged>(walk::at_path(s, t, &named(&path))?.map(|e| (e.mode, e.id)));
        let (base, ours, theirs) = (at(base)?, at(ours)?, at(theirs)?);
        conflicts.push(Conflict {
            path: named(&path),
            why: Why::InTheWay,
            base,
            ours,
            theirs,
            parts: vec![],
            moved: None,
        });
    }
    conflicts.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((tree, conflicts))
}

#[derive(Default)]
struct Node {
    set: Option<Option<What>>,
    inside: BTreeMap<Vec<u8>, Node>,
}
/// Writes a folder with some files put in or removed. Also returns the paths that could not be
/// set because a file and a folder would have the same name.
fn write<S: Source + ?Sized>(
    s: &With<S>,
    folder: Oid,
    edits: BTreeMap<Path, Option<What>>,
) -> Result<(Oid, Vec<Path>)> {
    let mut root = Node::default();
    for (path, what) in edits {
        let mut at = &mut root;
        for part in path.split(|b| *b == b'/') {
            at = at.inside.entry(part.to_vec()).or_default();
        }
        at.set = Some(what);
    }
    let mut clashes = Vec::new();
    let made = node(s, Some(folder), root.inside, &Vec::new(), &mut clashes)?;
    let tree = made.unwrap_or_else(|| s.make(Object::from_tree(vec![])));
    Ok((tree, clashes))
}
/// `None` if nothing is left in it, because Git keeps no empty folders.
fn node<S: Source + ?Sized>(
    s: &With<S>,
    folder: Option<Oid>,
    edits: BTreeMap<Vec<u8>, Node>,
    at: &Path,
    clashes: &mut Vec<Path>,
) -> Result<Option<Oid>> {
    let entries = folder.map(|f| s.tree(f)).transpose()?.unwrap_or_default();
    let mut all: BTreeMap<Vec<u8>, What> = entries.into_iter().map(|e| (e.name, (e.mode, e.id))).collect();
    for (name, n) in edits {
        let path = under(at, &name);
        let had = all.remove(&name);
        let was_folder = had.filter(|h| h.0 == Mode::Folder);
        let inside = match (n.inside.is_empty(), was_folder) {
            (true, f) => f,
            (false, f) => node(s, f.map(|f| f.1), n.inside, &path, clashes)?.map(|f| (Mode::Folder, f)),
        };
        let file = n.set.unwrap_or(had.filter(|h| h.0 != Mode::Folder));
        if inside.is_some() && file.is_some() {
            clashes.push(path);
        }
        // Of a file and a folder in one place, the one that was there stays.
        let stays = if was_folder.is_some() { inside.or(file) } else { file.or(inside) };
        all.extend(stays.map(|w| (name, w)));
    }
    if all.is_empty() {
        return Ok(None);
    }
    let entries = all.into_iter().map(|(name, (mode, id))| Entry { mode, name, id }).collect();
    Ok(Some(s.make(Object::from_tree(entries))))
}

/// Merges two versions of a folder that both come from `base`.
pub fn trees(s: &(impl Source + ?Sized), base: Oid, ours: Oid, theirs: Oid) -> Result<Merged> {
    let s = With::over(s);
    let (tree, conflicts) = folders(&s, base, ours, theirs)?;
    Ok(Merged { tree, conflicts, made: s.made() })
}

/// Merges two commits, from where their histories parted.
pub fn commits(s: &(impl Source + ?Sized), ours: Oid, theirs: Oid) -> Result<Merged> {
    let s = With::over(s);
    let base = common(&s, ours, theirs, 1)?;
    let (tree, conflicts) = folders(&s, base, s.commit(ours)?.tree, s.commit(theirs)?.tree)?;
    Ok(Merged { tree, conflicts, made: s.made() })
}
/// What Git calls the two sides while it merges the places where histories parted.
const ONE: &str = "Temporary merge branch 1";
const TWO: &str = "Temporary merge branch 2";
/// The folder that two commits both come from. Where they parted in several places, those are
/// merged first, with what is open left marked in them, so that touching it again is a conflict.
/// The marks are those of Git to the letter: how much a file has in common with another, and so
/// whether it counts as moved, depends on them. `depth` says how many times this was asked for a
/// place where histories parted, as they get longer with it.
fn common<S: Source + ?Sized>(s: &With<S>, a: Oid, b: Oid, depth: usize) -> Result<Oid> {
    let mut bases = walk::merge_bases(s, a, b)?.into_iter();
    let Some(first) = bases.next() else { return Ok(s.make(Object::from_tree(vec![]))) };
    let mut tree = s.commit(first)?.tree;
    let mut so_far = first;
    for next in bases {
        // Each is further back than the two it is asked for, so this comes to an end.
        let under = common(s, so_far, next, depth + 1)?;
        let (merged, conflicts) = folders(s, under, tree, s.commit(next)?.tree)?;
        let mut marks = BTreeMap::new();
        for c in conflicts {
            let what = match (c.why, c.ours) {
                (Why::Lines | Why::Kind | Why::InTheWay, o) if !c.parts.is_empty() => {
                    let [ours, theirs] = match &c.moved {
                        Some([o, t]) => [format!("{ONE}:{o}"), format!("{TWO}:{t}")],
                        None => [ONE.into(), TWO.into()],
                    };
                    let id = s.make(Object::new(Kind::Blob, marked(&c.parts, &ours, &theirs, 7 + 2 * depth)));
                    Some((o.map_or(Mode::File, |o| o.0), id))
                }
                // Neither side is what they have in common, but what both started from is.
                _ => c.base.filter(|b| b.0 != Mode::Folder),
            };
            marks.insert(c.path.into_bytes(), what);
        }
        tree = write(s, merged, marks)?.0;
        so_far = next;
    }
    Ok(tree)
}

/// Changes to a folder, by path: what to put there, or nothing to remove it.
pub type Edits = Vec<(String, Option<(Mode, Vec<u8>)>)>;
/// The folder with some files written or removed. `None` if a file and a folder would then have
/// the same name.
pub fn edited<S: Source + ?Sized>(s: &With<S>, folder: Oid, edits: Edits) -> Result<Option<Oid>> {
    let put = |(mode, text)| (mode, s.make(Object::new(Kind::Blob, text)));
    let edits = edits.into_iter().map(|(p, e)| (p.into_bytes(), e.map(put))).collect();
    let (tree, clashes) = write(s, folder, edits)?;
    Ok(clashes.is_empty().then_some(tree))
}

/// What came of putting commits on top of something else.
#[derive(Clone, Debug)]
pub struct Replayed {
    /// The last new commit, or `onto` if nothing was left to add.
    pub tip: Oid,
    pub commits: Vec<Oid>,
    pub made: Vec<Object>,
}
/// Makes commits again on top of another one, as a rebase does: oldest first, without merge
/// commits, and without those that then change nothing. The authors stay. If one does not fit,
/// says which and why.
pub fn replay(
    s: &(impl Source + ?Sized),
    commits: &[Oid],
    onto: Oid,
    committer: &Person,
) -> Result<std::result::Result<Replayed, (Oid, Vec<Conflict>)>> {
    let s = With::over(s);
    let (mut tip, mut tree) = (onto, s.commit(onto)?.tree);
    let mut new = Vec::new();
    for id in commits {
        let c = s.commit(*id)?;
        if c.parents.len() > 1 {
            continue;
        }
        let base = match c.parents.first() {
            Some(p) => s.commit(*p)?.tree,
            None => s.make(Object::from_tree(vec![])),
        };
        let (next, conflicts) = folders(&s, base, tree, c.tree)?;
        if !conflicts.is_empty() {
            return Ok(Err((*id, conflicts)));
        }
        if next == tree {
            continue;
        }
        let c = Commit { tree: next, parents: vec![tip], committer: committer.clone(), signature: None, ..c };
        tip = s.make(Object::from_commit(&c));
        tree = next;
        new.push(tip);
    }
    Ok(Ok(Replayed { tip, commits: new, made: s.made() }))
}
