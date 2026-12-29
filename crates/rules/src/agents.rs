//! How an agent works through a step: it asks a model, does what the model asks for, and asks
//! again (FAC-3, FAC-16, G16). What a model answers is only taken once, is paid for whether or not
//! it is used, and decides nothing about what the agent may do.

/// Where an agent is in its work. Pausing is not one of these: its step says that, and the agent
/// goes on from the same place afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Phase {
    /// The next thing is to ask the model.
    Ready,
    /// Request number `n` is out, with money set aside for it.
    Thinking,
    /// Doing what the model asked for.
    Acting,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Move {
    /// Money for the most it can cost is set aside, and a request goes out.
    Ask,
    /// The model answered. `acts` says whether it asked for anything to be done.
    Answer {
        acts: bool,
    },
    /// No answer came, or none that can be used.
    NoAnswer,
    /// Everything the model asked for was done, or refused.
    Acted,
    End,
}

pub fn step(from: Phase, by: Move) -> Option<Phase> {
    use {Move as M, Phase::*};
    Some(match (from, by) {
        (Ready, M::Ask) => Thinking,
        (Thinking, M::Answer { acts: true }) => Acting,
        (Thinking, M::Answer { acts: false } | M::NoAnswer) => Ready,
        (Acting, M::Acted) => Ready,
        // While a request is out its money is not settled, so nothing ends before that is.
        (Ready | Acting, M::End) => Ended,
        _ => return None,
    })
}

/// Whether an answer is to the request that is out now. An answer that comes a second time, or
/// after the request was given up, changes nothing.
pub fn is_awaited(phase: Phase, out: u64, answers: u64) -> bool {
    phase == Phase::Thinking && out == answers
}

/// What a model costs, in millionths of a dollar for a million tokens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Price {
    pub input: u64,
    pub output: u64,
    /// What was kept from an earlier request and read again.
    pub cache_read: u64,
    pub cache_write: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Used {
    /// Neither read from the cache nor written to it.
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}
impl Used {
    pub fn all_input(&self) -> u64 {
        self.input.saturating_add(self.cache_read).saturating_add(self.cache_write)
    }
}

fn times(tokens: u64, price: u64) -> u128 {
    u128::from(tokens) * u128::from(price)
}
fn whole(exact: u128) -> u64 {
    u64::try_from(exact.div_ceil(1_000_000)).unwrap_or(u64::MAX)
}

/// What a request came to, rounded up.
pub fn cost(p: &Price, u: &Used) -> u64 {
    let all = [(u.input, p.input), (u.output, p.output), (u.cache_read, p.cache_read), (u.cache_write, p.cache_write)];
    whole(all.into_iter().fold(0, |sum: u128, (t, p)| sum.saturating_add(times(t, p))))
}

/// The most a request can cost with at most this much going in and out, however it is cached.
pub fn most(p: &Price, input: u64, output: u64) -> u64 {
    let dearest = p.input.max(p.cache_read).max(p.cache_write);
    whole(times(input, dearest).saturating_add(times(output, p.output)))
}

/// How much a model may write so that the request fits into `left`: `wanted`, or less, or `None`
/// if that would be under `least`, which is too little to get anything done.
pub fn room(p: &Price, input: u64, left: u64, wanted: u64, least: u64) -> Option<u64> {
    if most(p, input, wanted) <= left {
        return Some(wanted);
    }
    let dearest = p.input.max(p.cache_read).max(p.cache_write);
    let rest = times(left, 1_000_000).checked_sub(times(input, dearest))?;
    // The price is not 0 here, or `wanted` would have fitted.
    let fits = u64::try_from(rest.checked_div(u128::from(p.output))?).unwrap_or(u64::MAX);
    (fits >= least).then_some(fits.min(wanted))
}

/// Whether an agent should say where it is, because what its task may cost is almost used up: a fifth is
/// left, or less than twice what its next request can cost. Not if that is too little to answer at all.
pub fn sums_up(limit: u64, left: u64, next: u64) -> bool {
    left >= next && (left <= limit / 5 || left / 2 < next)
}

/// Whether an agent may do something now (FAC-3, FAC-14). `changes` is false for what only reads.
pub fn may_use(granted: bool, changes: bool, untrusted_run: bool, listed_for_untrusted: bool) -> bool {
    granted && (!changes || !untrusted_run || listed_for_untrusted)
}

/// Whether someone may end a cause for which an agent is paused (LIFE-8): what a person set ends only by a
/// person, or by itself at the time that they set for it.
pub fn may_end_pause(set_by_person: bool, is_person: bool, its_time_came: bool) -> bool {
    is_person || !set_by_person || its_time_came
}

/// Whether a cause counts as set by a person after someone sets it, again or for the first time.
pub fn hold_again(before: Option<bool>, is_person: bool) -> bool {
    is_person || before == Some(true)
}

/// Something an agent kept from an earlier task (FAC-18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Kept {
    /// Everyone this is for can read everything it came from.
    pub all_can_read: bool,
    /// It was written after reading something from outside that nobody accepted.
    pub untrusted: bool,
    /// A person accepted it since.
    pub accepted: bool,
}
/// Whether an agent may use it in a run now.
pub fn may_recall(kept: Kept, untrusted_run: bool) -> bool {
    kept.all_can_read && (!kept.untrusted || kept.accepted || untrusted_run)
}

