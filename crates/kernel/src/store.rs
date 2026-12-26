//! What the kernel needs from storage, small enough that a simulated one and Postgres can be held
//! to the same contract (`sim::contract`).

use crate::log::LogRecord;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// Nothing was committed.
    Unavailable(String),
    /// The connection was lost while committing, so it may or may not have happened. Repeating
    /// the request with the same key is safe and settles it.
    Unknown(String),
}

pub type Pairs = Vec<(Vec<u8>, Vec<u8>)>;

/// The state at one position of the log.
pub trait Snapshot {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError>;
    /// Those of these keys that have a value, in any order. The same as asking for each, and faster
    /// where every question is a trip to a database.
    fn get_many(&self, keys: &[Vec<u8>]) -> Result<Pairs, StoreError> {
        let mut found = Vec::new();
        for k in keys {
            found.extend(self.get(k)?.map(|v| (k.clone(), v)));
        }
        Ok(found)
    }
    /// Up to `limit` pairs whose keys start with `prefix` and sort after `after`, in key order.
    fn scan(&self, prefix: &[u8], after: Option<&[u8]>, limit: usize) -> Result<Pairs, StoreError>;
    /// Up to `limit` of all pairs after `after`, in key order, for whoever goes through everything
    /// once. A store that remembers what was read does not remember this.
    fn pass(&self, after: Option<&[u8]>, limit: usize) -> Result<Pairs, StoreError> {
        self.scan(b"", after, limit)
    }
    /// Up to `limit` log records after position `after`, in order.
    fn log(&self, after: u64, limit: usize) -> Result<Vec<LogRecord>, StoreError>;
    /// Up to `limit` log records of what one member did, before position `before`, newest first. A
    /// store that keeps the log in order only can go through all of it, as this does.
    fn log_by(&self, member: &str, before: u64, limit: usize) -> Result<Vec<LogRecord>, StoreError> {
        let before = usize::try_from(before.saturating_sub(1)).unwrap_or(usize::MAX);
        let all = self.log(0, before)?;
        Ok(all.into_iter().rev().filter(|r| r.actor.member == member).take(limit).collect())
    }
    /// How many commits led to this state.
    fn version(&self) -> u64;
    /// Every key that was written or removed after version `since`, up to this one. Nothing if
    /// that is too long ago to tell.
    fn written(&self, since: u64) -> Result<Option<Vec<Vec<u8>>>, StoreError>;
}

/// For how many commits a store has to be able to say what they wrote.
pub const REMEMBERED: u64 = 1000;

/// Changes to apply together with the log records that explain them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commit {
    pub records: Vec<LogRecord>,
    /// `None` removes the key.
    pub writes: BTreeMap<Vec<u8>, Option<Vec<u8>>>,
}

pub type Decide<'a> = dyn FnMut(&dyn Snapshot) -> Result<Option<Commit>, StoreError> + 'a;
/// Whether to go on.
pub type Whether<'a> = dyn FnMut(&dyn Snapshot) -> Result<bool, StoreError> + 'a;
pub type Look<'a> = dyn FnMut(&dyn Snapshot) -> Result<(), StoreError> + 'a;

/// Is given the realm something was committed to, or nothing if it may have been any.
pub type Heard = Arc<dyn Fn(Option<&str>) + Send + Sync>;

pub trait Store: Send + Sync {
    /// Runs `decide` with no other `transact` on the same realm in between, and commits what it
    /// returns all together or not at all. Returning `Ok` means the commit is durable.
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError>;
    /// Runs `look` against one unchanging state.
    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError>;
    /// Removes the state and the log of a realm for good, if `whether` says so with nothing committed
    /// in between. True if it did. The versions go on from where they were, so that nobody takes
    /// what they know of it for what there is.
    fn erase(&self, realm: &str, whether: &mut Whether) -> Result<bool, StoreError>;
    /// Every realm that has a log, in order, so that work goes on after a restart without anyone
    /// asking.
    fn realms(&self) -> Result<Vec<String>, StoreError>;
    /// From now on, calls `heard` soon after every commit, whichever server made it, so that nobody
    /// has to keep asking. It can come more than once, or without a commit, or rarely not at all: it
    /// only says that it is worth looking, and whoever waits for it also looks now and then anyway.
    /// `heard` runs between other work, so it has to be quick and must not use the store.
    fn listen(&self, heard: Heard);
}

