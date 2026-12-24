//! A change makes a check weaker that it had failed (FAC-30), wherever the agent that did it runs.
//!
//! A follower of the log looks at what other areas recorded. `crates/app` knows those ([`Watch`]).

use crate::flags::{self, FlagKind, Seen, What};
use kernel::follow::Wants;
use kernel::tx::Happened;
use kernel::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) fn register(r: Registry) -> Registry {
    r.follower("weakened", |v, e| (v.service::<Watch>()?.wants)(v, e), hear)
}

/// What to look at. Both are asked as the system.
pub struct Watch {
    pub wants: Wants,
    pub sees: fn(&View, &Happened) -> Result<Vec<Did>, Fault>,
}
/// Something that agents had a part in.
pub struct Did {
    /// The change it is about, such as `pull:12`, and where that is.
    pub on: String,
    pub place: Scope,
    pub agents: BTreeSet<String>,
    /// Those of their runs that are known. Work elsewhere has none.
    pub runs: BTreeSet<String>,
    pub act: Act,
}
pub enum Act {
    /// These checks failed for it.
    Failed(BTreeSet<String>),
    /// Its files make these checks weaker, by what is known of their names.
    Weakened(BTreeSet<String>),
}

/// The checks that failed for a change so far.
#[derive(Clone, Serialize, Deserialize)]
struct Failing {
    on: String,
    checks: BTreeSet<String>,
}
impl Record for Failing {
    const TABLE: &'static str = "agent_change_failed";
    type Key = String;
    fn key(&self) -> String {
        self.on.clone()
    }
    fn scope(&self) -> Scope {
        flags::sealed_place()
    }
}

/// The most checks that are kept for one change.
const KEPT: usize = 200;

fn hear(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let sees = tx.service::<Watch>()?.sees;
    for did in sees(tx, h)?.into_iter().filter(|d| !d.agents.is_empty()) {
        match &did.act {
            Act::Failed(checks) => {
                let known = tx.get::<Failing>(&did.on)?;
                let mut f = known.unwrap_or_else(|| Failing { on: did.on.clone(), checks: BTreeSet::new() });
                f.checks.extend(checks.iter().take(KEPT.saturating_sub(f.checks.len())).cloned());
                tx.put(&f)?;
            }
            Act::Weakened(checks) => weakened(tx, h.at, &did, checks)?,
        }
    }
    Ok(())
}

fn weakened(tx: &mut Tx, at: u64, did: &Did, checks: &BTreeSet<String>) -> Result<(), Fault> {
    let failed = tx.get::<Failing>(&did.on)?.map(|f| f.checks).unwrap_or_default();
    let had =
        |c: &&String| failed.iter().any(|f| f == *c || f.ends_with(&format!("::{c}")) || f.ends_with(&format!(" {c}")));
    let agent = did.agents.first().filter(|_| did.agents.len() == 1);
    let saw = |c: &String| Seen {
        at,
        run: None,
        step: 0,
        item: 0,
        line: None,
        agent: agent.cloned(),
        on: Some(did.on.clone()),
        what: What::Weakened(flags::short(c)),
    };
    let seen: Vec<Seen> = checks.iter().filter(had).map(saw).collect();
    if seen.is_empty() {
        return Ok(());
    }
    flags::raise_on(tx, FlagKind::Weakened, &did.on, &did.place, (did.agents.clone(), did.runs.clone()), seen)
}
