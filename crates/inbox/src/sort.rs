//! Reading the log and sorting it into inboxes.

use crate::follow;
use crate::model::Sorted;
use kernel::engine::Engine;
use kernel::op::ACCOUNTS;
use kernel::tx::Happened;
use kernel::*;
use serde_json::Value;

/// What the inbox needs to know about the other areas. `crates/app` fills it in.
pub struct Sources {
    /// Decides who is told of an event, or that something is dealt with.
    pub hear: fn(&mut Tx, &Happened) -> Result<(), Fault>,
    /// What an object is called, for whoever asks. Nothing if they cannot see it.
    pub title: fn(&View, &str) -> Result<Option<String>, Fault>,
    /// What an object is in, from small to large: a ticket's project, a run's workflow. Its
    /// repository is known already.
    pub around: fn(&View, &str) -> Result<Vec<String>, Fault>,
    /// The files that an object changes, for those who follow a path.
    pub paths: fn(&View, &str) -> Result<Vec<String>, Fault>,
}

/// How many commands are sorted in one commit.
const AT_ONCE: usize = 100;
/// How many commands that concern nobody may pile up before it is noted that they were read.
const IDLE: u64 = 50;

fn is_ours(e: &Event) -> bool {
    e.kind.starts_with("inbox.")
}

/// Sorts what happened since the last time. Any number of servers can do this at once.
pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    if realm == ACCOUNTS {
        return Ok(false);
    }
    let ((from, found, to), _) = engine.look(realm, Actor::nobody("system"), now, |v| {
        v.as_system("finding work shows nobody anything", |v| {
            let from = v.get::<Sorted>(&())?.unwrap_or_default().seq;
            let (found, to) = v.events(from, AT_ONCE)?;
            Ok((from, found.iter().any(|h| !is_ours(&h.event)), to))
        })
    })?;
    if !found && to - from < IDLE {
        return Ok(false);
    }
    engine.system(realm, "inbox.sort", now, move |tx| {
        let mut sorted = tx.get::<Sorted>(&())?.unwrap_or_default();
        // Another server was faster.
        if sorted.seq != from {
            return Ok(Value::Null);
        }
        let (all, to) = tx.events(from, AT_ONCE)?;
        for h in all.iter().filter(|h| !is_ours(&h.event)) {
            follow::took_part(tx, h)?;
            (tx.service::<Sources>()?.hear)(tx, h)?;
        }
        sorted.seq = to;
        tx.put(&sorted)?;
        Ok(Value::Null)
    })?;
    Ok(true)
}
