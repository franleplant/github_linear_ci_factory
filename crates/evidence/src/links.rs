//! What this area needs from others. `crates/app` fills it in, so that no area depends on another.

use crate::model::{Said, Strength};
use kernel::tx::Page;
use kernel::{Fault, Tx, View};
use objects::{Oid, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub struct Repository {
    pub id: String,
    pub name: String,
    pub default_branch: String,
    /// What the default branch points at. Absent while nothing was pushed.
    pub head: Option<Oid>,
}

/// A repository in a list.
pub struct Named {
    pub id: String,
    pub name: String,
}

/// Where a change is on its way to being merged, which decides what its evidence has to describe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "JudgedStage")]
pub enum Stage {
    /// Its own version, or that merged with the branch as it is now.
    #[default]
    Proposed,
    /// It is about to wait in the merge queue. What supports it also has to last until it lands.
    Entering,
    /// The merge queue tests it as `together`. What a run can repeat has to be about that. Reviews
    /// and recordings carry over from its own version (MQ-2).
    Tested,
}

/// Two versions of a repository to compare, usually those of a pull request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "JudgedChange")]
pub struct Change {
    /// Such as `pull:12`, or `compare:…` when there is no pull request.
    pub subject: String,
    pub repo: String,
    /// Where they part. Absent when everything is new.
    pub base: Option<Oid>,
    pub head: Oid,
    /// What it goes into: the tip of that branch, by whose settings files it is judged (CODE-17).
    pub target: Option<Oid>,
    /// A commit with the files as they would be once merged, if that was tried. Checks run on it, so
    /// what they say about it counts for this version of the change as well.
    #[serde(default)]
    pub together: Option<Oid>,
    #[serde(default)]
    pub stage: Stage,
    /// Everyone who contributed to it, who therefore cannot review it (PR-6).
    pub producers: Vec<String>,
    /// It has not been merged or closed.
    pub open: bool,
}

/// An acceptance criterion of a ticket that a change addresses.
pub struct Criterion {
    pub ticket: String,
    pub id: String,
    pub text: String,
}

/// Whose evidence counts for an unfinished ticket.
pub struct Counting {
    pub criteria: Vec<Criterion>,
    /// The subjects of its pull requests that are open, or merged since it was last reopened.
    pub changes: Vec<String>,
}

/// What a change does, for rules that ask for evidence of some changes only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "KindOfChange")]
pub enum Does {
    PublicInterface,
    StoredData,
    Permissions,
    Dependencies,
    Configuration,
    Cost,
    /// It touches code that the repository marks as critical.
    CriticalCode,
}

/// Evidence that a branch's rules require of a change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidenceDemanded")]
pub struct Demand {
    /// The rule it is in.
    pub rule: String,
    /// Only for changes to these paths. All changes, if empty.
    pub paths: Vec<String>,
    /// Only for changes that do one of these. All changes, if empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<Does>,
    /// At least one claim supported at this level or a stronger one.
    pub at_least: Strength,
    /// Also a recording or picture of the same thing before and after.
    pub before_and_after: bool,
}

/// Something that may be affected by a change, by name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AffectedPlace")]
pub struct Affected {
    /// Such as `repo:k3f9` or `team:core`.
    pub place: String,
    pub name: String,
    pub why: String,
}

/// Code that the repository marks as critical and that a change adds to, alters or takes away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marked {
    pub path: String,
    /// What is marked, if it is a name.
    pub name: Option<String>,
    /// From one to another, both included. The whole file, if absent.
    pub lines: Option<(u32, u32)>,
    /// None of it is left, and the lines are those it had before.
    pub gone: bool,
    pub why: String,
}

/// What came after a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Since {
    /// It is not merged. The subjects of pull requests that go into its branch, as far as the reader
    /// may see them.
    Waiting(Vec<String>),
    /// It landed as one commit, and its branch is at another now, or at the same.
    Merged { landed: Oid, tip: Oid },
    /// Its branch is gone.
    Unknown,
}

/// What is behind something that was made from changes, such as a deployment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Behind {
    /// The runs whose tools speak about it.
    pub runs: Vec<String>,
    /// The subjects of the pull requests in it, newest first, as far as the reader may see them.
    pub changes: Vec<String>,
}

/// Who wrote a line of code, and the change that brought it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestWrittenIn")]
pub struct Wrote {
    pub commit: String,
    /// The name in the commit.
    pub name: String,
    /// It is new in the change that is looked at.
    pub here: bool,
    /// The pull request, such as `pull:12`, if one brought it and the reader may see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Who opened that pull request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<kernel::Author>,
    /// The people who approved it.
    pub approved_by: Vec<kernel::Author>,
}

