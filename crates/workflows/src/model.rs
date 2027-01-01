//! What is stored about workflows, runs, steps, checks and money.

use crate::definition::{Definition, Kind, Limits, OverlapName, Size};
use kernel::access::Subject;
use kernel::record::index;
use kernel::{Author, EventType, Record, Scope};
use rules::budget;
use rules::lease::Lease;
use rules::runs;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[allow(clippy::trivially_copy_pass_by_ref)]
fn yes() -> bool {
    true
}
fn is_zero(n: &u64) -> bool {
    *n == 0
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !b
}

macro_rules! states {
    ($(#[$about:meta])* $name:ident = $rule:path { $($(#[$m:meta])* $v:ident),+ }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$m])* $v),+ }
        impl From<$name> for $rule {
            fn from(s: $name) -> Self { use $rule as R; match s { $($name::$v => R::$v),+ } }
        }
        impl From<$rule> for $name {
            fn from(s: $rule) -> Self { use $rule as R; match s { $(R::$v => $name::$v),+ } }
        }
    };
}
states! { DeploymentState = rules::deploy::Deployment {
    /// For the target to be free.
    Waiting,
    /// People have to approve it.
    Approval, InProgress, Paused, Live, RollingBack, RolledBack, Failed,
    /// A later one is live.
    Replaced,
    /// Someone refused it.
    Rejected,
    /// A newer one took its place, or it was cancelled.
    Withdrawn
} }
states! { RunState = runs::Run {
    /// In line for its turn, or for a free place.
    Queued,
    Running,
    /// Every remaining step waits for a decision, a time or an event.
    Waiting,
    Paused,
    /// Stopped, and cleaning up.
    Cancelling, Succeeded, Failed, Cancelled
} }
states! { StepState = runs::Step {
    Pending, Running, Waiting,
    /// An outside call was interrupted and nobody knows whether it happened.
    Unknown,
    Succeeded, Failed, Skipped, Cancelled
} }
impl StepState {
    pub fn is_over(self) -> bool {
        runs::Step::from(self).has_ended()
    }
}
impl RunState {
    pub fn is_final(self) -> bool {
        runs::Run::from(self).is_final()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WorkflowStatus")]
pub enum Status {
    /// Never turned on.
    Draft,
    On,
    /// Events it misses are counted, and can be replayed.
    Paused,
    /// Gone from every list. Kept so that its runs can still be read.
    Removed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Workflow {
    pub id: String,
    /// The team, repository or organization it belongs to.
    pub place: Scope,
    /// Accountable for what it does. It can never do more than they can (ACC-12).
    pub owner: String,
    pub name: String,
    pub about: String,
    pub status: Status,
    /// The version that runs. Versions count from 1.
    pub version: u64,
    /// The number of the newest version. One that waits to be accepted does not run yet.
    #[serde(default)]
    pub latest: u64,
    /// A change to it waits until someone else accepts it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reviewed: bool,
    /// The version that waits, if it is not kept in a repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<crate::in_code::Waits>,
    /// The file in its repository that says what it is, if it is kept there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The agent whose own work it is, given to it directly and not by a workflow that someone wrote.
    /// Plumbline keeps it in step with the agent, so nobody edits it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of_agent: Option<String>,
    /// The event kinds it listens to, and where.
    pub listens: Vec<(String, Scope)>,
    /// The event kinds it also listens to inside of a place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub everywhere: Vec<(String, Scope)>,
    /// The components that it uses, so that whoever changes one knows for whom.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<String>,
    /// Other workflows can run it, or use its step.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
    /// It is paused because an agent is that added or changed it, and goes on with that agent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_by: Option<Author>,
    /// Someone can start it with a run that failed, for an agent to look at (CI-9).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repairs: bool,
    /// Events that matched while it was paused.
    pub missed: u64,
    pub created_at: u64,
    pub created_by: Author,
}
impl Workflow {
    /// Whether someone paused it. Who it was has not always been kept.
    pub fn is_paused_by_hand(&self) -> bool {
        self.status == Status::Paused && (self.paused_by.is_some() || !self.held)
    }
}
/// The workflows that someone answers for.
pub const BY_OWNER: &str = "workflows by owner";
impl Record for Workflow {
    const TABLE: &'static str = "workflow";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // Also when it is removed, while its runs end.
        let mut all = vec![index(BY_OWNER, (&self.owner, &self.id))];
        if self.status == Status::Removed {
            return all;
        }
        all.push(index("place", (&self.place.0, &self.name)));
        if self.status != Status::Draft {
            // Once for each event and place, so that finding who listens reads only those.
            all.extend(self.listens.iter().map(|(kind, place)| index("listens", (kind, &place.0))));
            all.extend(self.everywhere.iter().map(|(kind, _)| index("everywhere", (kind, &self.id))));
        }
        all.extend(crate::components::indexes(&self.uses));
        if self.repairs {
            all.push(index("repairs", (&self.id,)));
        }
        if self.shared {
            all.push(index("component", (&self.id,)));
        }
        all.sort();
        all.dedup();
        all
    }
}
pub fn subject(workflow: &str) -> String {
    format!("workflow:{workflow}")
}

/// One saved text of a workflow. Never changed afterwards (WF-5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowVersion")]
pub struct Version {
    pub workflow: String,
    pub number: u64,
    pub place: Scope,
    /// As it was written, with its comments.
    pub text: String,
    pub definition: Definition,
    pub by: Author,
    pub at: u64,
}
impl Record for Version {
    const TABLE: &'static str = "workflow_version";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.workflow.clone(), self.number)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// An exact version of a repository's contents.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RepoContents")]
pub struct Contents {
    pub repo: String,
    pub commit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "RunStartedBy")]
pub enum StartedBy {
    Event,
    Schedule,
    Request,
    Hand,
    /// A step of another run.
    Workflow,
    /// Another part of Plumbline, such as the merge queue asking for checks.
    Plumbline,
}

/// What started a run (WF-14).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunCause")]
pub struct Cause {
    pub by: StartedBy,
    /// Read as `event` in conditions and values: `kind`, `subject`, `place`, `data`, `at` and `actor`.
    pub event: Value,
    /// Who started it by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<Author>,
    /// The run whose step or event started this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The run this one repeats (WF-15).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats: Option<String>,
    /// It was started again on purpose from an event considered before (G10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replays: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "RunPauseCause")]
pub enum PauseCause {
    Person,
    Budget,
    Emergency,
    /// Its owner left, or can no longer be found (ACC-5).
    Owner,
    /// The run that started it was paused.
    Parent,
    /// An agent that added or changed its workflow is paused or gone (CODE-18).
    Author,
    /// All agent work for its goal, project, team or repository is paused (FAC-34).
    Steered,
    /// A model that an agent in it needs does not answer. It goes on by itself once that does (FAC-2).
    Model,
}
/// There was at most one once, written without a list.
fn one_or_more<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Read {
        One(String),
        More(Vec<String>),
    }
    Ok(match Read::deserialize(d)? {
        Read::One(b) => vec![b],
        Read::More(all) => all,
    })
}
impl PauseCause {
    pub fn note(self) -> &'static str {
        match self {
            PauseCause::Person => "Paused by hand.",
            PauseCause::Budget => "Paused, because its budget cannot cover the next step.",
            PauseCause::Emergency => "Paused, because all agent activity here was stopped.",
            PauseCause::Owner => "Paused, because the owner of the workflow has left.",
            PauseCause::Parent => "Paused together with the run that started it.",
            PauseCause::Author => "Paused, because an agent that added or changed what runs here is paused or gone.",
            PauseCause::Steered => "Paused together with all agent work here.",
            PauseCause::Model => "Paused, because a model does not answer. It goes on by itself once that does.",
        }
    }
    /// What has to happen before the run can go on.
    pub fn to_do(self) -> &'static str {
        match self {
            PauseCause::Person => {
                "A person paused this run, so only a person can continue it. Ask someone who manages its workflow."
            }
            PauseCause::Budget => "The budget of this run cannot cover its next step. Raise it first.",
            PauseCause::Emergency => "All agent activity here is stopped. Lift the emergency stop first.",
            PauseCause::Owner => {
                "The owner of this workflow has left. Someone who manages it has to take it over first."
            }
            PauseCause::Parent => {
                "The run that started this one is paused. Resume that one, and this one goes on with it."
            }
            PauseCause::Author => {
                "An agent that added or changed what runs here is paused or gone. A person who manages it has to accept the workflow or take over the agent as it stands. Then this run goes on."
            }
            PauseCause::Steered => {
                "All agent work here is paused, and this run goes on when that is resumed. See fleet.steerings."
            }
            PauseCause::Model => {
                "A model that this run needs does not answer. The run goes on by itself once that does. See providers.list."
            }
        }
    }
}
impl From<PauseCause> for rules::runs::Cause {
    fn from(c: PauseCause) -> Self {
        match c {
            PauseCause::Person => Self::Asked,
            PauseCause::Budget => Self::Budget,
            PauseCause::Emergency => Self::Emergency,
            PauseCause::Owner => Self::Owner,
            PauseCause::Parent => Self::Parent,
            PauseCause::Author => Self::Author,
            PauseCause::Steered => Self::Steered,
            PauseCause::Model => Self::Model,
        }
    }
}
/// One of the things that keep a run paused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunPausedBy")]
pub struct PausedBy {
    pub cause: PauseCause,
    pub by: Option<Author>,
    pub at: u64,
}
/// A run goes on when nothing keeps it paused any more (LIFE-4). The first cause is `cause`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunPause")]
pub struct Pause {
    pub cause: PauseCause,
    pub by: Option<Author>,
    pub at: u64,
    /// What else keeps it paused, in the order it came.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<PausedBy>,
    /// When it is cancelled if nobody resumes it. The clock stands still in an emergency stop.
    pub until: u64,
    /// Since when nothing but a model that does not answer holds it. The clock stands still then too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still_since: Option<u64>,
    pub was_cancelling: bool,
    /// The pause of many agents that paused it, as in `fleet.steering`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steering: Option<String>,
    /// The budget that cannot cover its next step, or `step:` for what one task of an agent may cost,
    /// `step:requests` for how often it may ask its model, and `step:time` for how long it may work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// Other runs wait because of it, and the owner was told (WF-11).
    #[serde(default, skip_serializing_if = "is_false")]
    pub told: bool,
    /// Until when the machines of its agents hold still for it, with everything that is on them. If this is over,
    /// they are gone since then, with what was not pushed. Absent if no agent had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_until: Option<u64>,
}

impl Pause {
    pub fn all(&self) -> Vec<PausedBy> {
        let first = PausedBy { cause: self.cause, by: self.by.clone(), at: self.at };
        [first].into_iter().chain(self.also.iter().cloned()).collect()
    }
    pub fn has(&self, cause: PauseCause) -> bool {
        self.cause == cause || self.also.iter().any(|b| b.cause == cause)
    }
    /// Nothing else holds the run.
    pub fn is_only(&self, cause: PauseCause) -> bool {
        self.all().iter().all(|b| b.cause == cause)
    }
    /// Its causes changed. The time that nothing but a model held the run does not count towards the limit
    /// (WF-11).
    pub fn changed(&mut self, now: u64) {
        if self.is_only(PauseCause::Model) {
            self.still_since.get_or_insert(now);
        } else if let Some(since) = self.still_since.take() {
            self.until = self.until.saturating_add(now.saturating_sub(since));
        }
    }
    /// The same pause, kept by these causes. `None` if there are none.
    pub fn kept_by(self, mut causes: Vec<PausedBy>) -> Option<Self> {
        if causes.is_empty() {
            return None;
        }
        let PausedBy { cause, by, at } = causes.remove(0);
        Some(Self { cause, by, at, also: causes, ..self })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Run {
    pub id: String,
    /// Failures of earlier runs that this one has to try again (MQ-5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cases: Vec<FailedCase>,
    /// The part of a deployment that it carries out, if it was started for one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deploys: Option<crate::deploy::PartOf>,
    /// For a run that keeps a preview or a terminal open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<crate::doors::Behind>,
    /// For a test, which shows what the workflow would do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial: Option<crate::trial::Trial>,
    pub workflow: String,
    pub version: u64,
    pub place: Scope,
    pub name: String,
    pub state: RunState,
    /// In words, why it is where it is: what it waits for, or how it ended.
    pub note: String,
    pub cause: Cause,
    /// Runs about the same subject take turns (WF-11).
    pub about: String,
    /// The earlier run that has to end before this one starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead: Option<String>,
    /// The contents its checks speak about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contents: Option<Contents>,
    pub inputs: BTreeMap<String, Value>,
    /// What it gives back to a run that started it.
    #[serde(default)]
    pub output: Value,
    /// It succeeded, but an agent in it said that it did only a part of its work, or could not do it at
    /// all and the run went on without (FAC-11).
    #[serde(default, skip_serializing_if = "is_false")]
    pub partly: bool,
    /// How many runs led to this one (WF-13).
    pub depth: u64,
    /// Whoever started it by hand. The run can do nothing they could not, unless the workflow
    /// lends its access.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    /// Who answered for its workflow when it started, or for the agent outside Plumbline that asked for
    /// it. It stays so when someone takes over, so a run always leads back to the same (G17).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<Subject>,
    /// Where its result will be read, if it sees only what everyone there may see (CHAT-8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<Scope>,
    /// It is help for another run, and stays within what that could do (FAC-10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<Within>,
    /// The workflows behind the run that started this one, each with its version. Whatever limits
    /// those because of who made them limits this too (CODE-18).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub under: Vec<(String, u64)>,
    /// It has executed or read untrusted content (ACC-14).
    pub untrusted: bool,
    /// It was so from its beginning, by what started it or the version it is about. Doing all of it again
    /// begins the same way, and not with what its own steps read later.
    #[serde(default = "yes")]
    pub began_untrusted: bool,
    /// Its version is one that only a branch has, and not the one in force.
    #[serde(default, skip_serializing_if = "is_false")]
    pub edited: bool,
    /// It only shows what would happen: no other workflow starts because of it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rehearsal: bool,
    /// Any step was started, so stopping it cleans up.
    pub started: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause: Option<Pause>,
    /// It runs, but the program of an agent in it waits on its machine for more of what it used up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<Stands>,
    pub created_at: u64,
    pub created_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<u64>,
    /// Milliseconds spent running, up to `since`. Waiting and pauses do not count.
    pub worked: u64,
    /// Milliseconds that its steps were ready and waited for a machine.
    #[serde(default)]
    pub waited: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    pub limits: Limits,
    /// The budgets it draws on, its own first.
    pub draws: Vec<String>,
    /// Set aside for cleanup and not used yet, in millionths of a dollar.
    pub cleanup_aside: u64,
    /// Has a step run by an agent, so an emergency stop covers it.
    pub has_agent: bool,
    /// When it next looks at its own time limits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alarm: Option<u64>,
}
/// A program of an agent's own used up what it may, or its model does not answer. Its next question to its model waits, and its files stay
/// on its machine meanwhile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunStandsStill")]
pub struct Stands {
    /// What it needs more of, as in `short` of a pause, or `step:model` if its model does not answer.
    pub short: String,
    pub since: u64,
    /// How long its machine is kept for it. After that the run pauses.
    pub until: u64,
}
impl Run {
    /// What it needs more of before it can go on, since when, and when it is cancelled if nobody gives that.
    pub fn is_short(&self) -> Option<(&str, u64, u64)> {
        if let Some(s) = self.stands.as_ref().filter(|s| s.short != crate::engine::MODEL) {
            return Some((&s.short, s.since, s.until.saturating_add(self.limits.paused())));
        }
        let p = self.pause.as_ref().filter(|p| p.has(PauseCause::Budget))?;
        Some((p.short.as_deref()?, p.at, p.until))
    }
    /// The program of an agent waits on its machine, because its model does not answer.
    pub fn stands_for_model(&self) -> bool {
        self.stands.as_ref().is_some_and(|s| s.short == crate::engine::MODEL)
    }
    /// The position of its only step, if it carries out a step for something else.
    pub fn only(&self) -> Option<u64> {
        self.deploys.as_ref().map(|p| p.at).or(self.behind.as_ref().map(|b| b.at))
    }
    /// How many milliseconds it has been running by now. Waiting and pauses do not count.
    pub fn worked_by(&self, now: u64) -> u64 {
        self.worked + self.since.map_or(0, |s| now.saturating_sub(s))
    }
    /// Whether it takes a place among the runs that a workflow may have at once.
    fn takes_place(&self) -> bool {
        self.only().is_none() && self.trial.is_none()
    }
}
/// What the agent could do that asked for help.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunWithin")]
pub struct Within {
    /// Which step of the run that caused this one asked for it.
    pub at: u64,
    pub item: u64,
    /// That agent, and everyone who limited it.
    pub helps: Vec<String>,
    pub caps: Vec<kernel::Caps>,
    /// What could still be changed after reading something untrusted.
    pub when_untrusted: BTreeSet<String>,
}
impl Record for Run {
    const TABLE: &'static str = "run";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // Newest first.
        let latest = u64::MAX - self.created_seq;
        let mut all = if self.trial.is_some() {
            vec![index("tests", (&self.workflow, latest, &self.id))]
        } else {
            vec![
                index("workflow", (&self.workflow, latest, &self.id)),
                index("place", (&self.place.0, latest, &self.id)),
                index("newest", (latest, &self.id)),
            ]
        };
        if let Some(c) = self.contents.as_ref().filter(|_| self.trial.is_none()) {
            all.push(index("contents", (&c.repo, &c.commit)));
        }
        if let Some(r) = &self.cause.run {
            all.push(index("cause", (r,)));
        }
        if let Some(s) = self.cause.event["subject"].as_str().filter(|s| !s.is_empty()) {
            all.push(index("subject", (s, latest)));
        }
        if !self.state.is_final() {
            all.push(index("unfinished", (&self.workflow, &self.about, self.created_seq)));
            if self.trial.is_none() {
                all.push(index("open", (&self.place.0, self.created_seq)));
                all.push(index("going", (self.created_seq,)));
            }
        }
        match self.state {
            RunState::Queued => all.push(index("queued", (&self.workflow, self.takes_place(), self.created_seq))),
            // One for a deployment is part of the run that waits for it, which has a place already.
            RunState::Running | RunState::Waiting | RunState::Cancelling if self.takes_place() => {
                all.push(index("active", (&self.workflow,)));
            }
            _ => {}
        }
        all
    }
}
pub fn run_subject(run: &str) -> String {
    format!("run:{run}")
}

/// A runner's hold on a step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StepHold")]
pub struct Hold {
    pub runner: String,
    /// When another runner may take the step if this one says nothing.
    pub until: u64,
    /// When the machine was given to the step. It is paid for from then on.
    #[serde(default)]
    pub since: u64,
    /// The access token the step works with. It ends with the hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
}

/// A step of a run, or one item of a step with `each`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StepRun {
    pub run: String,
    /// The step's position in the workflow, from 0.
    pub at: u64,
    /// 0 for the step itself, and from 1 for the items of `each`.
    pub item: u64,
    pub place: Scope,
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub state: StepState,
    /// In words, why it was skipped, failed, or is waiting.
    pub note: String,
    /// What `each` stands for in this item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<Value>,
    /// The number of items, once they are known. The step ends when they all have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<u64>,
    /// How many times it was started. Whoever does it quotes this, so that a late answer from an
    /// earlier attempt is recognised and ignored.
    pub attempt: u64,
    pub failures: u64,
    /// The log position at which it was offered to runners.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered_at: Option<u64>,
    /// The kind or group of machines that it waits for, or empty for any that runs Linux.
    pub machines: String,
    /// How large its machine has to be. Its agent can want a larger one than the step names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<Size>,
    /// Budgets that pay for its machine besides the run's: that of the agent that wanted it, and of
    /// those that added it.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "one_or_more")]
    pub also_pays: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<Hold>,
    /// The machine that has or had the current attempt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<u64>,
    /// It may run on a machine where no container shuts it in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub directly: bool,
    /// The addresses outside, apart from sources of packages, that its programs were connected to. The first
    /// makes the run untrusted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reached: Vec<String>,
    /// When its attempt, its wait, or the delay before trying again is over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
    /// What it answered, read by later steps as `steps.id.output`.
    #[serde(default)]
    pub output: Value,
    /// The kind of event it waits for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awaits: Option<String>,
    /// The run it started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<String>,
    /// The deployment it waits for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    /// The preview it waits for, or started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<String>,
    /// It is an agent's, and waits until people or other agents are done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<Rest>,
    /// The program of an agent in it waits on its machine for more of what it used up, or the run is paused and
    /// the machine holds still.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stood: Option<Stood>,
    /// The decision it asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    /// Set aside for the current attempt, in millionths of a dollar.
    pub aside: u64,
    /// What all attempts cost together.
    pub cost: u64,
    /// The run whose result this is, when a repeat kept what had succeeded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reused_from: Option<String>,
    /// What it would have done, if it only said so in a test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub would: Option<crate::trial::Would>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StepRest")]
pub struct Rest {
    /// Milliseconds it still had to work when it began to wait.
    pub left: u64,
    /// What it waited for happened, so it goes on as soon as its run does.
    pub over: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StepStood")]
pub struct Stood {
    pub since: u64,
    /// Milliseconds it still had to work then.
    pub left: u64,
}
impl StepRun {
    pub fn lease(&self) -> Option<Lease<String>> {
        self.hold.as_ref().map(|h| Lease { holder: h.runner.clone(), epoch: self.attempt, until: h.until })
    }
}
impl Record for StepRun {
    const TABLE: &'static str = "run_step";
    type Key = (String, u64, u64);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.at, self.item)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = Vec::new();
        if let (StepState::Pending | StepState::Running, Some(seq)) = (self.state, self.offered) {
            let size = self.size.unwrap_or_default().processors();
            all.push(index("offered", (&self.machines, seq)));
            all.push(index("offered_at", (&self.machines, &self.place.0, seq)));
            all.push(index("offered_size", (&self.machines, size, seq)));
            all.push(index("offered_size_at", (&self.machines, &self.place.0, size, seq)));
            if self.directly {
                all.push(index("offered_direct", (&self.machines, size, seq)));
                all.push(index("offered_direct_at", (&self.machines, &self.place.0, size, seq)));
            }
        }
        if let (StepState::Running, Some(h)) = (self.state, &self.hold) {
            all.push(index("held", (&h.runner,)));
        }
        if let (StepState::Waiting, Some(kind)) = (self.state, &self.awaits) {
            all.push(index("awaits", (kind,)));
        }
        if let (StepState::Waiting, Some(d)) = (self.state, &self.decision) {
            all.push(index("decision", (d,)));
        }
        all
    }
}

/// What became of an event for one workflow (G10, WF-19).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "EventOutcome")]
pub enum Outcome {
    Started {
        run: String,
    },
    /// Nothing was started, for this reason.
    Not {
        reason: Reason,
        why: String,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "NotStartedReason")]
pub enum Reason {
    Condition,
    /// The workflow was paused. It can be replayed.
    Paused,
    Overlap,
    TooMany,
    Loop,
    /// The workflow or its owner cannot see where it happened.
    Access,
    /// The workflow cannot be read, or a value in it cannot be worked out.
    Broken,
    Emergency,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConsideredEvent")]
pub struct Considered {
    pub id: String,
    pub workflow: String,
    pub place: Scope,
    /// The log position of the event.
    pub seq: u64,
    pub at: u64,
    /// The event as conditions saw it.
    pub event: Value,
    pub outcome: Outcome,
    /// The run that led to the event, if one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The run started from it later, on purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replayed: Option<String>,
}
impl Record for Considered {
    const TABLE: &'static str = "workflow_considered";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let latest = u64::MAX - self.seq;
        let mut all = vec![index("workflow", (&self.workflow, latest)), index("event", (self.seq,))];
        if matches!(self.outcome, Outcome::Not { reason: Reason::Paused, .. }) && self.replayed.is_none() {
            all.push(index("missed", (&self.workflow, self.seq)));
        }
        all
    }
}

/// A limit on money that runs share (G16). Amounts are in millionths of a dollar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Budget")]
pub struct Money {
    /// `run:…`, `workflow:…`, `team:…`, `repo:…`, or `org`.
    pub id: String,
    pub place: Scope,
    pub limit: u64,
    pub spent: u64,
    pub aside: u64,
    /// `spent` starts again from nothing after this many milliseconds. Never, if absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<u64>,
    pub since: u64,
    /// What those who look after it were told in this period.
    #[serde(default)]
    pub told: Told,
    /// As much of `limit` is only for this period, as in `budgets.let_go_on`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub extra: u64,
    /// Only the work of these runs spends from it, until they are over or it starts again. Everything does, if empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub first: Vec<String>,
}
/// How far a budget is used up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "BudgetUsed")]
pub enum Told {
    #[default]
    Little,
    /// Four fifths are spent.
    Most,
    /// Something could not start, because it did not fit.
    Up,
}
impl From<Told> for budget::Used {
    fn from(t: Told) -> Self {
        match t {
            Told::Little => budget::Used::Little,
            Told::Most => budget::Used::Most,
            Told::Up => budget::Used::Up,
        }
    }
}
impl From<budget::Used> for Told {
    fn from(u: budget::Used) -> Self {
        match u {
            budget::Used::Little => Told::Little,
            budget::Used::Most => Told::Most,
            budget::Used::Up => Told::Up,
        }
    }
}
impl Money {
    pub fn budget(&self) -> budget::Budget {
        budget::Budget { limit: self.limit, spent: self.spent, aside: self.aside }
    }
    pub fn set(&mut self, b: budget::Budget) {
        (self.limit, self.spent, self.aside) = (b.limit, b.spent, b.aside);
    }
    /// Whether work that draws on these budgets may spend from this one now. What a run starts draws on the budget
    /// of that run too, so it goes first with it.
    pub fn lets(&self, draws: &[String]) -> bool {
        let goes_first =
            || draws.iter().any(|d| d.strip_prefix("run:").is_some_and(|r| self.first.iter().any(|f| f == r)));
        budget::may_draw(!self.first.is_empty(), !self.first.is_empty() && goes_first())
    }
    /// Whether someone chose what goes first, and that still holds.
    pub fn has_first(self, now: u64) -> bool {
        !self.at(now).first.is_empty()
    }
    /// As it is at `now`, in a new period if the last one is over. What is set aside carries over.
    pub fn at(mut self, now: u64) -> Self {
        if let Some(p) = self.period.filter(|p| *p > 0) {
            let over = now.saturating_sub(self.since) / p;
            if over > 0 {
                self.since += over * p;
                let (again, extra) = self.budget().begin_again(self.extra);
                self.set(again);
                self.extra = extra;
                self.first.clear();
                self.told = Told::Little;
            }
        }
        self
    }
}
impl Record for Money {
    const TABLE: &'static str = "budget";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // Every run has one, which its own page shows.
        if self.id.starts_with("run:") { Vec::new() } else { vec![index("place", (&self.place.0, &self.id))] }
    }
}

