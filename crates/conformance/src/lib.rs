//! Asks the TLA+ models whether what this Plumbline recorded is allowed (G1 to G5).
//!
//! TLC checks that the models in `spec/tla` keep their promises. The product is other code, so here
//! the product's own log is read as a history of the same model, from the same file: every event about a
//! ticket, a merge queue or a run of a workflow has to be a step that the model could take. It is done on every server, all the time, after the
//! fact. Nothing waits for it, and what it finds changes nothing: it is kept for people to look into.
//!
//! What it keeps are references and numbers, never what someone wrote.

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            type In = $in;
            type Out = $out;
        }
    };
}

mod ops;
pub mod queue;
pub mod runs;
pub mod tickets;
mod work;

pub use ops::*;
pub use work::{Found, NAME, Reached, Which, reached};

use kernel::Registry;

/// What the model says about one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Allowed,
    NotAllowed,
    /// The log does not say enough, because an older release wrote it.
    Unknown,
    /// Too many tickets hang together to look at them all.
    TooLarge,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    /// The position in the log.
    pub seq: u64,
    pub at: u64,
    /// Such as `ticket:k3f9`.
    pub subject: String,
    /// The name of the step in the model.
    pub step: String,
    pub verdict: Verdict,
}

pub fn register(r: Registry) -> Registry {
    r.query::<Get>().event::<NotAllowed>().worker(NAME, work::work)
}
