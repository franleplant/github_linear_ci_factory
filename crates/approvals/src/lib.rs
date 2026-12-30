//! Actions that a person has to approve first (FAC-9).
//!
//! A rule names operations. When an agent, a run or a program uses one of them where the rule holds,
//! the operation is carried out and called off again before anything is kept, so what it would have
//! done is known exactly. That is what a person is shown. The approval covers this and nothing else:
//! the same operation with the same input, by the same agent in the same run, while nothing that it
//! touches has changed, and once. The decision is `rules::approval`.
//!
//! A rule holds for everyone in a place, or for one agent wherever it works ([`AsksFirst`]). It can also
//! name a kind of step, such as publishing a version ([`Step`]).
//!
//! Asking people belongs to chat. `crates/app` turns a request into a question, and its answer into
//! [`answered`].

#[macro_use]
mod ops;
mod agent;
mod check;
mod many;
mod model;
mod record;
mod steps;

pub use agent::*;
pub use check::{WAITS, answered, ask_to_tell, asked_with, lapse, may_answer, may_tell, redo_of, told};
pub use many::*;
pub use model::*;
pub use ops::*;
pub use record::*;
pub use steps::{Step, made_of};

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    r.query::<Policies>()
        .query::<Get>()
        .query::<List>()
        .query::<OfAgentSteps>()
        .query::<OfAgentsSteps>()
        .query::<ForNew>()
        .command::<SetPolicy>()
        .command::<SetForAgent>()
        .command::<SetForAgents>()
        .command::<SetForNew>()
        .event::<PolicySet>()
        .event::<AsksFirstSet>()
        .event::<NewAskFirstSet>()
        .event::<ApprovalAsked>()
        .event::<ApprovalAnswered>()
        .event::<ApprovalUsed>()
        .check(check::check)
        .refusal_that_does(check::is_asking, |tx, who, _, r| check::keep(tx, who, r))
}
