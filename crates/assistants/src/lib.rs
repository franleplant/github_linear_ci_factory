//! An agent of one's own (FAC-31). One person talks with it in a direct conversation, and it hands parts of
//! what they want to other agents and workflows, follows them, and says there how it went.
//!
//! The conversation is private, so a run about it can write nowhere else, which the kernel sees to. The only
//! way out is [`Hand`]: a text, for one place, that the person wrote themselves or agreed to word for word.
//! How to talk in a conversation and how to start work belongs to other areas. `crates/app` knows ([`Ways`]).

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

mod hand;
mod model;
mod policy;
mod standing;
mod yours;

pub use hand::*;
pub use model::*;
pub use policy::*;
pub use standing::*;
pub use yours::*;

use kernel::*;

pub fn register(r: Registry) -> Registry {
    r.query::<Show>()
        .command::<Begin>()
        .command::<End>()
        .command::<Hand>()
        .command::<Answer>()
        .command::<SetStanding>()
        .command::<EndStanding>()
        .query::<Policy>()
        .command::<SetPolicy>()
        .event::<AssistantChanged>()
        .event::<AssistantPolicyChanged>()
        .timer(hand::GOES, hand::on_goes)
        .timer(hand::BACK, hand::on_back)
        .timer(standing::DUE, standing::on_due)
        .follower("assistants", hand::wants, hand::hear)
}
