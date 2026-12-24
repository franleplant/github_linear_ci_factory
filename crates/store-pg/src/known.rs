//! What a server already knows of one organization's state, so that it does not ask Postgres again.
//!
//! The state has a version, which every commit moves on by one. What is kept here holds from the
//! version it was learned at up to [`Known::at`]. Before anything newer is read, [`Known::catch_up`]
//! drops what other servers changed in between. So an answer from here is always the one Postgres
//! would give for the version asked about, or there is none.

use kernel::store::Pairs;
use std::collections::BTreeMap;
use std::ops::Bound;
use std::sync::Arc;

/// Shared, because everyone who reads waits for whoever is copying here.
pub type Value = Option<Arc<[u8]>>;
/// Each with the version from which it is known to hold.
type Values = BTreeMap<Vec<u8>, (u64, Value)>;
/// By prefix, and then by where the scan began and how much it asked for.
type Scans = BTreeMap<Vec<u8>, BTreeMap<(Option<Vec<u8>>, usize), (u64, Arc<Pairs>)>>;

#[derive(Default)]
struct Generation {
    values: Values,
    scans: Scans,
    bytes: usize,
}

/// What was used lately is in `new`. When that is full it becomes `old`, and what was in `old` and
/// not used since is forgotten.
#[derive(Default)]
pub struct Known {
    at: u64,
    room: usize,
    new: Generation,
    old: Generation,
}

/// What an entry costs besides its bytes, roughly.
const ENTRY: usize = 100;
/// Scans that found more than this are not kept.
const LARGEST: usize = 64 << 10;

fn size(pairs: &Pairs) -> usize {
    pairs.iter().map(|(k, v)| k.len() + v.len() + ENTRY).sum::<usize>() + ENTRY
}

impl Known {
    /// Keeps about `room` bytes at most.
    pub fn limit(&mut self, room: usize) {
        self.room = room;
    }
    /// The version up to which everything here holds.
    pub fn at(&self) -> u64 {
        self.at
    }

    /// The value at version `at`: nothing if that is not known here, and otherwise what is there.
    pub fn get(&mut self, key: &[u8], at: u64) -> Option<Value> {
        if at > self.at {
            return None;
        }
        if let Some((since, value)) = self.new.values.get(key) {
            return (*since <= at).then(|| value.clone());
        }
        let (since, value) = self.old.values.remove(key)?;
        self.keep(key.to_vec(), since, value.clone());
        (since <= at).then_some(value)
    }
    /// Remembers what Postgres said about version `at`.
    pub fn learn(&mut self, key: &[u8], value: Option<&[u8]>, at: u64) {
        // About an older version, it may have changed since.
        if at == self.at {
            self.keep(key.to_vec(), at, value.map(Arc::from));
        }
    }
    fn keep(&mut self, key: Vec<u8>, since: u64, value: Value) {
        self.make_room(key.len() + value.as_ref().map_or(0, |v| v.len()) + ENTRY);
        self.new.values.insert(key, (since, value));
    }

    pub fn scan(&mut self, prefix: &[u8], after: Option<&[u8]>, limit: usize, at: u64) -> Option<Arc<Pairs>> {
        if at > self.at {
            return None;
        }
        let asked = (after.map(<[u8]>::to_vec), limit);
        if let Some((since, pairs)) = self.new.scans.get(prefix).and_then(|s| s.get(&asked)) {
            return (*since <= at).then(|| Arc::clone(pairs));
        }
        let (since, pairs) = self.old.scans.get_mut(prefix)?.remove(&asked)?;
        self.keep_scan(prefix, asked, since, Arc::clone(&pairs));
        (since <= at).then_some(pairs)
    }
    pub fn learn_scan(&mut self, prefix: &[u8], after: Option<&[u8]>, limit: usize, pairs: Arc<Pairs>, at: u64) {
        if at == self.at && size(&pairs) <= LARGEST {
            self.keep_scan(prefix, (after.map(<[u8]>::to_vec), limit), at, pairs);
        }
    }
    fn keep_scan(&mut self, prefix: &[u8], asked: (Option<Vec<u8>>, usize), since: u64, pairs: Arc<Pairs>) {
        self.make_room(size(&pairs) + prefix.len());
        self.new.scans.entry(prefix.to_vec()).or_default().insert(asked, (since, pairs));
    }

    fn make_room(&mut self, bytes: usize) {
        if self.new.bytes + bytes > self.room / 2 {
            self.old = std::mem::take(&mut self.new);
        }
        self.new.bytes += bytes;
    }

    /// This server committed `writes`, which made version `to` of the one before it. Does nothing
    /// if that is not the version known here, because catching up then covers it.
    pub fn commit(&mut self, writes: &BTreeMap<Vec<u8>, Option<Vec<u8>>>, to: u64) {
        if self.at + 1 != to {
            return;
        }
        self.at = to;
        for (key, value) in writes {
            self.forget(key);
            self.keep(key.clone(), to, value.as_deref().map(Arc::from));
        }
    }
    /// Moves on to version `to`. `changed` has the keys of every commit since [`Known::at`], or is
    /// nothing if that is too long ago to tell.
    pub fn catch_up<'a>(&mut self, changed: Option<impl Iterator<Item = &'a [u8]>>, to: u64) {
        match changed {
            Some(keys) => keys.for_each(|k| self.forget(k)),
            None => (self.new, self.old) = Default::default(),
        }
        self.at = to;
    }
    fn forget(&mut self, key: &[u8]) {
        for g in [&mut self.new, &mut self.old] {
            g.values.remove(key);
            forget_scans(&mut g.scans, key);
        }
    }
}

