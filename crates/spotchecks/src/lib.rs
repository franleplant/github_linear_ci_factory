//! Spot checks (FAC-33). A share of the work that no person looked at is picked at random, and a person
//! who took no part in it says whether they would have accepted it.
//!
//! Whether something is picked follows from a signature of the server over what it is. Nobody without the
//! server's key can know it before the work has ended, and everyone with its public key can check it later.
//! What work there is, and what it is about, belongs to other areas. `crates/app` knows them ([`Sources`]).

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
macro_rules! event {
    ($name:ident $kind:literal $about:literal) => {
        #[derive(Serialize, JsonSchema)]
        pub struct $name {
            pub subject: String,
        }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
        }
    };
}

mod model;
mod ops;
mod policy;

pub use model::*;
pub use ops::*;
pub use policy::*;

use kernel::*;

pub fn register(r: Registry) -> Registry {
    r.query::<Policies>()
        .command::<SetPolicy>()
        .query::<List>()
        .query::<Get>()
        .command::<Look>()
        .event::<Picked>()
        .event::<LookedAt>()
        .event::<PolicyChanged>()
        .follower("spot checks", ops::wants, ops::hear)
}
