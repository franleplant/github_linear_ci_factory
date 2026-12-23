//! What one area does because of another, after the fact (QUAL-4).
//!
//! A follower hears everything that happened, in the order of the log, in commits of its own. So
//! the command that made it happen never waits for it, and cannot fail because of it: chat,
//! notifications or calls to other services that are broken do not stop a push or a merge.
//! After a crash it goes on exactly where it was, and it hears of each event once.
//!
//! What has to be true together with the command is a reaction instead: see
//! [`crate::Registry::reaction`].
//!
//! When a follower fails at an event, that event is kept for later, and so is all that follows
//! about the same object, because order matters there. Everything else goes on.

use crate::access::{Actor, Scope};
use crate::engine::Engine;
use crate::event::Event;
use crate::op::{ACCOUNTS, Fault, Registry};
use crate::record::Record;
use crate::tx::{Happened, Tx, View};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Does what follows from an event. What it reads is how things are now, not how they were then.
/// A follower that is new to an organization hears its whole history, so it has to leave alone
/// what is too old to matter.
pub type Hear = fn(&mut Tx, &Happened) -> Result<(), Fault>;

pub type Wants = fn(&View, &Event) -> Result<bool, Fault>;

#[derive(Clone, Copy)]
pub struct Follower {
    /// Which events concern it. Only those cost a commit, so leave out what it makes happen itself,
    /// and everything while there is nobody to do it for.
    pub wants: Wants,
    pub hear: Hear,
}

