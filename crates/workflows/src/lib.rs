//! Workflows, runs, checks, and what runners do (WF, CI).
//!
//! `definition` is what a workflow says, `model` what is stored, `engine` how runs move, and
//! `triggers` what starts them. Other areas use [`checks`], [`start`], [`stop`], [`decided`] and
//! the events in `model`.

pub mod authors;
pub mod components;
pub mod definition;
pub mod deploy;
pub mod doors;
pub mod engine;
pub mod entrusted;
pub mod explain;
pub mod expr;
pub mod given;
pub mod hands;
pub mod hide;
pub mod in_code;
pub mod jumps;
pub mod kept;
pub mod kinds;
pub mod lodging;
pub mod logs;
pub mod made;
pub mod model;
pub mod ops;
pub mod origin;
pub mod outside;
pub mod person;
pub mod proofs;
mod publishing;
pub mod quick;
pub mod reach;
pub mod reported;
pub mod results;
mod reuse;
pub mod rewrite;
pub mod runners;
pub mod schedule;
pub mod secrets;
pub mod spending;
pub mod stands;
pub mod trial;
pub mod triggers;
pub mod trouble;
pub mod usage;
pub mod vault;
pub mod workbenches;
pub mod worker;

pub use engine::{Start, asked, decided, start, stop};
use kernel::{Fault, Registry, View};
use model::Check;

pub fn register(r: Registry) -> Registry {
    let r = model::register_events(r);
    let r = r.put_again::<model::Workflow>(model::BY_OWNER, None);
    let r = r.put_again::<model::StepRun>("steps on offer by place", Some("offered"));
    let r = r.put_again::<model::StepRun>("steps on offer by size", Some("offered"));
    let r = ops::register(r);
    let r = secrets::register(r);
    let r = proofs::register(r);
    let r = logs::register(r);
    let r = kept::register(r);
    let r = made::register(r);
    let r = in_code::register(r);
    let r = results::register(r);
    let r = reach::register(deploy::register(r));
    let r = doors::register(r);
    let r = workbenches::register(r);
    let r = entrusted::register(r);
    let r = explain::register(r);
    let r = jumps::register(usage::register(r));
    let r = trial::register(r);
    let r = origin::register(r);
    let r = quick::register(r);
    let r = reported::register(r);
    let r = given::register(r);
    let r = components::register(r);
    let r = trouble::register(r);
    let r = hands::register(r);
    let r = publishing::register(r);
    runners::register(r)
        .command::<triggers::Receive>()
        .reaction(triggers::on_event)
        .reaction(engine::on_people)
        .reaction(authors::on_people)
        .reaction(lodging::on_run)
        .timer(engine::QUEUE, engine::on_queue)
        .timer(engine::ALARM, engine::on_alarm)
        .timer(engine::RENEWED, engine::on_renewed)
        .timer(triggers::SCHEDULE, triggers::on_due)
        .effect(engine::ACT, |_, _, _| Ok(()))
        .effect(engine::CALL, |_, _, _| Ok(()))
        .worker("workflows.act", worker::act)
        // Several, so that one slow service does not hold up the others.
        .worker("workflows.call.1", outside::call)
        .worker("workflows.call.2", outside::call)
        .worker("workflows.call.3", outside::call)
        .worker("workflows.call.4", outside::call)
}

/// Every check on exactly these contents, with all its results.
pub fn checks(v: &View, repo: &str, commit: &str) -> Result<Vec<Check>, Fault> {
    Ok(v.list::<Check>(&(repo, commit), None, usize::MAX)?.items)
}
