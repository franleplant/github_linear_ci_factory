//! Sorting what happened into inboxes.

use crate::follow;
use crate::model::Sorted;
use kernel::tx::Happened;
use kernel::*;

/// Objects that belong together, such as decisions that ask the same.
pub type Groups = Vec<Vec<String>>;

/// What the inbox needs to know about the other areas. `crates/app` fills it in.
pub struct Sources {
    /// Decides who is told of an event, or that something is dealt with.
    pub hear: fn(&mut Tx, &Happened) -> Result<(), Fault>,
    /// What an object is called, for whoever asks. Nothing if they cannot see it.
    pub title: fn(&View, &str) -> Result<Option<String>, Fault>,
    /// Whether an object is over: merged, done, decided, or closed in any other way.
    pub is_over: fn(&View, &str) -> Result<bool, Fault>,
    /// Which of these objects are the same question, each group of them together, the one that was
    /// asked first ahead.
    pub same: fn(&View, &[String]) -> Result<Groups, Fault>,
    /// The same, for those that only read alike and each want an answer of their own.
    pub sounds_same: fn(&View, &[String]) -> Result<Groups, Fault>,
    /// What an object is in, from small to large: a ticket's project, a run's workflow. Its
    /// repository is known already.
    pub around: fn(&View, &str) -> Result<Vec<String>, Fault>,
    /// The files that an object changes, for those who follow a path.
    pub paths: fn(&View, &str) -> Result<Vec<String>, Fault>,
}

/// The name of the inbox among those who follow the log.
pub const NAME: &str = "inbox";

pub(crate) fn wants(_: &View, e: &Event) -> Result<bool, Fault> {
    Ok(!e.kind.starts_with("inbox."))
}
/// Sorts one event into the inboxes of those it concerns.
pub(crate) fn hear(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    // Before the inbox followed the log as every area does, it kept its own position.
    if tx.get::<Sorted>(&())?.is_some_and(|s| h.seq <= s.seq) {
        return Ok(());
    }
    follow::took_part(tx, h)?;
    (tx.service::<Sources>()?.hear)(tx, h)?;
    // After what is over was cleared away, because some want to be reminded of just that.
    crate::saved::happened(tx, h)
}
