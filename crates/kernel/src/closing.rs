//! An organization that an owner is deleting (ACC-13). It stops at once: nobody can read or change
//! anything in it, and nothing in it goes on by itself. An owner can bring it back until a set time,
//! and after that nothing of it is left.

use crate::access::{Author, Scope};
use crate::op::{Fault, RefusalCode};
use crate::record::Record;
use crate::tx::State;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OrganizationClosing")]
pub struct Closing {
    pub by: Author,
    pub at: u64,
    /// Until then an owner can bring it back.
    pub until: u64,
    /// It is being erased, so nobody can bring it back any more.
    #[serde(default)]
    pub over: bool,
}
impl Record for Closing {
    const TABLE: &'static str = "organization_closing";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// The only work that still goes on: telling the accounts of its people about it.
pub(crate) const STILL: &str = "membership.copy";

/// What closes one.
pub(crate) const CLOSES: &str = "access.delete_organization";

pub(crate) fn closing(state: &State) -> Result<Option<Closing>, Fault> {
    state.get::<Closing>(&())
}
pub(crate) fn refuse_if_closing(state: &State) -> Result<(), Fault> {
    let Some(c) = closing(state)? else { return Ok(()) };
    let why = "This organization is being deleted. Until it is gone, an owner can restore it from the list of their organizations.";
    Err(Fault::refuse(RefusalCode::Forbidden, why).with(json!({ "restorable_until": c.until })))
}