type Answer<T> = Result<T, Fault>;
/// The name of a test, and who set it aside and why.
type SetAside = (String, Said);

/// All of these read with the rights of whoever is asking, unless they say otherwise.
pub struct Links {
    /// A repository by its name or identifier.
    pub repository: fn(&View, &str) -> Answer<Repository>,
    /// A page of the repositories that the reader can read, by name.
    pub repositories: fn(&View, Option<String>) -> Answer<Page<Named>>,
    /// The code in it.
    pub code: fn(&View, &str) -> Answer<Box<dyn Source>>,
    /// The commit that a branch, tag or the start of an identifier stands for.
    pub resolve: fn(&View, &str, &str) -> Answer<Oid>,
    /// A pull request by its subject.
    pub change: fn(&View, &str) -> Answer<Option<Change>>,
    /// The title of a pull request by its subject.
    pub title: fn(&View, &str) -> Answer<Option<String>>,
    /// The pull request that put a commit on the branch it goes into.
    pub landed: fn(&View, &str, Oid) -> Answer<Option<String>>,
    /// The subjects of pull requests that address a ticket and are open or merged, as far as the
    /// reader may see them.
    pub addressing: fn(&View, &str) -> Answer<Vec<String>>,
    /// Whose evidence counts for a ticket. Nothing once it is finished.
    pub counting: fn(&View, &str) -> Answer<Option<Counting>>,
    /// What is behind a deployment, preview or release. Absent for anything else.
    pub behind: fn(&View, &str) -> Answer<Option<Behind>>,
    /// What came after a change.
    pub since: fn(&View, &Change) -> Answer<Since>,
    /// The subjects of pull requests that merged after a change and touched any of these files, the
    /// last one first, as far as the reader may see them.
    pub later: fn(&View, &Change, &[String]) -> Answer<Vec<String>>,
    /// The subjects of open pull requests that were begun once a change had merged and touch any of
    /// these files, as far as the reader may see them.
    pub open_on: fn(&View, &Change, &[String]) -> Answer<Vec<String>>,
    /// The subjects of open pull requests in a repository.
    pub open: fn(&View, &str) -> Answer<Vec<String>>,
    /// Those that merged there within the last week, newest first, and at most this many.
    pub merged: fn(&View, &str, usize) -> Answer<Vec<String>>,
    /// The acceptance criteria a pull request addresses.
    pub criteria: fn(&View, &str) -> Answer<Vec<Criterion>>,
    /// The words of one criterion of a ticket.
    pub criterion: fn(&View, &str, &str) -> Answer<Option<String>>,
    /// Tests of a repository whose failures do not count at present, with who decided that and why.
    pub set_aside: fn(&View, &str) -> Answer<Vec<SetAside>>,
    /// What the rules of the branch it goes into ask of its evidence (EV-21).
    pub demands: fn(&View, &Change) -> Answer<Vec<Demand>>,
    /// Critical code that a change touches, by the marks on the branch it goes into (CODE-17).
    pub marked: fn(&View, &Change) -> Answer<Vec<Marked>>,
    /// What runs the code that a change to these paths goes into, by name.
    pub services: fn(&View, &Change, &[String]) -> Answer<Vec<Affected>>,
    /// The owners of these paths, by name.
    pub owners: fn(&View, &Change, &[String]) -> Answer<Vec<Affected>>,
    /// What a pull request still needs may have changed.
    pub touched: fn(&mut Tx, &str) -> Answer<()>,
    /// Who wrote a line of a file as it is at a commit, counted from 1. Nothing if that is older than
    /// one looks back.
    pub wrote: fn(&View, &Change, Oid, &str, u32) -> Answer<Option<Wrote>>,
    /// Comments on a pull request, as whoever asks.
    pub say: fn(&mut Tx, &str, String) -> Answer<()>,
    /// A ticket's criterion is now supported or not, and its matches accepted or not.
    pub supported: fn(&mut Tx, &str, &str, bool, bool) -> Answer<()>,
    /// Opens a ticket in a team, about a repository, with a title and description. Returns its
    /// identifier.
    pub ticket: fn(&mut Tx, &str, &str, &str, &str) -> Answer<String>,
    /// Runs one step of a run again on the same contents. Returns the new run.
    pub repeat: fn(&mut Tx, &str, &str) -> Answer<String>,
    /// Runs one step of a run again, on the code from before a change with the tests of the change. A
    /// test: nothing else starts because of it. Returns the new run.
    pub without: fn(&mut Tx, &Change, &str, &str) -> Answer<String>,
    /// Whether the merge queue has this step of a run done again on what it tests.
    pub repeats_in_queue: fn(&View, &str, &str) -> Answer<bool>,
}
