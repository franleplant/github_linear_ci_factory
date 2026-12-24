//! What may merge with no person involved (FAC-25). A policy never takes away what a branch rule
//! asks for. It only stands in for the person who would ask for the merge.

/// How much can go wrong with a change, as far as what it touches tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Risk {
    /// Only what no program runs by itself: documentation and tests.
    Low,
    Medium,
    High,
}

/// What a policy allows at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Limits {
    pub on: bool,
    pub files: Option<u64>,
    pub lines: Option<u64>,
    pub risk: Risk,
    pub untrusted: bool,
}

/// What is true about a change at this moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Change {
    pub files: u64,
    /// Absent if they could not be counted.
    pub lines: Option<u64>,
    pub risk: Risk,
    /// All it touches is where the policy allows that.
    pub paths: bool,
    pub author: bool,
    pub evidence: bool,
    /// What its author did before leaves it inside the policy (FAC-35).
    pub record: bool,
    /// It contains what nobody with write access accepted (ACC-14).
    pub untrusted: bool,
    /// It changes how changes are judged (CODE-17).
    pub rules: bool,
    /// Whoever set the policy is a person who manages the repository now.
    pub set_by_manager: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Off,
    SetBy,
    Rules,
    Untrusted,
    Author,
    Path,
    Files,
    Lines,
    Risk,
    Evidence,
    Record,
}

/// Everything that keeps a change from merging under a policy. It merges only if there is nothing.
pub fn stops(l: Limits, c: Change) -> [Option<Stop>; 11] {
    let over = |limit: Option<u64>, n: Option<u64>| limit.is_some_and(|l| n.is_none_or(|n| n > l));
    [
        (!l.on).then_some(Stop::Off),
        (!c.set_by_manager).then_some(Stop::SetBy),
        c.rules.then_some(Stop::Rules),
        (c.untrusted && !l.untrusted).then_some(Stop::Untrusted),
        (!c.author).then_some(Stop::Author),
        (!c.paths).then_some(Stop::Path),
        over(l.files, Some(c.files)).then_some(Stop::Files),
        over(l.lines, c.lines).then_some(Stop::Lines),
        (c.risk > l.risk).then_some(Stop::Risk),
        (!c.evidence).then_some(Stop::Evidence),
        (!c.record).then_some(Stop::Record),
    ]
}
pub fn may(l: Limits, c: Change) -> bool {
    stops(l, c).iter().all(Option::is_none)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-25, ACC-14, CODE-17. All cases: nothing merges under a policy that is off, that nobody
    /// who manages the repository stands behind, or whose limits it is not within.
    #[kani::proof]
    fn a_policy_lets_only_through_what_it_allows() {
        let (l, c): (Limits, Change) = (kani::any(), kani::any());
        if may(l, c) {
            assert!(l.on && c.set_by_manager && !c.rules);
            assert!(!c.untrusted || l.untrusted);
            assert!(c.author && c.paths && c.evidence && c.record && c.risk <= l.risk);
            assert!(l.files.is_none_or(|n| c.files <= n));
            assert!(l.lines.is_none_or(|n| c.lines.is_some_and(|c| c <= n)));
        }
    }

    /// All cases: a stricter policy lets nothing through that a looser one stops.
    #[kani::proof]
    fn a_stricter_policy_lets_no_more_through() {
        let (loose, strict, c): (Limits, Limits, Change) = (kani::any(), kani::any(), kani::any());
        let tighter = |a: Option<u64>, b: Option<u64>| b.is_none_or(|b| a.is_some_and(|a| a <= b));
        kani::assume(!strict.on || loose.on);
        kani::assume(!strict.untrusted || loose.untrusted);
        kani::assume(strict.risk <= loose.risk);
        kani::assume(tighter(strict.files, loose.files) && tighter(strict.lines, loose.lines));
        assert!(!may(strict, c) || may(loose, c));
    }
}
