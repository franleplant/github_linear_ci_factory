//! Agents, the models they think with, and how they work (FAC).
//!
//! `definition` is what an agent is, `providers` where its models come from, and `work` how it goes
//! through a step of a workflow: a state machine in the log, moved by `rules::agents`. A request to
//! a model is a wish in the outbox, carried out by `think`. What the model asks for is an operation
//! like any other, done by `act` with the agent's own access. So a server can die at any moment,
//! and another goes on from the same place.

pub mod act;
pub mod definition;
pub mod ops;
pub mod providers;
pub mod talk;
pub mod think;
pub mod transcript;
pub mod work;

use kernel::Registry;

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl kernel::Operation for $name {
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
    ($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* }) => {
        #[derive(serde::Serialize, schemars::JsonSchema)]
        pub struct $name { $(pub $f: $t),* }
        impl kernel::EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
        }
    };
}
pub(crate) use {event, operation};

pub fn register(r: Registry) -> Registry {
    let r = ops::register(r);
    let r = providers::register(r);
    let r = transcript::register(r);
    r.reaction(work::on_event)
        .timer(work::BEGIN, work::on_begin)
        .event::<work::Moved>()
        .effect(work::THINK, |_, _, _| Ok(()))
        .effect(work::ACT, |_, _, _| Ok(()))
        // Several, because a model takes its time and each request holds one of them up.
        .worker("agents.think.1", think::think)
        .worker("agents.think.2", think::think)
        .worker("agents.think.3", think::think)
        .worker("agents.think.4", think::think)
        .worker("agents.think.5", think::think)
        .worker("agents.think.6", think::think)
        .worker("agents.think.7", think::think)
        .worker("agents.think.8", think::think)
        .worker("agents.act.1", act::act)
        .worker("agents.act.2", act::act)
}