/// Drops the scans whose answer may be different now that `key` has changed.
fn forget_scans(scans: &mut Scans, key: &[u8]) {
    // Every prefix of `key` sorts before it. So does much else, which is jumped over: whatever is
    // left has to begin with no more than what `key` and the entry just seen have in common.
    let mut upto = key.to_vec();
    loop {
        let range = (Bound::Unbounded, Bound::Included(upto.as_slice()));
        let Some((prefix, found)) = scans.range_mut::<[u8], _>(range).next_back() else { return };
        let common = prefix.iter().zip(key).take_while(|(a, b)| a == b).count();
        let is_prefix = common == prefix.len();
        if is_prefix {
            found.retain(|(after, limit), (_, pairs)| {
                let before = after.as_ref().is_some_and(|a| key <= a.as_slice());
                let beyond = pairs.len() == *limit && pairs.last().is_none_or(|(last, _)| key > last.as_slice());
                before || beyond
            });
            if common == 0 {
                return;
            }
        }
        upto.truncate(if is_prefix { common - 1 } else { common });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::rng::Rng;

    type State = BTreeMap<Vec<u8>, Vec<u8>>;

    fn with_room(room: usize) -> Known {
        Known { room, ..Known::default() }
    }
    fn bytes(rng: &mut Rng) -> Vec<u8> {
        (0..rng.below(4)).map(|_| [0x00, 0x61, 0xff][rng.below(3)]).collect()
    }
    fn scan(s: &State, prefix: &[u8], after: Option<&[u8]>, limit: usize) -> Pairs {
        let fits = |k: &Vec<u8>| k.starts_with(prefix) && after.is_none_or(|a| k.as_slice() > a);
        s.iter().filter(|(k, _)| fits(k)).take(limit).map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// Two servers and readers that still look at older versions, against every version there was.
    #[test]
    fn what_is_known_is_never_out_of_date() {
        // Answers from memory, about older versions, after catching up, and after forgetting all.
        let mut reached = [0; 4];
        for seed in 0..300 {
            let mut rng = Rng(seed);
            let room = [600, 4000, 1 << 20][rng.below(3)];
            let mut servers = [with_room(room), with_room(room)];
            let mut states: Vec<State> = vec![State::new()];
            let mut changes: Vec<Vec<Vec<u8>>> = vec![vec![]];
            for _ in 0..400 {
                let now = states.len() - 1;
                let who = rng.below(2);
                if rng.one_in(3) {
                    let mut writes = BTreeMap::new();
                    for _ in 0..rng.below(4) {
                        writes.insert(bytes(&mut rng), (!rng.one_in(3)).then(|| bytes(&mut rng)));
                    }
                    let mut next = states[now].clone();
                    for (k, v) in &writes {
                        match v {
                            Some(v) => next.insert(k.clone(), v.clone()),
                            None => next.remove(k),
                        };
                    }
                    states.push(next);
                    changes.push(writes.keys().cloned().collect());
                    // Its reply can be lost, or overtaken by one who has caught up already.
                    if !rng.one_in(4) {
                        servers[who].commit(&writes, now as u64 + 1);
                    }
                    continue;
                }
                let known = &mut servers[who];
                // Most look at the newest version, and some began to look a while ago.
                let at = if rng.one_in(4) { now.saturating_sub(rng.below(4)) } else { now };
                if known.at() < at as u64 {
                    let from = usize::try_from(known.at()).unwrap() + 1;
                    let keys = changes[from..=at].iter().flatten().map(Vec::as_slice);
                    let lost = rng.one_in(10);
                    known.catch_up((!lost).then_some(keys), at as u64);
                    reached[if lost { 3 } else { 2 }] += 1;
                }
                let (key, state) = (bytes(&mut rng), &states[at]);
                if rng.one_in(2) {
                    let truth = state.get(&key);
                    match known.get(&key, at as u64) {
                        Some(said) => {
                            assert_eq!(
                                said.as_deref(),
                                truth.map(Vec::as_slice),
                                "seed {seed}, {key:?} at {at} of {now}"
                            );
                            reached[usize::from(at < now)] += 1;
                        }
                        None => known.learn(&key, truth.map(Vec::as_slice), at as u64),
                    }
                } else {
                    let after = rng.one_in(3).then(|| bytes(&mut rng));
                    let limit = 1 + rng.below(3);
                    let truth = scan(state, &key, after.as_deref(), limit);
                    match known.scan(&key, after.as_deref(), limit, at as u64) {
                        Some(said) => {
                            assert_eq!(*said, truth, "seed {seed}, {key:?} after {after:?} at {at} of {now}");
                            reached[usize::from(at < now)] += 1;
                        }
                        None => known.learn_scan(&key, after.as_deref(), limit, Arc::new(truth), at as u64),
                    }
                }
            }
        }
        assert!(reached.iter().all(|n| *n > 500), "too few interesting cases: {reached:?}");
    }

    #[test]
    fn it_stays_within_its_room() {
        let mut known = with_room(100_000);
        for n in 0..10_000_u32 {
            known.learn(&n.to_be_bytes(), Some(&[7; 100]), 0);
        }
        let kept = known.new.values.len() + known.old.values.len();
        assert!((200..=490).contains(&kept), "{kept}");
        assert_eq!(known.get(&9_999_u32.to_be_bytes(), 0), Some(Some(vec![7; 100].into())));
        assert_eq!(known.get(&1_u32.to_be_bytes(), 0), None);
    }
}
