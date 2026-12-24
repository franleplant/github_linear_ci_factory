//! Places to work (CI-20): who may open one, what it may change, and when it stops by itself.

use crate::access::Level;

/// Whoever can change the code can open one. Whoever can only read it needs a policy that says so.
pub fn may_open(level: Level, readers_may: bool) -> bool {
    level >= Level::Write || (readers_may && level >= Level::Read)
}

/// Whether people who can only read may open one, by what the organization and the place itself say. Nobody
/// may unless one of the two says so, and a no of either holds.
pub fn readers_may(org: Option<bool>, place: Option<bool>) -> bool {
    org.or(place) == Some(true) && place != Some(false)
}

/// What a workbench wants to move in its repository: a branch, or anything else such as a tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Moves {
    ItsBranch,
    Other,
}
/// Why a workbench may not move something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stays {
    /// It worked with something from outside that nobody accepted.
    Untrusted,
    NotItsBranch,
    /// Whoever opened it may not change the repository.
    NoAccess,
}
/// Whether a workbench may move a branch or tag. The rules for the branch come on top of this.
pub fn may_move(what: Moves, opener: Level, untrusted: bool) -> Result<(), Stays> {
    match (what, untrusted) {
        (_, true) => Err(Stays::Untrusted),
        (Moves::Other, _) => Err(Stays::NotItsBranch),
        (Moves::ItsBranch, _) if opener < Level::Write => Err(Stays::NoAccess),
        _ => Ok(()),
    }
}

/// Times are in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Times {
    pub opened: u64,
    /// When somebody last typed, or something was last shown.
    pub used: u64,
    pub idle: u64,
    pub longest: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    /// Nobody used it for as long as it waits.
    Idle,
    /// It was open for as long as it may be, whoever uses it.
    Longest,
}
/// Whether an open one has to stop by now, and why.
pub fn ends(t: Times, now: u64) -> Option<Ends> {
    if now.saturating_sub(t.opened) >= t.longest {
        Some(Ends::Longest)
    } else if now.saturating_sub(t.used.max(t.opened)) >= t.idle {
        Some(Ends::Idle)
    } else {
        None
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// CI-20: only who can read the code, and who cannot change it only where policy says so.
    #[kani::proof]
    fn nobody_opens_a_workbench_without_access() {
        let level: Level = kani::any();
        let readers_may: bool = kani::any();
        let may = may_open(level, readers_may);
        assert!(!may || level >= Level::Read);
        assert!(!may || readers_may || level >= Level::Write);
        assert!(may || level < Level::Write);
    }

    /// CI-20, ADM-2: nothing said is a no, and neither of the two can overrule a no of the other.
    #[kani::proof]
    fn readers_open_a_workbench_only_if_policy_says_so() {
        let (org, place): (Option<bool>, Option<bool>) = (kani::any(), kani::any());
        let may = readers_may(org, place);
        assert!(!may || (org != Some(false) && place != Some(false)));
        assert!(!may || org == Some(true) || place == Some(true));
        assert!(may || org != Some(true) || place == Some(false));
        assert!(may || place != Some(true) || org == Some(false));
    }

    /// CI-20, G14: a workbench moves its own branch and nothing else, only for someone who may change the
    /// code, and nothing at all once it worked with something from outside.
    #[kani::proof]
    fn a_workbench_moves_only_its_own_branch() {
        let (what, opener, untrusted): (Moves, Level, bool) = (kani::any(), kani::any(), kani::any());
        let may = may_move(what, opener, untrusted).is_ok();
        assert_eq!(may, what == Moves::ItsBranch && opener >= Level::Write && !untrusted);
    }

    /// CI-20: it never stops while somebody uses it, never goes on for longer than it may, and once it
    /// has to stop, it still has to later if nobody uses it.
    #[kani::proof]
    fn a_workbench_stops_when_nobody_uses_it_and_never_before() {
        let t: Times = kani::any();
        let (now, later): (u64, u64) = (kani::any(), kani::any());
        kani::assume(t.opened <= t.used && t.used <= now && now <= later);
        match ends(t, now) {
            None => assert!(now - t.used < t.idle && now - t.opened < t.longest),
            Some(Ends::Idle) => assert!(now - t.used >= t.idle),
            Some(Ends::Longest) => assert!(now - t.opened >= t.longest),
        }
        assert!(ends(t, now).is_none() || ends(t, later).is_some());
    }
}
