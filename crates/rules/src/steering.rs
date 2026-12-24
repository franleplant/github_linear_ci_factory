//! Steering much work of agents at once (FAC-34): what still counts, and what ending one leaves.

/// Whether a pause still holds.
#[must_use]
pub fn holds(ended: bool, until: Option<u64>, now: u64) -> bool {
    !ended && until.is_none_or(|u| now < u)
}

/// What becomes of something when a pause ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then<T> {
    /// Something else had paused it, or nothing.
    Stays,
    /// Another pause covers it too, and holds it from now on.
    PassesTo(T),
    GoesOn,
}
/// `by` is the pause that something was paused by, if it was one of these. `other` is another one
/// that still holds and covers it.
#[must_use]
pub fn after<T: PartialEq>(by: Option<T>, ended: &T, other: Option<T>) -> Then<T> {
    match (by, other) {
        (Some(b), _) if b != *ended => Then::Stays,
        (None, _) => Then::Stays,
        (Some(_), Some(o)) => Then::PassesTo(o),
        (Some(_), None) => Then::GoesOn,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-34. All inputs: ending a pause lets something go on only if that same pause had paused it
    /// and no other covers it.
    #[kani::proof]
    fn ending_a_pause_touches_only_what_it_paused() {
        let (by, ended, other): (Option<u8>, u8, Option<u8>) = (kani::any(), kani::any(), kani::any());
        match after(by, &ended, other) {
            Then::GoesOn => assert!(by == Some(ended) && other.is_none()),
            Then::PassesTo(o) => assert!(by == Some(ended) && other == Some(o)),
            Then::Stays => assert!(by != Some(ended)),
        }
    }
    /// FAC-34. All inputs: a pause that is over never holds again.
    #[kani::proof]
    fn a_pause_that_is_over_stays_over() {
        let (ended, until, now, later): (bool, Option<u64>, u64, u64) =
            (kani::any(), kani::any(), kani::any(), kani::any());
        kani::assume(later >= now);
        assert!(!holds(ended, until, later) || holds(ended, until, now));
        assert!(!holds(true, until, now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_ends_at_its_time_and_not_before() {
        assert!(holds(false, None, u64::MAX) && holds(false, Some(5), 4));
        assert!(!holds(false, Some(5), 5) && !holds(true, Some(5), 4));
    }
    #[test]
    fn what_a_budget_paused_stays_paused() {
        assert_eq!(after(None, &"a", None), Then::Stays);
        assert_eq!(after(Some("b"), &"a", None), Then::Stays);
        assert_eq!(after(Some("a"), &"a", Some("b")), Then::PassesTo("b"));
        assert_eq!(after(Some("a"), &"a", None), Then::GoesOn);
    }
}
