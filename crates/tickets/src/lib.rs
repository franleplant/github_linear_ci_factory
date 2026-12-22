//! Tickets: the unit of work (TKT). This is the first slice, and the pattern other areas follow:
//! records and events in `model`, one operation per thing a person or agent can do in `ops`.

pub mod model;
pub mod ops;

use keel_kernel::Registry;

pub fn register(r: Registry) -> Registry {
    r.command::<ops::Create>()
        .query::<ops::Get>()
        .query::<ops::List>()
        .query::<ops::Ready>()
        .command::<ops::Link>()
        .command::<ops::Unlink>()
        .command::<ops::Claim>()
        .command::<ops::ClaimNext>()
        .command::<ops::Renew>()
        .command::<ops::Release>()
        .command::<ops::Finish>()
        .command::<ops::Cancel>()
        .command::<ops::Reopen>()
        .event::<model::Created>()
        .event::<model::Linked>()
        .event::<model::Unlinked>()
        .event::<model::Claimed>()
        .event::<model::Released>()
        .event::<model::Closed>()
        .event::<model::Reopened>()
}
