//! A program of an agent's own that used up what it may, or whose model does not answer, and waits for that on its
//! machine (FAC-2, FAC-16, FAC-39).
//! A pause would take the machine away, with everything on it that was not pushed, and such a program cannot
//! go on elsewhere. So its next question waits instead, and the time of its run and step stands still.
//! The machine still costs what it costs, so that is set aside first, and there is an end to it.
//!
//! While a person pauses a run (LIFE-4, FAC-34), the machines of its agents hold still in the same way: nothing runs
//! on them, and nothing can be done with their access. An emergency stop (FAC-17) takes them away at once.

use crate::definition::MINUTE;
use crate::doors;
use crate::engine::{self, Attempt, Doing};
use crate::hands::{self, What};
use crate::model::*;
use crate::runners::Machine;
use crate::spending::{Spent, What as On};
use kernel::access::Token;
use kernel::*;
use rules::budget;

/// How long a machine is kept for that. After it, the run pauses as any other does.
pub const KEPT: u64 = 2 * 60 * MINUTE;

/// The program of this step may not go on without more of `short`, which is a budget, a limit as in
/// [`Pause::short`], or [`engine::MODEL`]. Answers whether it waits on its machine. If not, nobody could pay for that.
pub fn stand(tx: &mut Tx, a: &Attempt, short: &str) -> Result<bool, Fault> {
    let mut doing = Doing::load(tx, &a.run)?;
    let Some(i) = doing.live(a) else { return Ok(false) };
    let stands = doing.stand(tx, i, short)?;
    doing.save(tx)?;
    Ok(stands)
}
/// Some of the money that it was short of is free again. More requests or time only a person gives.
pub fn try_again(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    let of_money = |s: &Stands| ![engine::REQUESTS, engine::TIME, engine::MODEL].contains(&s.short.as_str());
    match tx.get::<Run>(&run.to_owned())?.and_then(|r| r.stands).filter(of_money) {
        Some(_) => go_on(tx, run, 0),
        None => Ok(()),
    }
}
/// It was given more, and this many minutes more to work, or something it waited for may have changed. It goes on,
/// and finds out for itself whether that is enough.
pub(crate) fn go_on(tx: &mut Tx, run: &str, minutes: u64) -> Result<(), Fault> {
    let mut doing = Doing::load(tx, run)?;
    doing.stands_no_more(tx, minutes)?;
    doing.save(tx)
}

/// The machines of a paused run are free at once, and so are those of the runs that it started.
pub(crate) fn over(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    let mut doing = Doing::load(tx, run)?;
    if doing.run.state != RunState::Paused {
        return Ok(());
    }
    let children = doing.children();
    doing.lets_machines_go(tx)?;
    doing.save(tx)?;
    children.iter().try_for_each(|child| over(tx, child))
}

