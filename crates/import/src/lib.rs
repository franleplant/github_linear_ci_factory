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

pub mod fetch;
pub mod item;
pub mod model;
pub mod ops;
pub mod read;
pub mod services;
pub mod step;
pub mod write;

use item::{Item, What};
use kernel::*;
use serde_json::Value;

pub fn register(r: Registry) -> Registry {
    ops::register(r)
        .event::<model::Moved>()
        .effect(read::READ, read::on_read)
        .effect(fetch::FETCH, fetch::on_fetched)
        .effect(write::WRITE, |_, _, _| Ok(()))
        .effect(write::ACCEPT, |_, _, _| Ok(()))
        .worker("imports: reading", read::work)
        .worker("imports: files", fetch::work)
        .worker("imports: writing", write::work)
        .worker("imports: accepting", write::accepting)
        .timer(step::LOOK, step::look)
        .timer(step::SWEEP, step::sweep)
        .effect(step::SEND, step::on_sent)
        .worker("imports: sending", step::work)
        .reaction(|tx, e| tx.as_system("an import that is kept in step", |tx| step::noticed(tx, e)))
}

/// How items become things here. Always called as the system, for an import that an administrator
/// started.
pub trait Target: Send + Sync {
    /// The item in the words of the area it goes to, field by field. A refusal says why it cannot
    /// come along.
    fn map(&self, tx: &mut Tx, to: &write::Into, item: &Item) -> Result<Value, Fault>;
    /// Makes a team with this name for what is imported, and says what its address has.
    fn team(&self, tx: &mut Tx, name: &str) -> Result<String, Fault>;
    /// What was made of an item before, in the same fields. Nothing if it is gone.
    fn now(&self, v: &View, what: What, subject: &str) -> Result<Option<Value>, Fault>;
    /// Makes it, or changes what was made before. Gives what it is called here, such as `ticket:k3f9`.
    /// `read` is when it began there, and what was read, unless a person decides about it later.
    fn save(
        &self,
        tx: &mut Tx,
        to: &write::Into,
        what: What,
        read: (u64, Option<&item::Data>),
        old: Option<&str>,
        new: Value,
    ) -> Result<String, Fault>;
    /// Takes away what was made of an item that is no longer there. False if it stays.
    fn remove(&self, tx: &mut Tx, what: What, subject: &str) -> Result<bool, Fault>;
    /// The place and the exact content of what was made, if it holds any that needs accepting.
    fn content(&self, v: &View, what: What, subject: &str) -> Result<Option<(Scope, trust::Origin)>, Fault>;
    /// The same for code: branches, tags, and the commits of pull requests that merged, as an import
    /// left them, if nobody moved them after `until`.
    fn code(&self, v: &View, subject: &str, until: u64) -> Result<Vec<(Scope, trust::Origin)>, Fault>;
    /// Whether what cannot be read item by item is here, such as the commits of a repository.
    fn ready(&self, tx: &mut Tx, to: &write::Into) -> Result<Ready, Fault>;
    /// Keeps what is not read item by item in step as well, such as branches.
    fn begin(&self, tx: &mut Tx, to: &write::Into) -> Result<(), Fault>;
    /// All of it was written, or it is not kept in step any more.
    fn done(&self, tx: &mut Tx, to: &write::Into) -> Result<(), Fault>;
    /// What an event is about that is there or belongs there, when both are kept in step.
    fn concerns(&self, v: &View, to: &write::Into, e: &Event) -> Result<Vec<String>, Fault>;
    /// What to do there so that it says the same in these fields. Takes out those that have no
    /// place there.
    fn change(
        &self,
        v: &View,
        to: &write::Into,
        what: What,
        subject: &str,
        fields: &mut serde_json::Map<String, Value>,
        new: bool,
    ) -> Result<services::send::Telling, Fault>;
    /// The member who has this address, looked up in the log of the accounts.
    fn account(&self, v: &View, email: &str) -> Result<Option<String>, Fault>;
}
pub enum Ready {
    Yes,
    /// Not yet, and what is in the way, if anything is.
    No(Option<String>),
}
/// What the engine is given.
pub struct Targets(pub Box<dyn Target>);
