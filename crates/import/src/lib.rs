//! Bringing in what an organization has in other services (ADM-4, ADM-6).
//!
//! An import first reads everything there and keeps it as [`item::Item`]s, which say the same
//! thing for every service. Nothing is written yet, so people can look at what would arrive, who
//! wrote it and what cannot come along. Then it writes a few at a time, each few in one commit with
//! how far it is, so it can stop at any point and go on from there.
//!
//! What became of each item is remembered in [`model::Arrived`]. Repeating an import finds it there
//! and changes it instead of adding it again, and never writes over what somebody changed here:
//! that is a [`model::Conflict`] for a person.
//!
//! This crate knows no other area. How an item becomes a ticket or a message is a [`Target`], which
//! the `app` crate gives.

pub mod item;
pub mod model;
pub mod ops;
pub mod read;
pub mod services;
pub mod write;

use item::{Item, What};
use kernel::*;
use serde_json::Value;

pub fn register(r: Registry) -> Registry {
    ops::register(r)
        .event::<model::Moved>()
        .effect(read::READ, read::on_read)
        .effect(write::WRITE, |_, _, _| Ok(()))
        .effect(write::ACCEPT, |_, _, _| Ok(()))
        .worker("imports: reading", read::work)
        .worker("imports: writing", write::work)
        .worker("imports: accepting", write::accepting)
}

/// How items become things here. Always called as the system, for an import that an administrator
/// started.
pub trait Target: Send + Sync {
    /// The item in the words of the area it goes to, field by field. A refusal says why it cannot
    /// come along.
    fn map(&self, tx: &mut Tx, to: &write::Into, item: &Item) -> Result<Value, Fault>;
    /// What was made of an item before, in the same fields. Nothing if it is gone.
    fn now(&self, v: &View, what: What, subject: &str) -> Result<Option<Value>, Fault>;
    /// Makes it, or changes what was made before. Gives what it is called here, such as `ticket:k3f9`.
    /// `at` is when it began there.
    fn save(
        &self,
        tx: &mut Tx,
        to: &write::Into,
        what: What,
        at: u64,
        old: Option<&str>,
        new: Value,
    ) -> Result<String, Fault>;
    /// Takes away what was made of an item that is no longer there. False if it stays.
    fn remove(&self, tx: &mut Tx, what: What, subject: &str) -> Result<bool, Fault>;
    /// The place and the exact content of what was made, if it holds any that needs accepting.
    fn content(&self, v: &View, what: What, subject: &str) -> Result<Option<(Scope, trust::Origin)>, Fault>;
    /// The member who has this address, looked up in the log of the accounts.
    fn account(&self, v: &View, email: &str) -> Result<Option<String>, Fault>;
}
/// What the engine is given.
pub struct Targets(pub Box<dyn Target>);
