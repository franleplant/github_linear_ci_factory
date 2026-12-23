//! History: what came before what, where two lines of work parted, and which commits touched a
//! path. Newest first by the date a commit gives. Dates can be wrong, so they only decide the
//! order things are looked at and shown in, never whether something is an ancestor.

use crate::{Commit, Entry, Mode, Oid, Result, Source};
use std::collections::{BTreeMap, BTreeSet};

/// Commits still to look at, newest first.
#[derive(Default)]
struct Queue<T>(BTreeMap<(i64, Oid), T>);
impl<T> Queue<T> {
    fn pop(&mut self) -> Option<(Oid, T)> {
        self.0.pop_last().map(|((_, id), t)| (id, t))
    }
    /// The entry for a commit, made if it is not waiting yet.
    fn entry(&mut self, id: Oid, at: i64, new: impl FnOnce() -> T) -> &mut T {
        self.0.entry((at, id)).or_insert_with(new)
    }
}

/// The history of `tips` without that of `hidden`: up to `limit` commits after skipping `skip`.
pub fn log(s: &impl Source, tips: &[Oid], hidden: &[Oid], skip: usize, limit: usize) -> Result<Vec<(Oid, Commit)>> {
    let mut queue: Queue<()> = Queue::default();
    let mut hide: BTreeSet<Oid> = BTreeSet::new();
    let mut seen = BTreeSet::new();
    if !hidden.is_empty() {
        hide = without(s, hidden, tips)?;
    }
    for t in tips {
        if !hide.contains(t) && seen.insert(*t) {
            queue.entry(*t, s.commit(*t)?.committer.at, || ());
        }
    }
    let mut out = Vec::new();
    let mut passed = 0;
    while let Some((id, ())) = queue.pop() {
        let c = s.commit(id)?;
        for p in &c.parents {
            if !hide.contains(p) && seen.insert(*p) {
                queue.entry(*p, s.commit(*p)?.committer.at, || ());
            }
        }
        if passed == skip {
            out.push((id, c));
            if out.len() == limit {
                break;
            }
        } else {
            passed += 1;
        }
    }
    Ok(out)
}

const OURS: u8 = 1;
const THEIRS: u8 = 2;
/// Reached from something already known to be common, so nothing new comes of it.
const OLD: u8 = 4;

struct Painted {
    paint: BTreeMap<Oid, u8>,
    /// Common ancestors that no other common ancestor was seen to have in its history.
    best: Vec<Oid>,
}
/// How many more commits to look at once it seems that nothing new can come. A commit with a date
/// before that of its own parent can hide what lies behind it, and this is how many of those in a
/// row are seen through. Git looks at 5.
const FURTHER: usize = 256;

/// Goes back from both sides until nothing is left that only one of them reaches.
fn paint(s: &impl Source, ours: &[Oid], theirs: &[Oid]) -> Result<Painted> {
    let mut paint: BTreeMap<Oid, u8> = BTreeMap::new();
    let mut queue: Queue<()> = Queue::default();
    for (side, ids) in [(OURS, ours), (THEIRS, theirs)] {
        for id in ids {
            *paint.entry(*id).or_default() |= side;
            queue.entry(*id, s.commit(*id)?.committer.at, || ());
        }
    }
    let mut best = Vec::new();
    // Where dates are wrong, common history can come up late, so this goes on until everything
    // left is also older than what looked like it was only ours, and then a little further.
    let mut oldest = i64::MAX;
    let mut further = 0;
    while let Some(((newest, _), ())) = queue.0.last_key_value() {
        if *newest < oldest && queue.0.keys().all(|(_, id)| paint[id] & OLD != 0) {
            further += 1;
            if further > FURTHER {
                break;
            }
        } else {
            further = 0;
        }
        let Some((id, ())) = queue.pop() else { break };
        let c = s.commit(id)?;
        let mut p = paint[&id];
        if p == OURS {
            oldest = oldest.min(c.committer.at);
        }
        if p == OURS | THEIRS {
            best.push(id);
            p |= OLD;
        }
        for parent in c.parents {
            let had = paint.entry(parent).or_default();
            if *had | p != *had {
                *had |= p;
                queue.entry(parent, s.commit(parent)?.committer.at, || ());
            }
        }
    }
    best.retain(|id| paint[id] & OLD == 0);
    best.sort();
    best.dedup();
    Ok(Painted { paint, best })
}

/// The part of `hidden`'s history that `tips` could run into. With more wrong dates in a row
/// than [`FURTHER`] it can be too small, and a commit is then taken for new that is not. It is
/// never too large.
fn without(s: &impl Source, hidden: &[Oid], tips: &[Oid]) -> Result<BTreeSet<Oid>> {
    let painted = paint(s, tips, hidden)?;
    Ok(painted.paint.into_iter().filter(|(_, p)| p & THEIRS != 0).map(|(id, _)| id).collect())
}

/// Whether `old` is `new` or somewhere in its history. The usual question about a push.
pub fn is_ancestor(s: &impl Source, old: Oid, new: Oid) -> Result<bool> {
    let mut queue: Queue<()> = Queue::default();
    let mut seen = BTreeSet::from([new]);
    queue.entry(new, 0, || ());
    while let Some((id, ())) = queue.pop() {
        if id == old {
            return Ok(true);
        }
        for p in s.commit(id)?.parents {
            if p == old {
                return Ok(true);
            }
            if seen.insert(p) {
                queue.entry(p, s.commit(p)?.committer.at, || ());
            }
        }
    }
    Ok(false)
}

