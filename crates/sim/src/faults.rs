//! A store that fails the way real ones do.

use crate::rng::Rng;
use kernel::store::{Decide, Look, MemStore, Store, StoreError};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct FaultyStore {
    inner: MemStore,
    rng: Mutex<Rng>,
    /// One in this many commits goes wrong. `0` for never.
    pub every: usize,
    /// While set, nothing goes wrong.
    pub calm: AtomicBool,
}
impl FaultyStore {
    pub fn new(seed: u64, every: usize) -> Self {
        FaultyStore { inner: MemStore::default(), rng: Mutex::new(Rng(seed)), every, calm: AtomicBool::new(false) }
    }
}
impl Store for FaultyStore {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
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
    fn realms(&self) -> Result<Vec<String>, StoreError> {
        self.inner.realms()
    }
}
