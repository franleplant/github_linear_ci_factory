//! Actions that a person has to approve first (FAC-9).
//!
//! A rule names operations. When an agent, a run or a program uses one of them where the rule holds,
//! the operation is carried out and called off again before anything is kept, so what it would have
//! done is known exactly. That is what a person is shown. The approval covers this and nothing else:
//! the same operation with the same input, by the same agent in the same run, while nothing that it
//! touches has changed, and once. The decision is `rules::approval`.
//!
//! Asking people belongs to chat. `crates/app` turns a request into a question, and its answer into
//! [`answered`].

mod check;
mod model;
mod ops;

pub use check::{WAITS, answered, ask_to_tell, asked_with, lapse, may_tell, redo_of, told};
pub use model::*;
pub use ops::*;

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    r.query::<Policies>()
        .query::<Get>()
        .query::<List>()
        .command::<SetPolicy>()
        .event::<PolicySet>()
        .event::<ApprovalAsked>()
        .event::<ApprovalAnswered>()
        .event::<ApprovalUsed>()
        .check(check::check)
        .refusal_that_does(check::is_asking, check::keep)
}
