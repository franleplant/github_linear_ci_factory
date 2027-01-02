//! Tickets that agents make for their own steps (TKT-19).

use crate::links::{On, refresh, ripple};
use crate::model::*;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What is left of a temporary ticket on its parent once it is removed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StepDone {
    pub parent: String,
    pub team: String,
    pub ticket: String,
    pub title: String,
    pub category: Category,
    /// What was learned or done, from its last note.
    pub outcome: String,
    pub removed_at: u64,
}
impl Record for StepDone {
    const TABLE: &'static str = "ticket_step";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.parent.clone(), self.ticket.clone())
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
}

/// Rings when a temporary ticket's time is over.
pub fn over(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["ticket"].as_str().unwrap_or_default().to_owned();
    let Some(t) = tx.get::<Ticket>(&id)?.filter(|t| t.temporary_until.is_some_and(|u| u <= tx.now())) else {
        return Ok(());
    };
    // Parts of its own go up to its parent.
    for mut c in tx.by::<Ticket>("parent", &(&id,), None, usize::MAX)?.items {
        c.parent.clone_from(&t.parent);
        tx.put(&c)?;
    }
    if let Some(p) = t.parent.as_ref().map(|p| tx.get::<Ticket>(p)).transpose()?.flatten() {
        let note = tx.list::<Note>(&(&id,), None, 1)?.items.pop();
        let outcome = note.map(|n| [n.findings, n.progress].into_iter().find(|s| !s.is_empty()).unwrap_or(n.next));
        tx.put(&StepDone {
            parent: p.id.clone(),
            team: p.team.clone(),
            ticket: id.clone(),
            title: t.title.clone(),
            category: t.category,
            outcome: outcome.or(t.reason.clone()).unwrap_or_default().chars().take(500).collect(),
            removed_at: tx.now(),
        })?;
        let e = said::StepRemoved { ticket: p.id.clone(), step: id.clone() };
        tx.emit(&p.scope(), &p.subject(), &e)?;
    }
    let blocked: Vec<Block> = tx.by::<Block>("blocker", &(&id,), None, usize::MAX)?.items;
    for b in tx.list::<Block>(&(&id,), None, usize::MAX)?.items.iter().chain(&blocked) {
        tx.remove(b)?;
    }
    let back = tx.by::<Relation>("other", &(&id,), None, usize::MAX)?.items;
    for r in tx.list::<Relation>(&(&id,), None, usize::MAX)?.items.iter().chain(&back) {
        tx.remove(r)?;
    }
    for a in tx.list::<Await>(&(&id,), None, usize::MAX)?.items {
        tx.remove(&a)?;
    }
    for n in tx.list::<Note>(&(&id,), None, usize::MAX)?.items {
        tx.remove(&n)?;
    }
    crate::wording::removed(tx, &id)?;
    for d in tx.by::<Ticket>("duplicate", &(&id,), None, usize::MAX)?.items {
        ripple(tx, On::Ticket(d.id))?;
    }
    crate::shaken::settled(tx, &mut t.clone())?;
    tx.remove(&t)?;
    let left: Vec<&str> = blocked.iter().map(|b| b.blocked.as_str()).chain(t.parent.as_deref()).collect();
    refresh(tx, &left)
}
