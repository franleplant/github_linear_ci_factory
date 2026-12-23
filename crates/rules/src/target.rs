//! When a promise is at risk: once three quarters of its time are over (PLAN-12).

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Fine,
    AtRisk,
    Late,
}
fn risky_from(since: u64, due: u64) -> u64 {
    due - due.saturating_sub(since).div_ceil(4)
}
pub fn stage(since: u64, due: u64, now: u64) -> Stage {
    match now {
        n if n >= due => Stage::Late,
        n if n >= risky_from(since, due) => Stage::AtRisk,
        _ => Stage::Fine,
    }
}
/// The next time at which the stage changes. `None` once it is late.
pub fn next(since: u64, due: u64, now: u64) -> Option<u64> {
    match stage(since, due, now) {
        Stage::Fine => Some(risky_from(since, due)),
        Stage::AtRisk => Some(due),
        Stage::Late => None,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Whoever looks whenever told to sees every stage in order, and is warned before it is late.
    #[kani::proof]
    fn a_promise_is_at_risk_before_it_is_late() {
        let (since, due, now): (u64, u64, u64) = (kani::any(), kani::any(), kani::any());
        kani::assume(since < due && now < due);
        let at = next(since, due, now).unwrap_or(0);
        assert!(at > now);
        assert!(stage(since, due, at) > stage(since, due, now));
        if stage(since, due, now) == Stage::Fine {
            assert!(at < due && stage(since, due, at) == Stage::AtRisk);
        }
        assert!(next(since, due, due).is_none());
    }
}
