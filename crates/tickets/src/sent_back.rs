//! What someone said was wrong when they opened a ticket again that an agent had finished. The ticket keeps
//! only the latest reason, and whoever says the same of several can say it once for all agents (FAC-32).

use crate::model::{Category, Ticket};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SentBack {
    pub ticket: String,
    pub team: String,
    /// The agent that had finished it, and the run it did that in.
    pub did: Author,
    pub by: Author,
    pub at: u64,
    pub why: String,
    /// When it had been finished. Before the agent heard of something, it could not have heeded that.
    #[serde(default)]
    pub done_at: u64,
}
impl Record for SentBack {
    const TABLE: &'static str = "ticket_sent_back";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        // Latest first.
        (self.ticket.clone(), u64::MAX - self.at)
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![record::index("latest", (u64::MAX - self.at,))]
    }
}
/// Call before the ticket is opened again, or given again after its agent said that it was done.
pub(crate) fn note(tx: &mut Tx, t: &Ticket, why: &str) -> Result<(), Fault> {
    let finished = t.word.as_ref().filter(|_| t.category == Category::Done).map(|w| w.by.clone());
    let given = tx.as_system("only whose work it is", |tx| crate::given::of(tx, &t.id))?;
    let handed_in = given.filter(|g| g.is_handed_in(t));
    let done_at = handed_in.as_ref().and_then(|g| g.ended).or(t.closed_at);
    let Some(did) = finished.or(handed_in.map(|g| Author { member: g.agent, client: None, run: g.run })) else {
        return Ok(());
    };
    let (by, at) = (tx.actor().author(), tx.now());
    tx.put(&SentBack {
        ticket: t.id.clone(),
        team: t.team.clone(),
        did,
        by,
        at,
        why: why.to_owned(),
        done_at: done_at.unwrap_or(at),
    })
}
/// The agent whose work on a ticket someone can speak of: the one that finished it, or that had it before
/// someone opened it again.
pub fn whose(v: &View, t: &Ticket) -> Result<Option<Author>, Fault> {
    if let Some(w) = t.word.as_ref().filter(|_| t.category == Category::Done) {
        return Ok(Some(w.by.clone()));
    }
    before(v, t)
}
/// The agent that had finished a ticket which is open again.
pub(crate) fn before(v: &View, t: &Ticket) -> Result<Option<Author>, Fault> {
    if t.category.is_closed() {
        return Ok(None);
    }
    Ok(v.list::<SentBack>(&(&t.id,), None, 1)?.items.pop().map(|s| s.did))
}
