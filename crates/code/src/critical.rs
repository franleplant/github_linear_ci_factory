//! Code that a repository marks as critical (CODE-10), in `.forge/critical`:
//!
//! ```text
//! # what                      -- why
//! src/billing/**              -- moves money
//! src/session.rs#verify       -- decides who is signed in
//! src/session.rs:10-40        -- the same, by lines
//! ```
//!
//! Lines are those of the file as it was when the mark was written. They are followed from there,
//! so code added above them later does not shift the mark onto something else. A change is judged
//! by the marks on the branch it goes to (CODE-17), so give that branch's version here.

use crate::gate::CRITICAL;
use crate::owners::{Problem, lines};
use crate::packs::fault;
use kernel::Fault;
use objects::{Mode, Oid, Source, blame, diff, paths, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Lines from one to another, counted from 1, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct LineRange {
    pub from: u32,
    pub to: u32,
}
impl LineRange {
    pub fn meets(self, other: LineRange) -> bool {
        self.from <= other.to && other.from <= self.to
    }
}

/// Which part of the files a mark is about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkedPart {
    /// All of each.
    All,
    /// The definition of this name, such as `Wallet.pay`.
    Symbol(String),
    /// These lines, as they were at the commit that wrote the mark.
    Lines {
        range: LineRange,
        /// Absent if that was longer ago than was looked. Then they are the lines as they are now.
        at: Option<Oid>,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CriticalMark {
    pub line: u32,
    /// Which files, as in a file of owners.
    pub pattern: String,
    pub part: MarkedPart,
    pub reason: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Critical {
    pub marks: Vec<CriticalMark>,
    pub problems: Vec<Problem>,
}
/// A mark where it is in one version of a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CriticalCode {
    pub path: String,
    pub reason: String,
    /// The name that is marked, if it is one.
    pub symbol: Option<String>,
    /// The whole file, if absent.
    pub lines: Option<LineRange>,
}

/// How many commits are looked at to find when a mark was written.
const FAR: usize = 5_000;

/// The marks as they are at a commit.
pub fn read(s: &impl Source, commit: Oid) -> Result<Critical, Fault> {
    let tree = s.commit(commit).map_err(fault)?.tree;
    let Some(e) = walk::at_path(s, tree, CRITICAL).map_err(fault)? else { return Ok(Critical::default()) };
    if !matches!(e.mode, Mode::File | Mode::Executable) {
        return Ok(Critical::default());
    }
    let text = String::from_utf8_lossy(&s.blob(e.id).map_err(fault)?).into_owned();
    let mut out = parse(&text);
    if out.marks.iter().any(|m| matches!(m.part, MarkedPart::Lines { .. })) {
        let pieces = blame::blame(s, commit, CRITICAL, FAR).map_err(fault)?.unwrap_or_default();
        for m in &mut out.marks {
            if let MarkedPart::Lines { at, .. } = &mut m.part {
                let n = m.line - 1;
                *at = pieces.iter().find(|p| p.start <= n && n < p.start + p.count).and_then(|p| p.commit);
            }
        }
    }
    Ok(out)
}

fn parse(text: &str) -> Critical {
    let mut out = Critical::default();
    for (line, l) in lines(text) {
        let mut wrong = |text: &str| out.problems.push(Problem { line, text: text.into() });
        let Some((what, reason)) = l.split_once("--").map(|(w, r)| (w.trim(), r.trim())).filter(|(_, r)| !r.is_empty())
        else {
            wrong("Say why after two dashes, as in src/billing/** -- moves money.");
            continue;
        };
        let (pattern, part) = if let Some((p, name)) = what.split_once('#') {
            (p, (!name.trim().is_empty()).then(|| MarkedPart::Symbol(name.trim().to_owned())))
        } else if let Some((p, range)) = what.rsplit_once(':') {
            let (from, to) = range.split_once('-').unwrap_or((range, range));
            let range = from.trim().parse().ok().zip(to.trim().parse().ok()).map(|(from, to)| LineRange { from, to });
            let range = range.filter(|r| r.from > 0 && r.from <= r.to);
            (p, range.map(|range| MarkedPart::Lines { range, at: None }))
        } else {
            (what, Some(MarkedPart::All))
        };
        let Some(part) = part else {
            wrong("Write lines as src/a.rs:10-40, and a name as src/a.rs#pay.");
            continue;
        };
        if let Some(p) = paths::problem(pattern).or(pattern.is_empty().then_some("Say which files.")) {
            wrong(p);
            continue;
        }
        out.marks.push(CriticalMark { line, pattern: pattern.into(), part, reason: reason.into() });
    }
    out
}

/// Where lines of one version of a file are in another. Nothing if none of them are left.
fn follow(range: LineRange, was: &[u8], is: &[u8]) -> Option<LineRange> {
    let mut found: Option<(u32, u32)> = None;
    let mut add = |from: u32, to: u32| {
        if from < to {
            found = Some(found.map_or((from, to), |(f, t)| (f.min(from), t.max(to))));
        }
    };
    let (from, to) = (range.from - 1, range.to);
    let (mut was_at, mut is_at) = (0, 0);
    let end = u32::MAX / 2;
    let last = diff::Hunk { before: end..end, after: end..end };
    for h in diff::lines(was, is).into_iter().chain([last]) {
        // Lines that stayed the same, up to here.
        let (a, b) = (from.max(was_at), to.min(h.before.start));
        if a < b {
            add(is_at + (a - was_at), is_at + (b - was_at));
        }
        // What became of marked lines is marked, with what they were changed together with.
        if h.before.start < to && h.before.end > from {
            add(h.after.start, h.after.end);
        }
        (was_at, is_at) = (h.before.end, h.after.end);
    }
    found.map(|(f, t)| LineRange { from: f + 1, to: t })
}

fn text(s: &impl Source, what: Option<(Mode, Oid)>) -> Result<Option<Vec<u8>>, Fault> {
    match what {
        Some((Mode::File | Mode::Executable, id)) => Ok(Some(s.blob(id).map_err(fault)?)),
        _ => Ok(None),
    }
}

impl Critical {
    /// What is marked in a file with these contents.
    pub fn places(&self, s: &impl Source, path: &str, is: &[u8]) -> Result<Vec<CriticalCode>, Fault> {
        let mut out = Vec::new();
        let mut names = None;
        let count = is.split_inclusive(|b| *b == b'\n').count() as u32;
        for m in self.marks.iter().filter(|m| paths::covers(&m.pattern, path)) {
            let mut add = |symbol: Option<&String>, lines: Option<LineRange>| {
                out.push(CriticalCode { path: path.into(), reason: m.reason.clone(), symbol: symbol.cloned(), lines });
            };
            match &m.part {
                MarkedPart::All => add(None, None),
                MarkedPart::Symbol(name) => {
                    let all = names.get_or_insert_with(|| symbols::symbols(path, &String::from_utf8_lossy(is)));
                    for d in all.iter().filter(|d| d.is(name)) {
                        add(Some(name), Some(LineRange { from: d.from, to: d.to }));
                    }
                }
                MarkedPart::Lines { range, at } => {
                    let was = match at {
                        Some(c) => {
                            let tree = s.commit(*c).map_err(fault)?.tree;
                            let e = walk::at_path(s, tree, path).map_err(fault)?;
                            text(s, e.map(|e| (e.mode, e.id)))?
                        }
                        None => None,
                    };
                    let now = was.map_or(Some(*range), |was| follow(*range, &was, is));
                    if let Some(r) = now.filter(|r| r.from <= count) {
                        add(None, Some(LineRange { to: r.to.min(count), ..r }));
                    }
                }
            }
        }
        Ok(out)
    }

    /// The marked code that a change adds to, alters or takes away. Lines are those of the new
    /// version of the file, and of the old one where nothing is left of them.
    pub fn touched(&self, s: &impl Source, changes: &[diff::Change]) -> Result<Vec<CriticalCode>, Fault> {
        let mut out: Vec<CriticalCode> = Vec::new();
        if self.marks.is_empty() {
            return Ok(out);
        }
        for c in changes {
            let old_path = c.moved_from.as_deref().unwrap_or(&c.path);
            let (was, is) = (text(s, c.before)?, text(s, c.after)?);
            let hunks = diff::lines(was.as_deref().unwrap_or_default(), is.as_deref().unwrap_or_default());
            let moved = c.moved_from.is_some();
            let new = match &is {
                Some(is) => self.places(s, &c.path, is)?,
                // A link, a submodule or a folder can only be marked as a whole.
                None => self.whole(&c.path),
            };
            let old = match &was {
                Some(was) => self.places(s, old_path, was)?,
                None => self.whole(old_path),
            };
            let changed = |p: &CriticalCode, side: fn(&diff::Hunk) -> &std::ops::Range<u32>, other: bool| {
                let Some(r) = p.lines else { return true };
                other || hunks.iter().any(|h| within(side(h), r))
            };
            let mut hits: Vec<CriticalCode> = new
                .into_iter()
                .filter(|p| c.after.is_some() && changed(p, |h| &h.after, was.is_none() || moved))
                .collect();
            for p in old.into_iter().filter(|_| c.before.is_some()) {
                let known = hits.iter().any(|h| (&h.reason, &h.symbol) == (&p.reason, &p.symbol));
                if !known && changed(&p, |h| &h.before, is.is_none() || moved) {
                    hits.push(p);
                }
            }
            out.extend(hits);
        }
        Ok(out)
    }
    fn whole(&self, path: &str) -> Vec<CriticalCode> {
        let marks = self.marks.iter().filter(|m| m.part == MarkedPart::All && paths::covers(&m.pattern, path));
        marks.map(|m| CriticalCode { path: path.into(), reason: m.reason.clone(), symbol: None, lines: None }).collect()
    }
}

/// Whether lines that changed, counted from 0, are among some. Where nothing is on this side, the
/// change is between two lines, and both have to be among them.
fn within(changed: &std::ops::Range<u32>, r: LineRange) -> bool {
    if changed.is_empty() {
        r.from <= changed.start && changed.start < r.to
    } else {
        changed.start < r.to && r.from <= changed.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objects::{Kind, Object};

    #[test]
    fn marks_are_read_and_mistakes_are_named() {
        let c = parse(
            "# x\nsrc/** -- money\n\na.rs#Wallet.pay -- pays\na.rs:3-9 -- old\na.rs:9-3 -- wrong\nb\n!c -- d\n#\n",
        );
        let said: Vec<_> = c.marks.iter().map(|m| (m.line, m.pattern.as_str(), m.reason.as_str())).collect();
        assert_eq!(said, [(2, "src/**", "money"), (4, "a.rs", "pays"), (5, "a.rs", "old")]);
        assert_eq!(c.marks[1].part, MarkedPart::Symbol("Wallet.pay".into()));
        assert_eq!(c.problems.iter().map(|p| p.line).collect::<Vec<_>>(), [6, 7, 8]);
    }

    /// Compared with keeping a list of which lines are marked through the same edits.
    #[test]
    fn marked_lines_are_followed_through_edits() {
        let text = |l: &[u32]| l.iter().map(|n| format!("{n}\n")).collect::<String>().into_bytes();
        let was: Vec<u32> = (1..=20).collect();
        let marked = LineRange { from: 6, to: 10 };
        for start in 0..20 {
            for gone in 0..6.min(20 - start) {
                for added in 0..4 {
                    let mut is = was.clone();
                    is.splice(start..start + gone, 100..100 + added);
                    let found = follow(marked, &text(&was), &text(&is));
                    let touched = start < 10 && start + gone > 5;
                    // What is left of the lines, with new ones that replaced some of them.
                    let counts = |n: &u32| (6..=10).contains(n) || (touched && *n >= 100);
                    let first = is.iter().position(counts).map(|i| i as u32 + 1);
                    let last = is.iter().rposition(counts).map(|i| i as u32 + 1);
                    let expected = first.zip(last).map(|(from, to)| LineRange { from, to });
                    assert_eq!(found, expected, "from {start}, {gone} gone, {added} added");
                }
            }
        }
    }

    #[test]
    fn a_change_touches_what_is_marked_and_not_what_is_beside_it() {
        let mut store = std::collections::BTreeMap::new();
        let mut keep = |t: &str| {
            let o = Object::new(Kind::Blob, t.as_bytes().to_vec());
            let id = o.id();
            store.insert(id, o);
            Some((Mode::File, id))
        };
        let was = keep("fn a() {\n    1\n}\nfn b() {\n    2\n}\n");
        let inside = keep("fn a() {\n    1\n}\nfn b() {\n    3\n}\n");
        let beside = keep("fn a() {\n    7\n}\nfn b() {\n    2\n}\n");
        let before_it = keep("fn a() {\n    1\n}\nfn c() {}\nfn b() {\n    2\n}\n");
        let gone = keep("fn a() {\n    1\n}\n");
        let c = parse("a.rs#b -- why\nsecret/** -- all of it\n");
        let hits = |path: &str, before, after| {
            let change = diff::Change { path: path.into(), before, after, moved_from: None };
            c.touched(&store, &[change])
                .unwrap()
                .into_iter()
                .map(|p| p.lines.map(|l| (l.from, l.to)))
                .collect::<Vec<_>>()
        };
        assert_eq!(hits("a.rs", was, inside), [Some((4, 6))]);
        assert_eq!(hits("a.rs", was, beside), []);
        assert_eq!(hits("a.rs", was, before_it), []);
        assert_eq!(hits("a.rs", was, gone), [Some((4, 6))]);
        assert_eq!(hits("a.rs", was, None), [Some((4, 6))]);
        assert_eq!(hits("a.rs", None, was), [Some((4, 6))]);
        assert_eq!(hits("secret/key", None, was), [None]);
        assert_eq!(hits("other", None, was), []);
    }
}
