//! What a workflow says (WF-1 to WF-3, WF-9 to WF-12). It is written as text in TOML, and this
//! is the same thing as data, which the canvas and agents work with.
//!
//! ```toml
//! name = "Test every push"
//! on = [{ event = "branch.moved", when = "event.data.branch == 'main'" }]
//!
//! [[steps]]
//! id = "test"
//! run = "cargo test"
//! check = "tests"
//!
//! [[steps]]
//! id = "tell"
//! after = "failure"
//! act = { op = "tickets.create", input = { team = "core", title = "Tests fail on {{ event.data.branch }}" } }
//! ```

use crate::expr;
use kernel::access::{Caps, Scope};
use rules::budget;
use rules::runs::Overlap;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "WorkflowDefinition")]
pub struct Definition {
    pub name: String,
    /// What it is for, in a sentence.
    #[serde(default, skip_serializing_if = "is_default")]
    pub about: String,
    /// How to use it, for others who run it from their workflows. A few lines.
    #[serde(default, skip_serializing_if = "is_default")]
    pub help: String,
    /// What starts it. Without any, it never starts.
    #[serde(default, skip_serializing_if = "is_default")]
    pub on: Vec<Trigger>,
    /// Checked for every trigger, after the trigger's own `when`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// Asked for when it is started by hand or by another workflow. Read as `inputs.name`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub inputs: Vec<Input>,
    /// What runs are about, for `limits.overlap`. The event's subject if left out, such as `ticket:k3f9`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub limits: Limits,
    /// What it may do, beyond reading its own repository or team.
    #[serde(default, skip_serializing_if = "is_default")]
    pub may: May,
    /// Where steps run, by name, such as `dev`. Checks, agents and people who open a terminal in a run
    /// all get the same.
    #[serde(default, skip_serializing_if = "is_default")]
    pub environments: BTreeMap<String, Environment>,
    #[serde(default)]
    pub steps: Vec<Step>,
    /// What a workflow that runs this one gets back, such as `{ link = "{{ steps.build.output }}" }`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub outputs: BTreeMap<String, Value>,
}

