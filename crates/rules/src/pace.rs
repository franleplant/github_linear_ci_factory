//! How many requests one sign-in may make (MCP-15): a steady pace, and a number that can come at once.
//!
//! One number is kept for each: the moment at which everything it used so far is paid off, if each
//! request costs the same time. A request is let through while that is not too far ahead.

/// Times are in one unit, such as microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    /// What one request costs. One in this time can go on for ever.
    pub each: u64,
    /// How far ahead one may be. `ahead / each` requests can come at once.
    pub ahead: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// Let through. Keep this for the next one.
    Yes { paid: u64 },
    /// Nothing changes. The same is let through after this long.
    Wait { time: u64 },
}

pub fn pass(p: Pace, paid: u64, now: u64) -> Pass {
    // What was not used does not add up.
    let next = paid.max(now).saturating_add(p.each);
    let most = now.saturating_add(p.ahead);
    if next <= most { Pass::Yes { paid: next } } else { Pass::Wait { time: next - most } }
}

/// How many more can come at once.
pub fn left(p: Pace, paid: u64, now: u64) -> u64 {
    now.saturating_add(p.ahead).saturating_sub(paid.max(now)).checked_div(p.each).unwrap_or(u64::MAX)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Small enough to go through every case, and nowhere near the end of time.
    fn any() -> (Pace, u64, u64) {
        let (each, ahead, paid, now): (u16, u16, u32, u32) = kani::any();
        kani::assume(each > 0 && each <= ahead);
        (Pace { each: each.into(), ahead: ahead.into() }, paid.into(), now.into())
    }

    /// MCP-15. Whoever waits as long as they were told is let through, and not a moment earlier.
    #[kani::proof]
    fn waiting_as_told_is_enough_and_needed() {
        let (p, paid, now) = any();
        if let Pass::Wait { time } = pass(p, paid, now) {
            assert!(time > 0);
            assert!(matches!(pass(p, paid, now + time), Pass::Yes { .. }));
            assert!(matches!(pass(p, paid, now + time - 1), Pass::Wait { .. }));
        }
    }

    /// MCP-15. Each request let through costs its time, and nobody is ever further ahead than
    /// allowed. So in any time `t`, no more than `(ahead + t) / each` are let through.
    #[kani::proof]
    fn nobody_gets_further_ahead_than_allowed() {
        let (p, paid, now) = any();
        if let Pass::Yes { paid: next } = pass(p, paid, now) {
            assert!(next >= paid + p.each && next >= now + p.each);
            assert!(next <= now + p.ahead);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// Counted, and not only reasoned about: any requests, in any window.
        #[test]
        fn no_window_has_more_than_stated(gaps in prop::collection::vec(0u64..40, 1..200), each in 1u64..20, room in 1u64..20) {
            let p = Pace { each, ahead: each * room };
            let (mut now, mut paid, mut passed) = (1000, 0, Vec::new());
            for g in gaps {
                now += g;
                let before = left(p, paid, now);
                match pass(p, paid, now) {
                    Pass::Yes { paid: n } => {
                        prop_assert_eq!(left(p, n, now), before - 1);
                        paid = n;
                        passed.push(now);
                    }
                    Pass::Wait { .. } => prop_assert_eq!(before, 0),
                }
            }
            for (i, from) in passed.iter().enumerate() {
                for (k, to) in passed.iter().enumerate().skip(i) {
                    prop_assert!((k - i + 1) as u64 <= room + (to - from) / each + 1);
                }
            }
        }
    }
}
