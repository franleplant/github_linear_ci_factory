//! Code hosting (CODE): repositories, their branches and tags, the rules for changing them, and
//! reading what is in them.
//!
//! Branches and tags are records in the log, so moving one is a command like any other. What they
//! point at is in the file store, in packs named by their hash. [`gate`] is the only way a branch
//! moves, whoever asks.
//!
//! What other areas use, connected in `crates/app`: [`gate::move_ref`] and [`gate::judge`] to land
//! a change and to say what it still needs, [`commits::make`] for commits made for someone,
//! [`signing::signed`] for who signed one, [`checks::report`] for a check's result, and
//! [`Repo::reader`] for reading code, history and comparisons through the `objects` crate.

pub mod accept;
pub mod advice;
pub mod arrive;
pub mod brought;
pub mod checks;
pub mod commits;
pub mod critical;
pub mod fix;
pub mod gate;
pub mod large;
pub mod life;
pub mod map;
pub mod mirror;
pub mod model;
mod notes;
pub mod ops;
pub mod owners;
pub mod packs;
pub mod parts;
pub mod releases;
pub mod search;
pub mod secrets;
pub mod signing;
pub mod transfer;

pub use model::{Ref, Repo};

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    let r = r
        .event::<model::Created>()
        .event::<model::Changed>()
        .event::<model::VisibilityChanged>()
        .event::<model::Forked>()
        .event::<model::RepoDeleted>()
        .event::<model::RepoRestored>()
        .event::<model::TransferOffered>()
        .event::<model::RepoMoved>()
        .event::<model::RepoArrived>()
        .event::<model::MirrorSet>()
        .event::<model::MirrorStopped>()
        .event::<model::MirrorState>()
        .event::<model::BranchMoved>()
        .event::<model::BranchDeleted>()
        .event::<model::TagMoved>()
        .event::<model::TagDeleted>()
        .event::<model::RulesChanged>()
        .event::<model::Judged>()
        .event::<model::CheckReported>()
        .event::<model::KeyAdded>()
        .event::<model::KeyRemoved>()
        .event::<model::ChangeAccepted>()
        .event::<model::VulnerabilitiesFound>()
        .event::<model::VulnerabilitiesGone>()
        .event::<model::PackagesChanged>()
        .event::<model::VulnerabilityDismissed>()
        .event::<model::SecretFound>()
        .event::<model::SecretAllowed>()
        .event::<model::ReleasePublished>()
        .event::<model::ReleaseChanged>()
        .event::<model::ReleaseGone>()
        .event::<model::PartDescribed>()
        .event::<model::FileLocked>()
        .event::<model::FileUnlocked>()
        .reaction(fix::follow)
        .worker(search::WORKER, search::index)
        .worker(secrets::WORKER, secrets::look_through)
        .worker(parts::READER, parts::read)
        .worker(map::READER, map::read)
        .worker(transfer::WORKER, transfer::work)
        .effect(parts::LICENSES, parts::licensed)
        .effect(mirror::WORK, mirror::done)
        .effect(map::DESCRIBE, |_, _, _| Ok(()))
        .timer(life::PURGE, life::purge)
        .timer(ops::push::FORGET, ops::push::forget);
    ops::register(r)
}
