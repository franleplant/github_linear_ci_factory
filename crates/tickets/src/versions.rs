//! What a document said before: who wrote when, what changed, and going back (PLAN-11).

use crate::documents::{self, Doc, DocKept, KEEP, Put};
use crate::operation;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Edits by one person that are closer together than this are shown as one.
const PAUSE: u64 = 10 * 60 * 1000;
/// Two versions further apart than this are compared by their texts alone.
const FAR: u64 = 1000;

/// The text at a version.
fn at(v: &View, d: &Doc, version: u64) -> Result<String, Fault> {
    if version > d.version {
        return Err(Fault::not_found("such version of the document"));
    }
    if version == d.version {
        return Ok(d.text.clone());
    }
    let from = version - version % KEEP;
    let kept = v.get::<DocKept>(&(d.id.clone(), from))?;
    let kept = kept.ok_or_else(|| Fault::Broken(format!("version {from} is missing")))?;
    let edits = documents::edits(v, d, from, version)?;
    Ok(edits.iter().fold(kept.text, |text, e| documents::applied(&text, &e.puts)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Fate {
    Same,
    Added,
    Removed,
}
/// A run of text and what became of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Stretch {
    pub fate: Fate,
    pub text: String,
}
fn push(to: &mut Vec<Stretch>, fate: Fate, text: &str) {
    match to.last_mut() {
        _ if text.is_empty() => {}
        Some(last) if last.fate == fate => last.text.push_str(text),
        _ => to.push(Stretch { fate, text: text.into() }),
    }
}
/// Goes on by `n` characters that are in the text now, and keeps them or takes them out.
fn go(rest: &mut VecDeque<Stretch>, done: &mut Vec<Stretch>, mut n: usize, remove: bool) {
    while n > 0 {
        let Some(run) = rest.pop_front() else { return };
        if run.fate == Fate::Removed {
            push(done, run.fate, &run.text);
            continue;
        }
        let cut = run.text.char_indices().nth(n).map_or(run.text.len(), |(at, _)| at);
        let (now, later) = run.text.split_at(cut);
        n -= now.chars().count();
        if !later.is_empty() {
            rest.push_front(Stretch { fate: run.fate, text: later.into() });
        }
        match (run.fate, remove) {
            (fate, false) => push(done, fate, now),
            (Fate::Same, true) => push(done, Fate::Removed, now),
            // Added and taken out again: it is in neither text.
            _ => {}
        }
    }
}
/// The same runs after one more edit.
fn after(runs: Vec<Stretch>, puts: &[Put]) -> Vec<Stretch> {
    let (mut rest, mut done, mut at) = (VecDeque::from(runs), Vec::new(), 0);
    for p in puts {
        go(&mut rest, &mut done, p.at - at, false);
        go(&mut rest, &mut done, p.remove, true);
        push(&mut done, Fate::Added, &p.insert);
        at = p.at + p.remove;
    }
    for r in rest {
        push(&mut done, r.fate, &r.text);
    }
    done
}
/// The same runs as few as can be: words that were taken out and written again at the same place
/// stayed, whoever did it. Between words, so that nobody reads half of one.
fn settled(runs: Vec<Stretch>) -> Vec<Stretch> {
    fn close(done: &mut Vec<Stretch>, old: &mut String, new: &mut String) {
        let words = |s: &str| s.split_inclusive(char::is_whitespace).map(str::to_owned).collect::<Vec<_>>();
        let (a, b) = (words(&std::mem::take(old)), words(&std::mem::take(new)));
        let begin = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let end = a[begin..].iter().rev().zip(b[begin..].iter().rev()).take_while(|(x, y)| x == y).count();
        push(done, Fate::Same, &a[..begin].concat());
        push(done, Fate::Removed, &a[begin..a.len() - end].concat());
        push(done, Fate::Added, &b[begin..b.len() - end].concat());
        push(done, Fate::Same, &a[a.len() - end..].concat());
    }
    let (mut done, mut old, mut new) = (Vec::new(), String::new(), String::new());
    for r in runs {
        match r.fate {
            Fate::Removed => old.push_str(&r.text),
            Fate::Added => new.push_str(&r.text),
            Fate::Same => {
                close(&mut done, &mut old, &mut new);
                push(&mut done, Fate::Same, &r.text);
            }
        }
    }
    close(&mut done, &mut old, &mut new);
    done
}
fn compared(v: &View, d: &Doc, from: u64, to: u64) -> Result<Vec<Stretch>, Fault> {
    let old = at(v, d, from)?;
    let start = vec![Stretch { fate: Fate::Same, text: old.clone() }];
    if to.saturating_sub(from) > FAR {
        return Ok(settled(after(start, &documents::between(&old, &at(v, d, to)?))));
    }
    Ok(settled(documents::edits(v, d, from, to)?.iter().fold(start, |runs, e| after(runs, &e.puts))))
}
/// The edit that takes back everything these runs show.
fn back(runs: &[Stretch]) -> Vec<Put> {
    let (mut puts, mut at): (Vec<Put>, usize) = (Vec::new(), 0);
    let mut open = false;
    for r in runs {
        let n = r.text.chars().count();
        if r.fate == Fate::Same {
            (at, open) = (at + n, false);
            continue;
        }
        if !open {
            puts.push(Put { at, remove: 0, insert: String::new() });
            open = true;
        }
        let Some(p) = puts.last_mut() else { continue };
        if r.fate == Fate::Added {
            p.remove += n;
            at += n;
        } else {
            p.insert.push_str(&r.text);
        }
    }
    puts
}

operation!(History: HistoryIn => DocHistory, "documents.history", "History of document", "Who wrote in a document and when, latest first. Edits by one person without a long pause are one entry.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HistoryIn {
    pub document: String,
    /// Go on from here, with `next` of the answer before.
    #[serde(default)]
    pub before: Option<u64>,
}
/// Edits that one person made without a long pause.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Sitting {
    pub by: Author,
    /// When the last of them was made.
    pub at: u64,
    /// The version before them, and the one they led to.
    pub from: u64,
    pub to: u64,
    /// Characters written and taken out.
    pub added: usize,
    pub removed: usize,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DocHistory {
    pub sittings: Vec<Sitting>,
    /// There is more before this version.
    pub next: Option<u64>,
}
impl Query for History {
    fn run(v: &View, i: HistoryIn) -> Result<DocHistory, Fault> {
        let d = documents::load(v, &i.document)?;
        let to = i.before.unwrap_or(d.version).min(d.version);
        let from = to.saturating_sub(500);
        let mut sittings: Vec<Sitting> = Vec::new();
        let mut began = 0;
        for e in documents::edits(v, &d, from, to)?.iter().rev() {
            let added: usize = e.puts.iter().map(|p| p.insert.chars().count()).sum();
            let removed: usize = e.puts.iter().map(|p| p.remove).sum();
            match sittings.last_mut() {
                Some(s) if s.by == e.by && e.at + PAUSE > began => {
                    s.from = e.version - 1;
                    s.added += added;
                    s.removed += removed;
                }
                _ => sittings.push(Sitting {
                    by: e.by.clone(),
                    at: e.at,
                    from: e.version - 1,
                    to: e.version,
                    added,
                    removed,
                }),
            }
            began = e.at;
        }
        Ok(DocHistory { sittings, next: (from > 0).then_some(from) })
    }
}

operation!(Compare: CompareIn => Vec<Stretch>, "documents.compare", "Compare versions", "What was written and what was taken out between two versions of a document.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CompareIn {
    pub document: String,
    pub from: u64,
    /// The text as it is now, if left out.
    #[serde(default)]
    pub to: Option<u64>,
}
impl Query for Compare {
    fn run(v: &View, i: CompareIn) -> Result<Vec<Stretch>, Fault> {
        let d = documents::load(v, &i.document)?;
        let to = i.to.unwrap_or(d.version);
        if i.from > to || to > d.version {
            return Err(Fault::invalid("Give an earlier version and a later one."));
        }
        compared(v, &d, i.from, to)
    }
}

operation!(Restore: RestoreIn => Doc, "documents.restore", "Go back to version", "Makes the text of a document what it was at an earlier version. This is a new edit, so nothing is lost, and it can be taken back the same way.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RestoreIn {
    pub document: String,
    pub version: u64,
}
impl Command for Restore {
    fn run(tx: &mut Tx, i: RestoreIn) -> Result<Doc, Fault> {
        let mut d = documents::open(tx, &i.document)?;
        if i.version > d.version {
            return Err(Fault::not_found("such version of the document"));
        }
        let puts = back(&compared(tx, &d, i.version, d.version)?);
        documents::change(tx, &mut d, puts)?;
        Ok(d)
    }
}

/// What one member wrote in a document since a time.
pub struct Wrote {
    /// The version before that, if nobody else wrote in between or later.
    pub before: Option<u64>,
}
/// Nothing if they wrote nothing since, or the text is again as it was.
pub fn wrote(v: &View, d: &Doc, member: &str, since: u64) -> Result<Option<Wrote>, Fault> {
    let mut first = None;
    let mut others = false;
    let mut others_until_first = false;
    for n in (1..=d.version).rev().take(FAR as usize) {
        let Some(e) = v.get::<documents::DocEdit>(&(d.id.clone(), n))?.filter(|e| e.at >= since) else { break };
        if e.by.member == member {
            (first, others_until_first) = (Some(n), others);
        } else {
            others = true;
        }
    }
    let Some(first) = first else { return Ok(None) };
    if at(v, d, first - 1)? == d.text {
        return Ok(None);
    }
    Ok(Some(Wrote { before: (!others_until_first).then_some(first - 1) }))
}

/// Whether anybody but this member wrote in it. Of a text with very many edits nobody looks at all, so there it counts
/// as if somebody did.
pub fn others_wrote(v: &View, d: &Doc, member: &str) -> Result<bool, Fault> {
    if d.version > FAR {
        return Ok(true);
    }
    for n in 1..=d.version {
        if v.get::<documents::DocEdit>(&(d.id.clone(), n))?.is_some_and(|e| e.by.member != member) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn puts(len: usize, shape: &[(usize, usize, String)]) -> Vec<Put> {
        let (mut from, mut puts) = (0, Vec::new());
        for (gap, remove, insert) in shape {
            let at = from + gap + usize::from(!puts.is_empty());
            if at + remove > len {
                break;
            }
            puts.push(Put { at, remove: *remove, insert: insert.clone() });
            from = at + remove;
        }
        puts
    }
    fn only(runs: &[Stretch], not: Fate) -> String {
        runs.iter().filter(|r| r.fate != not).map(|r| r.text.as_str()).collect()
    }
    #[test]
    fn what_was_taken_out_and_written_again_stayed() {
        let run = |fate, text: &str| Stretch { fate, text: text.into() };
        let runs = vec![
            run(Fate::Same, "It takes "),
            run(Fate::Removed, "a week."),
            run(Fate::Added, "a week."),
            run(Fate::Same, " Give back "),
            run(Fate::Removed, "up to 50 euros"),
            run(Fate::Added, "up to 100 euros"),
        ];
        let shown = [
            run(Fate::Same, "It takes a week. Give back up to "),
            run(Fate::Removed, "50 "),
            run(Fate::Added, "100 "),
            run(Fate::Same, "euros"),
        ];
        assert_eq!(settled(runs), shown);
    }
    proptest! {
        /// Whatever was edited, the runs hold both texts, and taking them back gives the old one.
        #[test]
        fn what_changed_can_be_read_and_taken_back(
            old in "[abé\n]{0,20}",
            shapes in prop::collection::vec(prop::collection::vec((0usize..5, 0usize..4, "[xyü]{0,3}"), 0..4), 0..6),
        ) {
            let mut text = old.clone();
            let mut runs = vec![Stretch { fate: Fate::Same, text: old.clone() }];
            for shape in shapes {
                let edit = puts(text.chars().count(), &shape);
                text = documents::applied(&text, &edit);
                runs = after(runs, &edit);
            }
            let runs = settled(runs);
            prop_assert_eq!(&only(&runs, Fate::Removed), &text);
            prop_assert_eq!(&only(&runs, Fate::Added), &old);
            let edit = back(&runs);
            prop_assert!(rules::splice::fits(&documents::sizes(&edit), text.chars().count()));
            prop_assert_eq!(documents::applied(&text, &edit), old);
        }
    }
}
