//! Workbenches that agents open (CI-20). One is a part of the run that the agent works in: it draws on
//! the same budgets, can do no more than the agent can there, knows and is trusted as that run, and
//! closes when that run ends or is paused.
//!
//! Nobody types in it. What the agent wants done is done there instead of on a machine of its own, one
//! errand at a time, in the same way as in [`crate::hands`].

use crate::doors::{self, Door, DoorKind, DoorState};
use crate::engine::{Attempt, Doing, Start};
use crate::hands::{Came, Desk, Lent, What, tell};
use crate::model::*;
use crate::workbenches;
use kernel::*;
use rules::workbenches::may_open;

/// Whether whoever asks is an agent at work in a run.
pub(crate) fn is_agent_at_work(v: &View) -> Result<bool, Fault> {
    let me = v.actor();
    let who = v.as_system("what kind of member they are themselves", |v| v.get::<Member>(&me.member))?;
    Ok(me.run.is_some() && who.is_some_and(|m| m.is_agent()))
}
/// Whether a run keeps a workbench open.
pub(crate) fn is_behind(run: &Run) -> bool {
    run.behind.as_ref().is_some_and(|b| b.kind == DoorKind::Workbench)
}
/// The workbenches that this agent opened in its run and has not left.
pub(crate) fn of_run(v: &View, who: &Actor) -> Result<Vec<Door>, Fault> {
    let run = who.run.clone().unwrap_or_default();
    let mut all = v.by::<Door>("in", &(run, &who.member), None, usize::MAX)?.items;
    all.retain(|d| d.workbench.as_ref().is_some_and(|w| !w.left));
    Ok(all)
}

impl Start {
    /// What an agent opens is limited and paid for as this says, and is otherwise like `s`.
    pub(crate) fn with(self, s: Start) -> Start {
        Start {
            untrusted: self.untrusted || s.untrusted,
            audience: self.audience,
            within: self.within,
            under: self.under,
            draws: self.draws,
            parent: self.parent,
            ..s
        }
    }
}
/// What limits the run of a workbench that an agent opens, or nothing if a person does.
pub(crate) fn within(tx: &mut Tx, d: &mut Door) -> Result<Option<Start>, Fault> {
    let me = tx.actor().clone();
    let Some(run) = d.opened_by.run.clone() else { return Ok(None) };
    let budgets = std::iter::once(me.member.clone()).chain(tx.added_by(&me.member)?);
    let budgets: Vec<String> = budgets.map(|a| format!("agent:{a}")).collect();
    let untrusted = tx.in_untrusted_run() || tx.is_untrusted_run(&run)?;
    let doing = tx.as_system("its own run", |tx| Doing::load(tx, &run))?;
    let mut helps: Vec<String> = me.helps.iter().chain(&me.owner).chain(&me.asked_by).cloned().collect();
    helps.sort();
    helps.dedup();
    let step = doing.steps.iter().find(|s| s.kind == crate::definition::Kind::Agent && s.state == StepState::Running);
    let within = Within {
        at: step.map_or(0, |s| s.at),
        item: step.map_or(0, |s| s.item),
        helps,
        caps: me.caps,
        when_untrusted: me.when_untrusted.unwrap_or_default(),
    };
    let mut draws = doing.run.draws.clone();
    draws.extend(budgets);
    // It ends with the agent's run, so no more is set aside for it.
    d.minutes = d.minutes.min((doing.run.limits.millis() / 60_000).max(1));
    let cause = doing.run.cause.clone();
    Ok(Some(Start {
        untrusted: untrusted || doing.run.untrusted,
        audience: me.audience,
        within: Some(within),
        under: doing.under(),
        draws,
        parent: Some(doing.run),
        ..Start::new(cause)
    }))
}

/// Whoever reads what came out of a run may have read all that the run did (FAC-27, ACC-14).
pub(crate) fn learns(tx: &mut Tx, run: &str, from: &str) -> Result<(), Fault> {
    tx.has_read_all(run, from)?;
    let from = tx.get::<Run>(&from.to_owned())?.is_some_and(|r| r.untrusted) || tx.is_untrusted_run(from)?;
    if from && !tx.is_untrusted_run(run)? {
        tx.mark_untrusted(run);
    }
    Ok(())
}
fn key(d: &Door) -> (String, u64, u64) {
    (d.run.clone(), d.at, 0)
}