impl Doing {
    /// The step in which a program of an agent's own is at work on a machine.
    pub(crate) fn program(&self, v: &View) -> Result<Option<usize>, Fault> {
        for (i, s) in self.steps.iter().enumerate() {
            if s.state == StepState::Running
                && s.hold.is_some()
                && hands::desk(v, s)?.is_some_and(|d| matches!(d.what, What::Program { .. }) && d.came.is_none())
            {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }
    pub(crate) fn stand(&mut self, tx: &mut Tx, i: usize, short: &str) -> Result<bool, Fault> {
        if self.run.state != RunState::Running || self.steps[i].hold.is_none() {
            return Ok(false);
        }
        if self.steps[i].stood.is_some() {
            return Ok(true);
        }
        let now = tx.now();
        if !self.waits(tx, i, now.saturating_add(KEPT))? {
            return Ok(false);
        }
        self.run.worked = self.run.worked_by(now);
        self.run.since = None;
        if self.run.stands.is_none() {
            self.run.stands = Some(Stands { short: short.into(), since: now, until: now.saturating_add(KEPT) });
            let (run, workflow) = (self.run.id.clone(), self.run.workflow.clone());
            tx.emit(&self.run.place, &run_subject(&run), &RunStands { run: run.clone(), workflow })?;
        }
        Ok(true)
    }
    /// Its run is paused, and the machine that an agent works on in this step can hold still for that. If not, or if
    /// nobody could pay for it, the machine is lost.
    pub(crate) fn holds_still(&mut self, tx: &mut Tx, i: usize) -> Result<bool, Fault> {
        let now = tx.now();
        let Some(hold) = self.steps[i].hold.clone().filter(|h| h.until > now) else { return Ok(false) };
        let stills = tx.get::<Machine>(&hold.runner)?.is_some_and(|m| m.stills);
        if !stills || self.step(i)?.cleanup || hands::desk(tx, &self.steps[i])?.is_none_or(|d| d.closing.is_some()) {
            return Ok(false);
        }
        if self.steps[i].stood.is_some() {
            self.lasts(tx, i, now)?;
        } else if !self.waits(tx, i, now)? {
            return Ok(false);
        }
        // Whoever is there could not do anything either.
        doors::hand_back_from(tx, &self.steps[i], "The run was paused, and its machine holds still.")?;
        Ok(true)
    }
    /// The machines are free again, although the run is still paused. What was not pushed from them is gone.
    pub(crate) fn lets_machines_go(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        self.lets_go(tx, |_| true)
    }
    pub(crate) fn lets_go(&mut self, tx: &mut Tx, which: impl Fn(&StepRun) -> bool) -> Result<(), Fault> {
        let now = tx.now();
        for i in 0..self.steps.len() {
            if self.steps[i].stood.is_some() && which(&self.steps[i]) {
                self.interrupt(tx, i, "The run was paused.")?;
                if let Some(p) = &mut self.run.pause {
                    p.machine_until = Some(p.machine_until.map_or(now, |u| u.min(now)));
                }
            }
        }
        Ok(())
    }
    /// Machines hold still only for so long, and one that does not answer any more is lost.
    pub(crate) fn held_long_enough(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        let now = tx.now();
        let until = self.run.pause.as_ref().and_then(|p| p.machine_until);
        let is_over = until.is_some_and(|u| u <= now);
        self.lets_go(tx, |s| is_over || s.hold.as_ref().is_none_or(|h| h.until <= now))
    }
    /// Sets aside what its machine costs while it waits, and lets its time stand still. What it has of Plumbline's
    /// access lasts until then. Answers whether anybody can pay for that.
    fn waits(&mut self, tx: &mut Tx, i: usize, access: u64) -> Result<bool, Fault> {
        let now = tx.now();
        let most = budget::cost(KEPT, self.size(i)?.per_minute());
        let payers = self.payers(i);
        self.widen(tx, |limit| limit.saturating_add(most))?;
        // Looked at first, because being refused tells people that the budget is used up.
        if engine::left_in(tx, &payers)? < most || engine::set_aside(tx, &payers, most)?.is_err() {
            self.widen(tx, |limit| limit.saturating_sub(most))?;
            return Ok(false);
        }
        let s = &mut self.steps[i];
        s.aside += most;
        let left = s.until.take().map_or(0, |u| u.saturating_sub(now));
        s.stood = Some(Stood { since: now, left });
        self.lasts(tx, i, access)?;
        Ok(true)
    }
    /// What its task may cost in all, with what waiting for more costs.
    fn widen(&self, tx: &mut Tx, to: impl Fn(u64) -> u64) -> Result<(), Fault> {
        if let Some(mut m) = tx.get::<Money>(&format!("run:{}", self.run.id))? {
            m.limit = to(m.limit);
            tx.put(&m)?;
        }
        Ok(())
    }
    /// It waits no more, however that came. Gives back what was set aside for it to wait longer.
    pub(crate) fn moves_again(&mut self, tx: &mut Tx, i: usize) -> Result<Option<Stood>, Fault> {
        let Some(stood) = self.steps[i].stood.take() else { return Ok(None) };
        let now = tx.now();
        let cost = |millis| Ok::<_, Fault>(budget::cost(millis, self.size(i)?.per_minute()));
        let spare = cost(KEPT)?.saturating_sub(cost(now.saturating_sub(stood.since))?);
        let on = Spent::by_run(tx, &self.run, On::Machine)?;
        engine::settle(tx, &self.payers(i), spare, 0, &on)?;
        self.widen(tx, |limit| limit.saturating_sub(spare))?;
        self.steps[i].aside = self.steps[i].aside.saturating_sub(spare);
        if self.steps.iter().all(|s| s.stood.is_none()) && self.run.stands.take().is_some() {
            self.run.since = Some(now);
        }
        Ok(Some(stood))
    }
    pub(crate) fn stands_no_more(&mut self, tx: &mut Tx, minutes: u64) -> Result<(), Fault> {
        for i in 0..self.steps.len() {
            let Some(Stood { left, .. }) = self.moves_again(tx, i)? else { continue };
            let more = minutes.saturating_mul(MINUTE);
            let most = budget::cost(more, self.size(i)?.per_minute());
            if let Err(short) = engine::set_aside(tx, &self.payers(i), most)? {
                self.pause(tx, PauseCause::Budget, None)?;
                self.is_short_of(tx, &short)?;
                return Ok(());
            }
            let until = tx.now().saturating_add(left).saturating_add(more);
            let s = &mut self.steps[i];
            s.aside += most;
            s.until = Some(until);
            self.lasts(tx, i, until)?;
            self.works(tx, i)?;
        }
        Ok(())
    }
    /// Until when programs in the step can use Plumbline as its run.
    fn lasts(&self, tx: &mut Tx, i: usize, until: u64) -> Result<(), Fault> {
        let Some(client) = self.steps[i].hold.as_ref().and_then(|h| h.client.clone()) else { return Ok(()) };
        for t in tx.by::<Token>("client", &(client,), None, usize::MAX)?.items {
            tx.put(&Token { expires: Some(until), ..t })?;
        }
        Ok(())
    }
    /// Nobody gave it more in time, so it pauses, and its machine is free for others.
    pub(crate) fn stood_too_long(&mut self, tx: &mut Tx) -> Result<bool, Fault> {
        let Some(s) = self.run.stands.clone().filter(|s| s.until <= tx.now()) else { return Ok(false) };
        if s.short == engine::MODEL {
            return self.pause(tx, PauseCause::Model, None);
        }
        if !self.pause(tx, PauseCause::Budget, None)? {
            return Ok(false);
        }
        self.is_short_of(tx, &s.short)?;
        Ok(true)
    }
}
