//! Which answers to keep an eye on have to be worked out again after a commit.
//!
//! Everything an answer depends on was read from the state, because operations have no other way
//! to learn anything. So as long as nobody writes to a key that was read, or into a stretch that
//! was scanned, the same question has the same answer. This holds for access too, which is looked
//! up in the same state. Two things are not covered: what depends on the time alone, and what a
//! service such as the file store says.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// Where an answer came from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Footprint {
    pub(crate) keys: BTreeSet<Vec<u8>>,
    pub(crate) scans: Vec<Stretch>,
    /// It depends on where the log ends, so on every commit.
    pub(crate) log: bool,
}
/// All keys that begin with `prefix`, come after `after`, and are not beyond `last`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stretch {
    pub prefix: Vec<u8>,
    pub after: Option<Vec<u8>>,
    /// Nothing if it goes on to the end of the prefix.
    pub last: Option<Vec<u8>>,
}
impl Stretch {
    fn has(&self, key: &[u8]) -> bool {
        key.starts_with(&self.prefix)
            && self.after.as_ref().is_none_or(|a| key > a.as_slice())
            && self.last.as_ref().is_none_or(|l| key <= l.as_slice())
    }
}
impl Footprint {
    /// Whether the answer may be another one after these keys were written.
    pub fn is_touched(&self, written: &[Vec<u8>]) -> bool {
        self.log && !written.is_empty()
            || written.iter().any(|k| self.keys.contains(k) || self.scans.iter().any(|s| s.has(k)))
    }
}

/// What is read on this thread, while somebody wants to know.
struct Watching {
    realm: String,
    /// The oldest version that was read.
    at: Option<u64>,
    from: Footprint,
    /// More happened than can be told.
    lost: bool,
}
thread_local! {
    static WATCHING: RefCell<Option<Watching>> = const { RefCell::new(None) };
}
pub(crate) fn is_watching() -> bool {
    WATCHING.with_borrow(Option::is_some)
}
pub(crate) fn note(realm: &str, version: u64, read: &Footprint) {
    WATCHING.with_borrow_mut(|w| {
        let Some(w) = w else { return };
        w.lost |= w.realm != realm;
        w.at = Some(w.at.map_or(version, |at| at.min(version)));
        w.from.keys.extend(read.keys.iter().cloned());
        w.from.scans.extend(read.scans.iter().cloned());
        w.from.log |= read.log;
    });
}
pub(crate) fn lose() {
    WATCHING.with_borrow_mut(|w| w.iter_mut().for_each(|w| w.lost = true));
}
pub(crate) fn during<T>(realm: &str, f: impl FnOnce() -> T) -> (T, Option<(u64, Footprint)>) {
    let new = Watching { realm: realm.to_owned(), at: None, from: Footprint::default(), lost: false };
    WATCHING.set(Some(new));
    let done = f();
    let seen = WATCHING.take().filter(|w| !w.lost);
    (done, seen.and_then(|w| Some((w.at?, w.from))))
}

/// What the latest commits wrote, for an answer that was still being worked out when they came.
#[derive(Default)]
pub struct Lately {
    /// Each with the version before and after it, in order and without a gap.
    all: VecDeque<(u64, u64, Vec<Vec<u8>>)>,
    keys: usize,
}
impl Lately {
    /// How many keys it remembers at most. That is a minute of heavy use.
    const MOST: usize = 100_000;

    /// `written` is what the commits after version `from` up to `to` wrote, if it is known.
    pub fn add(&mut self, from: u64, to: u64, written: Option<Vec<Vec<u8>>>) {
        let written = written.filter(|_| from <= to);
        if written.is_none() || self.all.back().is_some_and(|(_, last, _)| *last != from) {
            (self.all, self.keys) = Default::default();
        }
        let Some(written) = written.filter(|_| from < to) else { return };
        self.keys += written.len();
        self.all.push_back((from, to, written));
        while self.keys > Self::MOST {
            let Some((.., first)) = self.all.pop_front() else { return };
            self.keys -= first.len();
        }
    }
    /// Whether an answer from version `at` may be another one at version `now`.
    pub fn touches(&self, answer: &Footprint, at: u64, now: u64) -> bool {
        if at >= now {
            return false;
        }
        let known = self.all.front().is_some_and(|(from, ..)| *from <= at)
            && self.all.back().is_some_and(|(_, to, _)| *to >= now);
        !known || self.all.iter().any(|(_, to, written)| *to > at && answer.is_touched(written))
    }
}

