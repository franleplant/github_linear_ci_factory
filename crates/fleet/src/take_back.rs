//! Taking back what one agent did, such as when it worked on a wrong idea for two days (FAC-36, QUAL-11). Each thing
//! goes the way it would go by itself, so nothing is erased, and it can be undone in the same way.

use crate::retire::agent;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// So far back, if nothing is said.
const WEEK: u64 = 7 * 24 * 3_600_000;
/// So many things at once.
pub const MOST: usize = 100;

/// What takes it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TakenBackBy")]
pub enum How {
    /// A merged change: a new pull request reverts it, which somebody then merges.
    Revert,
    /// An open pull request is closed.
    Close,
    /// A ticket that it made is cancelled.
    Cancel,
    /// A ticket that it closed is opened again.
    Reopen,
    /// A document or a ticket says again what it said before.
    GoBack,
    /// A document that it began is put away.
    PutAway,
    /// A saved fact is retired.
    Retire,
    /// A ticket that it changed, and that cannot be put back by itself, so a person has to look.
    Look,
}
/// One thing that an agent did, and what stands against taking it back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MadeByAgent")]
pub struct Thing {
    /// The object, such as `pull:12`.
    pub about: String,
    pub title: String,
    pub how: How,
    pub at: u64,
    /// Why it cannot be taken back here. Then it is not among what can be chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cannot: Option<String>,
    /// Later changes of others on the same lines, which is why it cannot be reverted by itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub built_on: Vec<String>,
    /// It goes only together with this: a later change on the same lines, or for a finished ticket the change that
    /// finished it. If that goes without the ticket, the ticket opens again once the change is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<String>,
    /// An open pull request takes it back already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_by: Option<String>,
    /// Who works on this ticket now. They stop, or are told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_by: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AllMadeByAgent")]
pub struct Things {
    /// The latest first.
    pub things: Vec<Thing>,
    /// So many messages and comments it wrote. They stay.
    pub messages: u64,
    /// It did more than was looked through. Ask for a shorter time.
    pub more: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MadeIn")]
pub struct MadeIn {
    pub agent: String,
    /// Milliseconds since 1970. The last 7 days if left out.
    #[serde(default)]
    pub since: Option<u64>,
}
operation!(Made: MadeIn => Things, "fleet.made", "What an agent made and changed", "What an agent made and changed since a time, as far as you can see it: merged and open pull requests, tickets it made, closed or edited, documents and saved facts. Says how each is taken back, and what stands against it, such as a later change of somebody else. Take some or all of it back with fleet.take_back.");
impl Query for Made {
    fn run(v: &View, i: MadeIn) -> Result<Things, Fault> {
        let agent = agent(v, &i.agent)?;
        let since = i.since.unwrap_or_else(|| v.now().saturating_sub(WEEK));
        (v.service::<Undoing>()?.made)(v, &agent, since)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TakeWorkBackIn")]
pub struct TakeBackIn {
    pub agent: String,
    /// What goes, as `about` of fleet.made, such as `pull:12` or `ticket:k3f9`. At most 100.
    pub things: Vec<String>,
    /// Why. It stands on everything that is taken back.
    pub reason: String,
    /// As in fleet.made.
    #[serde(default)]
    pub since: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkTakenBack")]
pub struct TookBack {
    /// New pull requests that revert merged changes. The changes stay until these are merged.
    pub pulls: Vec<String>,
    /// So many other things are taken back already.
    pub done: u64,
}
operation!(TakeBack: TakeBackIn => TookBack, "fleet.take_back", "Take back what an agent did", "Takes back what you choose of what an agent made and changed, for one reason. Merged changes get a pull request each that reverts them, open ones are closed, tickets it made are cancelled, also those that such a change finished, and those it closed are opened again, documents and tickets go back to their text from before, and saved facts are retired. All of it happens, or none. Nothing is erased. Only a person does this. Read fleet.made first.");
impl Command for TakeBack {
    fn run(tx: &mut Tx, i: TakeBackIn) -> Result<TookBack, Fault> {
        let me = tx.actor().member.clone();
        if tx.actor().run.is_some() || !tx.get::<Member>(&me)?.is_some_and(|m| m.is_active_person()) {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person takes back what an agent did. Say in a comment what should go, and why.",
            ));
        }
        let agent = agent(tx, &i.agent)?;
        let chosen: BTreeSet<String> = i.things.into_iter().collect();
        if chosen.is_empty() || chosen.len() > MOST {
            return Err(Fault::invalid(format!("Choose between 1 and {MOST} things.")));
        }
        let reason = i.reason.trim();
        if reason.is_empty() || reason.len() > 2000 {
            return Err(Fault::invalid(
                "Say why it goes, in at most 2,000 bytes. It stands on everything that is taken back.",
            ));
        }
        let since = i.since.unwrap_or_else(|| tx.now().saturating_sub(WEEK));
        let (made, undo) = tx.service::<Undoing>().map(|u| (u.made, u.undo))?;
        let mut things = made(tx, &agent, since)?.things;
        things.retain(|t| chosen.contains(&t.about));
        if things.len() < chosen.len() {
            return Err(Fault::conflict(
                "Some of these are not there any more, or somebody took them back a moment ago. Read fleet.made again and choose among those.",
            ));
        }
        if let Some((t, why)) = things.iter().find_map(|t| t.cannot.as_ref().map(|why| (t, why))) {
            return Err(Fault::conflict(format!("“{}” cannot be taken back here. {why} Leave it out.", t.title)));
        }
        if let Some(t) = things.iter().find(|t| t.taken_by.is_some()) {
            return Err(Fault::conflict(format!(
                "An open pull request takes “{}” back already. Merge that one.",
                t.title
            )));
        }
        let alone = things.iter().find(|t| t.with.as_ref().is_some_and(|w| !chosen.contains(w)));
        if let Some(t) = alone.filter(|t| t.how == How::Cancel) {
            return Err(Fault::conflict(format!(
                "“{}” is done, by {}. Take that back with it, or leave the ticket out.",
                t.title,
                t.with.as_deref().unwrap_or_default()
            )));
        }
        if let Some(t) = alone {
            return Err(Fault::conflict(format!(
                "“{}” goes only together with {}, which came later and is on the same lines. Choose both, or neither.",
                t.title,
                t.with.as_deref().unwrap_or_default()
            )));
        }
        undo(tx, &agent, &things, reason, since)
    }
}
type Undo = fn(&mut Tx, &Member, &[Thing], &str, u64) -> Result<TookBack, Fault>;
/// How the areas find and undo what an agent did. `crates/app` fills it in.
pub struct Undoing {
    pub made: fn(&View, &Member, u64) -> Result<Things, Fault>,
    pub undo: Undo,
}
