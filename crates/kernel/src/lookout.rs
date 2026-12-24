//! Whether looking for work again could find any.
//!
//! About a hundred parts of the server look for work of their own after every commit, and most find
//! none. Each says what it read ([`Engine::watching`]), and what the latest commits wrote is asked
//! for once for all of them, so a commit costs one question and not hundreds (QUAL-1).

use crate::engine::Engine;
use crate::store::Heard;
use crate::watch::{self, Footprint, Lately};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// What looking for work read, and the oldest version that it read.
pub struct Looked {
    pub(crate) at: u64,
    pub(crate) from: Footprint,
}

/// How often something was heard about any organization, and about each.
type News = Mutex<(u64, BTreeMap<String, u64>)>;

#[derive(Default)]
pub(crate) struct Lookout {
    listens: OnceLock<()>,
    news: Arc<News>,
    written: Mutex<BTreeMap<String, Arc<Mutex<Written>>>>,
}
/// What was written to one organization lately.
#[derive(Default)]
struct Written {
    /// The news and the version up to which it is known.
    heard: (u64, u64),
    at: Option<u64>,
    lately: Lately,
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    /// Calls `heard` when it is worth looking at an organization again. See [`crate::Store::listen`].
    pub fn listen(&self, heard: Heard) {
        // The lookout hears first, so whoever is told and asks it gets the newest.
        self.lookout.listens.get_or_init(|| {
            let news = Arc::clone(&self.lookout.news);
            self.store.listen(Arc::new(move |realm| {
                let mut news = lock(&news);
                match realm {
                    Some(realm) => *news.1.entry(realm.to_owned()).or_default() += 1,
                    None => news.0 += 1,
                }
            }));
        });
        self.store.listen(heard);
    }

    /// Does something that looks for work, and says what it read of this organization. As long as
    /// [`Engine::is_same`], looking again finds the same, except for what depends on the time or on
    /// something outside the store. Says nothing if `f` changed something, failed to read, or
    /// looked at something else too.
    pub fn watching<T>(&self, realm: &str, f: impl FnOnce() -> T) -> (T, Option<Looked>) {
        let (done, seen) = watch::during(realm, f);
        (done, seen.map(|(at, from)| Looked { at, from }))
    }

    /// Whether nothing of what was read has been written since, as far as this server has heard. No
    /// if that cannot be told. Only for those who [`Engine::listen`].
    pub fn is_same(&self, realm: &str, looked: &Looked) -> bool {
        let written = Arc::clone(lock(&self.lookout.written).entry(realm.to_owned()).or_default());
        let mut w = lock(&written);
        let heard = {
            let news = lock(&self.lookout.news);
            (news.0, news.1.get(realm).copied().unwrap_or_default())
        };
        if w.heard != heard || w.at.is_none_or(|known| known < looked.at) {
            let since = w.at.unwrap_or(looked.at);
            let Ok(new) = self.written(realm, since) else { return false };
            w.lately.add(since, new.version, new.keys);
            (w.at, w.heard) = (Some(new.version), heard);
        }
        w.at.is_some_and(|known| known >= looked.at && !w.lately.touches(&looked.from, looked.at, known))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{Actor, Place, Scope};
    use crate::op::Registry;
    use crate::store::MemStore;
    use crate::tx::View;
    use proptest::prelude::*;
    use rules::access::Visibility;
    use serde_json::Value;
    use std::collections::BTreeSet;

    fn put(e: &Engine, id: u8, name: u8) {
        e.system("r", "put", 1, move |tx| {
            let place =
                Place { scope: Scope(format!("team:{id}")), name: name.to_string(), visibility: Visibility::Public };
            tx.put(&place)?;
            Ok(Value::Null)
        })
        .unwrap();
    }
    fn look(e: &Engine, id: u8) -> Option<String> {
        let f = |v: &View| Ok(v.state.get::<Place>(&format!("team:{id}"))?.map(|p| p.name));
        e.look("r", Actor::nobody("system"), 1, f).unwrap().0
    }
    fn engine() -> Engine {
        let e = Engine::new(Registry::default(), Arc::new(MemStore::default()));
        e.listen(Arc::new(|_| ()));
        e
    }

    struct Look {
        of: [u8; 2],
        seen: [Option<String>; 2],
        looked: Looked,
        written: bool,
        /// Commits are asked for several at a time, so one of these may also be from before it.
        doubt: bool,
    }
    proptest! {
        /// Several look at one or two things each, at different times, and ask whether it is the
        /// same, in any order between the commits.
        #[test]
        fn what_is_the_same_was_not_written(
            steps in prop::collection::vec((0..3_u8, 0..4_u8, 0..4_u8), 1..40),
        ) {
            let e = engine();
            let (mut looks, mut unasked) = (Vec::<Look>::new(), BTreeSet::new());
            for (n, (what, a, b)) in steps.into_iter().enumerate() {
                let see = || [look(&e, a), look(&e, b)];
                match what {
                    0 => {
                        put(&e, a, n as u8);
                        looks.iter_mut().filter(|l| l.of.contains(&a)).for_each(|l| l.written = true);
                        unasked.insert(a);
                    }
                    1 => {
                        let (seen, looked) = e.watching("r", see);
                        let doubt = unasked.contains(&a) || unasked.contains(&b);
                        looks.push(Look { of: [a, b], seen, looked: looked.unwrap(), written: false, doubt });
                    }
                    _ => for l in &looks {
                        let same = e.is_same("r", &l.looked);
                        prop_assert!(!same || !l.written && l.seen == l.of.map(|id| look(&e, id)));
                        prop_assert!(same || l.written || l.doubt);
                        unasked.clear();
                    },
                }
            }
        }
    }
    #[test]
    fn whoever_changed_something_or_looked_elsewhere_looks_again() {
        let e = engine();
        put(&e, 1, 1);
        assert!(e.watching("r", || look(&e, 1)).1.is_some());
        let both = || (look(&e, 1), put(&e, 2, 2));
        assert!(e.watching("r", both).1.is_none());
        assert!(e.watching("other", || look(&e, 1)).1.is_none());
        assert!(e.watching("r", || e.each_value("r", &mut |_| ())).1.is_none());
        assert!(e.watching("r", || ()).1.is_none());
        // One that watches is not told what others read before or after it.
        look(&e, 2);
        let looked = e.watching("r", || look(&e, 1)).1.unwrap();
        put(&e, 2, 1);
        assert!(e.is_same("r", &looked));
    }
}