/// Many footprints, arranged so that a commit costs about the same however many there are.
#[derive(Default)]
pub struct Watched {
    all: BTreeMap<u64, Kept>,
    keys: BTreeMap<Arc<[u8]>, BTreeSet<u64>>,
    /// By prefix.
    scans: BTreeMap<Arc<[u8]>, BTreeSet<u64>>,
    log: BTreeSet<u64>,
}
struct Kept {
    keys: Vec<Arc<[u8]>>,
    prefixes: Vec<Arc<[u8]>>,
    scans: Vec<Stretch>,
}
/// The key as it is kept already, because many answers depend on the same ones.
fn enter(into: &mut BTreeMap<Arc<[u8]>, BTreeSet<u64>>, key: &[u8], id: u64) -> Arc<[u8]> {
    if let Some((same, _)) = into.get_key_value(key) {
        let same = Arc::clone(same);
        into.entry(Arc::clone(&same)).or_default().insert(id);
        return same;
    }
    let key: Arc<[u8]> = key.into();
    into.insert(Arc::clone(&key), BTreeSet::from([id]));
    key
}
fn leave(from: &mut BTreeMap<Arc<[u8]>, BTreeSet<u64>>, key: &[u8], id: u64) {
    if let Some(ids) = from.get_mut(key) {
        ids.remove(&id);
        if ids.is_empty() {
            from.remove(key);
        }
    }
}
impl Watched {
    /// Keeps the footprint of answer `id`, instead of the one it had.
    pub fn put(&mut self, id: u64, f: Footprint) {
        self.remove(id);
        let keys = f.keys.iter().map(|k| enter(&mut self.keys, k, id)).collect();
        let prefixes = f.scans.iter().map(|s| enter(&mut self.scans, &s.prefix, id)).collect();
        if f.log {
            self.log.insert(id);
        }
        self.all.insert(id, Kept { keys, prefixes, scans: f.scans });
    }
    pub fn remove(&mut self, id: u64) {
        let Some(kept) = self.all.remove(&id) else { return };
        kept.keys.iter().for_each(|k| leave(&mut self.keys, k, id));
        kept.prefixes.iter().for_each(|p| leave(&mut self.scans, p, id));
        self.log.remove(&id);
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    pub fn all(&self) -> impl Iterator<Item = u64> {
        self.all.keys().copied()
    }
    /// Those whose answer may be another one after these keys were written.
    pub fn touched(&self, written: &[Vec<u8>]) -> BTreeSet<u64> {
        let mut found = if written.is_empty() { BTreeSet::new() } else { self.log.clone() };
        for key in written {
            found.extend(self.keys.get(key.as_slice()).into_iter().flatten());
            for n in 0..=key.len() {
                let Some(ids) = self.scans.get(&key[..n]) else { continue };
                let has = |id: &&u64| self.all.get(id).is_some_and(|k| k.scans.iter().any(|s| s.has(key)));
                found.extend(ids.iter().filter(has));
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::key::encode;
    use proptest::prelude::*;

    fn bytes() -> impl Strategy<Value = Vec<u8>> {
        prop::collection::vec(prop::sample::select(vec![0, 1, 255]), 0..4)
    }
    fn footprint() -> impl Strategy<Value = Footprint> {
        let stretch = (bytes(), prop::option::of(bytes()), prop::option::of(bytes()));
        let stretch = stretch.prop_map(|(prefix, after, last)| Stretch { prefix, after, last });
        (prop::collection::btree_set(bytes(), 0..4), prop::collection::vec(stretch, 0..4), prop::bool::weighted(0.1))
            .prop_map(|(keys, scans, log)| Footprint { keys, scans, log })
    }
    proptest! {
        #[test]
        fn many_together_say_what_each_alone_would(
            steps in prop::collection::vec((0..6_u64, prop::option::weighted(0.8, footprint())), 0..20),
            written in prop::collection::vec(bytes(), 0..4),
        ) {
            let (mut many, mut each) = (Watched::default(), BTreeMap::new());
            for (id, f) in steps {
                match f {
                    Some(f) => { many.put(id, f.clone()); each.insert(id, f); }
                    None => { many.remove(id); each.remove(&id); }
                }
            }
            let alone: BTreeSet<u64> = each.iter().filter(|(_, f)| f.is_touched(&written)).map(|(id, _)| *id).collect();
            prop_assert_eq!(many.touched(&written), alone);
            // Nothing is left behind.
            each.keys().for_each(|id| many.remove(*id));
            prop_assert!(many.all.is_empty() && many.keys.is_empty() && many.scans.is_empty() && many.log.is_empty());
        }
    }
    proptest! {
        /// Commits are noted a few at a time, and sometimes nobody knows what they wrote.
        #[test]
        fn an_answer_that_came_late_is_kept_only_if_nothing_it_read_was_written_since(
            commits in prop::collection::vec(prop::collection::vec(bytes(), 0..3), 1..12),
            steps in prop::collection::vec((1..4_usize, prop::bool::weighted(0.9)), 1..12),
            f in footprint(),
            at in 0..12_usize,
        ) {
            let (mut lately, mut now, mut exact) = (Lately::default(), 0, true);
            for (n, known) in steps {
                let to = (now + n).min(commits.len());
                lately.add(now as u64, to as u64, known.then(|| commits[now..to].concat()));
                exact &= known;
                now = to;
            }
            let at = at.min(now);
            let said = lately.touches(&f, at as u64, now as u64);
            prop_assert!(said || !f.is_touched(&commits[at..now].concat()));
            // It is not careful without need: from the start on it knows everything.
            prop_assert!(!exact || at > 0 || said == f.is_touched(&commits[..now].concat()));
        }
    }
    #[test]
    fn a_stretch_ends_where_the_scan_ended() {
        let (a, b, c) = (encode(&("x", 1_u64)), encode(&("x", 2_u64)), encode(&("x", 3_u64)));
        let s = Stretch { prefix: encode("x"), after: Some(a.clone()), last: Some(b.clone()) };
        assert_eq!([&a, &b, &c].map(|k| s.has(k)), [false, true, false]);
    }
}
