//! What Plumbline does without being asked: ringing timers and calling outside services (WF-16).
//!
//! Every server does this for every organization. Two servers doing it at once is safe, because
//! what is due is taken in the log.

use crate::advisories::Advisories;
use crate::health::Health;
use crate::mail::{self, Post};
use crate::mirror::Mirrors;
use crate::now;
use crate::pictures::Camera;
use githost::Host;
use kernel::{Engine, Fault, Looked};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long to rest when there was nothing to do and nothing happened. What falls due by itself, such
/// as a timer, waits at most this long.
const REST: Duration = Duration::from_secs(1);
/// What happens within this time is looked at together.
const TOGETHER: Duration = Duration::from_millis(20);
/// How many pieces of one kind to do before looking at the next organization.
const TURN: usize = 50;

/// Runs `one` in every organization until it has nothing to do there, then rests, except where
/// something it read is written. Never returns. How it goes is part of the server's health.
pub(crate) fn keep(engine: &Engine, name: &str, one: &dyn Fn(&str) -> Result<bool, Fault>) {
    let health = engine.service::<Health>().ok();
    // What it read where there was nothing to do.
    let mut idle: BTreeMap<String, Looked> = BTreeMap::new();
    // Where it failed the last time it looked, and whether it could not even tell where to look.
    let (mut failing, mut lost) = (BTreeSet::new(), false);
    let (tell, told) = channel();
    let tell = Mutex::new(tell);
    engine.listen(Arc::new(move |realm| {
        // Fails only when the server is ending.
        let _ = tell.lock().unwrap_or_else(PoisonError::into_inner).send(realm.map(str::to_owned));
    }));
    let mut sweep = Instant::now();
    let mut again: BTreeSet<String> = BTreeSet::new();
    loop {
        let everything = sweep <= Instant::now();
        if everything {
            let all = engine.realms();
            lost = all.is_err();
            match all {
                Ok(all) => again.extend(all),
                Err(e) => eprintln!("{name}: {e:?}"),
            }
            sweep = Instant::now() + REST;
        }
        for realm in std::mem::take(&mut again) {
            // What falls due by itself or comes from outside the store is found by the sweep.
            if !everything && idle.get(&realm).is_some_and(|looked| engine.is_same(&realm, looked)) {
                continue;
            }
            idle.remove(&realm);
            failing.remove(&realm);
            for n in 1.. {
                let (found, looked) = engine.watching(&realm, || one(&realm));
                match found {
                    Ok(true) if n == TURN => {
                        again.insert(realm);
                        break;
                    }
                    Ok(true) => {}
                    Ok(false) => {
                        idle.extend(looked.map(|l| (realm, l)));
                        break;
                    }
                    Err(e) => {
                        eprintln!("{name} in {realm}: {e:?}");
                        failing.insert(realm);
                        break;
                    }
                }
            }
        }
        if let Some(h) = health {
            h.went(name, failing.is_empty() && !lost, now());
        }
        if again.is_empty()
            && let Ok(news) = told.recv_timeout(sweep.saturating_duration_since(Instant::now()))
        {
            std::thread::sleep(TOGETHER);
            for realm in std::iter::once(news).chain(told.try_iter()) {
                match realm {
                    Some(realm) => _ = again.insert(realm),
                    None => sweep = Instant::now(),
                }
            }
        }
    }
}

/// The same for repositories: mirrors, putting small packs together, and what is published about
/// the packages they use.
pub fn start_code(engine: &Arc<Engine>, host: Arc<Host>, mirrors: Mirrors, advisories: Arc<Advisories>) {
    crate::advisories::start(engine, advisories);
    let e = Arc::clone(engine);
    std::thread::spawn(move || crate::clear::keep(&e));
    let e = Arc::clone(engine);
    std::thread::spawn(move || keep(&e, "tidying", &|realm| host.tidy(realm, now())));
    let e = Arc::clone(engine);
    std::thread::spawn(move || keep(&e, "mirrors", &|realm| mirrors.work(realm)));
}

/// Starts it in the background, for as long as the server runs. Each worker has a thread of its
/// own, so a slow outside service holds up nothing else (QUAL-4).
pub fn start(engine: &Arc<Engine>, post: Arc<Post>, camera: Camera) {
    let e = Arc::clone(engine);
    std::thread::spawn(move || keep(&e, "pictures", &|realm| camera.work(&e, realm)));
    crate::outgoing::start(engine);
    let e = Arc::clone(engine);
    std::thread::spawn(move || keep(&e, "mail", &|realm| mail::work(&e, realm, &post)));
    let e = Arc::clone(engine);
    std::thread::spawn(move || {
        keep(&e, "timers", &|realm| {
            let mut rang = Ok(false);
            for kind in e.timers_due(realm, now())? {
                // One kind that fails must not hold up those after it.
                match e.ring(realm, kind, now()) {
                    Ok(true) if rang.is_ok() => rang = Ok(true),
                    Ok(_) => {}
                    Err(e) => rang = Err(e),
                }
            }
            rang
        });
    });
    for (&name, &work) in &engine.registry().workers {
        let e = Arc::clone(engine);
        std::thread::spawn(move || keep(&e, name, &|realm| work(&e, realm, now())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel::Visibility;
    use kernel::access::{Place, Scope};
    use kernel::op::Registry;
    use kernel::store::MemStore;
    use serde_json::Value;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn put(e: &Engine, id: &str, name: &str) {
        let scope = Scope(format!("team:{id}"));
        let place = Place { scope, name: name.into(), visibility: Visibility::Public };
        e.system("r", "put", 1, move |tx| tx.put(&place).map(|()| Value::Null)).unwrap();
    }
    fn waits(e: &Engine) -> bool {
        let work = "team:work".to_owned();
        let look = |v: &kernel::View| {
            let place = v.as_system("a test", |v| v.get::<Place>(&work))?;
            Ok(place.is_some_and(|p| p.name == "waits"))
        };
        e.look("r", kernel::Actor::nobody("system"), 1, look).unwrap().0
    }

    /// QUAL-1: what has nothing to do with it costs a worker no look, and its own work does not wait
    /// for the sweep.
    #[test]
    fn a_worker_looks_when_something_it_read_was_written() {
        let e = Arc::new(Engine::new(Registry::default(), Arc::new(MemStore::default())));
        put(&e, "work", "done");
        let looks = Arc::new(AtomicUsize::new(0));
        let (engine, counted) = (Arc::clone(&e), Arc::clone(&looks));
        std::thread::spawn(move || {
            keep(&engine, "test", &|_| {
                counted.fetch_add(1, Ordering::SeqCst);
                let found = waits(&engine);
                if found {
                    put(&engine, "work", "done");
                }
                Ok(found)
            });
        });
        std::thread::sleep(REST / 2);
        let (began, before) = (Instant::now(), looks.load(Ordering::SeqCst));
        for n in 0..50 {
            put(&e, "other", &n.to_string());
            std::thread::sleep(TOGETHER * 2);
        }
        let sweeps = began.elapsed().as_secs() as usize + 1;
        let looked = looks.load(Ordering::SeqCst) - before;
        assert!(looked <= sweeps, "looked {looked} times in {sweeps} sweeps");

        let mut took: Vec<Duration> = (0..9)
            .map(|_| {
                put(&e, "work", "waits");
                let began = Instant::now();
                while waits(&e) {
                    assert!(began.elapsed() < REST * 10, "the work was never done");
                    std::thread::sleep(Duration::from_millis(1));
                }
                began.elapsed()
            })
            .collect();
        took.sort();
        assert!(took[4] < REST / 4, "{took:?}");
    }
}
