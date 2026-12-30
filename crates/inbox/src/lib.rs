//! What reaches a person or agent without their asking: the inbox and what they follow (NAV-3,
//! NAV-11).
//!
//! No other area writes to an inbox. A follower of the log (`sort`) hands everything that happened
//! to `Sources::hear`, which `crates/app` fills in. That says who should be told, with the functions
//! in `tell`. So a command never waits for its notifications, nothing is told of a command that
//! failed, and after a crash the follower goes on exactly where it was.

pub mod away;
pub mod device;
pub mod follow;
pub mod home;
pub mod model;

pub mod ops;
pub mod routes;
pub mod saved;
pub mod sort;
pub mod tell;
pub mod untold;

pub use sort::Sources;
pub use tell::{Notice, news, over, settled, tell};

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    model::register_events(r)
        .query::<home::Show>()
        .query::<home::Count>()
        .query::<home::AtWork>()
        .command::<home::Look>()
        .command::<home::CaughtUp>()
        .query::<away::Since>()
        .query::<untold::Untold>()
        .command::<untold::Heard>()
        .query::<ops::List>()
        .query::<ops::Count>()
        .command::<ops::Clear>()
        .command::<ops::PutOff>()
        .command::<ops::BringBack>()
        .query::<follow::List>()
        .query::<follow::Get>()
        .command::<follow::Set>()
        .query::<routes::Get>()
        .command::<routes::Choose>()
        .query::<routes::Fetch>()
        .query::<device::List>()
        .command::<device::Add>()
        .command::<device::Show>()
        .command::<device::Test>()
        .command::<device::Remove>()
        .effect(device::PUSH, device::sent)
        .timer(routes::GO, routes::go)
        .effect(routes::MAIL, |_, _, _| Ok(()))
        .query::<saved::List>()
        .command::<saved::Save>()
        .command::<saved::Unsave>()
        .timer(saved::REMIND, saved::ring)
        .timer(ops::BACK, ops::is_back)
        .timer(ops::FORGET, ops::forget)
        .follower(sort::NAME, sort::wants, sort::hear)
}
