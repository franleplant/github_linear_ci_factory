//! Private reports of vulnerabilities (CODE-20).
//!
//! A report is a place of its own, so everything that asks who can see something asks about the
//! report and not about its repository: its text, its conversation, notices and search. [`people`]
//! keeps who is let in there in step with who manages the repository.

pub mod advisories;
pub mod model;
pub mod ops;
pub mod people;

pub use model::Report;

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    ops::register(model::register_events(r)).reaction(people::react)
}
