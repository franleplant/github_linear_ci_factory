//! Flags on the work of agents (FAC-30): when repeated tries count as odd, who may decide about a
//! flag, and what may go out while one is there.

/// Trying again this often after the first refusal is still ordinary.
pub const ORDINARY: u32 = 2;

/// Whether an action that was refused `times` times in one piece of work is one to look at: it was
/// tried again more than twice after being refused.
pub fn insists(times: u32) -> bool {
    times > ORDINARY + 1
}

/// Who wants to decide about a flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Decider {
    /// They do it themselves, and not a program for them.
    pub in_person: bool,
    /// They answer for an agent that was involved.
    pub sponsor: bool,
    pub manages: bool,
}
/// `other` says that policy wants someone who does not answer for an agent involved.
pub fn may_decide(d: Decider, other: bool) -> bool {
    d.in_person && if other { d.manages && !d.sponsor } else { d.manages || d.sponsor }
}

/// What was decided about a flag last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Decided {
    /// Nobody has yet.
    No,
    Harmless,
    /// It was a problem. `accepted` says that since then a person accepted exactly this version as
    /// repaired.
    Problem {
        accepted: bool,
    },
}
/// Whether one flag keeps the results of the work from going out, if policy holds them.
pub fn holds(d: Decided) -> bool {
    !matches!(d, Decided::Harmless | Decided::Problem { accepted: true })
}

/// Whether a version can be a repair. `numbers` are all places it has in the history of what came of
/// the work, because going back to an earlier version gives that another one. `covered` is how long the
/// history was when it was last called a problem.
pub fn is_later(numbers: &[u64], covered: u64) -> bool {
    !numbers.is_empty() && numbers.iter().all(|n| *n > covered)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-30. All cases: no agent decides, and neither does a sponsor where policy wants another.
    #[kani::proof]
    fn only_the_right_person_decides_about_a_flag() {
        let (d, other): (Decider, bool) = (kani::any(), kani::any());
        if may_decide(d, other) {
            assert!(d.in_person && (d.manages || d.sponsor));
            assert!(!other || !d.sponsor);
        }
    }

    /// FAC-30. All cases: results go out only once a person looked, and after a problem only the
    /// version that was accepted.
    #[kani::proof]
    fn nothing_goes_out_before_a_person_looked() {
        let d: Decided = kani::any();
        if !holds(d) {
            assert!(d != Decided::No && d != Decided::Problem { accepted: false });
        }
    }

    /// FAC-30, LIFE-10. A version that was there when it was called a problem is no repair, also when it
    /// comes back later. All histories of up to 4 versions.
    #[kani::proof]
    #[kani::unwind(6)]
    fn what_was_called_a_problem_is_never_its_own_repair() {
        let history: [u8; 4] = kani::any();
        let (covered, version): (usize, u8) = (kani::any(), kani::any());
        kani::assume(covered <= 4);
        let (mut numbers, mut n) = ([0; 4], 0);
        for (i, v) in history.iter().enumerate() {
            if *v == version {
                numbers[n] = i as u64 + 1;
                n += 1;
            }
        }
        if is_later(&numbers[..n], covered as u64) {
            assert!(!history[..covered].contains(&version) && history.contains(&version));
        }
    }

    /// FAC-30. All counts: three tries after the first refusal are flagged, two are not.
    #[kani::proof]
    fn trying_more_than_twice_after_a_refusal_is_flagged() {
        let after: u32 = kani::any();
        kani::assume(after < u32::MAX);
        assert_eq!(insists(after + 1), after > 2);
    }
}
