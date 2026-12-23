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
use kernel::{Engine, Fault};
use std::collections::BTreeSet;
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
/// something happens. Never returns. How it goes is part of the server's health.
pub(crate) fn keep(engine: &Engine, name: &str, one: &dyn Fn(&str) -> Result<bool, Fault>) {
    let health = engine.service::<Health>().ok();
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
        if sweep <= Instant::now() {
            let all = engine.realms();
            lost = all.is_err();
            match all {
                Ok(all) => again.extend(all),
                Err(e) => eprintln!("{name}: {e:?}"),
            }
            sweep = Instant::now() + REST;
        }
        for realm in std::mem::take(&mut again) {
            failing.remove(&realm);
            for n in 1.. {
                match one(&realm) {
                    Ok(true) if n == TURN => {
                        again.insert(realm);
                        break;
                    }
                    Ok(true) => {}
                    Ok(false) => break,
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
        let kinds: Vec<&str> = e.registry().timers.keys().copied().collect();
        keep(&e, "timers", &|realm| {
            let mut rang = Ok(false);
            for kind in &kinds {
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
