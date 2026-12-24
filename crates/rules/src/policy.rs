//! What an organization and each of its places set as the most that is allowed (ADM-2). What holds
//! at a place is all of them together, so a place can only ask for more than the organization does.

use crate::access::{Level, Visibility};
use crate::unattended::{Limits, Risk};

/// The most that a policy allows. One that says nothing is [`EVERYTHING`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Policy {
    /// People outside the organization may see what is made public.
    pub public: bool,
    /// The most that agents may do.
    pub agents: Level,
    /// What may merge with no person involved.
    pub unattended: Limits,
    /// A pass after a retry counts as evidence.
    pub retries_count: bool,
    /// Evidence counts before its match to the claim is accepted.
    pub matches_unread: bool,
    /// A check may be weakened without a person who accepts it.
    pub warnings_unread: bool,
    /// How many days evidence has to be kept at least.
    pub keep_days: Option<u32>,
}

pub const EVERYTHING: Policy = Policy {
    public: true,
    agents: Level::Manage,
    unattended: Limits { on: true, files: None, lines: None, risk: Risk::High, untrusted: true },
    retries_count: true,
    matches_unread: true,
    warnings_unread: true,
    keep_days: None,
};

fn fewer(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if a < b { a } else { b }),
        (a, b) => a.or(b),
    }
}

/// What two policies allow together.
pub fn both(a: Policy, b: Policy) -> Policy {
    let (x, y) = (a.unattended, b.unattended);
    Policy {
        public: a.public && b.public,
        agents: a.agents.min(b.agents),
        unattended: Limits {
            on: x.on && y.on,
            files: fewer(x.files, y.files),
            lines: fewer(x.lines, y.lines),
            risk: x.risk.min(y.risk),
            untrusted: x.untrusted && y.untrusted,
        },
        retries_count: a.retries_count && b.retries_count,
        matches_unread: a.matches_unread && b.matches_unread,
        warnings_unread: a.warnings_unread && b.warnings_unread,
        keep_days: a.keep_days.max(b.keep_days),
    }
}

/// Who can see a place, whatever its own setting says.
pub fn seen(p: Policy, set: Visibility) -> Visibility {
    if set == Visibility::Public && !p.public { Visibility::Organization } else { set }
}

/// How long evidence is kept, where a repository says how long. None is for good.
pub fn kept(p: Policy, set: Option<u32>) -> Option<u32> {
    set.map(|days| days.max(p.keep_days.unwrap_or(0)))
}

#[cfg(kani)]
mod proofs {
    use super::*;
    use crate::unattended::{Change, may};

    fn no_wider(a: Policy, b: Policy) {
        assert!(!a.public || b.public);
        assert!(a.agents <= b.agents);
        assert!(!a.retries_count || b.retries_count);
        assert!(!a.matches_unread || b.matches_unread);
        assert!(!a.warnings_unread || b.warnings_unread);
        assert!(a.keep_days >= b.keep_days);
    }

    /// ADM-2. All cases: what holds at a place allows nothing that the organization's policy or
    /// the place's own does not, and nothing merges by itself there that one of them would stop.
    #[kani::proof]
    fn a_place_can_only_tighten() {
        let (org, place): (Policy, Policy) = (kani::any(), kani::any());
        let all = both(org, place);
        no_wider(all, org);
        no_wider(all, place);
        let c: Change = kani::any();
        assert_eq!(may(all.unattended, c), may(org.unattended, c) && may(place.unattended, c));
    }

    /// All cases: a policy that says nothing changes nothing, and neither does the order.
    #[kani::proof]
    fn saying_nothing_changes_nothing() {
        let (a, b): (Policy, Policy) = (kani::any(), kani::any());
        assert_eq!(both(a, EVERYTHING), a);
        assert_eq!(both(a, b), both(b, a));
    }

    /// ADM-2. All cases: nothing is public where policy does not allow it, and policy never opens
    /// a place or hides one from members.
    #[kani::proof]
    fn policy_only_closes_to_outsiders() {
        let (p, set): (Policy, Visibility) = (kani::any(), kani::any());
        let now = seen(p, set);
        assert!(p.public || now != Visibility::Public);
        assert!(now == set || (set == Visibility::Public && now == Visibility::Organization));
    }

    /// ADM-2, EV-21. All cases: evidence is never kept for less time than policy asks.
    #[kani::proof]
    fn evidence_is_kept_as_long_as_asked() {
        let (p, set): (Policy, Option<u32>) = (kani::any(), kani::any());
        let days = kept(p, set);
        assert!(days.is_none() == set.is_none());
        assert!(days.is_none_or(|d| p.keep_days.is_none_or(|least| d >= least)));
        assert!(days.is_none_or(|d| set.is_none_or(|own| d >= own)));
    }
}
