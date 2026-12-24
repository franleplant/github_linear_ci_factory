//! What the queue asks of whatever runs checks. Areas do not depend on each other, so `crates/app`
//! fills these in. Each is called as the system.

use crate::model::Case;
use kernel::*;
pub use rules::queue::Repeat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A run that ended, and the version it ran on.
#[derive(Clone, Debug, PartialEq)]
pub struct Ended {
    pub repo: String,
    pub commit: String,
    /// Checks it was to give and said nothing about, because it was stopped or did not get there.
    pub silent: Vec<String>,
}

/// How far the workflows of a repository are with a check that a branch asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "QueueCheckGiven")]
pub enum Gives {
    /// No workflow has it.
    Nothing,
    /// One has it, and is a draft or paused.
    Off,
    /// One that is on has it, and does not start for the queue.
    NotForQueue,
    Ready,
}

/// The new run, or why there is none.
type Again = Result<Result<String, String>, Fault>;
type Repeats = Result<Vec<(Case, Repeat)>, Fault>;

#[derive(Clone, Copy)]
pub struct Others {
    /// What became of a run that ended. Nothing if it was not about an exact version.
    pub ended: fn(&View, run: &str) -> Result<Option<Ended>, Fault>,
    /// Starts a run again on the same version, together with the cases that failed. Gives the new
    /// run, or why it cannot.
    pub again: fn(&mut Tx, run: &str) -> Again,
    /// Stops whatever still runs for a version that is not needed any more.
    pub stop: fn(&mut Tx, repo: &str, commit: &str) -> Result<(), Fault>,
    /// What all runs on a version cost so far, in millionths of a dollar.
    pub cost: fn(&View, repo: &str, commit: &str) -> Result<u64, Fault>,
    /// Whether a run tried again everything that failed before for a pull request, in the workflow
    /// it is a run of (MQ-5). Nothing, if nothing failed there.
    pub covers: fn(&View, run: &str, pull: u64) -> Result<Option<bool>, Fault>,
    /// What failed before for a pull request in the workflow of this run, or earlier in this very
    /// run, and what the run did with it. `check` is one that the run just gave.
    pub repeated: fn(&View, run: &str, check: &str, pull: u64) -> Repeats,
    /// The runs on a version, by identifier.
    pub runs: fn(&View, repo: &str, commit: &str) -> Result<Vec<String>, Fault>,
    /// Whether any of them has not ended.
    pub busy: fn(&View, repo: &str, commit: &str) -> Result<bool, Fault>,
    /// Whether a workflow gives this check for a version that the queue tests.
    pub gives: fn(&View, repo: &str, commit: &str, check: &str) -> Result<Gives, Fault>,
}
impl Default for Others {
    /// Checks come from elsewhere, and nothing can be started or stopped.
    fn default() -> Self {
        Others {
            ended: |_, _| Ok(None),
            again: |_, _| Ok(Err("Nothing here can run it again.".into())),
            stop: |_, _, _| Ok(()),
            cost: |_, _, _| Ok(0),
            covers: |_, _, _| Ok(None),
            repeated: |_, _, _, _| Ok(vec![]),
            runs: |_, _, _| Ok(vec![]),
            busy: |_, _, _| Ok(false),
            gives: |_, _, _, _| Ok(Gives::Ready),
        }
    }
}
pub(crate) fn others(v: &View) -> Result<Others, Fault> {
    v.service::<Others>().copied()
}
