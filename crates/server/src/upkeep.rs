//! What Plumbline does without being asked: ringing timers and calling outside services (WF-16).
//!
//! Every server does this for every organization. Two servers doing it at once is safe, because
//! what is due is taken in the log.

use crate::advisories::Advisories;
use crate::mail::{self, Post};
use crate::mirror::Mirrors;
use crate::now;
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
/// something happens. Never returns.
pub(crate) fn keep(engine: &Engine, name: &str, one: &dyn Fn(&str) -> Result<bool, Fault>) {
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
            match engine.realms() {
                Ok(all) => again.extend(all),
                Err(e) => eprintln!("{name}: {e:?}"),
            }
            sweep = Instant::now() + REST;
        }
        for realm in std::mem::take(&mut again) {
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
                        break;
                    }
                }
            }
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
pub fn start(engine: &Arc<Engine>, post: Arc<Post>) {
    crate::outgoing::start(engine);
    let e = Arc::clone(engine);
    std::thread::spawn(move || keep(&e, "mail", &|realm| mail::work(&e, realm, &post)));
    let e = Arc::clone(engine);
    std::thread::spawn(move || {
        let kinds: Vec<&str> = e.registry().timers.keys().copied().collect();
        keep(&e, "timers", &|realm| {
            let mut did = false;
            for kind in &kinds {
                // One kind that fails must not hold up those after it.
                match e.ring(realm, kind, now()) {
                    Ok(rang) => did |= rang,
                    Err(e) => eprintln!("timer {kind} in {realm}: {e:?}"),
                }
            }
            Ok(did)
        });
    });
    for (&name, &work) in &engine.registry().workers {
        let e = Arc::clone(engine);
        std::thread::spawn(move || keep(&e, name, &|realm| work(&e, realm, now())));
    }
}
