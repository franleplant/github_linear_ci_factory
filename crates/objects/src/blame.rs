//! Who last wrote each line of a file.

use crate::diff::{self, lines};
use crate::walk::at_path;
use crate::{Commit, Mode, Oid, Result, Source};
use std::collections::{BTreeMap, BTreeSet};

/// Lines `start..start + count` of the file, counted from 0, as they came from one commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub start: u32,
    pub count: u32,
    /// `None` if they are older than the search went.
    pub commit: Option<Oid>,
    /// What the file was called then, and where the lines were in it.
    pub path: String,
    pub line: u32,
}

/// Lines still to explain: where each is in the file asked about, by where it is in this version.
type Lines = BTreeMap<u32, u32>;

fn count(data: &[u8]) -> u32 {
    u32::try_from(data.split_inclusive(|b| *b == b'\n').count()).unwrap_or(u32::MAX)
}

/// Explains every line of `path` as it is in `tip`, looking at no more than `most` commits.
/// `None` if there is no such file.
pub fn blame(s: &impl Source, tip: Oid, path: &str, most: usize) -> Result<Option<Vec<Piece>>> {
    let file = |c: &Commit, path: &str| -> Result<Option<Oid>> {
        let found = at_path(s, c.tree, path)?;
        Ok(found.filter(|e| matches!(e.mode, Mode::File | Mode::Executable)).map(|e| e.id))
    };
    let first = s.commit(tip)?;
    let Some(blob) = file(&first, path)? else { return Ok(None) };
    let all = count(&s.blob(blob)?);
    // Newest first, so that lines reaching one commit along two ways are usually explained once.
    let mut queue: BTreeMap<(i64, Oid, String), Lines> = BTreeMap::new();
    queue.insert((i64::MAX, tip, path.to_owned()), (0..all).map(|n| (n, n)).collect());
    let mut explained: BTreeMap<u32, (Option<Oid>, String, u32)> = BTreeMap::new();
    let mut looked = 0;
    while let Some(((_, id, path), mut open)) = queue.pop_last() {
        if looked >= most {
            explained.extend(open.into_iter().map(|(here, n)| (n, (None, path.clone(), here))));
            continue;
        }
        looked += 1;
        let c = s.commit(id)?;
        let Some(blob) = file(&c, &path)? else { continue };
        let mut parents = Vec::new();
        for p in &c.parents {
            parents.push((*p, s.commit(*p)?));
        }
        // A parent with the very same file explains all of it.
        let mut same = None;
        for (p, parent) in &parents {
            if file(parent, &path)? == Some(blob) {
                same = Some((*p, parent.committer.at));
                break;
            }
        }
        if let Some((p, at)) = same {
            queue.entry((at, p, path)).or_default().extend(open);
            continue;
        }
        let now = s.blob(blob)?;
        for (p, parent) in parents {
            if open.is_empty() {
                break;
            }
            let (was, old) = match file(&parent, &path)? {
                Some(old) => (path.clone(), old),
                None => match moved_from(s, &parent, &c, &path)? {
                    Some(m) => m,
                    None => continue,
                },
            };
            let mut hunks = lines(&s.blob(old)?, &now).into_iter().peekable();
            let (mut kept, mut changed) = (Lines::new(), Lines::new());
            let (mut before, mut after) = (0, 0);
            for (here, n) in open {
                while let Some(h) = hunks.next_if(|h| h.after.end <= here) {
                    (before, after) = (h.before.end, h.after.end);
                }
                if hunks.peek().is_some_and(|h| h.after.contains(&here)) {
                    changed.insert(here, n);
                } else {
                    kept.insert(before + (here - after), n);
                }
            }
            open = changed;
            if !kept.is_empty() {
                queue.entry((parent.committer.at, p, was)).or_default().extend(kept);
            }
        }
        explained.extend(open.into_iter().map(|(here, n)| (n, (Some(id), path.clone(), here))));
    }
    let mut out: Vec<Piece> = Vec::new();
    for (n, (commit, path, line)) in explained {
        match out.last_mut() {
            Some(p) if p.commit == commit && p.path == path && p.line + p.count == line && p.start + p.count == n => {
                p.count += 1;
            }
            _ => out.push(Piece { start: n, count: 1, commit, path, line }),
        }
    }
    Ok(Some(out))
}

/// Where a file that is new in `c` was in its parent, if it moved.
fn moved_from(s: &impl Source, parent: &Commit, c: &Commit, path: &str) -> Result<Option<(String, Oid)>> {
    let changes = diff::trees(s, Some(parent.tree), Some(c.tree))?;
    // Only this file's origin matters, which keeps a commit that adds thousands cheap.
    let part: Vec<_> = changes.into_iter().filter(|c| c.after.is_none() || c.path == path).collect();
    let found = diff::with_moves(s, part)?.into_iter().find(|c| c.path == path);
    Ok(found.and_then(|c| Some((c.moved_from?, c.before?.1))))
}

/// The commits that explain at least one line.
pub fn commits(pieces: &[Piece]) -> BTreeSet<Oid> {
    pieces.iter().filter_map(|p| p.commit).collect()
}
