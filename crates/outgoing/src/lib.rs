//! Outgoing web requests (MCP-16): what happens is sent on to other services, signed, retried, and
//! kept in a log from which it can be sent again.
//!
//! A [`Delivery`] is made in the same commit as the event it is about, so none is missed and none
//! made twice. Sending is outside work: the server takes it from the outbox, sends it, and brings
//! back what came of it. A receiver can get the same one more than once, always with the same id.

mod model;
mod ops;
pub mod sign;

pub use model::*;
pub use ops::*;

use kernel::Registry;

/// The kind of outside work the server takes: `{"delivery": "…"}`.
pub const SEND: &str = "outgoing.send";
pub(crate) const REPEAT: &str = "outgoing.repeat_some";

pub fn register(r: Registry) -> Registry {
    r.command::<Create>()
        .command::<Edit>()
        .command::<Remove>()
        .query::<List>()
        .query::<Get>()
        .query::<Deliveries>()
        .query::<One>()
        .command::<Try>()
        .command::<Repeat>()
        .command::<RepeatAll>()
        .event::<Changed>()
        .event::<Stopped>()
        .follower("outgoing", concerns, send_on)
        .effect(SEND, sent)
        .timer(REPEAT, repeat_some)
}
