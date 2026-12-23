//! Letting a workflow publish what it read in a restricted place (FAC-27). The kernel asks for the
//! record that is kept here whenever a run puts something elsewhere.

use crate::model::PublishingSet;
use crate::ops::{operation, workflow};
use kernel::access::Place;
use kernel::op::RefusalCode;
use kernel::reads::Publishing;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What stands for every service outside Plumbline.
const OUTSIDE: &str = "outside";

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Allow>().query::<Allowed>()
}

operation!(Allow: AllowIn => PublishingOut, "workflows.allow_publishing", "Allow publishing", "Lets one workflow put what it reads in a restricted place where people can see it who cannot read that place, or stops letting it. For whoever manages the restricted place.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AllowPublishingIn")]
pub struct AllowIn {
    /// The restricted place it reads, such as `repo:web` or `team:core`.
    pub from: Scope,
    pub workflow: String,
    /// The place it may publish to. Write `outside` for services outside Plumbline.
    pub to: Scope,
    /// Leave it out to allow it, and give false to stop allowing it.
    #[serde(default = "yes")]
    pub allowed: bool,
}
fn yes() -> bool {
    true
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PublishingOut {
    /// The workflows that may publish what they read here, and where.
    pub items: Vec<PublishingItem>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PublishingItem {
    pub workflow: String,
    /// Left out if you cannot see the workflow.
    pub workflow_name: Option<String>,
    pub to: Scope,
    /// Left out if you cannot see the place, and for services outside Plumbline.
    pub to_name: Option<String>,
    pub by: kernel::Author,
    pub at: u64,
}
fn of(v: &View, from: &Scope) -> Result<PublishingOut, Fault> {
    let mut items = Vec::new();
    for p in v.list::<Publishing>(&(&from.0,), None, usize::MAX)?.items {
        items.push(PublishingItem {
            workflow_name: v.get::<crate::model::Workflow>(&p.workflow)?.map(|w| w.name),
            to_name: v.get::<Place>(&p.to.0)?.map(|p| p.name),
            workflow: p.workflow,
            to: p.to,
            by: p.by,
            at: p.at,
        });
    }
    Ok(PublishingOut { items })
}
impl Command for Allow {
    fn run(tx: &mut Tx, i: AllowIn) -> Result<PublishingOut, Fault> {
        tx.require(&i.from, Level::Manage)?;
        if tx.actor().run.is_some() {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "A run cannot decide what a workflow may publish. Ask a person who manages the place it reads.",
            ));
        }
        if i.from == i.to {
            return Err(Fault::invalid(
                "What a workflow reads in a place can always go back there. Choose another place.",
            ));
        }
        let key = (i.from.0.clone(), i.workflow.clone(), i.to.0.clone());
        let old = tx.get::<Publishing>(&key)?;
        match old {
            // Also when the workflow or the place is gone by now.
            Some(p) if !i.allowed => tx.remove(&p)?,
            None if i.allowed => {
                let w = workflow(tx, &i.workflow)?;
                if i.to.0 != OUTSIDE && tx.get::<Place>(&i.to.0)?.is_none() {
                    return Err(Fault::not_found("such place to publish to"));
                }
                let by = tx.actor().author();
                tx.put(&Publishing { from: i.from.clone(), workflow: w.id, to: i.to.clone(), by, at: tx.now() })?;
            }
            _ => return of(tx, &i.from),
        }
        let set = PublishingSet { workflow: i.workflow, to: i.to, allowed: i.allowed };
        tx.emit(&i.from, &i.from.0, &set)?;
        of(tx, &i.from)
    }
}

operation!(Allowed: AllowedIn => PublishingOut, "workflows.publishing", "Allowed publishing", "The workflows that may put what they read in a place where people can see it who cannot read that place.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PublishingIn")]
pub struct AllowedIn {
    /// The place they read, such as `repo:web` or `team:core`.
    pub from: Scope,
}
impl Query for Allowed {
    fn run(v: &View, i: AllowedIn) -> Result<PublishingOut, Fault> {
        v.require(&i.from, Level::Read)?;
        of(v, &i.from)
    }
}
