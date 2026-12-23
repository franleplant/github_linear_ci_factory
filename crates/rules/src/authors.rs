//! Who added or changed a workflow, and what it may do because of them (ACC-12, CODE-18), at one place.
//! `spec/lean/Plumbline/Authors.lean` has the same for everything together.

use crate::access::Level;

/// What several people may do between them: whatever one of them may.
pub fn together(each: &[Level]) -> Level {
    let mut level = Level::None;
    let mut i = 0;
    while i < each.len() {
        level = level.max(each[i]);
        i += 1;
    }
    level
}

/// Whether a change waits until a person accepts it. `may` is what the workflow could do before,
/// `asks` what the change adds to its permissions, and `could` what whoever makes it may do now.
/// `outside` is a run that read something from outside.
pub fn waits(may: Level, asks: Level, could: Level, outside: bool) -> bool {
    outside || may > could || asks > could
}

#[cfg(kani)]
mod proofs {
    use super::*;
    use crate::access::narrowed;

    fn level() -> Level {
        match kani::any::<u8>() % 4 {
            0 => Level::None,
            1 => Level::Read,
            2 => Level::Write,
            _ => Level::Manage,
        }
    }

    /// CODE-18. All cases of one place and one change, whatever its owner gains later.
    #[kani::proof]
    #[kani::unwind(4)]
    fn a_change_never_lends_what_its_author_could_not_do() {
        let (limit, could, later) = (level(), level(), level());
        // The limits add up, and none clears another.
        let now = narrowed(later, &[limit, could]);
        assert!(now <= could && now <= limit);
    }

    /// CODE-18. Whoever makes a change that goes through at once gets nothing done through the
    /// workflow, old or new, that they could not do themselves.
    #[kani::proof]
    fn what_goes_through_at_once_is_within_its_author() {
        let (may, asks, could) = (level(), level(), level());
        let outside: bool = kani::any();
        if !waits(may, asks, could, outside) {
            assert!(may <= could && asks <= could && !outside);
        }
    }

    /// CODE-18. Up to three people who accept together allow what one of them could, and no more.
    #[kani::proof]
    #[kani::unwind(5)]
    fn accepting_together_adds_nothing_that_nobody_could() {
        let all = [level(), level(), level()];
        let n: usize = kani::any();
        kani::assume(n <= all.len());
        let result = together(&all[..n]);
        let mut found = result == Level::None;
        let mut i = 0;
        while i < n {
            assert!(all[i] <= result);
            found = found || all[i] == result;
            i += 1;
        }
        assert!(found);
    }
}
