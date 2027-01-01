//! Corrections that last (FAC-32). A person says what an agent should have done, Plumbline proposes
//! where to keep it, and someone who may change that place agrees. From then on each run says which
//! corrections it was given.
//!
//! Where a correction can be kept belongs to other areas. `crates/app` knows them ([`Places`]).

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

mod against;
mod asked;
mod belief;
mod earlier;
mod model;
mod ops;
mod told;

pub use against::{differs, says_the_same};
pub use asked::*;
pub use belief::*;
pub use earlier::*;
pub use model::*;
pub use ops::*;
pub use told::*;

use kernel::*;

pub fn register(r: Registry) -> Registry {
    r.query::<List>()
        .query::<Get>()
        .command::<Propose>()
        .command::<Keep>()
        .command::<Change>()
        .command::<Retire>()
        .query::<Mine>()
        .command::<Heard>()
        .query::<AskedAlready>()
        .query::<FinishedBefore>()
        .command::<Redo>()
        .query::<Same>()
        .command::<SetRight>()
        .event::<CorrectionChanged>()
        .event::<CorrectionHeard>()
        .follower("corrections", ops::wants, ops::hear)
}
