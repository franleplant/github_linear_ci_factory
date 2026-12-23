//! Programs that people connect to act for them, such as an agent on their machine (MCP-6). This is
//! the part of OAuth 2.1 that decides: what a program asks for, what its person allows, and the
//! short-lived tokens that come of it. `crates/server/src/oauth.rs` speaks the protocol.
//!
//! No secret comes here. Codes and tokens are made by whoever hands them out, and only their
//! SHA-256 is seen by an operation or written to the log.

mod look_up;
mod model;
mod ops;
mod tokens;

pub use look_up::{Described, described};
pub use model::*;
pub use ops::*;
pub use tokens::*;

use kernel::Registry;

pub(crate) const LOOK_UP: &str = "programs.look_up";
pub(crate) const FORGET: &str = "programs.forget";

pub fn register(r: Registry) -> Registry {
    r.query::<Review>()
        .command::<LookUp>()
        .command::<Approve>()
        .query::<List>()
        .command::<Remove>()
        .query::<Rules>()
        .command::<SetRules>()
        .event::<Added>()
        .event::<Ended>()
        .event::<RulesChanged>()
        .effect(LOOK_UP, look_up::found)
        .worker("programs", look_up::work)
        .timer(FORGET, tokens::forget)
}
