use crate::work::{self, Found, Reached, Which};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Never what someone wrote, so that it can be in the audit log.
#[derive(Serialize, JsonSchema)]
pub struct NotAllowed {
    pub model: String,
    pub subject: String,
    /// The name of the step in the model.
    pub step: String,
    /// The position in the log.
    pub seq: u64,
}
impl EventType for NotAllowed {
    const KIND: &'static str = "conformance.not_allowed";
    const ABOUT: &'static str =
        "Plumbline did something that one of its own models does not allow. That is a mistake in Plumbline.";
    const AUDITED: bool = true;
}

/// Said on the page, so that an empty list is never read as nothing being wrong.
fn covers(which: Which) -> &'static str {
    match which {
        Which::Tickets => {
            "This covers what the log says about who holds a ticket, what it waits for, and when it is finished, one step after another. It does not cover times: whether a hold ran out too early or too late. It does not cover pull requests, runs, decisions and dates that a ticket waits for. What the log does not say is not seen."
        }
        Which::MergeQueue => {
            "This covers that a queue only merges what passed every check that is required at that moment, as exactly the commit that was tested on top of the branch as it is, each pull request once and with the commits it was queued with, and that nothing leaves for a failure while something ahead of it is to blame. It does not cover approvals and other policy, priorities, private fixes, merges past the queue, or whether the checks themselves were right. What the log does not say is not seen."
        }
        Which::Workflows => {
            "This covers how a run of a workflow and its steps move: that runs about the same thing take turns as their workflow says, that a step only works while its run does and succeeds once, that nothing but cleanup works after a run was stopped, that a run only succeeds when none of its steps is still going on, and that a run that ended stays so. It does not cover which event started a run, approvals, times, who did a step, or whether a run should have failed. What the log does not say is not seen."
        }
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConformanceIn")]
pub struct GetIn {
    /// From an earlier answer, for the next page.
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NotAllowedStep")]
pub struct Shown {
    /// What it happened to, such as `ticket:k3f9`.
    pub subject: String,
    /// The name of the step in the model.
    pub step: String,
    /// The position in the log.
    pub seq: u64,
    pub at: u64,
    pub model: String,
    /// Which text of the model said so.
    pub version: String,
}
/// How far the log agrees with one model.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConformanceModel")]
pub struct Agrees {
    /// Its name, and which text of it is in use.
    pub model: String,
    pub version: String,
    /// Up to which position the log was read.
    pub reached: u64,
    /// How many steps the model allows, and how many it does not.
    pub allowed: u64,
    pub not_allowed: u64,
    /// Steps that could not be judged, because an older release did not write down enough.
    pub unknown: u64,
    /// Steps that could not be judged, because too much hangs together.
    pub too_large: u64,
    pub covers: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Conformance")]
pub struct GetOut {
    /// The model of tickets, which came first. Programs were promised that they find it here. It says
    /// nothing about the others, so read `models` instead.
    #[serde(flatten)]
    pub tickets: Agrees,
    /// Every model, that of tickets included.
    pub models: Vec<Agrees>,
    /// How long the log is.
    pub length: u64,
    /// Steps that are not allowed, the first ones first.
    pub items: Vec<Shown>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

operation!(Get: GetIn => GetOut, "conformance.get", "Check against the models", "Says whether everything that happened to tickets, in merge queues and in runs of workflows here is allowed by the models that Plumbline was checked with, and lists what is not. For administrators.");
impl Query for Get {
    fn run(v: &View, i: GetIn) -> Result<GetOut, Fault> {
        v.require(&Scope::org(), Level::Manage)?;
        let agrees = |which: Which| -> Result<Agrees, Fault> {
            let Reached { model, seq, allowed, not_allowed, unknown, too_large } = work::reached(v, which)?;
            let (version, covers) = (which.version(), covers(which).into());
            Ok(Agrees { model, version, reached: seq, allowed, not_allowed, unknown, too_large, covers })
        };
        let models = Which::ALL.into_iter().map(agrees).collect::<Result<_, _>>()?;
        let page = v.list::<Found>(&(), i.after.as_deref(), 100)?;
        let show = |f: Found| {
            let Found { subject, step, seq, at, model, version, .. } = f;
            Shown { subject, step, seq, at, model, version }
        };
        let items = page.items.into_iter().map(show).collect();
        Ok(GetOut { tickets: agrees(Which::Tickets)?, models, length: v.position()?, items, next: page.next })
    }
}
