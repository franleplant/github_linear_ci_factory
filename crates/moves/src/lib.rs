//! Work with an agent that moves between someone's own machine and here (FAC-38): the conversation, the plan,
//! the branch it is on, and the ticket.
//!
//! What arrives is what that person's client reports. Nothing starts before the person has read exactly what
//! arrived and accepted it. What leaves is what they were shown. Recognizable credentials are left out both
//! ways. The hold on the ticket goes along in the same commit, so there are never two who work on it.
//! How to start an agent, and who holds a ticket, belongs to other areas. `crates/app` knows ([`Ways`]).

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

mod away;
mod here;
mod model;

pub use away::*;
pub use here::*;
pub use model::*;

use kernel::*;

pub fn register(r: Registry) -> Registry {
    r.query::<List>()
        .query::<Get>()
        .command::<Send>()
        .command::<Accept>()
        .command::<Decline>()
        .query::<Look>()
        .command::<Take>()
        .event::<WorkMoved>()
        .follower("moves", away::wants, away::hear)
}
