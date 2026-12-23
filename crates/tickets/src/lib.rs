//! Tickets and planning: the unit of work, what it waits on, who holds it, and the plans it is
//! part of (TKT, PLAN, LIFE-3).
//!
//! `model` holds what is stored. `life` moves tickets and `links` works out what they wait on, both
//! by the rules in `crates/rules`. `outside` is what other areas report. The rest are operations.

pub mod dates;
pub mod flow;
pub mod life;
pub mod links;
pub mod model;
pub mod ops;
pub mod outside;
pub mod temporary;
pub mod work;

use kernel::Registry;

/// Declares an operation: its name, title and description, and what goes in and out.
#[macro_export]
#[doc(hidden)]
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

pub fn register(r: Registry) -> Registry {
    let r = r
        .command::<ops::Create>()
        .query::<ops::Get>()
        .query::<ops::List>()
        .query::<ops::History>()
        .command::<ops::Update>()
        .command::<ops::Link>()
        .command::<ops::Unlink>()
        .command::<ops::PutOff>()
        .command::<ops::Move>()
        .query::<work::Ready>()
        .query::<work::Why>()
        .command::<work::Claim>()
        .command::<work::ClaimNext>()
        .command::<work::Renew>()
        .command::<work::Release>()
        .command::<work::TakeOver>()
        .command::<work::HandBack>()
        .command::<work::AddNote>()
        .query::<work::Notes>()
        .command::<work::Finish>()
        .command::<work::Cancel>()
        .command::<work::Reopen>()
        .command::<work::SetStatus>()
        .query::<flow::GetFlow>()
        .command::<flow::SetFlow>()
        .timer("tickets.hold", life::hold_may_end)
        .timer("tickets.date", links::date_came)
        .timer("tickets.temporary", temporary::over);
    flow::said::register_events(model::said::register_events(r))
}