/// The emergency stop of a place (FAC-17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentStop")]
pub struct Stop {
    pub place: Scope,
    pub by: Author,
    pub at: u64,
}
impl Record for Stop {
    const TABLE: &'static str = "emergency_stop";
    type Key = String;
    fn key(&self) -> String {
        self.place.0.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Running,
    Passed,
    Failed,
    /// It ended without a result, because its run was cancelled or it was skipped.
    None,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CheckResult {
    /// The run that gave it. Absent for a result reported by another service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    pub attempt: u64,
    pub passed: bool,
    pub at: u64,
}
/// A pass or fail result about exact contents. Every result is kept, so a check that failed and
/// then passed on the same contents can be recognised as unreliable (MQ-5, CI-8).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Check {
    pub contents: Contents,
    pub name: String,
    pub state: CheckState,
    /// In order.
    pub results: Vec<CheckResult>,
    /// The workflow and version that defines it, or absent for a reported one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<(String, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The outside service that reported it (CI-19). Shown as reported, always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_by: Option<String>,
    /// Where that service says more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}
impl Record for Check {
    const TABLE: &'static str = "check";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        // What others report is next to ours and to each other's, and never in its place.
        let name = self.reported_by.as_ref().map_or_else(|| self.name.clone(), |by| format!("{}\n{by}", self.name));
        (self.contents.repo.clone(), self.contents.commit.clone(), name)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.contents.repo)
    }
}

