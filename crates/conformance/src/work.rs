//! Reads the log from where it was, and keeps what it found, in one commit.

use crate::ops::NotAllowed;
use crate::tickets::Tickets;
use crate::{Judged, Verdict};
use kernel::log::sha256_hex;
use kernel::op::ACCOUNTS;
use kernel::tx::Happened;
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const NAME: &str = "conformance";
pub const MODEL: &str = "Tickets";

/// How many commands are read at once.
const AT_ONCE: usize = 500;
/// What happened waits this long, so that a busy hour costs few commits.
const TOGETHER: u64 = 10_000;
/// How many commands that say nothing to the model may pile up before it is noted that they were read.
const IDLE: u64 = 1_000;

/// How far the log was read, and what came of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reached {
    pub model: String,
    /// Up to which position.
    pub seq: u64,
    /// How many steps were allowed, were not, could not be judged for lack of knowledge, or were too large.
    pub allowed: u64,
    pub not_allowed: u64,
    pub unknown: u64,
    pub too_large: u64,
}
impl Record for Reached {
    const TABLE: &'static str = "conformance_reached";
    type Key = String;
    fn key(&self) -> String {
        self.model.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// A step that the model does not allow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub model: String,
    /// The beginning of the SHA-256 hash of the model that said so.
    pub version: String,
    pub seq: u64,
    /// Which step of that command it was, from 0.
    pub nth: u64,
    pub at: u64,
    pub subject: String,
    pub step: String,
}
impl Record for Found {
    const TABLE: &'static str = "conformance_found";
    type Key = (u64, u64, String);
    fn key(&self) -> Self::Key {
        (self.seq, self.nth, self.model.clone())
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// Which text of the model judges.
pub fn version() -> String {
    sha256_hex(crate::tickets::TEXT.as_bytes())[..12].to_owned()
}
pub fn reached(v: &View) -> Result<Reached, Fault> {
    let new = Reached { model: MODEL.into(), ..Reached::default() };
    Ok(v.get::<Reached>(&MODEL.to_owned())?.unwrap_or(new))
}

/// What came of reading a stretch of the log. Nothing if there is no hurry.
struct Read {
    from: u64,
    to: Reached,
    changed: Vec<crate::tickets::Known>,
    found: Vec<Found>,
}

fn read(v: &View) -> Result<Option<Read>, Fault> {
    let before = reached(v)?;
    let (all, to) = v.events(before.seq, AT_ONCE)?;
    let concerns = |h: &&Happened| h.event.kind.starts_with("ticket.");
    let long_ago = all.iter().find(concerns).is_some_and(|h| h.at + TOGETHER <= v.now());
    let full = to - before.seq >= AT_ONCE as u64;
    if !(long_ago || full || to - before.seq >= IDLE) {
        return Ok(None);
    }
    let mut tickets = Tickets::new(v);
    let mut judged: Vec<Judged> = Vec::new();
    for did in all.chunk_by(|a, b| a.seq == b.seq) {
        judged.extend(tickets.read(did)?);
    }
    let mut next = Reached { seq: to, ..before.clone() };
    let mut found: Vec<Found> = Vec::new();
    for j in judged {
        match j.verdict {
            Verdict::Allowed => next.allowed += 1,
            Verdict::Unknown => next.unknown += 1,
            Verdict::TooLarge => next.too_large += 1,
            Verdict::NotAllowed => {
                next.not_allowed += 1;
                let nth = found.iter().filter(|f| f.seq == j.seq).count() as u64;
                let Judged { seq, at, subject, step, .. } = j;
                found.push(Found { model: MODEL.into(), version: version(), seq, nth, at, subject, step });
            }
        }
    }
    Ok(Some(Read { from: before.seq, to: next, changed: tickets.changed.into_values().collect(), found }))
}

/// Any number of servers can do this at once. The model is asked while nothing waits, and only the
/// answers are kept in a commit.
pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    if realm == ACCOUNTS {
        return Ok(false);
    }
    let nobody = Actor::nobody("system");
    let (read, _) = engine.look(realm, nobody, now, |v| v.as_system("only references are kept", read))?;
    let Some(read) = read else { return Ok(false) };
    for f in &read.found {
        // Whoever runs the server sees it too.
        let Found { subject, step, seq, model, version, .. } = f;
        eprintln!("conformance: {subject}: {step} at position {seq} is not allowed by {model} {version}");
    }
    engine.system(realm, "conformance.keep", now, move |tx| {
        // Otherwise another server was faster.
        if reached(tx)?.seq == read.from {
            for k in &read.changed {
                tx.put(k)?;
            }
            for f in &read.found {
                tx.put(f)?;
                let e = NotAllowed { subject: f.subject.clone(), step: f.step.clone(), seq: f.seq };
                tx.emit(&Scope::org(), &f.subject, &e)?;
            }
            tx.put(&read.to)?;
        }
        Ok(Value::Null)
    })?;
    Ok(true)
}
