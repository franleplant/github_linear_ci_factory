//! Storing records again after a release gave them another index (ADM-10).
//!
//! A record is entered in its indexes when it is stored, so those from before are missing in a new
//! one. After [`Registry::put_again`], servers go through them once, a few in each commit, while
//! everything else goes on. Until that is done, such an index finds only a part.

use crate::access::{Actor, Scope};
use crate::engine::Engine;
use crate::op::{Fault, Registry};
use crate::record::Record;
use crate::tx::Tx;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How far one of them has come.
#[derive(Clone, Serialize, Deserialize)]
struct PutAgain {
    name: String,
    /// After which one to go on. Nothing once all are done.
    after: Option<String>,
}
impl Record for PutAgain {
    const TABLE: &'static str = "put_again";
    type Key = String;
    fn key(&self) -> String {
        self.name.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// How many are stored in one commit.
const AT_ONCE: usize = 100;
const WORKER: &str = "put_again";

/// Stores some again, and gives where to go on.
pub(crate) type Step = fn(&mut Tx, Option<&str>) -> Result<Option<String>, Fault>;

fn step<R: Record>(tx: &mut Tx, after: Option<&str>) -> Result<Option<String>, Fault> {
    let page = tx.list::<R>(&(), after, AT_ONCE)?;
    page.items.iter().try_for_each(|r| tx.put(r))?;
    Ok(page.next)
}

fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    for (&name, &step) in &engine.registry().put_again {
        let reached = |v: &crate::View| v.as_system("a position", |v| v.get::<PutAgain>(&name.to_owned()));
        let is_done = |p: &Option<PutAgain>| p.as_ref().is_some_and(|p| p.after.is_none());
        let (now_at, _) = engine.look(realm, Actor::nobody("system"), now, reached)?;
        if is_done(&now_at) {
            continue;
        }
        engine.system(realm, "put_again", now, move |tx| {
            let at = tx.get::<PutAgain>(&name.to_owned())?;
            // Otherwise another server was faster.
            if !is_done(&at) {
                let after = step(tx, at.and_then(|p| p.after).as_deref())?;
                tx.put(&PutAgain { name: name.into(), after })?;
            }
            Ok(Value::Null)
        })?;
        return Ok(true);
    }
    Ok(false)
}

impl Registry {
    /// Stores every record of a type once more, because it got another index. `name` says which
    /// change that was, such as `tickets by due day`, and is never used again.
    pub fn put_again<R: Record>(mut self, name: &'static str) -> Self {
        if self.put_again.insert(name, step::<R>).is_some() {
            self.duplicates.push(name);
        }
        #[cfg(feature = "stored")]
        PUT_AGAIN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(R::TABLE);
        self.workers.insert(WORKER, work);
        self
    }
}

#[cfg(feature = "stored")]
static PUT_AGAIN: std::sync::Mutex<std::collections::BTreeSet<&str>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());
#[cfg(feature = "stored")]
pub(crate) fn is_put_again(table: &str) -> bool {
    PUT_AGAIN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains(table)
}