/// The best common ancestors: those that are not in the history of another one. Usually one.
pub fn merge_bases(s: &impl Source, a: Oid, b: Oid) -> Result<Vec<Oid>> {
    if a == b {
        return Ok(vec![a]);
    }
    let found = paint(s, &[a], &[b])?.best;
    // Wrong dates can leave one that is further back.
    let mut best = Vec::new();
    for id in &found {
        let mut behind = false;
        for other in found.iter().filter(|o| *o != id) {
            behind = behind || is_ancestor(s, *id, *other)?;
        }
        if !behind {
            best.push(*id);
        }
    }
    Ok(best)
}

/// What is at a path. The empty path is the folder itself.
pub fn at_path(s: &impl Source, tree: Oid, path: &str) -> Result<Option<Entry>> {
    let mut at = Entry { mode: Mode::Folder, name: Vec::new(), id: tree };
    for part in path.split('/').filter(|p| !p.is_empty()) {
        if at.mode != Mode::Folder {
            return Ok(None);
        }
        match s.tree(at.id)?.into_iter().find(|e| e.name == part.as_bytes()) {
            Some(e) => at = e,
            None => return Ok(None),
        }
    }
    Ok(Some(at))
}

/// Commits that changed a path, and whether the search gave up before the beginning of history
/// because it had looked at `most` commits.
pub struct Touched {
    pub commits: Vec<(Oid, Commit)>,
    pub gave_up: bool,
}

/// The commits in the history of `tip` that explain what a path is now. Where a merge took one
/// side as it was, only that side is followed, as `git log` does.
pub fn touching(s: &impl Source, tip: Oid, path: &str, skip: usize, limit: usize, most: usize) -> Result<Touched> {
    let what = |c: &Commit| -> Result<Option<(Mode, Oid)>> { Ok(at_path(s, c.tree, path)?.map(|e| (e.mode, e.id))) };
    let mut queue: Queue<()> = Queue::default();
    queue.entry(tip, 0, || ());
    let mut seen = BTreeSet::from([tip]);
    let (mut commits, mut passed, mut looked) = (Vec::new(), 0, 0);
    while let Some((id, ())) = queue.pop() {
        if looked == most {
            return Ok(Touched { commits, gave_up: true });
        }
        looked += 1;
        let c = s.commit(id)?;
        let here = what(&c)?;
        let mut same = None;
        for p in &c.parents {
            if what(&s.commit(*p)?)? == here {
                same = Some(*p);
                break;
            }
        }
        let next = same.map_or_else(|| c.parents.clone(), |p| vec![p]);
        for p in next {
            if seen.insert(p) {
                queue.entry(p, s.commit(p)?.committer.at, || ());
            }
        }
        if same.is_none() && (here.is_some() || !c.parents.is_empty()) {
            if passed < skip {
                passed += 1;
            } else {
                commits.push((id, c));
                if commits.len() == limit {
                    break;
                }
            }
        }
    }
    Ok(Touched { commits, gave_up: false })
}

type Names = BTreeMap<Vec<u8>, (Mode, Oid)>;
/// The commit that last changed each thing in a folder. One is left out if it is further back
/// than `most` commits.
pub fn last_changes(s: &impl Source, tip: Oid, folder: &str, most: usize) -> Result<BTreeMap<Vec<u8>, Oid>> {
    let names = |c: &Commit| -> Result<Names> {
        Ok(match at_path(s, c.tree, folder)?.filter(|e| e.mode == Mode::Folder) {
            Some(e) => s.tree(e.id)?.into_iter().map(|e| (e.name, (e.mode, e.id))).collect(),
            None => Names::new(),
        })
    };
    let mut queue: Queue<Names> = Queue::default();
    let mut found = BTreeMap::new();
    let first = names(&s.commit(tip)?)?;
    queue.entry(tip, 0, || first);
    let mut looked = 0;
    while let Some((id, mut open)) = queue.pop() {
        open.retain(|n, _| !found.contains_key(n));
        if open.is_empty() {
            continue;
        }
        if looked == most {
            break;
        }
        looked += 1;
        for p in s.commit(id)?.parents {
            let c = s.commit(p)?;
            let there = names(&c)?;
            let (same, other): (Names, Names) = open.into_iter().partition(|(n, what)| there.get(n) == Some(what));
            open = other;
            if !same.is_empty() {
                queue.entry(p, c.committer.at, Names::new).extend(same);
            }
        }
        found.extend(open.into_keys().map(|n| (n, id)));
    }
    Ok(found)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::{Kind, Object, Person};

    type Repo = BTreeMap<Oid, Object>;
    fn commit(r: &mut Repo, at: i64, parents: &[Oid]) -> Oid {
        let who = Person { name: "A".into(), email: "a@x".into(), at, zone: 0 };
        let tree = Object::new(Kind::Tree, vec![]).id();
        let c = Commit {
            tree,
            parents: parents.to_vec(),
            author: who.clone(),
            committer: who,
            signature: None,
            message: "m".into(),
        };
        let o = Object::from_commit(&c);
        let id = o.id();
        r.insert(id, o);
        id
    }

    /// The far side reaches `early` only through commits that claim to be older than it is.
    #[test]
    fn commits_with_wrong_dates_do_not_hide_what_is_behind_them() {
        let mut r = Repo::new();
        let early = commit(&mut r, 50, &[]);
        let wrong = commit(&mut r, 1, &[early]);
        let wrong = commit(&mut r, 2, &[wrong]);
        let theirs = commit(&mut r, 60, &[wrong]);
        let ours = commit(&mut r, 70, &[early, wrong]);
        let new: Vec<Oid> = log(&r, &[ours], &[theirs], 0, 10).unwrap().into_iter().map(|(id, _)| id).collect();
        assert_eq!(new, [ours]);
        assert_eq!(merge_bases(&r, ours, theirs).unwrap(), [wrong]);
    }
}
