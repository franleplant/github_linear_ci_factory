//! Work outside the log: running a container, calling a model, sending an email (G11, WF-16).
//!
//! A command records the wish for it in the same commit as everything else. A worker does the
//! work and brings the result back. The work may happen more than once if a worker dies, so its
//! `id` goes with it to services that can recognise a repeat. The result is taken exactly once.

use crate::access::Scope;
use crate::op::{Fault, OnResult};
use crate::record::{Record, index};
use crate::tx::{Tx, View};
use rules::lease::{self, Lease};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub id: String,
    pub kind: String,
    /// Where the wish came from, for the log and for access.
    pub scope: Scope,
    pub payload: Value,
    /// Not before this time.
    pub due: u64,
    /// How many times a worker has taken it.
    pub attempts: u64,
    /// The worker's hold: when it runs out another worker may take it. `0` when nobody has it.
    pub until: u64,
    pub worker: String,
}
impl Record for Effect {
    const TABLE: &'static str = "effect";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // Whichever is later: when it is due, or when the current worker's hold runs out.
        vec![index("next", (&self.kind, self.due.max(self.until)))]
    }
}

fn hold(e: &Effect) -> Option<Lease<String>> {
    (e.attempts > 0).then(|| Lease { holder: e.worker.clone(), epoch: e.attempts, until: e.until })
}

fn first(v: &View, kind: &str) -> Result<Option<Effect>, Fault> {
    let first = v.by::<Effect>("next", &(kind,), None, 1)?.items.into_iter().next();
    Ok(first.filter(|e| e.due.max(e.until) <= v.now()))
}
pub(crate) fn is_due(v: &View, kind: &str) -> Result<bool, Fault> {
    Ok(first(v, kind)?.is_some())
}

pub(crate) fn take(tx: &mut Tx, kind: &str, worker: &str, duration: u64) -> Result<Option<Effect>, Fault> {
    let Some(mut e) = first(tx, kind)? else { return Ok(None) };
    let Ok(l) = lease::claim(&hold(&e), e.attempts, worker.to_owned(), tx.now(), duration) else {
        return Ok(None);
    };
    (e.worker, e.attempts, e.until) = (l.holder, l.epoch, l.until);
    tx.put(&e)?;
    Ok(Some(e))
}

/// Takes the result. A late result from a worker whose hold ran out is still good if nobody else
/// finished first, because the work is the same. A second result finds nothing and is ignored.
pub(crate) fn finish(tx: &mut Tx, id: &str, result: &Value, on: OnResult) -> Result<bool, Fault> {
    let Some(e) = tx.get::<Effect>(&id.to_owned())? else {
        return Ok(false);
    };
    tx.remove(&e)?;
    on(tx, &e.payload, result)?;
    Ok(true)
}
