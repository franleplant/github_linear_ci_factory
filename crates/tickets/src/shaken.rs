//! Finished work whose ground gave way: something that it waited on, and was built on, is opened again
//! (PLAN-8, PLAN-10). Nobody can tell from here whether it still holds, so its ticket says so until a person
//! has looked, and whoever gave the ticket out hears of it.

use crate::model::{Block, Category, Ticket, said};
use crate::{given, links};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What a finished ticket was built on was opened again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Shaken {
    /// The ticket that was opened again.
    pub on: String,
    pub at: u64,
    /// The person who hears of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tells: Option<String>,
}

/// Whoever finished it, if that is a person. Otherwise whoever answers for the agent's work on it.
fn tells(v: &View, t: &Ticket) -> Result<Option<String>, Fault> {
    let Some(who) = &t.assignee else { return crate::word::tells(v, t, "") };
    let is_person = v.get::<Member>(who)?.is_some_and(|m| m.is_active_person());
    if is_person { Ok(Some(who.clone())) } else { crate::word::tells(v, t, who) }
}

/// Marks what was finished after this ticket was, and waited on it. `closed` is when this one was finished.
/// Work further on is marked if one of those is opened again too, because until then it may well hold.
pub(crate) fn reopened(tx: &mut Tx, id: &str, closed: u64) -> Result<(), Fault> {
    tx.as_system("work that was built on it needs a look, whoever can see it", |tx| {
        let mut all = BTreeSet::new();
        for b in tx.by::<Block>("blocker", &(id,), None, usize::MAX)?.items {
            all.extend(links::family(tx, &b.blocked)?);
        }
        for other in all {
            let Some(mut t) = tx.get::<Ticket>(&other)? else { continue };
            if t.category != Category::Done || t.closed_at.is_none_or(|at| at < closed) {
                continue;
            }
            t.shaken = Some(Shaken { on: id.to_owned(), at: tx.now(), tells: tells(tx, &t)? });
            tx.put(&t)?;
            tx.emit(&t.scope(), &t.subject(), &said::Shaken { ticket: other, other: id.to_owned() })?;
        }
        Ok(())
    })
}
/// Finished tickets that this person has to look at again. The latest first.
pub fn shaken_for(v: &View, member: &str, most: usize) -> Result<Vec<Ticket>, Fault> {
    Ok(v.by::<Ticket>("built on opened again", &(member,), None, most)?.items)
}
pub(crate) fn indexes(t: &Ticket) -> Option<(&'static str, Vec<u8>)> {
    let s = t.shaken.as_ref().filter(|_| t.category == Category::Done)?;
    s.tells.as_ref().map(|m| record::index("built on opened again", (m, u64::MAX - s.at, &t.id)))
}

/// An agent that had a ticket stopped, and the ticket waits for something again. Nothing is wrong with the
/// agent, so it keeps the ticket, and begins once more when nothing holds that up. Call as the system.
pub(crate) fn waits_again(tx: &mut Tx, g: given::Given, mut t: Ticket) -> Result<(), Fault> {
    let agent = g.agent.clone();
    tx.put(&given::Given { run: None, not_started: None, ended: None, tells: None, ..g })?;
    crate::life::give_back(tx, &mut t)?;
    t.assignee = Some(agent);
    tx.put(&t)
}
