//! How freely an agent works follows from how its work turned out (FAC-35). This keeps, for every agent,
//! what became of each piece of work that is over, says next to it what the agent may do without a person,
//! and takes an agent out of a policy whose results said so. Only a person puts it back.
//!
//! Policies belong to the area they are about, which asks [`stand`] before it goes by one.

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
mod give;
mod model;
mod show;
mod stand;

pub use give::*;
pub use model::*;
pub use show::*;
pub use stand::*;

use kernel::*;

pub fn register(r: Registry) -> Registry {
    r.query::<Show>()
        .command::<Give>()
        .command::<Take>()
        .event::<FreedomLost>()
        .event::<FreedomGiven>()
        .event::<FreedomAsked>()
}
