//! Agents that get in each other's way (FAC-37): they undo each other's work, wait in a circle or for
//! nothing, write to each other without result, do the same twice, pass a ticket on unfinished, fail at the same thing again and
//! again, or hold to a rule that nobody set.
//!
//! This is apart from flags (FAC-30). It implies no fault, holds nothing up, and nobody has to close
//! it: whether it goes on is worked out from the record each time someone looks. `crates/app` knows
//! where agents work and write ([`Watch`]).

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $extra: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

pub mod heard;
mod model;
mod ops;
mod watch;

pub use model::*;
pub use ops::*;
pub use watch::{Act, Did, Named, Piece, Watch, left_at, left_by};

use kernel::*;

pub fn register(r: Registry) -> Registry {
    r.query::<List>()
        .query::<Get>()
        .query::<Mine>()
        .command::<Settle>()
        .command::<Heard>()
        .event::<Noticed>()
        .event::<TroubleHeard>()
        .put_again::<Leaves>("tickets that agents left unfinished, by agent", None)
        .follower("trouble", watch::wants, watch::hear)
}
