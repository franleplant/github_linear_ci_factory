//! Whether each part of the installation works (ADM-10), at `GET /health`.
//!
//! The answer says 200 while this server can do its work, and 503 when it cannot reach the
//! database or is about to stop, so that whatever spreads requests over servers sends none here.
//! Other parts may fail without that (QUAL-4). Anyone can read it, so it names parts and times and
//! never says why something fails. The reasons are in what the server prints.

use admin::status::{self, How};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use files::store::Files;
use kernel::{Engine, Fault};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How often the database is asked something, and how often a file is kept.
const LOOK: Duration = Duration::from_secs(2);
const FILE: u64 = 10_000;
/// A part that has not finished a round for this long is stuck. For the database, which is asked
/// all the time, much less is enough.
const STUCK: u64 = 15 * 60_000;
const SILENT: u64 = 15_000;

pub const DATABASE: &str = "database";
pub const FILES: &str = "files";

#[derive(Clone, Copy)]
struct Part {
    /// When it last finished a round, and when it last did so without a failure.
    at: u64,
    well: Option<u64>,
    fails: bool,
}

/// Known to the engine as a service, so that everything that works by itself can say how it goes.
#[derive(Clone, Default)]
pub struct Health(Arc<Inside>);
#[derive(Default)]
struct Inside {
    parts: Mutex<BTreeMap<String, Part>>,
    stopping: AtomicBool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Working,
    Failing,
    /// It began something long ago and has not come back.
    Stuck,
}
#[derive(Debug, Serialize)]
pub struct Said {
    pub state: State,
    /// In milliseconds since 1970. Nothing if it has not worked since this server started.
    pub last_worked: Option<u64>,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub release: &'static str,
    /// This server can be sent requests.
    pub ready: bool,
    pub stopping: bool,
    /// Every part works.
    pub all_working: bool,
    pub parts: BTreeMap<String, Said>,
}

impl Health {
    fn parts(&self) -> MutexGuard<'_, BTreeMap<String, Part>> {
        self.0.parts.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// `part` finished a round, with or without a failure.
    pub fn went(&self, part: &str, well: bool, now: u64) {
        let mut parts = self.parts();
        let before = parts.get(part).and_then(|p| p.well);
        let next = Part { at: now, well: if well { Some(now) } else { before }, fails: !well };
        match parts.get_mut(part) {
            Some(p) => *p = next,
            None => {
                parts.insert(part.to_owned(), next);
            }
        }
    }
    pub fn stopping(&self) {
        self.0.stopping.store(true, Ordering::Relaxed);
    }
    pub fn report(&self, now: u64) -> Report {
        let say = |(name, p): (&String, &Part)| {
            // Letters are only sent when there are some, so silence says nothing about them.
            let patience = match name.as_str() {
                DATABASE => SILENT,
                crate::mail::SENDING => u64::MAX,
                _ => STUCK,
            };
            let state = match p {
                Part { at, .. } if now.saturating_sub(*at) > patience => State::Stuck,
                Part { fails: true, .. } => State::Failing,
                _ => State::Working,
            };
            (name.clone(), Said { state, last_worked: p.well })
        };
        let parts: BTreeMap<String, Said> = self.parts().iter().map(say).collect();
        let stopping = self.0.stopping.load(Ordering::Relaxed);
        Report {
            release: env!("CARGO_PKG_VERSION"),
            ready: !stopping && parts.get(DATABASE).is_some_and(|d| d.state == State::Working),
            stopping,
            all_working: parts.values().all(|p| p.state == State::Working),
            parts,
        }
    }

    /// The same in the words of whoever uses it, for the operation `status.get`.
    pub fn told(&self) -> status::Parts {
        let me = self.clone();
        status::Parts(Box::new(move |now| {
            let how = |s: &State| match s {
                State::Working => How::Working,
                State::Failing => How::Failing,
                State::Stuck => How::Stuck,
            };
            let all = me.report(now).parts;
            let all: Vec<_> = all.iter().map(|(name, s)| (name.clone(), how(&s.state), s.last_worked)).collect();
            status::told(&all)
        }))
    }

    /// Looks at the database and the files for as long as the server runs. Each on its own thread,
    /// because one that hangs must not hide the other.
    pub fn watch(&self, engine: &Arc<Engine>, files: Files) {
        let (me, e) = (self.clone(), Arc::clone(engine));
        std::thread::spawn(move || {
            loop {
                me.tell(DATABASE, e.realms().map(|_| ()));
                std::thread::sleep(LOOK);
            }
        });
        let me = self.clone();
        std::thread::spawn(move || {
            loop {
                me.tell(FILES, keeps(&files));
                std::thread::sleep(Duration::from_millis(FILE));
            }
        });
    }
    fn tell(&self, part: &str, r: Result<(), Fault>) {
        if let Err(e) = &r {
            eprintln!("{part}: {e:?}");
        }
        self.went(part, r.is_ok(), crate::now());
    }

    pub fn routes(&self) -> Router {
        let me = self.clone();
        let say = move || {
            let report = me.report(crate::now());
            let status = if report.ready { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
            let r: Response = (status, [("cache-control", "no-store")], Json(report)).into_response();
            std::future::ready(r)
        };
        Router::new().route("/health", get(say))
    }
}

/// Whether a file can be kept and read again. It is the same one each time.
fn keeps(files: &Files) -> Result<(), Fault> {
    let text = b"Plumbline keeps this file to see whether files can be kept.\n";
    let kept = files.put(&mut text.as_slice())?;
    if files.read(&kept.hash)? == text { Ok(()) } else { Err(Fault::Broken("a file changed where it is kept".into())) }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn one_part_failing_leaves_the_server_ready() {
        let h = Health::default();
        assert!(!h.report(0).ready, "nothing is known yet");
        h.went(DATABASE, true, 1000);
        h.went("mail", true, 1000);
        assert!(h.report(1000).ready && h.report(1000).all_working);

        h.went("mail", false, 2000);
        let r = h.report(2000);
        assert!(r.ready && !r.all_working);
        assert_eq!((&r.parts["mail"].state, r.parts["mail"].last_worked), (&State::Failing, Some(1000)));

        h.went(DATABASE, false, 3000);
        assert!(!h.report(3000).ready);
        h.went(DATABASE, true, 4000);
        assert!(h.report(4000 + SILENT).ready);
        assert!(!h.report(4001 + SILENT).ready, "the database has not answered for too long");
        h.went(DATABASE, true, 5000 + STUCK);
        assert_eq!(h.report(5000 + STUCK).parts["mail"].state, State::Stuck);
        h.stopping();
        assert!(!h.report(5000 + STUCK).ready);
    }
}
