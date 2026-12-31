//! Which agents at work read what somebody writes in a conversation (FAC-7).

use crate::objects::Objects;
use crate::reading::operation;
use crate::spot;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::marker::PhantomData;

/// An agent that works on what a conversation is about, or did.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "HearsYou")]
pub struct Hears {
    pub agent: String,
    pub run: String,
    /// If not, its work here is over, and it reads only what names it.
    pub at_work: bool,
    /// It reads what you write here with its next step, unless you name somebody. If not, you may not steer it.
    pub reads: bool,
    /// How many of your messages it has not read yet.
    pub unread: u64,
    /// When it last read one of yours.
    pub read_at: Option<u64>,
}

operation!(WhoHears: WhoHearsIn => WhoHearsOut, "chat.hears", "Agents that hear you", "Which agents work or worked on the ticket or run of a conversation, whether they read what you write there without being named, and when they last did.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhoHearsIn {
    /// An object such as `ticket:k3f9` or `run:` with an identifier, or `thread:…`.
    pub conversation: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhoHearsOut {
    pub agents: Vec<Hears>,
}
impl<O: Objects> Query for WhoHears<O> {
    fn run(v: &View, i: WhoHearsIn) -> Result<WhoHearsOut, Fault> {
        let s = spot::spot::<O>(v, v.actor(), &i.conversation)?;
        Ok(WhoHearsOut { agents: O::hears(v, &s.id, &s.place)? })
    }
}
