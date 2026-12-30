//! Work that agents finished before they heard a correction. It may have the same fault, and nobody would
//! look at it again because of that. It is found by the words, for a person to judge.

use crate::model::*;
use crate::ops::{CorrectionState, find, is_person, state};
use crate::told::{agents_of, told_at};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use trouble::heard::topics;

const DAYS: u64 = 28 * 24 * 3_600_000;
/// So many are shown, and can be done again at once.
const MOST: usize = 50;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EarlierIn {
    pub correction: String,
}
/// Work that an agent finished before it heard the correction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EarlierWork {
    /// Such as `ticket:k3f9`.
    pub about: String,
    pub title: String,
    pub agent: String,
    /// When it was finished, in milliseconds since 1970.
    pub at: u64,
    /// What the agent said at the end, cut short.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Earlier {
    /// Those that name what the correction is about, the latest first.
    pub items: Vec<EarlierWork>,
    /// How many were looked through. The others name nothing of it, which does not mean that they are right.
    pub looked_at: usize,
    /// There were more than were looked through or are shown.
    pub cut: bool,
}
operation!(FinishedBefore: EarlierIn => Earlier, "corrections.earlier", "Finished before a correction", "Tickets that agents finished in the 28 days before they heard a correction, and that name what it is about, so they may have the same fault. It goes by the words in the title and in what the agent said at the end, so it can miss some and be wrong. Have those that are wrong done again with corrections.redo.");
impl Query for FinishedBefore {
    fn run(v: &View, i: EarlierIn) -> Result<Earlier, Fault> {
        earlier(v, &find(v, &i.correction)?)
    }
}
fn earlier(v: &View, c: &Correction) -> Result<Earlier, Fault> {
    let nothing = Earlier { items: vec![], looked_at: 0, cut: false };
    let Some(k) = c.kept.as_ref().filter(|_| c.ended.is_none()) else { return Ok(nothing) };
    let who = match k.at {
        KeptAt::Team | KeptAt::Everyone => agents_of(v, &k.at, k.team.as_deref())?,
        KeptAt::Memory | KeptAt::Instructions => BTreeSet::from([c.agent.clone()]),
        // Whom these reached and when is not known.
        KeptAt::Guidance { .. } | KeptAt::Rule { .. } => return Ok(nothing),
    };
    let (all, mut cut) = (v.service::<Places>()?.finished)(v, &who, k.when.saturating_sub(DAYS))?;
    let about = topics(&c.text);
    // One word alone is about anything, unless the correction has no more.
    let enough = about.len().clamp(1, 2);
    let (mut items, mut looked_at) = (Vec::new(), 0);
    for w in all {
        let heard = if c.is_for_many() { told_at(v, c, &w.agent)? } else { Some(k.when) };
        if heard.is_some_and(|t| t <= w.at) {
            continue;
        }
        looked_at += 1;
        let its = topics(&format!("{}. {}", w.title, w.said.as_deref().unwrap_or_default()));
        if its.intersection(&about).count() >= enough {
            items.push(w);
        }
    }
    cut |= items.len() > MOST;
    items.truncate(MOST);
    Ok(Earlier { items, looked_at, cut })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RedoIn {
    pub correction: String,
    /// Finished tickets that have the fault, such as `ticket:k3f9`.
    pub work: Vec<String>,
}
operation!(Redo: RedoIn => Earlier, "corrections.redo", "Have it done again", "Opens these finished tickets again with the text of a correction as the reason, and gives each back to the agent that had it. Answers with what is left of corrections.earlier. Needs write access to each ticket.");
impl Command for Redo {
    fn run(tx: &mut Tx, i: RedoIn) -> Result<Earlier, Fault> {
        if !is_person(tx)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person can have work done again because of a correction. An agent opens a ticket again with tickets.reopen.",
            ));
        }
        let c = find(tx, &i.correction)?;
        if state(tx, &c)? != CorrectionState::Holds {
            return Err(Fault::conflict("This correction does not hold, so the work would be done the same again."));
        }
        let work: BTreeSet<String> = i.work.into_iter().collect();
        if work.is_empty() || work.len() > MOST {
            return Err(Fault::invalid(format!("Choose between one and {MOST} finished tickets.")));
        }
        let redo = tx.service::<Places>()?.redo;
        for about in &work {
            redo(tx, about, &c.text)?;
        }
        earlier(tx, &c)
    }
}
