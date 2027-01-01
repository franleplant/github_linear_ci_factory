//! Pull requests (PR, LIFE-1): a proposed change to a branch, its versions and reviews, what it
//! still needs, and merging it.
//!
//! `model` holds what is stored. `change` puts the two sides together, `count` says which reviews
//! count, and `ready` lists what is missing, for the screen and for merging alike. `life` moves a
//! pull request, and merges only through `code::gate`. `others` is what this asks of other areas.
//!
//! The merge queue uses [`ready::standing`] with [`ready::Asking::queue`], [`life::land`] in the
//! commit that moves the branch, and [`life::left_queue`]. Evidence calls [`life::touched`].

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $flag:ident)*) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $flag: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

pub mod arrive;
pub mod branches;
pub mod change;
pub mod comments;
pub mod conflicts;
pub mod count;
pub mod doubts;
pub mod files;
pub mod hand;
pub mod kept;
pub mod life;
pub mod model;
mod named;
pub mod ops;
pub mod others;
pub mod ready;
pub mod returned;
pub mod revert;
pub mod reviewers;
pub mod stack;
pub mod templates;
pub mod unattended;
pub mod viewed;

pub use model::{Pull, State};
pub use others::Others;

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    let parts = [
        ops::register,
        stack::register,
        branches::register,
        conflicts::register,
        comments::register,
        revert::register,
        hand::register,
        reviewers::register,
        kept::register,
        viewed::register,
        files::register,
        unattended::register,
        doubts::register,
        templates::register,
    ];
    let r = parts.into_iter().fold(model::register_events(r).event::<arrive::Imported>(), |r, part| part(r));
    r.reaction(life::react).timer("pulls.look", life::look_now)
}