/// Exactly one of `event`, `schedule`, `request`, `by_hand` and `called`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "WorkflowTrigger")]
pub struct Trigger {
    /// Something that happened in Plumbline, such as `ticket.closed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// Where it happened, such as `team:core`. The workflow's own place if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Scope>,
    /// With `event`: also what happens inside that place. For the organization that is every team,
    /// repository and channel, and for a team the teams inside it, as far as everyone who can read
    /// the workflow's own place can read them. A run can read the place that its event was in.
    #[serde(default, skip_serializing_if = "is_default")]
    pub everywhere: bool,
    /// Five fields: minute, hour, day of the month, month, day of the week.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule: Option<String>,
    /// The time zone of the schedule, such as `America/Argentina/Buenos_Aires`. UTC if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    /// An incoming web request to the workflow's address with this name at its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    /// With `request`: the name of the secret that the sender signs its requests with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_with: Option<String>,
    /// Someone with write access can start it, giving its inputs.
    #[serde(default, skip_serializing_if = "is_default")]
    pub by_hand: bool,
    /// With `by_hand`: whoever starts it can do through it what they could not do themselves
    /// (FAC-26). Otherwise a run they start is limited to their own access too.
    #[serde(default, skip_serializing_if = "is_default")]
    pub lends_access: bool,
    /// Another workflow can run it as a step.
    #[serde(default, skip_serializing_if = "is_default")]
    pub called: bool,
    /// A condition, such as `event.data.branch == 'main'`. `event.about` has what is set on the
    /// ticket an event is about, such as `event.about.type == 'bug'`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

/// A place to run commands in: always the same, clean, and shut off from others (CI-2).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "WorkEnvironment")]
pub struct Environment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Commands that prepare it, such as installing a tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub size: Size,
    #[serde(default, skip_serializing_if = "is_default")]
    pub env: BTreeMap<String, String>,
}
impl Trigger {
    /// Where its event happens, for a workflow of this place.
    pub fn at<'a>(&'a self, own: &'a Scope) -> &'a Scope {
        self.place.as_ref().unwrap_or(own)
    }
}
impl Definition {
    /// Gives each step what its environment says, and says which steps name one that is not there.
    pub(crate) fn settle_in(&mut self) -> Vec<Problem> {
        let mut wrong = Vec::new();
        for (at, s) in self.steps.iter_mut().enumerate() {
            let Some(name) = &s.environment else { continue };
            let Some(e) = self.environments.get(name) else {
                let message = format!("There is no environment called {name}. Describe it under environments.{name}.");
                wrong.push(Problem { line: None, step: Some(at), field: "environment".into(), message });
                continue;
            };
            s.image = s.image.take().or_else(|| e.image.clone());
            s.setup = s.setup.take().or_else(|| e.setup.clone());
            if s.size == Size::default() {
                s.size = e.size;
            }
            for (k, v) in &e.env {
                s.env.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        wrong
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WorkflowInputKind")]
pub enum InputKind {
    #[default]
    Text,
    Number,
    YesNo,
    Choice,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "WorkflowInput")]
pub struct Input {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub about: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub kind: InputKind,
    /// For a choice.
    #[serde(default, skip_serializing_if = "is_default")]
    pub options: Vec<String>,
    /// Without one, the input has to be given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WorkflowOverlap")]
pub enum OverlapName {
    /// Runs about the same thing take turns.
    #[default]
    Wait,
    CancelOlder,
    Skip,
    Both,
}
impl From<OverlapName> for Overlap {
    fn from(o: OverlapName) -> Self {
        match o {
            OverlapName::Wait => Overlap::Wait,
            OverlapName::CancelOlder => Overlap::CancelOlder,
            OverlapName::Skip => Overlap::Skip,
            OverlapName::Both => Overlap::Both,
        }
    }
}

/// Limits that hold even when the author sets none (WF-10).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "WorkflowLimits")]
pub struct Limits {
    /// For a whole run, not counting time paused or waiting. 60 if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u64>,
    /// The most one run may cost, in dollars. 5 if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dollars: Option<f64>,
    /// Runs at the same time. 20 if left out. More wait in line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_once: Option<u64>,
    /// Runs started in any hour. 120 if left out. More are not started, and the reason is recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_hour: Option<u64>,
    /// What to do when a run about the same thing has not ended.
    #[serde(default, skip_serializing_if = "is_default")]
    pub overlap: OverlapName,
    /// How long a run may stay paused before it is cancelled. 72 if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_hours: Option<u64>,
}
pub(crate) const MINUTE: u64 = 60_000;
impl Limits {
    pub fn millis(&self) -> u64 {
        self.minutes.unwrap_or(60) * MINUTE
    }
    /// In millionths of a dollar. Checked to be sensible by [`problems`].
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn cost(&self) -> u64 {
        (self.dollars.unwrap_or(5.0).clamp(0.0, 1e6) * 1e6).round() as u64
    }
    pub fn at_once(&self) -> u64 {
        self.at_once.unwrap_or(20)
    }
    pub fn per_hour(&self) -> u64 {
        self.per_hour.unwrap_or(120)
    }
    pub fn paused(&self) -> u64 {
        self.paused_hours.unwrap_or(72) * 60 * MINUTE
    }
}

/// What an agent lists under `may.read` to read every place that it was let in to. A workflow has to
/// name its places, because nobody lets a workflow in anywhere.
pub const EVERYWHERE: &str = "*";
/// What may be done in places that are not listed.
pub fn elsewhere(read: &[Scope]) -> rules::access::Level {
    use rules::access::Level;
    if read.iter().any(|p| p.0 == EVERYWHERE) { Level::Read } else { Level::None }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "WorkflowPermissions")]
pub struct May {
    /// Places it can read, such as `repo:site`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub read: Vec<Scope>,
    /// Places it can change.
    #[serde(default, skip_serializing_if = "is_default")]
    pub write: Vec<Scope>,
    /// Places it can manage, which few workflows need.
    #[serde(default, skip_serializing_if = "is_default")]
    pub manage: Vec<Scope>,
    /// Network addresses its commands and calls can reach, such as `registry.npmjs.org`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub reach: Vec<String>,
    /// What it can still change after it has read something from outside that nobody accepted:
    /// operations such as `tickets.comment`, or `tickets.*` for a whole area. Nothing if left out.
    #[serde(default, skip_serializing_if = "is_default")]
    pub when_untrusted: Vec<String>,
    /// Secrets that its steps can name.
    #[serde(default, skip_serializing_if = "is_default")]
    pub secrets: Vec<String>,
    /// Services to which its steps can prove which workflow they are, such as `sts.amazonaws.com`, so
    /// that no key for them has to be kept as a secret.
    #[serde(default, skip_serializing_if = "is_default")]
    pub prove: Vec<String>,
    /// Kinds or groups of machines on which its commands run directly, such as `macos-arm64`, because
    /// those have no containers. Nothing shuts a command in there: it can reach whatever that machine
    /// can, and leave things behind. Not needed for machines that run steps in containers.
    #[serde(default, skip_serializing_if = "is_default")]
    pub directly: Vec<String>,
    /// Targets that it can deploy to, such as `production`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub deploy: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "StepAfter")]
pub enum After {
    /// Everything it needs succeeded.
    #[default]
    Success,
    /// Something it needs failed, or was skipped because something before it failed.
    Failure,
    /// Everything it needs ended, however it went.
    Any,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "MachineSize")]
pub enum Size {
    /// 2 processors and 4 GB.
    #[default]
    Small,
    /// 4 processors and 8 GB.
    Medium,
    /// 8 processors and 16 GB.
    Large,
}
impl Size {
    /// Its processors, and its memory in GB.
    pub fn holds(self) -> (u64, u64) {
        match self {
            Size::Small => (2, 4),
            Size::Medium => (4, 8),
            Size::Large => (8, 16),
        }
    }
    /// What a minute costs, in millionths of a dollar.
    pub fn per_minute(self) -> u64 {
        match self {
            Size::Small => 6_000,
            Size::Medium => 12_000,
            Size::Large => 24_000,
        }
    }
    pub fn processors(self) -> u64 {
        match self {
            Size::Small => 2,
            Size::Medium => 4,
            Size::Large => 8,
        }
    }
    pub fn gigabytes(self) -> u64 {
        self.processors() * 2
    }
}

/// Exactly one of `run`, `agent`, `ask`, `act`, `call`, `wait` and `workflow`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "WorkflowStep")]
pub struct Step {
    /// Short name for use in other steps, such as `test`.
    pub id: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub name: String,
    /// Steps that have to end first. The step before it if left out. Empty to start at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub after: After,
    /// A condition. The step is skipped if it does not hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// Runs the step once for each item: a list, or one value such as `{{ steps.find.output }}`.
    /// Read the item as `each`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<Value>,
    /// Runs the step once for each combination, such as `{ node = ["22", "24"], os = ["alpine", "debian"] }`.
    /// Read a setting as `each.node`, also in `image`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub matrix: BTreeMap<String, Vec<Value>>,
    /// Combinations to leave out. One setting is enough to leave out all that have it.
    #[serde(default, skip_serializing_if = "is_default")]
    pub without: Vec<BTreeMap<String, Value>>,
    /// Divides test files over several machines by how long they took before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Split>,
    /// Makes the command a deployment. It runs once for each part, with `$TARGET`, `$PERCENT` and
    /// `$DEPLOYMENT`. To go back, the command of the earlier version runs again with `$ROLLBACK` set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deploy: Option<Deploy>,
    /// Keeps the command running for people to try, such as the shop as a pull request changes it. The
    /// step ends once the port answers. The copy is closed when a newer one is ready, and when the
    /// pull request or branch is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<Preview>,
    /// Describes what people get who open a workbench in this repository: an environment on a branch
    /// with a terminal, made ready by `setup`. It is the only step of its workflow, which nothing
    /// starts by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workbench: Option<Workbench>,
    /// Files in the repository that the command depends on, such as `src/**`. If they and everything
    /// else it is given are as in an earlier run, that result is used again. Name all of them: the
    /// command is given these files and no others, and no Git history. Evidence that it makes stays
    /// current while they are the same.
    #[serde(default, skip_serializing_if = "is_default")]
    pub reuse: Vec<String>,

    /// A step that is shared: `NAME@VERSION` from the catalog, such as `node-test@1`. It takes the place
    /// of what this step does. What it needs has to be in `may`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses: Option<String>,
    /// What it asks for.
    #[serde(default, skip_serializing_if = "is_default")]
    pub with: BTreeMap<String, Value>,
    /// A command, run by `bash -e`. Give it values through `env`, not with `{{ }}`, so that text
    /// other people wrote is never read as a command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<Ask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<Act>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<Call>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait: Option<Wait>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<Child>,

    /// For commands and agents.
    #[serde(default, skip_serializing_if = "is_default")]
    pub env: BTreeMap<String, String>,
    /// Secrets given to this step only, as environment variables of the same name.
    #[serde(default, skip_serializing_if = "is_default")]
    pub secrets: Vec<String>,
    /// Proofs of which workflow it is, each for one service. The environment variable of this name says
    /// in which file the step finds it, for example `AWS_WEB_IDENTITY_TOKEN_FILE = "sts.amazonaws.com"`.
    /// It lasts 10 minutes, and the file is kept fresh while the step runs.
    #[serde(default, skip_serializing_if = "is_default")]
    pub prove: BTreeMap<String, String>,
    /// The name of the environment it runs in. What the step itself says wins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    /// The image it runs in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Commands that prepare the container before the step's own work, such as installing a tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub size: Size,
    /// The kind of machine that runs it: `linux-x86_64`, `linux-arm64`, or a group of your own machines
    /// such as `gpu`. If left out, any that runs Linux, and `linux-x86_64` where there are both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machines: Option<String>,

    /// Started before the step, ready when it starts, and reached at `localhost`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub services: Vec<Service>,
    /// Files to keep when the step has ended, whether it succeeded or not.
    #[serde(default, skip_serializing_if = "is_default")]
    pub keep: Vec<Keep>,
    /// Earlier steps whose kept files are put in this step's folder. Those of a step that ran several
    /// times are put in folders such as `test-1` and `test-2`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub take: Vec<String>,
    /// Folders to start from as an earlier run left them.
    #[serde(default, skip_serializing_if = "is_default")]
    pub cache: Vec<CacheOf>,

    /// 15 if left out, or 60 for an agent. A wait or a question has no limit of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u64>,
    /// How many more times to try after a failure.
    #[serde(default, skip_serializing_if = "is_default")]
    pub retries: u64,
    /// The first delay before trying again, doubled each time. 10 if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_seconds: Option<u64>,
    /// Whether doing it twice does no harm. Yes if left out, except for calls that are not `GET`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeatable: Option<bool>,
    /// What to do when nobody knows whether it happened.
    #[serde(default, skip_serializing_if = "is_default")]
    pub if_unknown: IfUnknown,
    /// The run goes on, and can succeed, if this step fails.
    #[serde(default, skip_serializing_if = "is_default")]
    pub may_fail: bool,
    /// Runs when everything else has ended, also after a failure or when the run is cancelled.
    #[serde(default, skip_serializing_if = "is_default")]
    pub cleanup: bool,
    /// Reports its result as a check with this name, for the version the run is about. The workflow
    /// of a repository reports only about that repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "StepIfUnknown")]
pub enum IfUnknown {
    /// Wait for a person to say what happened.
    #[default]
    Ask,
    Retry,
    Fail,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "StepPreview")]
pub struct Preview {
    /// Where the command serves the page, such as `3000`.
    pub port: u16,
    /// How long it stays open. 8 if left out, and 168 at most. It holds a machine for that long.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "StepWorkbench")]
pub struct Workbench {
    /// It stops when nobody typed and nothing was shown for so many minutes. 30 if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle: Option<u64>,
    /// How many days what was not pushed is kept after it stopped. 14 if left out, and 90 at most.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<u64>,
    /// It stops after so many hours, also while it is used. 8 if left out, and 24 at most. What was
    /// not pushed is there when it is opened again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<u64>,
}
impl Workbench {
    pub fn idle(&self) -> u64 {
        self.idle.unwrap_or(30)
    }
    pub fn keep(&self) -> u64 {
        self.keep.unwrap_or(14)
    }
    pub fn hours(&self) -> u64 {
        self.hours.unwrap_or(8)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "StepDeploy")]
pub struct Deploy {
    /// The name of a target.
    pub to: String,
    /// The parts to go out in, in percent, such as `[10, 50, 100]`. All at once if left out.
    #[serde(default, skip_serializing_if = "is_default")]
    pub parts: Vec<u64>,
    /// Minutes between one part and what comes after it.
    #[serde(default, skip_serializing_if = "is_default")]
    pub minutes: u64,
    /// A command that fails if the target is not healthy. It runs after each part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub healthy: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub if_unhealthy: IfUnhealthy,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "DeployIfUnhealthy")]
pub enum IfUnhealthy {
    /// Restore the version that was live before.
    #[default]
    RollBack,
    /// Stay where it is until someone decides.
    Pause,
}
/// The step runs `into` times at once, each with a part of the files. They are listed in the file
/// `$TESTS`, one on each line.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "StepSplit")]
pub struct Split {
    pub into: u64,
    /// Such as `tests/**/*.test.ts`. How long each took is known if the step keeps its results as `junit`.
    pub files: String,
}
/// Another program that a step uses, such as a database (CI-5).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "StepService")]
pub struct Service {
    /// Such as `postgres:16`.
    pub image: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub env: BTreeMap<String, String>,
    /// It is ready once this port answers.
    pub port: u16,
    /// Instead of what the image runs by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// How long it may take to be ready. 60 if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
}
/// The kinds of result that are read when a step keeps them. The evidence area reads each, which a
/// test in `app` compares.
pub const FORMATS: [&str; 16] = [
    "lean",
    "tlc",
    "kani",
    "junit",
    "cargo_test",
    "go_test",
    "lcov",
    "cobertura",
    "go_cover",
    "mutation",
    "sarif",
    "go_bench",
    "pytest_benchmark",
    "hyperfine",
    "axe",
    "evidence",
];
/// Files to keep, with what they are if they can be read as results.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "StepKeep")]
pub struct Keep {
    /// A path in the step's folder, where `*` is any part of a name and `**` any folders.
    pub path: String,
    /// 30 if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<u64>,
    /// The kind of result: `lean`, `tlc`, `kani`, `junit`, `cargo_test`, `go_test`, `lcov`,
    /// `cobertura`, `go_cover`, `mutation`, `sarif`, `go_bench`, `pytest_benchmark`, `hyperfine`,
    /// `axe`, or `evidence` for any other tool. Then it counts as evidence for the version it ran on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// `code`, or `model` for a proof about a model of the code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "StepCache")]
pub struct CacheOf {
    pub name: String,
    /// The folders, in the step's folder or as whole paths such as `/root/.cargo`.
    pub paths: Vec<String>,
    /// Files whose contents decide whether the cache is still exactly right, such as `Cargo.lock`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub key: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgentStep {
    /// The agent's identifier.
    pub agent: String,
    /// What it should do. `{{ }}` values are given to it as information, not as instructions.
    pub task: String,
    /// The most this step may cost, in dollars, within the run's limit. The run's limit if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dollars: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "AskStep")]
pub struct Ask {
    pub question: String,
    pub options: Vec<String>,
    /// Members who can answer. Anyone with write access if left out.
    #[serde(default, skip_serializing_if = "is_default")]
    pub of: Vec<String>,
    /// Which option is recommended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommend: Option<String>,
    /// The step fails if nobody answers in time. No answer is never an approval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<u64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ActStep")]
pub struct Act {
    /// Any operation, such as `tickets.create`.
    pub op: String,
    #[serde(default)]
    pub input: Value,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "CallStep")]
pub struct Call {
    pub url: String,
    /// `GET` if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
    /// Keep only the status. An answer comes from outside, so a run that keeps one is given no
    /// secrets afterwards.
    #[serde(default, skip_serializing_if = "is_default")]
    pub ignore_answer: bool,
}
/// `minutes`, or `event` with an optional condition.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "WaitStep")]
pub struct Wait {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// About the event awaited, as `event`. The run's own is `cause`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The step fails if the event has not come by then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_most_minutes: Option<u64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "WorkflowAsStep")]
pub struct Child {
    /// The workflow's identifier.
    pub id: String,
    /// The one in force when it runs, if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u64>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub inputs: BTreeMap<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "StepKind")]
pub enum Kind {
    Command,
    Deploy,
    Preview,
    Workbench,
    Agent,
    Ask,
    Act,
    Call,
    Wait,
    Workflow,
}
impl Step {
    /// Whether it runs once for each of several things.
    pub fn is_many(&self) -> bool {
        self.each.is_some() || !self.matrix.is_empty() || self.split.is_some()
    }
    /// What `matrix` and `split` give, each as `each` sees it. Stops well after there are too many.
    pub fn combinations(&self) -> Vec<Value> {
        let mut all = vec![serde_json::Map::new()];
        for (name, values) in &self.matrix {
            let with = |m: &serde_json::Map<String, Value>, v: &Value| {
                let mut m = m.clone();
                m.insert(name.clone(), v.clone());
                m
            };
            all = all.iter().flat_map(|m| values.iter().map(|v| with(m, v))).take(10_000).collect();
        }
        all.retain(|m| !self.without.iter().any(|w| w.iter().all(|(k, v)| m.get(k) == Some(v))));
        if let Some(p) = &self.split {
            let parts = |m: serde_json::Map<String, Value>| {
                (1..=p.into.min(1000)).map(move |n| {
                    let mut m = m.clone();
                    m.insert("part".into(), n.into());
                    m
                })
            };
            all = all.into_iter().flat_map(parts).take(10_000).collect();
        }
        all.into_iter().map(Value::Object).collect()
    }
    pub fn kinds(&self) -> Vec<Kind> {
        let all = [
            (self.deploy.is_some(), Kind::Deploy),
            (self.preview.is_some(), Kind::Preview),
            (self.workbench.is_some(), Kind::Workbench),
            (self.run.is_some() && self.deploy.is_none() && self.preview.is_none(), Kind::Command),
            (self.agent.is_some(), Kind::Agent),
            (self.ask.is_some(), Kind::Ask),
            (self.act.is_some(), Kind::Act),
            (self.call.is_some(), Kind::Call),
            (self.wait.is_some(), Kind::Wait),
            (self.workflow.is_some(), Kind::Workflow),
        ];
        all.into_iter().filter(|(is, _)| *is).map(|(_, k)| k).collect()
    }
    pub fn kind(&self) -> Kind {
        self.kinds().first().copied().unwrap_or(Kind::Wait)
    }
    pub fn title(&self) -> &str {
        if self.name.is_empty() { &self.id } else { &self.name }
    }
    /// Done by a runner, and not by Plumbline itself. An agent thinks on the server, and is given a
    /// machine only when it wants to work on one.
    pub fn needs_runner(&self) -> bool {
        self.kind() == Kind::Command
    }
    /// Whether what it does happens on a machine, in this run or in one that it starts.
    fn has_machine(&self) -> bool {
        self.needs_runner() || matches!(self.kind(), Kind::Deploy | Kind::Preview | Kind::Workbench)
    }
    pub fn is_repeatable(&self) -> bool {
        self.repeatable.unwrap_or_else(|| {
            self.call.as_ref().is_none_or(|c| matches!(c.method.as_deref(), None | Some("GET" | "HEAD")))
        })
    }
    /// The time limit of one attempt. Only waiting has none.
    pub fn millis(&self) -> u64 {
        self.minutes.unwrap_or(if self.agent.is_some() { 60 } else { 15 }) * MINUTE
    }
    /// The delay before attempt number `attempt + 1`, in milliseconds. At most an hour.
    pub fn retry_delay(&self, attempt: u64) -> u64 {
        let first = self.retry_seconds.unwrap_or(10).saturating_mul(1000);
        let doubled = first.saturating_mul(1 << attempt.saturating_sub(1).min(20));
        doubled.min(60 * MINUTE)
    }
    /// The most the machine for one attempt can cost. Models are paid for as they are used, out of
    /// what is set aside for each request.
    pub fn most(&self) -> u64 {
        if self.needs_runner() { budget::cost(self.millis(), self.size.per_minute()) } else { 0 }
    }
}

impl Definition {
    /// What each step needs, with the default filled in.
    pub fn needs(&self, at: usize) -> Vec<String> {
        let Some(s) = self.steps.get(at) else { return Vec::new() };
        match &s.needs {
            Some(n) => n.clone(),
            // Cleanup comes last however the steps are ordered.
            None if s.cleanup => Vec::new(),
            None => self.steps[..at].iter().rev().find(|b| !b.cleanup).map(|b| b.id.clone()).into_iter().collect(),
        }
    }
    pub fn step(&self, id: &str) -> Option<&Step> {
        self.steps.iter().find(|s| s.id == id)
    }
    /// The limit on everything its runs do (WF-9): its own place to read, and what `may` adds.
    pub fn caps(&self, own: &Scope) -> Caps {
        use rules::access::Level;
        let mut places = BTreeMap::from([(own.clone(), Level::Read)]);
        for (list, level) in
            [(&self.may.read, Level::Read), (&self.may.write, Level::Write), (&self.may.manage, Level::Manage)]
        {
            for p in list.iter().filter(|p| p.0 != EVERYWHERE) {
                let has = places.entry(p.clone()).or_insert(Level::None);
                *has = (*has).max(level);
            }
        }
        Caps { elsewhere: elsewhere(&self.may.read), places: places.into(), operations: None }
    }
    /// What cleanup can cost at most, set aside when a run starts (G16).
    pub fn cleanup_cost(&self) -> u64 {
        let of = |s: &Step| s.most().saturating_mul(s.retries + 1);
        self.steps.iter().filter(|s| s.cleanup).map(of).fold(0, u64::saturating_add)
    }
}

/// Something wrong with a workflow, and where (WF-6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowProblem")]
pub struct Problem {
    /// The line in the text, if it could not be read at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// The step it is in, by position from 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    /// The field it is about, such as `needs`.
    pub field: String,
    pub message: String,
}

/// The library that reads TOML starts without a capital and ends without a full stop.
pub fn sentence(text: &str) -> String {
    let mut rest = text.chars();
    let first = rest.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    format!("{first}{}{}", rest.as_str(), if text.ends_with('.') { "" } else { "." })
}

/// "invalid type: map, expected a sequence" speaks of the library's kinds of values, and not of what
/// someone types.
fn plainly(text: &str) -> String {
    let Some((found, wanted)) = text.strip_prefix("invalid type: ").and_then(|t| t.split_once(", expected ")) else {
        return sentence(text);
    };
    let (kind, value) = found.split_once(' ').unwrap_or((found, ""));
    let (kind, value) = if kind == "floating" { ("number", value.trim_start_matches("point ")) } else { (kind, value) };
    let (found, value) = match kind {
        "map" => ("a table", ""),
        "sequence" => ("a list", ""),
        "string" => ("the text", value),
        "integer" | "number" => ("the number", value),
        "boolean" => ("the value", value),
        _ => return sentence(text),
    };
    let wanted = match wanted {
        "a sequence" => "a list, such as [\"a\"], or a table under [[two brackets]]",
        "a map" => "a table",
        "a string" => "a text in quotes",
        "a boolean" => "true or false",
        w if w.starts_with(['u', 'i']) && w[1..].parse::<u8>().is_ok() => "a whole number",
        w => w.strip_prefix("struct ").map_or(w, |_| "a table"),
    };
    let gap = if value.is_empty() { "" } else { " " };
    format!("Here is {found}{gap}{value}, and this needs {wanted}.")
}

pub fn read(text: &str) -> Result<Definition, Problem> {
    toml::from_str(text).map_err(|e: toml::de::Error| {
        let line = e.span().map(|s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        Problem { line, step: None, field: String::new(), message: plainly(e.message()) }
    })
}
pub fn write(d: &Definition) -> Result<String, String> {
    // TOML has no null, which is only possible in values given as JSON.
    toml::to_string_pretty(d).map_err(|e| format!("This cannot be written as text: {e}."))
}

const NAMES: [&str; 7] = ["event", "cause", "inputs", "steps", "each", "run", "secrets"];
/// The most steps a workflow can have, and the most items `each` can have.
pub const MOST: usize = 256;

/// What the checker needs to know about the rest of the product.
pub struct Known<'a> {
    pub event: &'a dyn Fn(&str) -> bool,
    pub op: &'a dyn Fn(&str) -> bool,
}

struct Checker<'a> {
    d: &'a Definition,
    step: Option<usize>,
    found: Vec<Problem>,
}
impl Checker<'_> {
    fn say(&mut self, field: &str, message: impl Into<String>) {
        self.found.push(Problem { line: None, step: self.step, field: field.into(), message: message.into() });
    }
    fn names(&mut self, field: &str, e: &expr::Expr, before: &BTreeSet<String>) {
        // What a shared step says is about what it is given, and was checked when it was saved.
        let shared = self.step.and_then(|s| self.d.steps[s].uses.as_ref()).is_some();
        let shared = shared && !matches!(field, "when" | "each" | "with");
        for p in expr::paths(e) {
            let first = p.first().map_or("", String::as_str);
            if shared && first != "secrets" {
                continue;
            }
            if !NAMES.contains(&first) {
                self.say(field, format!("There is nothing called {first}. Start with one of {}.", NAMES.join(", ")));
            } else if p.len() > 1
                && p[1] == "about"
                && matches!((first, field), ("event", f) if !["on", "when", "wait.when"].contains(&f) || (f == "when" && self.step.is_some()))
            {
                // Not kept with the run, because more people can read a run than what it is about.
                self.say(field, "event.about is only there for the conditions of on, of the workflow and of wait. A step reads what it needs with a call.");
            } else if let ("inputs", Some(n)) = (first, p.get(1)) {
                if !self.d.inputs.iter().any(|i| i.name == *n) {
                    self.say(field, format!("There is no input called {n}."));
                }
            } else if let ("steps", Some(n)) = (first, p.get(1)) {
                if self.d.step(n).is_none() {
                    self.say(field, format!("There is no step called {n}."));
                } else if !before.contains(n) {
                    self.say(field, format!("Step {n} may not have ended by then. Add it to needs."));
                }
            } else if first == "secrets" {
                // Anywhere else, a value would be kept with the run for everyone to read.
                let named = |s: usize| p.get(1).is_some_and(|n| self.d.steps[s].secrets.contains(n));
                if !matches!(field, "call.headers" | "call.body") {
                    self.say(field, "Only the headers and the body of a call can hold a secret. Commands and agents read theirs from the environment.");
                } else if !self.step.is_some_and(named) {
                    self.say(field, "Name this secret in secrets, so that it can be seen what the step is given.");
                }
            } else if first == "each" && self.step.is_none_or(|s| !self.d.steps[s].is_many()) {
                self.say(field, "Only a step with each has an item to read.");
            }
        }
    }
    fn condition(&mut self, field: &str, text: Option<&String>, before: &BTreeSet<String>) {
        match text.map(|t| expr::parse(t)) {
            Some(Ok(e)) => self.names(field, &e, before),
            Some(Err(why)) => self.say(field, why),
            None => {}
        }
    }
    fn values(&mut self, field: &str, v: &Value, before: &BTreeSet<String>) {
        match v {
            Value::String(s) => match expr::pieces(s) {
                Ok(all) => {
                    for p in all {
                        if let expr::Piece::Value(e) = p {
                            self.names(field, &e, before);
                        }
                    }
                }
                Err(why) => self.say(field, why),
            },
            Value::Array(a) => a.iter().for_each(|v| self.values(field, v, before)),
            Value::Object(o) => o.values().for_each(|v| self.values(field, v, before)),
            _ => {}
        }
    }
    fn between(&mut self, field: &str, n: Option<u64>, least: u64, most: u64) {
        if n.is_some_and(|n| n < least || n > most) {
            self.say(field, format!("This goes from {least} to {most}."));
        }
    }
    fn dollars(&mut self, field: &str, n: Option<f64>) {
        if n.is_some_and(|n| !(0.0..=100_000.0).contains(&n)) {
            self.say(field, "This goes from 0 to 100000 dollars.");
        }
    }
}

/// Steps that have certainly ended before each step, or the steps of a circle.
fn earlier(d: &Definition) -> Result<Vec<BTreeSet<String>>, Vec<String>> {
    let mut known: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    loop {
        let before = known.len();
        for (i, s) in d.steps.iter().enumerate().filter(|(_, s)| !s.cleanup) {
            let needs: Vec<String> = d.needs(i).into_iter().filter(|n| d.step(n).is_some()).collect();
            if !known.contains_key(&s.id) && needs.iter().all(|n| known.contains_key(n)) {
                let all = needs.iter().flat_map(|n| known[n].iter().cloned().chain([n.clone()])).collect();
                known.insert(s.id.clone(), all);
            }
        }
        if known.len() == before {
            break;
        }
    }
    let work: BTreeSet<String> = d.steps.iter().filter(|s| !s.cleanup).map(|s| s.id.clone()).collect();
    let circle: Vec<String> = work.iter().filter(|id| !known.contains_key(*id)).cloned().collect();
    if !circle.is_empty() {
        return Err(circle);
    }
    // Cleanup runs after all the work, and after the cleanup before it.
    let mut ended = work;
    let mut out = Vec::new();
    for s in &d.steps {
        if s.cleanup {
            out.push(ended.clone());
            ended.insert(s.id.clone());
        } else {
            out.push(known.get(&s.id).cloned().unwrap_or_default());
        }
    }
    Ok(out)
}

fn is_name(s: &str) -> bool {
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.len() <= 60 && s.chars().all(fits)
}
/// A host name, or `*.` and a host name. Never everything.
fn is_address(s: &str) -> bool {
    let host = s.strip_prefix("*.").unwrap_or(s);
    let part = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    host.contains('.') && host.len() <= 253 && host.split('.').all(part)
}

fn is_inside(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && !path.split('/').any(|p| p == ".." || p.is_empty())
}

/// Everything wrong with it. A workflow with problems cannot be turned on.
pub fn problems(d: &Definition, known: &Known) -> Vec<Problem> {
    let mut c = Checker { d, step: None, found: Vec::new() };
    let none = BTreeSet::new();
    if d.name.trim().is_empty() || d.name.chars().count() > 200 {
        c.say("name", "A name has 1 to 200 characters.");
    }
    for t in &d.on {
        let ways = [t.event.is_some(), t.schedule.is_some(), t.request.is_some(), t.by_hand, t.called];
        if ways.iter().filter(|w| **w).count() != 1 {
            c.say("on", "Each trigger has exactly one of event, schedule, request, by_hand and called.");
        }
        if let Some(e) = t.event.as_ref().filter(|e| !(known.event)(e)) {
            c.say("on", format!("There is no event called {e}."));
        }
        if t.place.is_some() && t.event.is_none() {
            c.say("on", "Only an event has a place.");
        }
        if t.everywhere && t.event.is_none() {
            c.say("on", "Only an event can be heard everywhere.");
        }
        if t.lends_access && !t.by_hand {
            c.say("on", "Only starting by hand can lend access.");
        }
        if t.zone.is_some() && t.schedule.is_none() {
            c.say("on", "Only a schedule has a time zone.");
        }
        if let Some(name) = &t.request
            && (!is_name(name) || d.on.iter().filter(|o| o.request.as_ref() == Some(name)).count() > 1)
        {
            c.say("on", format!("{name} is not a name, or is used twice. Use letters, digits, - and _."));
        }
        match &t.signed_with {
            Some(s) if t.request.is_some() && !d.may.secrets.contains(s) => {
                c.say("on", format!("Add {s} to may.secrets, so that whoever turns this on sees it."));
            }
            Some(_) if t.request.is_none() => c.say("on", "Only an incoming request is signed."),
            None if t.request.is_some() => {
                c.say("on", "Say which secret the sender signs with, in signed_with. Otherwise anyone could start it.");
            }
            _ => {}
        }
        if let Some(Err(why)) = t.schedule.as_ref().map(|s| crate::schedule::read(s, t.zone.as_deref())) {
            c.say("on", why);
        }
        c.condition("on", t.when.as_ref(), &none);
    }
    c.condition("when", d.when.as_ref(), &none);
    if let Some(s) = &d.subject {
        c.values("subject", &s.as_str().into(), &none);
    }
    let mut names = BTreeSet::new();
    for i in &d.inputs {
        if !is_name(&i.name) || !names.insert(&i.name) {
            c.say("inputs", format!("{} is not a name, or is used twice. Use letters, digits, - and _.", i.name));
        }
        if (i.kind == InputKind::Choice) == i.options.is_empty() {
            c.say("inputs", format!("{} needs options if it is a choice, and only then.", i.name));
        }
        if let Some(Err(why)) = i.default.as_ref().map(|v| accepts(i, v)) {
            c.say("inputs", why);
        }
    }
    c.between("limits.minutes", d.limits.minutes, 1, 60 * 24 * 7);
    c.between("limits.at_once", d.limits.at_once, 1, 1000);
    c.between("limits.per_hour", d.limits.per_hour, 1, 100_000);
    c.between("limits.paused_hours", d.limits.paused_hours, 1, 24 * 90);
    c.dollars("limits.dollars", d.limits.dollars);
    let exact =
        |s: &&String| s.is_empty() || s.len() > 600 || s.contains(|c: char| c.is_whitespace() || "*{}".contains(c));
    if let Some(s) = d.may.prove.iter().find(exact) {
        c.say("may.prove", format!("{s} is not the exact name of a service, such as sts.amazonaws.com. The service says which name it expects, often as its audience."));
    }
    for k in d.may.directly.iter().filter(|k| !is_name(k)) {
        c.say("may.directly", format!("{k} is not a kind or a group of machines, such as macos-arm64."));
    }
    for a in d.may.reach.iter().filter(|a| !is_address(a)) {
        c.say("may.reach", format!("{a} is not an address such as registry.npmjs.org or *.npmjs.org."));
    }
    if d.may.read.iter().any(|p| p.0 == EVERYWHERE) {
        c.say("may.read", "Name each place. Only an agent can read every place that it was let in to.");
    }
    if d.steps.is_empty() || d.steps.len() > MOST {
        c.say("steps", format!("A workflow has 1 to {MOST} steps."));
    }
    let mut ids = BTreeSet::new();
    for (i, s) in d.steps.iter().enumerate() {
        c.step = Some(i);
        if !is_name(&s.id) || !ids.insert(&s.id) {
            c.say("id", format!("{} is not a name, or is used twice. Use letters, digits, - and _.", s.id));
        }
        for n in s.needs.iter().flatten() {
            match d.step(n) {
                None => c.say("needs", format!("There is no step called {n}.")),
                Some(other) if other.cleanup => {
                    c.say("needs", format!("{n} is cleanup, which comes after everything."))
                }
                Some(_) => {}
            }
        }
        if s.cleanup && s.is_many() {
            c.say("each", "The cost of cleanup is set aside before the run starts, so it cannot depend on a list.");
        }
        if s.cleanup && s.agent.is_some() {
            c.say("cleanup", "An agent cannot clean up, because nobody knows beforehand what that would cost.");
        }
        if s.cleanup && s.needs.as_ref().is_some_and(|n| !n.is_empty()) {
            c.say("needs", "Cleanup always comes after everything else, so it needs nothing.");
        }
    }
    let before = match earlier(d) {
        Ok(b) => b,
        Err(circle) => {
            c.step = None;
            c.say("steps", format!("These steps wait on each other in a circle: {}.", circle.join(", ")));
            return c.found;
        }
    };
    let mut checks = BTreeSet::new();
    for (i, s) in d.steps.iter().enumerate() {
        c.step = Some(i);
        step_problems(&mut c, s, &before[i], known);
        if let Some(name) = &s.check
            && (name.trim().is_empty()
                || name.len() > 100
                || name.ends_with(')')
                || name.chars().any(char::is_control)
                || !checks.insert(name))
        {
            c.say("check", "A check needs a name of its own, of at most 100 characters, without a bracket at its end.");
        }
    }
    c.step = None;
    let all = d.steps.iter().map(|s| s.id.clone()).collect();
    d.outputs.values().for_each(|v| c.values("outputs", v, &all));
    c.found
}

fn deploy_problems(c: &mut Checker, s: &Step, d: &Deploy) {
    if s.run.is_none() {
        c.say("deploy", "Give the command that deploys, with run.");
    }
    if !c.d.may.deploy.contains(&d.to) {
        c.say("deploy.to", format!("Add {} to may.deploy, so that whoever turns this on sees it.", d.to));
    }
    if s.is_many() || s.cleanup || !s.reuse.is_empty() {
        c.say("deploy", "A deployment is one step. Leave out each, matrix, split, reuse and cleanup.");
    }
    let grow = d.parts.windows(2).all(|w| w[0] < w[1]);
    if !grow || d.parts.len() > 20 || d.parts.iter().any(|p| *p == 0 || *p > 100) {
        c.say("deploy.parts", "Give growing numbers from 1 to 100, such as [10, 50, 100].");
    }
    if d.minutes > 7 * 24 * 60 {
        c.say("deploy.minutes", "Wait at most a week between parts.");
    }
    if d.healthy.as_ref().is_some_and(|h| h.trim().is_empty() || h.contains("{{")) {
        c.say("deploy.healthy", "Give a command that fails if something is wrong. It reads values as \"$NAME\".");
    }
}

fn step_problems(c: &mut Checker, s: &Step, before: &BTreeSet<String>, known: &Known) {
    s.with.values().for_each(|v| c.values("with", v, before));
    if s.uses.is_none() && !s.with.is_empty() {
        c.say("with", "Only a shared step is given something with this. Commands get values through env.");
    }
    match s.kinds().as_slice() {
        [_] => {}
        // Why nothing is in its place is said already.
        [] if s.uses.is_some() => return,
        [] => c.say("", "Say what this step does with one of run, agent, ask, act, call, wait and workflow."),
        _ => c.say("", "A step does one thing. Make a second step for the other."),
    }
    c.condition("when", s.when.as_ref(), before);
    if usize::from(s.each.is_some()) + usize::from(!s.matrix.is_empty() || s.split.is_some()) > 1 {
        c.say("each", "Use either each, or matrix and split.");
    }
    if !s.reuse.is_empty() && s.run.is_none() {
        c.say("reuse", "Only the results of commands can be used again.");
    }
    if s.reuse.iter().any(|p| !is_inside(p)) {
        c.say("reuse", "Give paths inside the repository, without .. and not starting with /.");
    }
    if let Some(d) = &s.deploy {
        deploy_problems(c, s, d);
    }
    if let Some(p) = &s.preview {
        if s.run.is_none() || s.deploy.is_some() {
            c.say("preview", "Give the command that serves it, with run.");
        }
        if s.is_many() || s.cleanup || !s.reuse.is_empty() {
            c.say("preview", "A preview is one step. Leave out each, matrix, split, reuse and cleanup.");
        }
        if p.port == 0 {
            c.say("preview.port", "Give the port that the command serves on, such as 3000.");
        }
        if p.hours.is_some_and(|h| h == 0 || h > 7 * 24) {
            c.say("preview.hours", "A preview lasts from an hour to a week.");
        }
    }
    if let Some(w) = &s.workbench {
        if c.d.steps.len() != 1 || !c.d.on.is_empty() {
            c.say("workbench", "A workbench is the only step of its workflow, and nothing starts it. People open it.");
        }
        if s.is_many() || s.cleanup || !s.secrets.is_empty() || !s.prove.is_empty() || !s.keep.is_empty() {
            c.say("workbench", "Leave out each, matrix, split, cleanup, secrets, prove and keep.");
        }
        c.between("workbench.idle", w.idle, 5, 8 * 60);
        c.between("workbench.keep", w.keep, 1, 90);
        c.between("workbench.hours", w.hours, 1, 24);
    }
    if s.without.iter().any(|w| w.is_empty() || w.keys().any(|k| !s.matrix.contains_key(k))) {
        c.say("without", "Name settings that are in the matrix.");
    }
    if let Some(p) = &s.split {
        c.between("split.into", Some(p.into), 1, 50);
        if !is_inside(&p.files) {
            c.say("split.files", "Give a path inside the step's folder, without .. and not starting with /.");
        }
        if s.run.is_none() {
            c.say("split", "Only commands can be split.");
        }
    }
    if s.each.is_none() && s.is_many() {
        let all = s.combinations().len();
        if all == 0 || all > MOST {
            c.say("matrix", format!("This gives {all} combinations. It has to be 1 to {MOST}."));
        }
    }
    if let Some(i) = &s.image {
        c.values("image", &i.as_str().into(), before);
    }
    if let Some(each) = &s.each {
        c.values("each", each, before);
        if !(each.is_array() || each.is_string()) || each.as_array().is_some_and(|a| a.len() > MOST) {
            c.say("each", format!("Give a list of at most {MOST} items, or a value that is a list."));
        }
        if s.check.is_some() && each.is_string() {
            c.say("check", "A check needs a list that is written out, so that it is known what has to pass.");
        }
    }
    if s.run.as_ref().is_some_and(|r| r.trim().is_empty()) {
        c.say("run", "The command is empty.");
    }
    for (field, text) in [("setup", &s.setup), ("run", &s.run)] {
        if text.as_ref().is_some_and(|r| r.contains("{{")) {
            c.say(field, "Give values to a command through env, and read them as \"$NAME\". Filled into the command, text that someone else wrote could run as part of it.");
        }
    }
    for (name, v) in &s.env {
        if !is_name(name) || name.contains('-') {
            c.say("env", format!("{name} cannot be the name of an environment variable."));
        }
        c.values("env", &v.as_str().into(), before);
    }
    for name in s.secrets.iter().filter(|n| !c.d.may.secrets.contains(n)).cloned().collect::<Vec<_>>() {
        c.say("secrets", format!("Add {name} to may.secrets, so that whoever turns this on sees it."));
    }
    for (name, service) in &s.prove {
        if !is_name(name) || name.contains('-') {
            c.say("prove", format!("{name} cannot be the name of an environment variable."));
        }
        if s.env.contains_key(name) || s.secrets.contains(name) {
            c.say("prove", format!("{name} is also given in env or secrets. Give one of them another name."));
        }
        if !c.d.may.prove.contains(service) {
            c.say("prove", format!("Add {service} to may.prove, so that whoever turns this on sees it."));
        }
    }
    let on_machine = s.has_machine() || s.kind() == Kind::Agent;
    if !on_machine && !s.prove.is_empty() {
        c.say("prove", "Only commands and agents can prove who they are.");
    }
    if !on_machine && !(s.env.is_empty() && s.image.is_none() && s.setup.is_none() && s.machines.is_none()) {
        c.say("env", "Only commands and agents have an environment.");
    }
    let kept = s.services.is_empty() && s.keep.is_empty() && s.take.is_empty() && s.cache.is_empty();
    if !on_machine && !kept {
        c.say("keep", "Only commands and agents have services, a cache, and files to keep or take.");
    }
    for v in s.services.iter().flat_map(|v| v.env.values()) {
        c.values("services", &v.as_str().into(), before);
    }
    if s.services.iter().any(|v| v.image.trim().is_empty() || v.port == 0) {
        c.say("services", "A service has an image, and the port at which it answers.");
    }
    if s.keep.iter().any(|k| !is_inside(&k.path)) {
        c.say("keep", "Give a path inside the step's folder, without .. and not starting with /.");
    }
    for f in s.keep.iter().filter_map(|k| k.format.as_deref()).filter(|f| !FORMATS.contains(f)) {
        c.say("keep", format!("Nothing reads the format {f}. Use one of {}, or leave it out.", FORMATS.join(", ")));
    }
    if s.keep.iter().filter_map(|k| k.about.as_deref()).any(|a| a != "code" && a != "model") {
        c.say("keep", "What a result is about is code or model.");
    }
    if s.keep.iter().any(|k| k.days.is_some_and(|d| d == 0 || d > 400)) {
        c.say("keep", "Files are kept for 1 to 400 days.");
    }
    if s.keep.iter().any(|k| k.about.as_deref().is_some_and(|a| a != "code" && a != "model")) {
        c.say("keep", "A result is about code or about a model.");
    }
    for t in s.take.iter().filter(|t| !before.contains(*t)) {
        c.say("take", format!("Step {t} may not have ended by then. Add it to needs."));
    }
    let names: BTreeSet<&String> = s.cache.iter().map(|k| &k.name).collect();
    if names.len() != s.cache.len() || s.cache.iter().any(|k| !is_name(&k.name) || k.paths.is_empty()) {
        c.say("cache", "Each cache has a name of its own and at least one folder.");
    }
    if s.cache.iter().any(|k| k.key.iter().any(|f| !is_inside(f)) || k.paths.iter().any(|p| p.contains(".."))) {
        c.say("cache", "Give files and folders without .. in them.");
    }
    if !s.has_machine() && s.call.is_none() && !s.secrets.is_empty() {
        c.say("secrets", "Only commands and calls can use secrets.");
    }
    c.between("minutes", s.minutes, 1, 60 * 24);
    c.between("retries", Some(s.retries), 0, 10);
    c.between("retry_seconds", s.retry_seconds, 1, 3600);
    if let Some(a) = &s.agent {
        c.dollars("agent.dollars", a.dollars);
        c.values("agent.task", &a.task.as_str().into(), before);
        if a.agent.is_empty() || a.task.trim().is_empty() {
            c.say("agent", "Choose an agent and say what it should do.");
        }
    }
    if let Some(a) = &s.ask {
        let distinct: BTreeSet<&String> = a.options.iter().collect();
        if a.question.trim().is_empty() || distinct.len() < 2 || distinct.len() != a.options.len() {
            c.say("ask", "A question needs at least two different options.");
        }
        if a.recommend.as_ref().is_some_and(|r| !a.options.contains(r)) {
            c.say("ask.recommend", "Recommend one of the options.");
        }
        c.between("ask.hours", a.hours, 1, 24 * 90);
        c.values("ask.question", &a.question.as_str().into(), before);
    }
    if let Some(a) = &s.act {
        if !(known.op)(&a.op) {
            c.say("act.op", format!("There is no action called {}.", a.op));
        }
        c.values("act.input", &a.input, before);
    }
    if let Some(a) = &s.call {
        c.values("call.url", &a.url.as_str().into(), before);
        a.headers.values().for_each(|h| c.values("call.headers", &h.as_str().into(), before));
        a.body.iter().for_each(|b| c.values("call.body", b, before));
        let host = a.url.strip_prefix("https://").and_then(|r| r.split(['/', ':', '?']).next()).unwrap_or_default();
        if host.is_empty() || host.contains("{{") {
            c.say("call.url", "Start with https:// and a fixed address. Only what follows it can be filled in.");
        } else if !c.d.may.reach.iter().any(|r| reaches(r, host)) {
            c.say("call.url", format!("Add {host} to may.reach, so that whoever turns this on sees it."));
        }
        if a.method.as_deref().is_some_and(|m| !["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"].contains(&m)) {
            c.say("call.method", "Use GET, HEAD, POST, PUT, PATCH or DELETE.");
        }
    }
    if let Some(w) = &s.wait {
        if w.minutes.is_some() == w.event.is_some() {
            c.say("wait", "Wait for either some minutes or an event.");
        }
        if let Some(e) = w.event.as_ref().filter(|e| !(known.event)(e)) {
            c.say("wait.event", format!("There is no event called {e}."));
        }
        c.between("wait.minutes", w.minutes, 1, 60 * 24 * 90);
        c.between("wait.at_most_minutes", w.at_most_minutes, 1, 60 * 24 * 90);
        c.condition("wait.when", w.when.as_ref(), before);
    }
    if let Some(w) = &s.workflow {
        w.inputs.values().for_each(|v| c.values("workflow.inputs", v, before));
    }
}

/// The names that the values of a step start with, such as `inputs` or `steps`.
pub(crate) fn reads(s: &Step) -> BTreeSet<String> {
    fn of(v: &Value, out: &mut BTreeSet<String>) {
        match v {
            Value::String(s) => {
                for p in expr::pieces(s).unwrap_or_default() {
                    if let expr::Piece::Value(e) = p {
                        out.extend(expr::paths(&e).into_iter().filter_map(|p| p.first().cloned()));
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|v| of(v, out)),
            Value::Object(o) => o.values().for_each(|v| of(v, out)),
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    of(&serde_json::to_value(s).unwrap_or_default(), &mut out);
    for when in [s.when.as_ref(), s.wait.as_ref().and_then(|w| w.when.as_ref())].into_iter().flatten() {
        if let Ok(e) = expr::parse(when) {
            out.extend(expr::paths(&e).into_iter().filter_map(|p| p.first().cloned()));
        }
    }
    out
}

/// Whether an entry of `may.reach` covers a host.
pub use kernel::policy::reaches;

fn accepts(i: &Input, v: &Value) -> Result<(), String> {
    let good = match i.kind {
        InputKind::Text => v.is_string(),
        InputKind::Number => v.is_number(),
        InputKind::YesNo => v.is_boolean(),
        InputKind::Choice => v.as_str().is_some_and(|s| i.options.iter().any(|o| o == s)),
    };
    let what = match i.kind {
        InputKind::Text => "a text".into(),
        InputKind::Number => "a number".into(),
        InputKind::YesNo => "true or false".into(),
        InputKind::Choice => format!("one of {}", i.options.join(", ")),
    };
    if good { Ok(()) } else { Err(format!("{} has to be {what}.", i.name)) }
}
/// Checks what was given for the inputs, and fills in the defaults.
pub fn inputs(d: &Definition, given: &BTreeMap<String, Value>) -> Result<BTreeMap<String, Value>, String> {
    if let Some(name) = given.keys().find(|n| !d.inputs.iter().any(|i| i.name == **n)) {
        return Err(format!("There is no input called {name}."));
    }
    let mut out = BTreeMap::new();
    for i in &d.inputs {
        let v = given.get(&i.name).or(i.default.as_ref()).ok_or_else(|| format!("{} has to be given.", i.name))?;
        accepts(i, v)?;
        out.insert(i.name.clone(), v.clone());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_kind_of_value_is_named_in_plain_words() {
        let of = |text: &str| read(text).unwrap_err().message;
        assert_eq!(
            of("name = \"x\"\n[on]\nby_hand = true\n"),
            "Here is a table, and this needs a list, such as [\"a\"], or a table under [[two brackets]]."
        );
        assert_eq!(of("name = 3\n"), "Here is the number `3`, and this needs a text in quotes.");
        assert_eq!(of("name = [\"x\"]\n"), "Here is a list, and this needs a text in quotes.");
        assert!(of("nmae = \"x\"\n").starts_with("Unknown field"));
    }

    fn check(text: &str) -> Vec<String> {
        let known = Known { event: &|e| e == "ticket.closed", op: &|o| o == "tickets.create" };
        problems(&read(text).unwrap(), &known).into_iter().map(|p| format!("{}: {}", p.field, p.message)).collect()
    }
    const GOOD: &str = r#"
        name = "Example"
        on = [{ event = "ticket.closed", when = "event.data.status == 'done'" }, { by_hand = true }]
        inputs = [{ name = "why", default = "none" }]
        may = { write = ["team:core"], reach = ["*.example.com"], secrets = ["KEY"] }
        [[steps]]
        id = "test"
        run = "make test"
        env = { WHY = "{{ inputs.why }}" }
        secrets = ["KEY"]
        [[steps]]
        id = "each"
        each = ["a", "b"]
        act = { op = "tickets.create", input = { team = "core", title = "{{ each }} {{ steps.test.state }}" } }
        [[steps]]
        id = "tell"
        needs = []
        call = { url = "https://api.example.com/{{ event.subject }}" }
        [[steps]]
        id = "clean"
        cleanup = true
        run = "echo $X"
        env = { X = "{{ steps.each.state }}" }
    "#;

    #[test]
    fn a_good_workflow_has_no_problems_and_survives_being_written_down() {
        assert_eq!(check(GOOD), Vec::<String>::new());
        let d = read(GOOD).unwrap();
        assert_eq!(read(&write(&d).unwrap()).unwrap(), d);
        assert_eq!(d.needs(1), ["test"]);
        assert!(d.needs(2).is_empty() && d.needs(3).is_empty());
    }

    #[test]
    fn each_mistake_is_found_where_it_is() {
        for (from, to, expected) in [
            ("ticket.closed", "ticket.eaten", "on: There is no event called ticket.eaten."),
            ("tickets.create", "tickets.eat", "act.op: There is no action called tickets.eat."),
            ("make test", "make {{ inputs.why }}", "run: Give values to a command through env"),
            ("inputs.why", "inputs.how", "env: There is no input called how."),
            ("steps.test.state", "steps.tell.state", "act.input: Step tell may not have ended by then."),
            ("needs = []", "needs = [\"tell\"]", "steps: These steps wait on each other in a circle: tell."),
            ("needs = []", "needs = [\"nope\"]", "needs: There is no step called nope."),
            ("\"*.example.com\"", "\"other.org\"", "call.url: Add api.example.com to may.reach"),
            ("\"*.example.com\"", "\"*\"", "may.reach: * is not an address"),
            (", secrets = [\"KEY\"]", "", "secrets: Add KEY to may.secrets"),
            ("needs = []", "prove = { AT = \"a.example\" }", "prove: Add a.example to may.prove"),
            ("api.example.com", "{{ event.subject }}", "call.url: Start with https:// and a fixed address."),
            ("each = [\"a\", \"b\"]", "", "act.input: Only a step with each has an item to read."),
            ("== 'done'", "= 'done'", "on: = has no meaning in a condition."),
            ("id = \"tell\"", "id = \"test\"", "id: test is not a name, or is used twice."),
            ("needs = []", "minutes = 0", "minutes: This goes from 1 to 1440."),
        ] {
            let text = GOOD.replace(from, to);
            assert_ne!(text, GOOD);
            let found = check(&text);
            assert!(found.iter().any(|p| p.starts_with(expected)), "{to}: {found:?}");
        }
        assert_eq!(read("name = \"x\"\n\nstep = 1").unwrap_err().line, Some(3));
    }

    #[test]
    fn an_address_does_not_cover_its_lookalikes() {
        assert!(reaches("*.example.com", "a.example.com") && reaches("example.com", "example.com"));
        for (entry, host) in
            [("*.example.com", "example.com"), ("*.example.com", "badexample.com"), ("example.com", "a.example.com")]
        {
            assert!(!reaches(entry, host), "{entry} {host}");
        }
    }
}