/// Has something done in the workbench that the agent opened in its run. Gives the number that
/// `step.errand` names once something came of it, or why it cannot be done. Nothing if it has none.
pub fn ask(tx: &mut Tx, a: &Attempt, lent: &Lent, what: &What) -> Result<Option<Result<u64, String>>, Fault> {
    let me = Doing::load(tx, &a.run)?.agent(&lent.member, lent.caps.clone());
    let Some(d) = of_run(tx, &me)?.pop() else { return Ok(None) };
    let no = |why: String| Ok(Some(Err(why)));
    if !matches!(d.state, DoorState::Open | DoorState::Starting) {
        let again = "Open it again to go on with what was kept of it, or close it with previews.close to use the machine that you had before.";
        let why = if d.note.is_empty() { "It is being stopped." } else { &d.note };
        return no(format!("Your workbench on {} was closed. {why} {again}", d.name));
    }
    if !may_open(tx.level_for(&me, &d.place)?, false) {
        return no("You cannot change this repository any more, so you cannot use its workbench.".into());
    }
    let old = tx.get::<Desk>(&key(&d))?;
    if old.is_some_and(|o| o.came.is_none()) {
        return no("Another step of this run has something done there now. Try again when that is over.".into());
    }
    // What it writes there can come from anything it read.
    learns(tx, &d.run, &a.run)?;
    let (run, at, item) = key(&d);
    let number = tx.seq();
    let desk = Desk {
        run,
        at,
        item,
        lent: lent.clone(),
        number,
        what: what.clone(),
        came: None,
        done_here: 0,
        had_one: false,
        closing: None,
        taken: None,
        wanted_by: Some(a.clone()),
    };
    tx.put(&desk)?;
    Ok(Some(Ok(number)))
}
/// What came of an errand in a workbench of this agent's run.
pub(crate) fn came(v: &View, a: &Attempt, number: u64) -> Result<Option<Came>, Fault> {
    for d in v.by::<Door>("in", &(&a.run,), None, usize::MAX)?.items {
        let desk = v.get::<Desk>(&key(&d))?;
        if let Some(desk) = desk.filter(|k| k.number == number && k.wanted_by.as_ref() == Some(a)) {
            return Ok(desk.came);
        }
    }
    Ok(None)
}
/// Nothing comes of what the agent wants done there any more.
fn nothing_comes(tx: &mut Tx, d: &Door, why: &str) -> Result<(), Fault> {
    let Some(mut desk) = tx.get::<Desk>(&key(d))?.filter(|k| k.came.is_none()) else { return Ok(()) };
    let Some(a) = desk.wanted_by.clone() else { return Ok(()) };
    desk.came = Some(Came { text: why.into(), failed: true, picture: None });
    tell(tx, &a, &desk)
}
/// The workbench is closed, for whatever reason.
pub(crate) fn ended(tx: &mut Tx, d: &Door) -> Result<(), Fault> {
    let why = format!("The workbench was closed during this, so nobody knows how far it got. {}", d.note);
    nothing_comes(tx, d, why.trim_end())
}
/// Its machine was started again, so nobody knows how far the last errand got.
pub(crate) fn again(tx: &mut Tx, run: &Run) -> Result<(), Fault> {
    let Some(b) = run.behind.as_ref().filter(|_| is_behind(run)) else { return Ok(()) };
    let d = doors::load(tx, &b.door)?;
    nothing_comes(tx, &d, "The machine was started again during this, so nobody knows how far it got.")
}

/// The agent is done with it, and works on a machine of its own again.
pub(crate) fn leave(tx: &mut Tx, mut d: Door, why: &str) -> Result<Door, Fault> {
    tx.as_system("it is the agent's own", |tx| {
        if let Some(w) = d.workbench.as_mut() {
            w.left = true;
        }
        tx.put(&d)?;
        workbenches::stop(tx, d, why)
    })
}
/// Closes what agents opened in a run that ended or was paused. What is not pushed is sent first, except in
/// an emergency.
pub(crate) fn on_run(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != RunMoved::KIND && e.kind != RunEnded::KIND {
        return Ok(());
    }
    let id = e.data["run"].as_str().unwrap_or_default().to_owned();
    let Some(run) = tx.get::<Run>(&id)? else { return Ok(()) };
    if !run.state.is_final() && !matches!(run.state, RunState::Paused | RunState::Cancelling) {
        return Ok(());
    }
    let emergency = run.pause.as_ref().is_some_and(|p| p.has(PauseCause::Emergency));
    // It cannot go on by itself, for example because a budget is used up. Its agent hears why.
    if let Some(b) = run.behind.as_ref().filter(|_| run.within.is_some() && run.state == RunState::Paused) {
        let d = doors::load(tx, &b.door)?;
        return doors::close(tx, d, &run.note).map(|_| ());
    }
    for d in tx.by::<Door>("in", &(&id,), None, usize::MAX)?.items {
        let why = if e.kind == RunEnded::KIND {
            "The run it was a part of ended."
        } else {
            "The run it is a part of was paused."
        };
        if emergency {
            doors::close(tx, d, why)?
        } else {
            workbenches::stop(tx, d, why)?
        };
    }
    Ok(())
}