/// A test that failed, and what it needs to fail in the same way again.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct FailedCase {
    /// The step's id in the workflow.
    pub step: String,
    pub test: String,
    /// The seed or the case that the test recorded, as it wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {
        $(
            #[derive(Serialize, JsonSchema)]
            pub struct $name { $(pub $f: $t),* }
            impl EventType for $name {
                const KIND: &'static str = $kind;
                const ABOUT: &'static str = $about;
            }
        )+
        pub(crate) fn register_events(r: kernel::Registry) -> kernel::Registry {
            r$(.event::<$name>())+
        }
    };
}
events! {
    Saved "workflow.saved" "A workflow was created, or a new version of it was saved." { workflow: String, version: u64 }
    TurnedOn "workflow.turned_on" "A workflow was turned on, or resumed after a pause." { workflow: String, version: u64 }
    PausedWith "workflow.paused_with_agent" "A workflow was paused because an agent that added or changed it is paused or gone. It goes on with the agent, or when a person accepts or takes over the workflow." { workflow: String, agent: String }
    ByAgent "workflow.changed_by_agent" "An agent turned on a workflow, or changed one that is on. Whoever answers for the workflow is told." { workflow: String, agent: String, owner: String, new: bool }
    TurnedOff "workflow.paused" "A workflow was paused. It starts nothing until it is resumed." { workflow: String }
    Waiting "workflow.waiting" "A workflow was changed, and the change waits until someone who manages the place accepts it." { workflow: String, version: u64 }
    Declined "workflow.declined" "A change to a workflow that waited was declined. The version before it stays in force." { workflow: String, version: u64 }
    ReviewSet "workflow.review_set" "Whether changes to a workflow need a second person was changed." { workflow: String, reviewed: bool }
    Accepted "workflow.accepted" "Someone accepted a change to a workflow that waited." { workflow: String, version: u64 }
    Removed "workflow.removed" "A workflow was removed. Its runs are kept." { workflow: String }
    TakenOver "workflow.taken_over" "Someone else became accountable for a workflow." { workflow: String, owner: String }
    Broke "workflow.broke" "A step of a workflow failed that did not fail before. It is said once, and not again for each run until the step has succeeded." { workflow: String, step: String, run: String, owner: String }
    WorksAgain "workflow.works_again" "A step of a workflow that had failed succeeded." { workflow: String, step: String, run: String }
    HeldUp "workflow.held_up" "A paused run of a workflow keeps later ones waiting. It is said once for each pause." { workflow: String, run: String, waiting: String, owner: String }
    Looped "workflow.looped" "Workflows started each other so many times in a row that the next one was not started." { workflow: String, run: String, owner: String }
    RunMoved "run.changed" "A run was queued, started, or is waiting, paused or stopping. When it is made, `line` is the same for all runs of the workflow about the same thing, and `overlap` says how they take turns." { run: String, workflow: String, state: RunState, line: Option<String>, overlap: Option<OverlapName> }
    PauseChanged "run.pause_changed" "Something else keeps a paused run from going on too, or one of several causes is gone. It is still paused." { run: String, workflow: String }
    RunStands "run.stands" "The program of an agent waits on its machine, because it used up what it may or because its model does not answer. If that is not over in time, the run pauses." { run: String, workflow: String }
    RunEnded "run.finished" "A run succeeded, failed, or was cancelled." { run: String, workflow: String, state: RunState }
    StepMoved "step.changed" "A step of a run started, ended, or is waiting." { run: String, step: String, item: u64, state: StepState, cleanup: Option<bool> }
    StepWorks "step.agent" "A run handed a step to an agent, or handed it back after a pause." { run: String, at: u64, item: u64, attempt: u64 }
    HandedBack "step.handed_back" "A person gave the machine of an agent back to it." { run: String, at: u64, item: u64, attempt: u64, door: String }
    Errand "step.errand" "A machine did what an agent wanted done on it." { run: String, at: u64, item: u64, attempt: u64, number: u64 }
    Blocked "step.blocked" "A machine blocked a connection to an address that the step may not reach." { run: String, at: u64, item: u64 }
    StepAsks "step.asks" "A run asked for a decision and waits for it." { run: String, at: u64, item: u64, attempt: u64 }
    CheckEnded "check.finished" "A check gave a result about an exact version." { repo: String, commit: String, name: String, passed: bool, run: Option<String> }
    CheckReceived "check.received" "Another service reported how its check goes on an exact version. It does not say that a check that ran here passed." { repo: String, commit: String, name: String, by: String, passed: Option<bool> }
    TestUnreliable "test.unreliable" "A test passed and failed on the same contents for the first time." { workflow: String, step: String, run: String }
    TestAside "test.set_aside" "Someone decided that a test's failures do not count for a while." { workflow: String, step: String }
    TestBack "test.taken_back" "A test's failures count again." { workflow: String, step: String }
    TargetSet "target.set" "Somewhere to deploy to was added, or its policy was changed." { target: String }
    TargetRemoved "target.removed" "A target was removed." { target: String }
    DeploymentMoved "deployment.moved" "A deployment changed state, such as awaiting approval, live, or rolled back." { deployment: String, target: String, repo: String, commit: String, state: DeploymentState }
    DeploymentWentOn "deployment.went_on" "Something about a deployment changed, but not its state, such as how much of it is out." { deployment: String, target: String, parts: u64 }
    DoorMoved "preview.changed" "A preview of a change, a terminal in a step, or a workbench was started, opened or closed." { door: String, kind: crate::doors::DoorKind, about: String, state: crate::doors::DoorState }
    DoorEntered "preview.entered" "Someone went into a preview, a terminal or a workbench." { door: String }
    WorkbenchRemoved "workbench.removed" "A workbench was removed, with what was not pushed from it." { workbench: String }
    CostJumped "usage.jumped" "An agent or workflow cost far more in one day than it usually does." { of: String }
    CostExpected "usage.expected" "Someone said that what an agent or workflow costs now is expected, or did something about it." { of: String }
    BudgetLow "budget.low" "Most of a budget is spent, or something did not fit in it any more." { budget: String, used: Told }
    BudgetSet "budget.set" "Someone changed how much may be spent." { budget: String }
    BudgetShared "budget.shared" "Someone let work go on that waited for money, and may have said which goes first." { budget: String }
    PublishingSet "publishing.changed" "Someone allowed a workflow to publish what it reads in a place, or stopped that." { workflow: String, to: Scope, allowed: bool }
    StopSet "emergency.stopped" "All agent activity in a place was stopped at once." { place: Scope }
    StopLifted "emergency.lifted" "An emergency stop was lifted. Runs it paused can be continued." { place: Scope }
}