/// How far a follower has come.
#[derive(Clone, Serialize, Deserialize)]
struct Reached {
    follower: String,
    seq: u64,
}
impl Record for Reached {
    const TABLE: &'static str = "follow.reached";
    type Key = String;
    fn key(&self) -> String {
        self.follower.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// An event that a follower failed at, or that waits behind one about the same object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Behind {
    pub follower: String,
    /// Which event of the command it was, from 0.
    pub n: u64,
    pub happened: Happened,
}
impl Record for Behind {
    const TABLE: &'static str = "follow.behind";
    type Key = (String, String, u64, u64);
    fn key(&self) -> Self::Key {
        (self.follower.clone(), self.happened.event.subject.clone(), self.happened.seq, self.n)
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// How many commands are heard in one commit.
const AT_ONCE: usize = 100;
/// How many commands that do not concern a follower may pile up before it is noted that it heard them.
const IDLE: u64 = 50;
/// How many commands to look through at most before it is noted.
const FAR: u64 = 10_000;
/// How long to wait before trying again what failed.
const AGAIN_AFTER: u64 = 60_000;
/// The timer that tries again.
pub(crate) const AGAIN: &str = "follow.again";
pub(crate) const WORKER: &str = "follow";

/// What followers failed at and have not done yet, for whoever looks after this organization.
pub fn behind(v: &View, limit: usize) -> Result<Vec<Behind>, Fault> {
    Ok(v.list::<Behind>(&(), None, limit)?.items)
}

/// Lets every follower hear what is new to it. Any number of servers can do this at once.
pub(crate) fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let mut did = false;
    if realm != ACCOUNTS {
        for &name in engine.registry().followers.keys() {
            did |= one(engine, realm, name, now)?;
        }
    }
    Ok(did)
}

/// How far a follower has come. What it does because of something later is still to come.
pub fn heard(v: &View, name: &str) -> Result<u64, Fault> {
    v.as_system("a position in the log says nothing about anyone", |v| reached(v, name))
}
fn reached(v: &View, name: &str) -> Result<u64, Fault> {
    Ok(v.get::<Reached>(&name.to_owned())?.map_or(0, |r| r.seq))
}

/// A stretch of the log, from after one position to another.
#[derive(Clone, Copy)]
struct Stretch {
    after: u64,
    to: u64,
}

fn one(engine: &Engine, realm: &str, name: &'static str, now: u64) -> Result<bool, Fault> {
    // Passes over what does not concern it without a commit.
    let ((from, next, concerned), _) = engine.look(realm, Actor::nobody("system"), now, |v| {
        v.as_system("finding work shows nobody anything", |v| {
            let from = reached(v, name)?;
            let Some(&f) = v.registry().followers.get(name) else {
                return Ok((from, Stretch { after: from, to: from }, false));
            };
            let mut after = from;
            loop {
                let (found, to) = v.events(after, AT_ONCE)?;
                if found.iter().any(|h| concerns(v, f, &h.event)) {
                    return Ok((from, Stretch { after, to }, true));
                }
                if to == after || to - from >= FAR {
                    return Ok((from, Stretch { after: to, to }, false));
                }
                after = to;
            }
        })
    })?;
    if !concerned && next.to - from < IDLE {
        return Ok(false);
    }
    // Usually all at once. If something in it fails, one command at a time, to find which.
    if step(engine, realm, name, from, next, false, now)? {
        return Ok(true);
    }
    let mut from = from;
    for after in next.after..next.to {
        let next = Stretch { after, to: after + 1 };
        if !step(engine, realm, name, from, next, false, now)? {
            step(engine, realm, name, from, next, true, now)?;
        }
        from = next.to;
    }
    Ok(true)
}

/// Hears a stretch in one commit, or only keeps it for later. Answers whether it could.
fn step(
    engine: &Engine,
    realm: &str,
    name: &'static str,
    from: u64,
    next: Stretch,
    keep: bool,
    now: u64,
) -> Result<bool, Fault> {
    let done = engine.system(realm, "follow.hear", now, move |tx| {
        // Otherwise another server was faster.
        if reached(tx, name)? == from {
            hear(tx, name, next, keep)?;
        }
        Ok(Value::Null)
    });
    match done {
        Ok(_) => Ok(true),
        Err(e @ Fault::Store(_)) => Err(e),
        // Nothing can be wrong with keeping it.
        Err(e) if keep => Err(e),
        Err(_) => Ok(false),
    }
}

fn hear(tx: &mut Tx, name: &str, next: Stretch, keep: bool) -> Result<(), Fault> {
    let Some(&f) = tx.registry().followers.get(name) else { return Ok(()) };
    let any_behind = !tx.list::<Behind>(&(name,), None, 1)?.items.is_empty();
    let (all, _) = tx.events(next.after, usize::try_from(next.to - next.after).unwrap_or(0))?;
    let mut last = (0, 0);
    for happened in all {
        last = if last.0 == happened.seq { (last.0, last.1 + 1) } else { (happened.seq, 0) };
        if !concerns(tx, f, &happened.event) {
            continue;
        }
        if !keep && !any_behind {
            tell(tx, f, &happened)?;
            continue;
        }
        let subject = happened.event.subject.clone();
        let waits = !tx.list::<Behind>(&(name, &subject), None, 1)?.items.is_empty();
        if !keep && !waits {
            tell(tx, f, &happened)?;
            continue;
        }
        tx.put(&Behind { follower: name.into(), n: last.1, happened })?;
        if !waits {
            again_at(tx, name, &subject, tx.now() + AGAIN_AFTER)?;
        }
    }
    tx.put(&Reached { follower: name.into(), seq: next.to })
}

/// What follows from something untrusted is untrusted too (ACC-14).
fn tell(tx: &mut Tx, f: Follower, h: &Happened) -> Result<(), Fault> {
    if h.event.untrusted { tx.from_outside(|tx| (f.hear)(tx, h)) } else { (f.hear)(tx, h) }
}

fn again_at(tx: &mut Tx, name: &str, subject: &str, due: u64) -> Result<(), Fault> {
    tx.at(AGAIN, &Scope::org(), json!({ "follower": name, "subject": subject }), due)?;
    Ok(())
}

/// Tries the first event that waits about an object. If it fails, the timer rings again later.
pub(crate) fn again(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let (Some(name), Some(subject)) = (payload["follower"].as_str(), payload["subject"].as_str()) else {
        return Ok(());
    };
    let mut waiting = tx.list::<Behind>(&(name, subject), None, 2)?.items.into_iter();
    let Some(b) = waiting.next() else { return Ok(()) };
    // A follower that a newer release does not have any more has nothing left to do.
    if let Some(&f) = tx.registry().followers.get(name) {
        tell(tx, f, &b.happened)?;
    }
    tx.remove(&b)?;
    if waiting.next().is_some() {
        again_at(tx, name, subject, tx.now())?;
    }
    Ok(())
}

/// Not knowing counts as yes, so that nothing is passed over because of a defect.
fn concerns(v: &View, f: Follower, e: &Event) -> bool {
    (f.wants)(v, e).unwrap_or(true)
}

impl Registry {
    /// Something an area does because of what happened, after it. See [`crate::follow`].
    pub fn follower(mut self, name: &'static str, wants: Wants, hear: Hear) -> Self {
        if self.followers.insert(name, Follower { wants, hear }).is_some() {
            self.duplicates.push(name);
        }
        self.workers.insert(WORKER, work);
        self.timers.insert(AGAIN, again);
        self
    }
}