/// All that a [`MemStore`] has of one organization at one moment.
#[derive(Clone, Default)]
pub struct Realm {
    pairs: BTreeMap<Vec<u8>, Vec<u8>>,
    log: Vec<LogRecord>,
    version: u64,
    /// What the last commits wrote, oldest first.
    written: VecDeque<Vec<Vec<u8>>>,
}

impl Realm {
    /// How long its log is.
    pub fn log_end(&self) -> u64 {
        self.log.last().map_or(0, |r| r.seq)
    }
}

/// A store in memory, for tests and simulation.
#[derive(Default)]
pub struct MemStore {
    realms: Mutex<BTreeMap<String, Arc<Realm>>>,
    listeners: Mutex<Vec<Heard>>,
}

impl MemStore {
    /// As it is now, for a test that tries several things from the same moment.
    pub fn moment(&self, realm: &str) -> Arc<Realm> {
        self.lock().get(realm).cloned().unwrap_or_default()
    }
    pub fn go_back(&self, realm: &str, to: Arc<Realm>) {
        self.lock().insert(realm.to_owned(), to);
    }
    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Arc<Realm>>> {
        self.realms.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Snapshot for Realm {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.pairs.get(key).cloned())
    }
    fn scan(&self, prefix: &[u8], after: Option<&[u8]>, limit: usize) -> Result<Pairs, StoreError> {
        Ok(self
            .pairs
            .range(after.filter(|a| *a > prefix).unwrap_or(prefix).to_vec()..)
            .filter(|(k, _)| after.is_none_or(|a| k.as_slice() > a))
            .take_while(|(k, _)| k.starts_with(prefix))
            .take(limit)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect())
    }
    fn log(&self, after: u64, limit: usize) -> Result<Vec<LogRecord>, StoreError> {
        let from = self.log.partition_point(|r| r.seq <= after);
        Ok(self.log[from..].iter().take(limit).cloned().collect())
    }
    fn version(&self) -> u64 {
        self.version
    }
    fn written(&self, since: u64) -> Result<Option<Vec<Vec<u8>>>, StoreError> {
        let missed = usize::try_from(self.version.saturating_sub(since)).unwrap_or(usize::MAX);
        let from = self.written.len().checked_sub(missed);
        Ok(from.map(|n| self.written.range(n..).flatten().cloned().collect()))
    }
}

impl Store for MemStore {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
        let mut realms = self.lock();
        let state = realms.entry(realm.to_owned()).or_default();
        if let Some(commit) = decide(&**state)? {
            let state = Arc::make_mut(state);
            state.version += 1;
            state.written.push_back(commit.writes.keys().cloned().collect());
            if state.written.len() as u64 > REMEMBERED {
                state.written.pop_front();
            }
            for (k, v) in commit.writes {
                match v {
                    Some(v) => state.pairs.insert(k, v),
                    None => state.pairs.remove(&k),
                };
            }
            state.log.extend(commit.records);
            drop(realms);
            for heard in self.listeners.lock().unwrap_or_else(PoisonError::into_inner).iter() {
                heard(Some(realm));
            }
        }
        Ok(())
    }
    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError> {
        match self.lock().get(realm) {
            Some(state) => look(&**state),
            None => look(&Realm::default()),
        }
    }
    fn erase(&self, realm: &str, whether: &mut Whether) -> Result<bool, StoreError> {
        let mut realms = self.lock();
        let Some(state) = realms.get_mut(realm) else { return Ok(false) };
        if !whether(&**state)? {
            return Ok(false);
        }
        *state = Arc::new(Realm { version: state.version + 1, ..Realm::default() });
        Ok(true)
    }
    fn realms(&self) -> Result<Vec<String>, StoreError> {
        Ok(self.lock().iter().filter(|(_, r)| !r.log.is_empty()).map(|(id, _)| id.clone()).collect())
    }
    fn listen(&self, heard: Heard) {
        self.listeners.lock().unwrap_or_else(PoisonError::into_inner).push(heard);
    }
}
