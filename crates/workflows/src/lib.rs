//! Workflows, runs, checks, and what runners do (WF, CI).
//!
//! `definition` is what a workflow says, `model` what is stored, `engine` how runs move, and
//! `triggers` what starts them. Other areas use [`checks`], [`start`], [`stop`], [`decided`] and
//! the events in `model`.

pub mod definition;
pub mod engine;
pub mod expr;
pub mod model;
pub mod ops;
pub mod runners;
pub mod schedule;
pub mod triggers;
pub mod worker;

pub use engine::{Start, asked, decided, start, stop};
use kernel::{Fault, Registry, View};
use model::Check;

pub fn register(r: Registry) -> Registry {
    let r = model::register_events(r);
    let r = ops::register(r);
    runners::register(r)
        .reaction(triggers::on_event)
        .timer(engine::QUEUE, engine::on_queue)
        .timer(engine::ALARM, engine::on_alarm)
        .timer(triggers::SCHEDULE, triggers::on_due)
        .effect(engine::ACT, |_, _, _| Ok(()))
        .worker("workflows.act", worker::act)
}

/// Every check on exactly these contents, with all its results.
pub fn checks(v: &View, repo: &str, commit: &str) -> Result<Vec<Check>, Fault> {
    Ok(v.list::<Check>(&(repo, commit), None, usize::MAX)?.items)
}
