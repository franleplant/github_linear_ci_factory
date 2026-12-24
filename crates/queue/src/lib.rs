//! The merge queue (MQ, LIFE-2): the only way into a branch that requires it, one tested group
//! after the other.
//!
//! `model` holds what is stored. `build` puts pull requests on top of each other, `line` moves a
//! queue on, as `rules::queue` decides, and `ops` is what people and agents can do. The queue
//! moves the branch only through `code::gate`, to the very commit that was tested.
//!
//! Everything it does is a commit of the log, begun by a timer that is in the log too. So after a
//! crash it goes on where it was (MQ-13).

pub mod build;
pub mod cause;
mod hidden;
pub mod line;
pub mod model;
pub mod ops;
pub mod others;
pub mod same;

pub use line::{enqueue, result, run_ended};
pub use others::Others;

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    ops::register(model::register_events(r)).reaction(line::react).timer(line::LOOK, line::on_look)
}
