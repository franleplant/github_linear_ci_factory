//! What every store has to do. Simulation results carry over to a store only because it passes
//! this too.

use crate::rng::Rng;
use kernel::Actor;
use kernel::log::LogRecord;
use kernel::store::{Commit, MemStore, Snapshot, Store, StoreError};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn bytes(rng: &mut Rng) -> Vec<u8> {
    // Few distinct values, with the awkward ones likely, so that keys collide and nest.
    (0..1 + rng.below(3)).map(|_| [0x00, 0x01, 0x61, 0xfe, 0xff][rng.below(5)]).collect()
}
fn record(realm: &str, seq: u64) -> LogRecord {
    LogRecord {
        realm: realm.into(),
        seq,
        previous: String::new(),
        at: seq,
        actor: Actor { member: ["", "ana", "bo"][(seq % 3) as usize].into(), ..Actor::nobody("system") },
        op: "test".into(),
        events: vec![],
        hash: format!("{seq}"),
    }
}

// Listening takes real time, and nothing it decides depends on it.
#[allow(clippy::disallowed_methods)]
/// Does the same random things to a store and to the reference, and compares everything each says.
/// Several `stores` are several servers on the same storage: any of them may commit, and all of
/// them have to see it.
pub fn check(stores: &[&dyn Store], realm: &str) {
    let reference = MemStore::default();
    let mut rng = Rng(7);
    let mut seq = 0;
    for round in 0..300 {
        let mut commit = Commit::default();
        for _ in 0..rng.below(6) {
            commit.writes.insert(bytes(&mut rng), (!rng.one_in(3)).then(|| bytes(&mut rng)));
        }
        seq += 1;
        commit.records.push(record(realm, seq));
        // One in five changes its mind, which must leave nothing behind.
        let outcome = rng.below(5);
        let server = stores[rng.below(stores.len())];
        for s in [server, &reference as &dyn Store] {
            let done = s.transact(realm, &mut |_| match outcome {
                0 if round % 2 == 0 => Ok(None),
                0 => Err(StoreError::Unavailable("changed its mind".into())),
                _ => Ok(Some(commit.clone())),
            });
            assert_eq!(done.is_err(), outcome == 0 && round % 2 != 0);
        }
        if outcome == 0 {
            seq -= 1;
        }
        let (key, prefix, after, limit) = (bytes(&mut rng), bytes(&mut rng), bytes(&mut rng), 1 + rng.below(5));
        let several: Vec<Vec<u8>> = (0..rng.below(5)).map(|_| bytes(&mut rng)).collect();
        let back = rng.below(4) as u64;
        let see = |s: &dyn Snapshot| {
            let mut written = s.written(s.version().saturating_sub(back))?.unwrap();
            written.sort();
            let mut many = s.get_many(&several)?;
            many.sort();
            many.dedup();
            Ok::<_, StoreError>((
                s.version(),
                written,
                s.get(&key)?,
                many,
                s.scan(&prefix, None, limit)?,
                s.scan(&prefix, Some(&after), limit)?,
                s.scan(&[], None, 1000)?,
                s.log(seq.saturating_sub(3), 2)?,
                s.log_by("ana", seq + 1 - back.min(seq), limit)?,
                s.log_by("bo", u64::MAX, limit)?,
            ))
        };
        let mut seen = Vec::new();
        for s in stores.iter().copied().chain([&reference as &dyn Store]) {
            s.read(realm, &mut |snapshot| {
                seen.push(see(snapshot)?);
                Ok(())
            })
            .unwrap();
            s.transact(realm, &mut |snapshot| {
                seen.push(see(snapshot)?);
                Ok(None)
            })
            .unwrap();
        }
        let expected = seen.pop();
        for other in seen {
            assert_eq!(Some(other), expected, "round {round}");
        }
    }
    let store = stores[0];
    // Whoever listens hears of each commit, and of nothing that was not committed.
    let (tell, told) = std::sync::mpsc::channel();
    let tell = std::sync::Mutex::new(tell);
    store.listen(Arc::new(move |realm| {
        // Nobody waits any more once the test is over.
        let _ = tell.lock().unwrap().send(realm.map(str::to_owned));
    }));
    // Whether anything was said about this realm in the next `wait` milliseconds.
    let heard = |wait: u64| {
        let end = Instant::now() + Duration::from_millis(wait);
        let next = || told.recv_timeout(end.saturating_duration_since(Instant::now())).ok();
        std::iter::from_fn(next).any(|r| r.as_deref() == Some(realm))
    };
    // What was committed above may still be on its way.
    while heard(1000) {}
    store.transact(realm, &mut |_| Ok(None)).unwrap();
    assert!(!heard(300), "heard of a commit that was not made");
    let last = Commit { records: vec![record(realm, seq + 1)], writes: Default::default() };
    store.transact(realm, &mut |_| Ok(Some(last.clone()))).unwrap();
    assert!(heard(5000), "a commit was not heard of");
    // Asking about a realm, or changing one's mind, does not make it one.
    store.transact(&format!("{realm}-other"), &mut |_| Ok(None)).unwrap();
    let realms = store.realms().unwrap();
    assert!(realms.contains(&realm.to_owned()) && !realms.contains(&format!("{realm}-other")));
    store
        .read(&format!("{realm}-other"), &mut |s| {
            assert_eq!(s.scan(&[], None, 10)?, vec![]);
            assert_eq!(s.log(0, 10)?, vec![]);
            Ok(())
        })
        .unwrap();
    erased(stores, realm);
}

/// Erasing leaves nothing behind for any server, and what is written after it is new.
fn erased(stores: &[&dyn Store], realm: &str) {
    let store = stores[0];
    let near = format!("{realm}-near");
    let one = |n: u64| Commit {
        records: vec![record(&near, n)],
        writes: [(b"k".to_vec(), Some(n.to_be_bytes().to_vec()))].into(),
    };
    store.transact(&near, &mut |_| Ok(Some(one(1)))).unwrap();
    let see = |s: &dyn Store, realm: &str| {
        let mut seen = None;
        s.read(realm, &mut |s| {
            seen = Some((s.version(), s.get(b"k")?, s.scan(&[], None, 1000)?.len(), s.log(0, 1000)?.len()));
            Ok(())
        })
        .unwrap();
        seen.unwrap()
    };
    let before: Vec<_> = stores.iter().map(|s| see(*s, realm)).collect();
    assert!(!store.erase(realm, &mut |_| Ok(false)).unwrap());
    assert!(store.erase(realm, &mut |_| Err(StoreError::Unavailable("changed its mind".into()))).is_err());
    assert_eq!(stores.iter().map(|s| see(*s, realm)).collect::<Vec<_>>(), before);
    assert!(store.erase(realm, &mut |s| Ok(!s.log(0, 1)?.is_empty())).unwrap());
    for s in stores {
        let (version, k, pairs, log) = see(*s, realm);
        assert!(version > before[0].0, "a server could take what it knows for what there is");
        assert_eq!((k, pairs, log), (None, 0, 0));
        assert!(!s.realms().unwrap().contains(&realm.to_owned()));
        assert_eq!(see(*s, &near).2, 1, "another one lost something");
    }
    store.transact(realm, &mut |_| Ok(Some(one(9)))).unwrap();
    for s in stores {
        assert_eq!(see(*s, realm).2, 1);
    }
    assert!(!store.erase(&format!("{realm}-other"), &mut |s| Ok(!s.log(0, 1)?.is_empty())).unwrap());
}