/// What one thing that a person did adds to the time they spent, in milliseconds, given when they
/// last did something about the same work. Things less than half an hour apart are taken as one
/// stretch of time, and one alone as 5 minutes (FAC-22).
pub fn attention(last: Option<u64>, now: u64) -> u64 {
    const ALONE: u64 = 5 * 60_000;
    const STRETCH: u64 = 30 * 60_000;
    match last.and_then(|l| now.checked_sub(l)) {
        Some(gap) if gap < STRETCH => gap,
        _ => ALONE,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-18. All cases: what someone may not read is never used for them, and a trusted run never
    /// uses what came from outside before a person accepted it.
    #[kani::proof]
    fn memory_does_not_leak_or_mislead() {
        let (kept, untrusted_run): (Kept, bool) = (kani::any(), kani::any());
        if may_recall(kept, untrusted_run) {
            assert!(kept.all_can_read);
            assert!(untrusted_run || !kept.untrusted || kept.accepted);
        }
    }

    /// LIFE-8. All orders of 6 steps for one cause: once a person paused an agent, it stays paused until a
    /// person ends that, whatever the system or agents do. An area holds it again under the same name.
    #[kani::proof]
    #[kani::unwind(7)]
    fn what_a_person_paused_only_a_person_lets_go() {
        let mut cause = Some(true);
        let mut person_ended = false;
        for _ in 0..6 {
            let (hold, is_person, its_time_came): (bool, bool, bool) = (kani::any(), kani::any(), kani::any());
            if hold {
                cause = Some(hold_again(cause, is_person));
            } else if cause.is_some_and(|set| may_end_pause(set, is_person, its_time_came)) {
                cause = None;
                person_ended |= is_person || its_time_came;
            }
            assert!(person_ended || cause == Some(true));
        }
    }

    /// G16, FAC-16. All cases: one request is out at a time, so money is set aside for one.
    #[kani::proof]
    fn one_request_is_out_at_a_time() {
        let (from, by): (Phase, Move) = (kani::any(), kani::any());
        if step(from, by) == Some(Phase::Thinking) {
            assert!(from == Phase::Ready && by == Move::Ask);
        }
        // Nothing ends while money is set aside for a request.
        if from == Phase::Thinking {
            assert!(step(from, Move::End).is_none());
        }
    }

    /// G11. All cases: once an answer is taken, the same one is not awaited any more, whatever
    /// happens until the next request, which has a higher number.
    #[kani::proof]
    fn an_answer_is_taken_once() {
        let (phase, out, n): (Phase, u64, u64) = (kani::any(), kani::any(), kani::any());
        let by = if kani::any() { Move::Answer { acts: kani::any() } } else { Move::NoAnswer };
        if is_awaited(phase, out, n) {
            if let Some(next) = step(phase, by) {
                assert!(!is_awaited(next, out, n));
                kani::assume(out < u64::MAX);
                assert!(!is_awaited(kani::any(), out + 1, n));
            }
        }
    }

    /// FAC-22. All cases: the time counted for someone is never longer than the time that passed
    /// since they last did something, so in total at most 5 minutes more than from first to last.
    #[kani::proof]
    fn attention_is_not_counted_twice() {
        let (last, now): (u64, u64) = (kani::any(), kani::any());
        if last <= now {
            assert!(attention(Some(last), now) <= now - last);
        }
        assert!(attention(None, now) == 5 * 60_000);
    }

    /// All cases: an agent that ended does nothing more.
    #[kani::proof]
    fn an_agent_that_ended_stays_ended() {
        assert!(step(Phase::Ended, kani::any()).is_none());
    }

    /// FAC-14. All cases: a run that read untrusted content changes only what its workflow lists
    /// for that case, and nothing is ever done that was not granted.
    #[kani::proof]
    fn an_untrusted_run_changes_only_what_is_listed() {
        let (granted, changes, untrusted, listed) = (kani::any(), kani::any(), kani::any(), kani::any());
        if may_use(granted, changes, untrusted, listed) {
            assert!(granted);
            assert!(!(changes && untrusted) || listed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    prop_compose! {
        fn price()(input in 0u64..100_000_000, output in 0u64..500_000_000, cache_read in 0u64..50_000_000, cache_write in 0u64..200_000_000) -> Price {
            Price { input, output, cache_read, cache_write }
        }
    }
    proptest! {
        /// Kani cannot multiply such numbers in reasonable time, so these are tried with random ones.
        #[test]
        fn a_request_never_costs_more_than_was_set_aside(
            p in price(), input in 0u64..2_000_000, output in 0u64..200_000, a in 0.0f64..1.0, b in 0.0f64..1.0, c in 0.0f64..1.0,
        ) {
            let part = |whole: u64, f: f64| (whole as f64 * f) as u64;
            let cache_read = part(input, a);
            let cache_write = part(input - cache_read, b);
            let u = Used { input: input - cache_read - cache_write, output: part(output, c), cache_read, cache_write };
            prop_assert!(cost(&p, &u) <= most(&p, input, output));
        }

        #[test]
        fn what_a_model_may_write_fits_into_what_is_left(
            p in price(), input in 0u64..2_000_000, left in 0u64..100_000_000, wanted in 1u64..200_000, least in 1u64..5_000,
        ) {
            let least = least.min(wanted);
            match room(&p, input, left, wanted, least) {
                Some(n) => {
                    prop_assert!(n >= least && n <= wanted && most(&p, input, n) <= left);
                    // As much as there is room for.
                    prop_assert!(n == wanted || most(&p, input, n + 1) > left);
                }
                None => prop_assert!(most(&p, input, least) > left),
            }
        }
    }

    #[test]
    fn costs_are_what_the_price_list_says() {
        let p = Price { input: 4_000_000, output: 20_000_000, cache_read: 200_000, cache_write: 5_000_000 };
        let u = Used { input: 1_000, output: 500, cache_read: 100_000, cache_write: 2_000 };
        // 0.004 + 0.01 + 0.02 + 0.01 dollars.
        assert_eq!(cost(&p, &u), 44_000);
        assert_eq!(cost(&p, &Used { output: 1, ..Used::default() }), 20);
    }
}
