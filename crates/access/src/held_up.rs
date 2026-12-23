use crate::model::*;
use kernel::follow::behind;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Something that should have followed from an event, and has not yet.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Late {
    /// What has not heard of it, such as `inbox`.
    pub part: String,
    /// The event's name, such as `ticket.closed`.
    pub event: String,
    /// What it was about. Absent if you cannot see that.
    pub object: Option<String>,
    /// When it happened. Milliseconds since 1970.
    pub at: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeldUpOut {
    pub items: Vec<Late>,
    /// There are more than these.
    pub more: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeldUpIn {}
operation!(HeldUp: HeldUpIn => HeldUpOut, "access.held_up", "What is held up", "What should have followed from something that happened and failed, such as telling another service. Each is tried again every minute. For administrators. If something stays here, its cause is in what the server prints.");
impl Query for HeldUp {
    fn run(view: &View, _: HeldUpIn) -> Result<HeldUpOut, Fault> {
        const MOST: usize = 100;
        view.require(&Scope::org(), Level::Manage)?;
        let mut all = behind(view, MOST + 1)?;
        let more = all.len() > MOST;
        all.truncate(MOST);
        let late = |b: kernel::follow::Behind| {
            let e = b.happened.event;
            let object = (view.level(&e.scope)? >= Level::Read).then_some(e.subject);
            Ok(Late { part: b.follower, event: e.kind, object, at: b.happened.at })
        };
        Ok(HeldUpOut { items: all.into_iter().map(late).collect::<Result<_, Fault>>()?, more })
    }
}
