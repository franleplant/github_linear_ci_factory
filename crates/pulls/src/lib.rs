//! Pull requests (PR, LIFE-1): a proposed change to a branch, its versions and reviews, what it
//! still needs, and merging it.
//!
//! `model` holds what is stored. `change` puts the two sides together, `count` says which reviews
//! count, and `ready` lists what is missing, for the screen and for merging alike. `life` moves a
//! pull request, and merges only through `code::gate`. `others` is what this asks of other areas.
//!
//! The merge queue uses [`ready::standing`] with [`ready::Asking::queue`], [`life::land`] in the
//! commit that moves the branch, and [`life::left_queue`]. Evidence calls [`life::touched`].

pub mod change;
pub mod count;
pub mod life;
pub mod model;
pub mod ops;
pub mod others;
pub mod ready;

pub use model::{Pull, State};
pub use others::Others;

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    ops::register(model::register_events(r)).reaction(life::react).timer("pulls.look", life::look_now)
}
