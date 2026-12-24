use crate::work::{self, Found};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Never what someone wrote, so that it can be in the audit log.
#[derive(Serialize, JsonSchema)]
pub struct NotAllowed {
    pub subject: String,
    /// The name of the step in the model.
    pub step: String,
    /// The position in the log.
    pub seq: u64,
}
impl EventType for NotAllowed {
    const KIND: &'static str = "conformance.not_allowed";
    const ABOUT: &'static str =
        "Plumbline did something that its own model of tickets does not allow. That is a mistake in Plumbline.";
    const AUDITED: bool = true;
}

/// Said on the page, so that an empty list is never read as nothing being wrong.
const COVERS: &str = "This covers what the log says about who holds a ticket, what it waits for, and when it is finished, one step after another. It does not cover times: whether a hold ran out too early or too late. It does not cover pull requests, runs, decisions and dates that a ticket waits for, or anything other than tickets. What the log does not say is not seen.";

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
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Conformance")]
pub struct GetOut {
    /// The model's name, and which text of it is in use.
    pub model: String,
    pub version: String,
    /// Up to which position the log was read, and how long it is.
    pub reached: u64,
    pub length: u64,
    /// How many steps the model allows, and how many it does not.
    pub allowed: u64,
    pub not_allowed: u64,
    /// Steps that could not be judged, because an older release did not write down enough.
    pub unknown: u64,
    /// Steps that could not be judged, because too many tickets hang together.
    pub too_large: u64,
    /// Those that are not allowed, the first ones first.
    pub items: Vec<Shown>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    pub covers: String,
}

operation!(Get: GetIn => GetOut, "conformance.get", "Check against the models", "Says whether everything that happened to tickets here is allowed by the model that Plumbline was checked with, and lists what is not. For administrators.");
impl Query for Get {
    fn run(v: &View, i: GetIn) -> Result<GetOut, Fault> {
        v.require(&Scope::org(), Level::Manage)?;
        let r = work::reached(v)?;
        let page = v.list::<Found>(&(), i.after.as_deref(), 100)?;
        let show = |f: Found| {
            let Found { subject, step, seq, at, model, version, .. } = f;
            Shown { subject, step, seq, at, model, version }
        };
        Ok(GetOut {
            model: r.model,
            version: work::version(),
            reached: r.seq,
            length: v.position()?,
            allowed: r.allowed,
            not_allowed: r.not_allowed,
            unknown: r.unknown,
            too_large: r.too_large,
            items: page.items.into_iter().map(show).collect(),
            next: page.next,
            covers: COVERS.into(),
        })
    }
}
