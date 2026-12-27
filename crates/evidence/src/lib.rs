//! Evidence (EV): what is claimed about a change, what supports it, and how strongly.
//!
//! `format` reads what tools print. `change`, `critical`, `weakened`, `impact`, `statement` and
//! `measure` work things out from the code. `model` holds what is stored, `intake` takes evidence
//! in, and `standing` puts it all together by the rules in `rules::evidence`.
//!
//! What other areas use, connected in `crates/app`: [`intake::produced`] for what a run made,
//! [`policy::lacks`] for what a change still needs before it can merge, [`ops::merged`] when it
//! has, and [`links::Links`] for what this area needs from them.

/// Declares an operation: its name, title and what it is about.
macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            type In = $in;
            type Out = $out;
        }
    };
}

pub mod brief;
pub mod change;
pub mod claims;
pub mod critical;
pub mod format;
pub mod glance;
pub mod impact;
pub mod intake;
pub mod links;
pub mod measure;
pub mod model;
pub mod ops;
pub mod overview;
pub mod owed;
pub mod page;
pub mod pictures;
pub mod policy;
pub mod position;
pub mod revert;
pub mod source;
pub mod standing;
pub mod statement;
pub mod stopped;
pub mod tests_of;
pub mod uses;
pub mod usual;
pub mod weakened;
pub mod without;

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    let r = r
        .query::<page::Show>()
        .query::<brief::InShort>()
        .command::<page::PickCode>()
        .command::<claims::Add>()
        .command::<claims::Edit>()
        .command::<claims::Withdraw>()
        .command::<claims::Dispute>()
        .command::<claims::Ask>()
        .command::<owed::Say>()
        .command::<claims::StopAsking>()
        .command::<claims::Link>()
        .command::<claims::Unlink>()
        .command::<claims::AcceptMatch>()
        .command::<claims::TakeBackMatch>()
        .command::<claims::Review>()
        .command::<claims::AcceptReport>()
        .command::<policy::AcceptWarning>()
        .query::<policy::Get>()
        .command::<policy::Set>()
        .command::<ops::Submit>()
        .query::<ops::Get>()
        .query::<ops::CustomView>()
        .query::<ops::List>()
        .query::<ops::Results>()
        .command::<ops::Repeat>()
        .command::<ops::OpenTicket>()
        .command::<without::Try>()
        .query::<overview::Look>()
        .query::<ops::Properties>()
        .query::<ops::ClaimHistory>()
        .query::<ops::About>()
        .query::<stopped::WhatStops>()
        .command::<stopped::Question>()
        .query::<pictures::Show>()
        .effect(pictures::TAKE, pictures::taken)
        .timer(intake::EXPIRE, intake::expire)
        .timer(usual::MEASURE, usual::measure);
    model::register_events(r)
}
