//! What changed between two versions: which files, and which lines in them.

use crate::{Mode, Oid, Result, Source};
use imara_diff::sources::byte_lines;
use imara_diff::{Algorithm, Diff, InternedInput};
use std::collections::BTreeMap;
use std::ops::Range;

type What = (Mode, Oid);

/// A file that is different, new, gone, or somewhere else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Where it is now, or was if it is gone.
    pub path: String,
    pub before: Option<What>,
    pub after: Option<What>,
    /// Where it was, if it moved.
    pub moved_from: Option<String>,
}

/// The files that differ between two folders, in the order of their paths. Moves are not looked
/// for: see [`with_moves`].
pub fn trees(s: &impl Source, before: Option<Oid>, after: Option<Oid>) -> Result<Vec<Change>> {
    let mut out = Vec::new();
    folder(s, before, after, "", &mut out)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}
fn folder(s: &impl Source, a: Option<Oid>, b: Option<Oid>, at: &str, out: &mut Vec<Change>) -> Result<()> {
    if a == b {
        return Ok(());
    }
    let mut names: BTreeMap<Vec<u8>, (Option<What>, Option<What>)> = BTreeMap::new();
    for e in a.map(|a| s.tree(a)).transpose()?.unwrap_or_default() {
        names.entry(e.name).or_default().0 = Some((e.mode, e.id));
    }
    for e in b.map(|b| s.tree(b)).transpose()?.unwrap_or_default() {
        names.entry(e.name).or_default().1 = Some((e.mode, e.id));
    }
    for (name, (before, after)) in names {
        if before == after {
            continue;
        }
        let name = String::from_utf8_lossy(&name);
        let path = if at.is_empty() { name.into_owned() } else { format!("{at}/{name}") };
        let is_folder = |w: &Option<What>| w.filter(|w| w.0 == Mode::Folder).map(|w| w.1);
        let (a, b) = (is_folder(&before), is_folder(&after));
        if a.is_some() || b.is_some() {
            folder(s, a, b, &path, out)?;
        }
        let file = |w: Option<What>| w.filter(|w| w.0 != Mode::Folder);
        let (before, after) = (file(before), file(after));
        if before.is_some() || after.is_some() {
            out.push(Change { path, before, after, moved_from: None });
        }
    }
    Ok(())
}

/// How many files gone and new may be compared with each other to find moves.
const PAIRS: usize = 40_000;
const LARGEST: u64 = 1 << 20;

/// Pairs files that are gone with new ones that are the same or at least half the same.
pub fn with_moves(s: &impl Source, changes: Vec<Change>) -> Result<Vec<Change>> {
    let is_file = |w: &Option<What>| w.is_some_and(|w| matches!(w.0, Mode::File | Mode::Executable));
    let (mut gone, rest): (Vec<_>, Vec<_>) = changes.into_iter().partition(|c| c.after.is_none() && is_file(&c.before));
    let (mut new, mut out): (Vec<_>, Vec<_>) = rest.into_iter().partition(|c| c.before.is_none() && is_file(&c.after));
    let mut pair = |gone: &mut Vec<Change>, new: &mut Vec<Change>, g: usize, n: usize| {
        let (g, n) = (gone.remove(g), new.remove(n));
        out.push(Change { moved_from: Some(g.path), before: g.before, ..n });
    };
    let mut n = 0;
    while n < new.len() {
        let id = new[n].after.map(|w| w.1);
        let name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_owned();
        let same = (0..gone.len()).filter(|g| gone[*g].before.map(|w| w.1) == id);
        // Of several that are the same, the one that kept its name.
        match same.min_by_key(|g| name(&gone[*g].path) != name(&new[n].path)) {
            Some(g) => pair(&mut gone, &mut new, g, n),
            None => n += 1,
        }
    }
    if gone.len() * new.len() <= PAIRS && !gone.is_empty() {
        let read = |w: Option<What>| -> Result<Option<BTreeMap<Vec<u8>, usize>>> {
            let Some((_, id)) = w else { return Ok(None) };
            if s.header(id)?.is_none_or(|(_, size)| size > LARGEST || size == 0) {
                return Ok(None);
            }
            let mut lines = BTreeMap::new();
            for l in s.blob(id)?.split_inclusive(|b| *b == b'\n') {
                *lines.entry(l.to_vec()).or_default() += l.len();
            }
            Ok(Some(lines))
        };
        let olds = gone.iter().map(|c| read(c.before)).collect::<Result<Vec<_>>>()?;
        let news = new.iter().map(|c| read(c.after)).collect::<Result<Vec<_>>>()?;
        let mut alike = Vec::new();
        for (g, a) in olds.iter().enumerate() {
            for (n, b) in news.iter().enumerate() {
                let (Some(a), Some(b)) = (a, b) else { continue };
                let shared: usize = a.iter().filter_map(|(l, size)| Some(*size.min(b.get(l)?))).sum();
                let all = a.values().sum::<usize>().max(b.values().sum());
                let share = shared * 100 / all.max(1);
                if share >= 50 {
                    alike.push((share, gone[g].path.clone(), new[n].path.clone()));
                }
            }
        }
        alike.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| (&a.1, &a.2).cmp(&(&b.1, &b.2))));
        for (_, from, to) in alike {
            let at = (gone.iter().position(|c| c.path == from), new.iter().position(|c| c.path == to));
            if let (Some(g), Some(n)) = at {
                pair(&mut gone, &mut new, g, n);
            }
        }
    }
    out.extend(gone);
    out.extend(new);
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// Lines `before` were replaced by lines `after`, counted from 0. One of the two can be empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub before: Range<u32>,
    pub after: Range<u32>,
}

/// The lines that differ, first to last. A line includes its line break.
pub fn lines(before: &[u8], after: &[u8]) -> Vec<Hunk> {
    let input = InternedInput::new(byte_lines(before), byte_lines(after));
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);
    diff.hunks().map(|h| Hunk { before: h.before, after: h.after }).collect()
}

/// As [`lines`], taking lines that differ only in spaces and tabs as the same.
pub fn lines_ignoring_space(before: &[u8], after: &[u8]) -> Vec<Hunk> {
    let bare =
        |text: &[u8]| -> Vec<u8> { text.iter().copied().filter(|b| !matches!(b, b' ' | b'\t' | b'\r')).collect() };
    let (before, after) = (bare(before), bare(after));
    let input = InternedInput::new(byte_lines(&before), byte_lines(&after));
    let diff = Diff::compute(Algorithm::Histogram, &input);
    diff.hunks().map(|h| Hunk { before: h.before, after: h.after }).collect()
}

/// Whether Git, and so everyone else, treats contents as not being text.
pub fn is_binary(data: &[u8]) -> bool {
    data[..data.len().min(8000)].contains(&0)
}
