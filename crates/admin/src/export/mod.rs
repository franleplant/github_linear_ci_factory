//! Exports: all that an organization has, or all that is someone's own, as one archive in open
//! formats (ADM-8).
//!
//! What goes in is said by [`contents::Kind`]s, one for each table. A worker reads them a few
//! records at a time, as whoever asked, so an export never has more than they can see at that
//! moment. Each piece is kept in the file store as soon as it is made, and an interruption loses at
//! most one. The archive itself is put together while it is downloaded: see [`archive`].

pub mod archive;
pub mod contents;
mod make;
mod model;
mod ops;

pub use contents::{Contents, Held, How, Kind, OF_OWNERS, own};
pub use make::work;
pub use model::*;
pub use ops::*;

use kernel::Registry;

pub(crate) fn register(r: Registry) -> Registry {
    ops::register(r)
        .event::<Announced>()
        .event::<Began>()
        .event::<Finished>()
        .event::<Stopped>()
        .effect(make::MAKE, make::on_made)
        .timer(make::BEGIN, make::begin)
        .timer(make::FORGET, make::forget)
        .worker("exports: making", make::work)
}
