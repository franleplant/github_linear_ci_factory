//! What Plumbline does without being asked: ringing timers and calling outside services (WF-16).
//!
//! Every server does this for every organization. Two servers doing it at once is safe, because
//! what is due is taken in the log.

use crate::advisories::Advisories;
use crate::health::Health;
use crate::mail::{self, Post};
use crate::mirror::Mirrors;
use crate::now;
use githost::Host;
use kernel::{Engine, Fault};
use std::sync::Arc;
use std::time::Duration;

/// How long to rest when there was nothing to do.
const REST: Duration = Duration::from_millis(200);
/// How many pieces of one kind to do before looking at the next organization.
const TURN: usize = 50;

/// Runs `one` in every organization until it has nothing to do there, then rests. Never returns.
/// How each round went is part of the server's health.
pub(crate) fn keep(engine: &Engine, name: &str, one: &dyn Fn(&str) -> Result<bool, Fault>) {
    let health = engine.service::<Health>();
    loop {
        let (mut did, mut well) = (false, true);
        match engine.realms() {
            Ok(realms) => {
                for realm in realms {
                    for _ in 0..TURN {
                        match one(&realm) {
                            Ok(true) => did = true,
                            Ok(false) => break,
                            Err(e) => {
                                eprintln!("{name} in {realm}: {e:?}");
                                well = false;
                                break;
                            }
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("{name}: {e:?}");
                well = false;
            }
        }
        if let Some(h) = health {
            h.went(name, well, now());
        }
        if !did {
            std::thread::sleep(REST);
        }
    }
}

/// The same for repositories: mirrors, putting small packs together, and what is published about
/// the packages they use.
pub fn start_code(engine: &Arc<Engine>, host: Arc<Host>, mirrors: Mirrors, advisories: Arc<Advisories>) {
    crate::advisories::start(engine, advisories);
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
