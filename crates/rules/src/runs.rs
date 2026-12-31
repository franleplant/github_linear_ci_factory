//! How a run and its steps move (LIFE-4, LIFE-5), and when a run may start (WF-11).
//!
//! The two tables in PRODUCT.md are complete: a move that is not listed is refused. Here a move
//! is what happened, and the answer is the state it leads to, or `None` if it cannot happen now.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Run {
    Queued,
    Running,
    /// Every remaining step waits for a decision, a time or an event.
    Waiting,
    Paused,
    /// Stopped, with cleanup still to finish.
    Cancelling,
    Succeeded,
    Failed,
    Cancelled,
}
impl Run {
    pub fn is_final(self) -> bool {
        matches!(self, Run::Succeeded | Run::Failed | Run::Cancelled)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum RunMove {
    /// Capacity is free and [`may_start`] agrees.
    Start,
    /// Nothing can go on until something outside happens.
    Wait,
    Wake,
    Pause,
    /// The cause of the pause is gone.
    Resume,
    /// Stopped by a person, a newer run, or the time limit of a pause.
    Stop,
    /// Every step ended.
    End {
        ok: bool,
    },
    /// Cleanup ended or reached its time limit.
    CleanedUp,
}

/// What the tables depend on besides the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct RunFacts {
    /// Any step was ever started, so there may be something to clean up.
    pub started: bool,
    /// An emergency stop covers this run (FAC-17). No cleanup runs meanwhile.
    pub emergency: bool,
    /// It was cancelling when it was paused, so it can only go back to that.
    pub was_cancelling: bool,
}

pub fn run(from: Run, by: RunMove, facts: RunFacts) -> Option<Run> {
    use {Run::*, RunMove as M};
    Some(match (from, by) {
        (Queued, M::Start) if !facts.emergency => Running,
        (Running, M::Wait) => Waiting,
        (Waiting, M::Wake) => Running,
        (Queued | Running | Waiting, M::Pause) => Paused,
        // Only an emergency stops a cleanup.
        (Cancelling, M::Pause) if facts.emergency => Paused,
        (Paused, M::Resume) if facts.emergency => return None,
        (Paused, M::Resume) => {
            if facts.was_cancelling {
                Cancelling
            } else {
                Queued
            }
        }
        (Paused, M::Stop) if facts.emergency => Cancelled,
        (Queued, M::Stop) if facts.emergency => return None,
        (Queued | Paused, M::Stop) => {
            if facts.started {
                Cancelling
            } else {
                Cancelled
            }
        }
        (Running | Waiting, M::Stop) => Cancelling,
        (Running, M::End { ok }) => {
            if ok {
                Succeeded
            } else {
                Failed
            }
        }
        (Cancelling, M::CleanedUp) => Cancelled,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Step {
    Pending,
    Running,
    Waiting,
    /// An outside call was interrupted and nobody knows whether it happened.
    Unknown,
    Succeeded,
    Failed,
    Skipped,
    Cancelled,
}
impl Step {
    /// Nothing moves it any more, unless a retry is left.
    pub fn has_ended(self) -> bool {
        matches!(self, Step::Succeeded | Step::Failed | Step::Skipped | Step::Cancelled)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum StepMove {
    /// The steps it needs ended as required.
    Start,
    /// Its condition is false, or something it needs did not succeed.
    Skip,
    Wait,
    Wake,
    End {
        ok: bool,
    },
    /// Whoever was doing it went away, or its run was paused.
    Interrupt,
    /// The author's retries allow another attempt.
    Retry,
    /// A person says what happened.
    Settle {
        ok: bool,
    },
    /// Its run was cancelled.
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct StepFacts {
    /// Doing it a second time does no harm (WF-12).
    pub repeatable: bool,
    /// The author allows an outside call with an unknown result to be tried again.
    pub retry_unknown: bool,
    pub retries_left: bool,
    /// It still runs after the run was cancelled.
    pub cleanup: bool,
}

pub fn step(from: Step, by: StepMove, facts: StepFacts) -> Option<Step> {
    use {Step::*, StepMove as M};
    let ended = |ok| if ok { Succeeded } else { Failed };
    Some(match (from, by) {
        (Pending, M::Start) => Running,
        (Pending, M::Skip) => Skipped,
        (Running, M::Wait) => Waiting,
        (Waiting, M::Wake) => Running,
        (Running, M::End { ok }) => ended(ok),
        (Running, M::Interrupt) if facts.repeatable => Pending,
        // Also when its run was cancelled: a call that went out may have happened.
        (Running, M::Interrupt) => Unknown,
        (Failed, M::Retry) if facts.retries_left => Pending,
        (Unknown, M::Retry) if facts.retry_unknown && facts.retries_left => Pending,
        (Unknown, M::Settle { ok }) => ended(ok),
        (Pending | Running | Waiting, M::Cancel) if !facts.cleanup => Cancelled,
        _ => return None,
    })
}

/// What happens when a run starts while others for the same subject have not ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Overlap {
    Wait,
    CancelOlder,
    Skip,
    Both,
}

/// What to do with a new event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admit {
    Queue,
    StopOlderAndQueue,
    /// No run, and the reason is recorded (G10).
    Refuse,
}
pub fn admit(rule: Overlap, unfinished: bool) -> Admit {
    match rule {
        Overlap::Skip if unfinished => Admit::Refuse,
        Overlap::CancelOlder if unfinished => Admit::StopOlderAndQueue,
        _ => Admit::Queue,
    }
}

/// Whether a queued run may start. `ahead` says whether a run for the same subject that was made
/// before this one has not ended. Paused and cancelling runs have not ended.
pub fn may_start(rule: Overlap, ahead: bool) -> bool {
    rule == Overlap::Both || !ahead
}

/// Why a run is paused. All its causes are kept, and it goes on when none is left (LIFE-4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Cause {
    /// Somebody paused it by hand.
    Asked,
    Budget,
    Emergency,
    Owner,
    Parent,
    Author,
    /// All agent work there was paused (FAC-34).
    Steered,
    /// A model that an agent in it needs does not answer (FAC-2).
    Model,
}
/// What may end a cause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum End {
    /// Somebody wants the run to go on, whatever holds it. `person` is false for agents and runs.
    Wanted { person: bool },
    /// This one cause is over, and nobody spoke of the others.
    Over(Cause),
}
/// Whether a cause ends now. `holds` says whether what it is about is still so, which does not
/// apply to what somebody did by hand. What a person paused, only a person continues.
pub fn ends(cause: Cause, by_person: bool, how: End, holds: bool) -> bool {
    match how {
        End::Wanted { person } if cause == Cause::Asked => person || !by_person,
        End::Wanted { .. } => !holds,
        End::Over(over) => over == cause && cause != Cause::Asked && !holds,
    }
}

/// Whether the machines that agents work on can hold still for a pause, with all that is on them, so that the
/// work goes on where it was. An emergency stop takes them away at once. Without money nobody pays for one, and
/// where nobody answers for the work or no model does, it is not known to be over soon.
pub fn holds_still(cause: Cause) -> bool {
    matches!(cause, Cause::Asked | Cause::Steered | Cause::Author | Cause::Parent)
}

/// How deep events may lead to runs that lead to events (WF-13).
pub const DEPTH: u64 = 8;
/// The depth of a run started by something that a run at `cause` did, or `None` to stop there.
pub fn next_depth(cause: Option<u64>) -> Option<u64> {
    match cause {
        None => Some(0),
        Some(d) if d < DEPTH => Some(d + 1),
        Some(_) => None,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// LIFE-4, all cases: nothing leaves a final state, and a run never ends as succeeded or
    /// failed except by its steps ending while it runs.
    #[kani::proof]
    fn a_run_that_ended_stays_ended() {
        let (from, by, facts): (Run, RunMove, RunFacts) = (kani::any(), kani::any(), kani::any());
        let to = run(from, by, facts);
        if from.is_final() {
            assert!(to.is_none());
        }
        if matches!(to, Some(Run::Succeeded | Run::Failed)) {
            assert!(from == Run::Running);
        }
    }

    /// LIFE-4 and WF-15, all cases: once stopping, a run never goes back to work. Through a
    /// pause it needs `was_cancelling`, which the caller sets when pausing.
    #[kani::proof]
    fn a_stopped_run_never_works_again() {
        let (by, facts): (RunMove, RunFacts) = (kani::any(), kani::any());
        if let Some(to) = run(Run::Cancelling, by, facts) {
            assert!(matches!(to, Run::Paused | Run::Cancelled));
            if to == Run::Paused {
                let then = RunFacts { was_cancelling: true, started: true, ..kani::any() };
                let next = run(to, kani::any(), then);
                assert!(matches!(next, None | Some(Run::Cancelling | Run::Cancelled)));
            }
        }
    }

    /// FAC-17, all cases: under an emergency stop nothing starts, resumes or cleans up.
    #[kani::proof]
    fn an_emergency_starts_nothing() {
        let (from, by): (Run, RunMove) = (kani::any(), kani::any());
        let facts = RunFacts { emergency: true, ..kani::any() };
        let to = run(from, by, facts);
        if matches!(from, Run::Queued | Run::Paused) {
            assert!(matches!(to, None | Some(Run::Paused | Run::Cancelled)));
        }
    }

    /// FAC-17, all cases: no machine holds still for an emergency stop, and what a person paused can go on where it
    /// was.
    #[kani::proof]
    fn an_emergency_keeps_no_machine() {
        let cause: Cause = kani::any();
        assert!(!(cause == Cause::Emergency && holds_still(cause)));
        assert!(!matches!(cause, Cause::Asked | Cause::Steered) || holds_still(cause));
    }

    /// WF-15, all cases: a run with a started step is not called cancelled without cleanup,
    /// except in an emergency.
    #[kani::proof]
    fn cleanup_is_skipped_only_when_nothing_ran_or_in_an_emergency() {
        let (from, by, facts): (Run, RunMove, RunFacts) = (kani::any(), kani::any(), kani::any());
        if run(from, by, facts) == Some(Run::Cancelled) && from != Run::Cancelling {
            assert!(!facts.started || facts.emergency);
        }
    }

    /// LIFE-5 and WF-12, all cases: a step that is not safe to repeat is attempted again only if
    /// the author allowed it or it is known to have failed.
    #[kani::proof]
    fn an_uncertain_call_is_not_repeated_unasked() {
        let (from, by, facts): (Step, StepMove, StepFacts) = (kani::any(), kani::any(), kani::any());
        if step(from, by, facts) == Some(Step::Pending) {
            assert!(match from {
                Step::Running => facts.repeatable,
                Step::Unknown => facts.retry_unknown && facts.retries_left,
                Step::Failed => facts.retries_left,
                _ => false,
            });
        }
    }

    /// LIFE-5, all cases: what succeeded, was skipped or was cancelled stays so.
    #[kani::proof]
    fn a_finished_step_is_never_repeated() {
        let from: Step = kani::any();
        if from.has_ended() && from != Step::Failed {
            assert!(step(from, kani::any(), kani::any()).is_none());
        }
    }

    /// WF-11, all cases: except where the author chose both, a run starts only with none ahead.
    #[kani::proof]
    fn runs_for_one_subject_take_turns() {
        let (rule, ahead): (Overlap, bool) = (kani::any(), kani::any());
        if may_start(rule, ahead) {
            assert!(!ahead || rule == Overlap::Both);
        }
    }

    /// LIFE-4, all cases: what a person paused goes on only when a person wants it, and nothing goes
    /// on while what holds it is still so. The end of one cause ends no other.
    #[kani::proof]
    fn a_pause_ends_only_with_its_cause() {
        let (cause, by_person, how, holds): (Cause, bool, End, bool) =
            (kani::any(), kani::any(), kani::any(), kani::any());
        if ends(cause, by_person, how, holds) {
            assert!(cause == Cause::Asked || !holds);
            assert!(!(cause == Cause::Asked && by_person) || how == End::Wanted { person: true });
            if let End::Over(over) = how {
                assert!(over == cause);
            }
        }
    }

    /// WF-13, all cases of one link: depth grows by one and never passes the limit, so a chain
    /// has at most `DEPTH + 1` runs.
    #[kani::proof]
    fn a_loop_ends() {
        let cause: Option<u64> = kani::any();
        if let Some(d) = next_depth(cause) {
            assert!(d <= DEPTH);
            assert!(cause.is_none_or(|c| d == c + 1));
        }
    }
}
