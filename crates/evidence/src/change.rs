//! What a change does to the code: which files, which pieces of them, and which lines.

use crate::source::{self, Language, Symbol, What};
use objects::diff::{self, Hunk};
use objects::{Oid, Source};
use std::cell::OnceCell;
use std::ops::Range;

/// Text larger than this is counted and not looked into.
const LARGEST: u64 = 1 << 20;
/// How much of one change is looked into, so that a page always comes.
const ALL: u64 = 48 << 20;

/// What was read out of one side of a file. Several parts of a page ask for it, and reading a long
/// file again for each of them is what made large changes slow.
#[derive(Default)]
struct Known {
    bare: OnceCell<String>,
    symbols: OnceCell<Vec<Symbol>>,
}

pub struct FileChange {
    /// Where it is now, or was if it is gone.
    pub path: String,
    pub moved_from: Option<String>,
    /// Absent if there was none, or if it is not text that is looked into.
    pub before: Option<String>,
    pub after: Option<String>,
    /// It exists after the change.
    pub stays: bool,
    pub existed: bool,
    pub generated: bool,
    pub hunks: Vec<Hunk>,
    /// It is text and was looked into.
    pub read: bool,
    was: Known,
    is: Known,
}
impl FileChange {
    pub fn language(&self) -> Option<Language> {
        source::language(&self.path)
    }
    pub fn is_test(&self) -> bool {
        source::is_test_file(&self.path)
    }
    /// Lines added and removed.
    pub fn size(&self) -> (u32, u32) {
        self.hunks.iter().fold((0, 0), |(a, r), h| (a + h.after.len() as u32, r + h.before.len() as u32))
    }
    fn side(&self, after: bool) -> (&str, &Known) {
        let (text, known) = if after { (&self.after, &self.is) } else { (&self.before, &self.was) };
        (text.as_deref().unwrap_or_default(), known)
    }
    /// The text before or after, without what comments and strings say. Empty if it is not code.
    pub fn bare(&self, after: bool) -> &str {
        let (text, known) = self.side(after);
        known.bare.get_or_init(|| self.language().map(|l| source::bare(l, text)).unwrap_or_default())
    }
    /// Everything named in the file before or after.
    pub fn symbols(&self, after: bool) -> &[Symbol] {
        let (text, known) = self.side(after);
        let read = |l| source::symbols_in(l, text, self.bare(after));
        known.symbols.get_or_init(|| self.language().map(read).unwrap_or_default())
    }
}

/// The files that differ between two versions. With no version before, everything is new.
pub fn files(s: &impl Source, before: Option<Oid>, after: Oid) -> objects::Result<Vec<FileChange>> {
    let tree = |c: Oid| s.commit(c).map(|c| c.tree);
    let (before, after) = (before.map(tree).transpose()?, tree(after)?);
    let mut left = ALL;
    let mut out = Vec::new();
    for c in diff::with_moves(s, diff::trees(s, before, Some(after))?)? {
        let mut read = true;
        let mut text = |w: Option<(objects::Mode, Oid)>| -> objects::Result<Option<String>> {
            let Some((mode, id)) = w else { return Ok(None) };
            let size = s.header(id)?.map_or(0, |h| h.1);
            if !matches!(mode, objects::Mode::File | objects::Mode::Executable) || size > LARGEST || size > left {
                read = false;
                return Ok(None);
            }
            left -= size;
            let bytes = s.blob(id)?;
            if diff::is_binary(&bytes) {
                read = false;
                return Ok(None);
            }
            Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
        };
        let (old, new) = (text(c.before)?, text(c.after)?);
        let hunks = if read {
            diff::lines(old.as_deref().unwrap_or_default().as_bytes(), new.as_deref().unwrap_or_default().as_bytes())
        } else {
            vec![]
        };
        let generated = source::is_generated(&c.path, new.as_deref().or(old.as_deref()).unwrap_or_default());
        out.push(FileChange {
            stays: c.after.is_some(),
            existed: c.before.is_some(),
            path: c.path,
            moved_from: c.moved_from,
            before: old,
            after: new,
            generated,
            hunks,
            read,
            was: Known::default(),
            is: Known::default(),
        });
    }
    Ok(out)
}

/// A function, a type, or a stretch of lines outside of either, that a change touches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub path: String,
    pub name: Option<String>,
    pub what: Option<What>,
    /// Lines of it now. Where it is gone, lines of it before.
    pub from: u32,
    pub to: u32,
    /// Lines that are new or different.
    pub changed: Vec<(u32, u32)>,
    pub added: u32,
    pub removed: u32,
    pub gone: bool,
}

fn first(r: &Range<u32>) -> u32 {
    r.start + 1
}

pub fn pieces(f: &FileChange) -> Vec<Piece> {
    let gone = !f.stays;
    let symbols = f.symbols(!gone);
    let total = f.after.as_ref().or(f.before.as_ref()).map_or(0, |t| t.lines().count() as u32).max(1);
    let mut out: Vec<Piece> = Vec::new();
    for h in &f.hunks {
        let side = if gone { &h.before } else { &h.after };
        // Where lines were only taken out, the change is at the line that follows.
        let lines =
            if side.is_empty() { first(side).min(total)..=first(side).min(total) } else { first(side)..=side.end };
        let mut removed = h.before.len() as u32;
        for line in lines {
            let symbol = source::around(symbols, line);
            let (from, to) = symbol.map_or((line, line), |s| (s.from, s.to));
            let same = |p: &Piece| match symbol {
                Some(s) => p.from == s.from && p.to == s.to,
                None => p.name.is_none() && line <= p.to + 1 && line >= p.from,
            };
            let at = out.iter().rposition(same).unwrap_or_else(|| {
                out.push(Piece {
                    path: f.path.clone(),
                    name: symbol.map(|s| s.name.clone()),
                    what: symbol.map(|s| s.what),
                    from,
                    to,
                    changed: vec![],
                    added: 0,
                    removed: 0,
                    gone,
                });
                out.len() - 1
            });
            let p = &mut out[at];
            p.to = p.to.max(line);
            p.removed += std::mem::take(&mut removed);
            if !side.is_empty() {
                p.added += u32::from(!gone);
                match p.changed.last_mut() {
                    Some((_, to)) if *to + 1 == line => *to = line,
                    _ => p.changed.push((line, line)),
                }
            }
        }
    }
    out
}
