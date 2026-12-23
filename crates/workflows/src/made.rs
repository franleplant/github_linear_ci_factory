//! What a run made and what it changed, such as tickets, pull requests and messages (WF-14).

use crate::model::Run;
use crate::ops::{may_know, operation};
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>().reaction(on_event)
}

/// What people know by a page of its own. Runs, questions and deployments are shown at their steps.
const KINDS: &[&str] = &[
    "agent",
    "channel",
    "claim",
    "document",
    "initiative",
    "message",
    "project",
    "pull",
    "release",
    "repo",
    "ticket",
    "workflow",
];
const NEW: &[&str] = &["added", "created", "posted", "published"];

/// Something that a run made or changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MadeByRun")]
pub struct Made {
    pub run: String,
    /// Such as `ticket:k3f9`.
    pub subject: String,
    pub place: Scope,
    /// Whether the run made it. Otherwise it was there before, and the run did something to it.
    pub new: bool,
    /// What the run did to it, as kinds of events, each named once.
    pub did: Vec<String>,
    pub at: u64,
}
impl Record for Made {
    const TABLE: &'static str = "workflow_made";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.subject.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let Some(run) = tx.actor().run.clone() else { return Ok(()) };
    if !e.subject.split_once(':').is_some_and(|(kind, _)| KINDS.contains(&kind)) {
        return Ok(());
    }
    let new = e.kind.rsplit_once('.').is_some_and(|(_, what)| NEW.contains(&what));
    tx.as_system("what a run did is noted where it did it, and shown to those who can see that place", |tx| {
        let key = (run, e.subject.clone());
        let mut m = match tx.get::<Made>(&key)? {
            Some(m) => m,
            None => Made { run: key.0, subject: key.1, place: e.scope.clone(), new, did: Vec::new(), at: tx.now() },
        };
        if m.did.contains(&e.kind) && m.place == e.scope {
            return Ok(());
        }
        // It may have moved since.
        m.place = e.scope.clone();
        if !m.did.contains(&e.kind) {
            m.did.push(e.kind.clone());
        }
        tx.put(&m)
    })
}

operation!(List: ListIn => Page<Made>, "runs.made", "What a run made", "The tickets, pull requests, messages and other things that a run made or changed, as far as you can see them.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MadeByRunIn")]
pub struct ListIn {
    pub run: String,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Made>, Fault> {
        let r = v.get::<Run>(&i.run)?.ok_or_else(|| Fault::not_found("such run"))?;
        may_know(v, &r.id)?;
        v.list(&(&r.id,), i.after.as_deref(), 100)
    }
}
