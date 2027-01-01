//! Agents, the models they think with, and how they work (FAC).
//!
//! `definition` is what an agent is, `providers` where its models come from, and `work` how it goes
//! through a step of a workflow: a state machine in the log, moved by `rules::agents`. A request to
//! a model is a wish in the outbox, carried out by `think`. What the model asks for is an operation
//! like any other, done by `act` with the agent's own access. So a server can die at any moment,
//! and another goes on from the same place.

pub mod act;
pub(crate) mod added;
pub mod at_limit;
pub mod circles;
pub mod compare;
pub mod connections;
pub mod definition;
pub mod draft;
pub mod flags;
pub mod flow;
pub mod hands;
pub(crate) mod improve;
pub mod instead;
pub mod keys;
pub mod lacks;
pub mod mcp;
pub mod memory;
pub mod ops;
pub mod outage;
pub mod owed;
pub mod own;
pub mod pause;
pub mod people;
pub mod program;
pub mod providers;
pub mod quality;
pub mod reach;
pub mod ready;
pub mod short;
pub mod stopped;
pub mod talk;
pub mod think;
pub mod transcript;
pub mod tryout;
pub mod uses;
pub mod weakened;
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
    let r = added::register(r);
    let r = pause::register(r);
    let r = draft::register(r);
    let r = compare::register(r);
    let r = improve::register(r);
    let r = own::register(r);
    let r = memory::register(r);
    let r = tryout::register(providers::register(r));
    let r = stopped::register(outage::register(r));
    let r = short::register(circles::register(at_limit::register(lacks::register(r))));
    let r = quality::register(r);
    let r = ready::register(r);
    let r = connections::register(r);
    let r = transcript::register(r);
    let r = flow::register(r);
    let r = program::register(r);
    let r = flags::register(r);
    let r = weakened::register(r);
    r.reaction(work::on_event)
        .timer(work::BEGIN, work::on_begin)
        .timer(work::BACK, work::on_back)
        .timer(work::HANDED, work::on_handed)
        .timer(own::HEARD, own::on_heard)
        .timer(own::GONE, own::on_gone)
        .event::<work::Moved>()
        .effect(work::THINK, |_, _, _| Ok(()))
        .effect(work::ACT, |_, _, _| Ok(()))
        .effect(work::REACH, |_, _, _| Ok(()))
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
        .worker("agents.reach.1", reach::reach)
        .worker("agents.reach.2", reach::reach)
        .worker("agents.reach.3", reach::reach)
        .worker("agents.reach.4", reach::reach)
        .worker("connections.look", reach::look)
}
