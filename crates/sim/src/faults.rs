//! A store that fails the way real ones do.

use crate::rng::Rng;
use kernel::store::{Decide, Heard, Look, MemStore, Store, StoreError, Whether};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Something another server does, and in how many commits from now.
type Meanwhile = (usize, Box<dyn FnOnce() + Send>);

pub struct FaultyStore {
    meanwhile: Mutex<Option<Meanwhile>>,
    inner: MemStore,
    rng: Mutex<Rng>,
    /// One in this many commits goes wrong. `0` for never.
    pub every: usize,
    /// While set, nothing goes wrong.
    pub calm: AtomicBool,
    /// How many commits it still does before it is gone.
    left: Mutex<Option<usize>>,
}
impl FaultyStore {
    pub fn new(seed: u64, every: usize) -> Self {
        FaultyStore {
            meanwhile: Mutex::default(),
            inner: MemStore::default(),
            rng: Mutex::new(Rng(seed)),
            every,
            calm: AtomicBool::new(false),
            left: Mutex::default(),
        }
    }
    pub fn inner(&self) -> &MemStore {
        &self.inner
    }
    /// After `commits` more, it does nothing any more, as for a server that died there. `None` for never.
    pub fn goes_after(&self, commits: Option<usize>) {
        *self.left.lock().unwrap() = commits;
    }
    /// Does `what` just before the commit that comes after `commits` others, so that it falls
    /// between the parts of something that takes several.
    pub fn meanwhile(&self, commits: usize, what: impl FnOnce() + Send + 'static) {
        *self.meanwhile.lock().unwrap() = Some((commits, Box::new(what)));
    }
    pub fn no_more(&self) {
        *self.meanwhile.lock().unwrap() = None;
    }
}
impl Store for FaultyStore {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
        let now = {
            let mut next = self.meanwhile.lock().unwrap();
            match next.take() {
                Some((0, what)) => Some(what),
                Some((n, what)) => {
                    *next = Some((n - 1, what));
                    None
                }
                None => None,
            }
        };
        if let Some(what) = now {
            what();
        }
        if let Some(left) = &mut *self.left.lock().unwrap() {
            let Some(less) = left.checked_sub(1) else { return Err(StoreError::Unavailable("simulated".into())) };
            *left = less;
        }
        let what = {
            let mut rng = self.rng.lock().unwrap();
            if self.every > 0 && !self.calm.load(Ordering::Relaxed) && rng.one_in(self.every) {
                rng.below(4)
            } else {
                9
            }
        };
        match what {
            // Not reachable.
            0 => Err(StoreError::Unavailable("simulated".into())),
            // Lost while committing, and it did not happen.
            1 => {
                self.inner.transact(realm, &mut |s| decide(s).map(|_| None))?;
                Err(StoreError::Unknown("simulated, not committed".into()))
            }
            // Lost while committing, and it did happen.
            2 | 3 => {
                self.inner.transact(realm, decide)?;
                Err(StoreError::Unknown("simulated, committed".into()))
            }
            _ => self.inner.transact(realm, decide),
        }
    }
    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError> {
        self.inner.read(realm, look)
    }
    fn erase(&self, realm: &str, whether: &mut Whether) -> Result<bool, StoreError> {
        let what = {
            let mut rng = self.rng.lock().unwrap();
            let fails = self.every > 0 && !self.calm.load(Ordering::Relaxed) && rng.one_in(self.every);
            if fails { rng.below(2) } else { 9 }
        };
        match what {
            0 => Err(StoreError::Unavailable("simulated".into())),
            1 => {
                self.inner.erase(realm, whether)?;
                Err(StoreError::Unknown("simulated, committed".into()))
            }
            _ => self.inner.erase(realm, whether),
        }
    }
    fn realms(&self) -> Result<Vec<String>, StoreError> {
        self.inner.realms()
    }
    fn listen(&self, heard: Heard) {
        self.inner.listen(heard);
    }
}
