//! Work that overlaps with other work (TKT-25): when it is raised, and who hears what about it.

/// What two pieces of work have in common now, against what those involved have looked at before.
/// Each bit of `code` is a file that both change, and `asks` says that they seem to want the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Common {
    pub code: u64,
    pub asks: bool,
}
impl Common {
    pub fn is_nothing(self) -> bool {
        self.code == 0 && !self.asks
    }
    /// Whether there is anything here that was not there `before`.
    pub fn is_more_than(self, before: Common) -> bool {
        self.code & !before.code != 0 || (self.asks && !before.asks)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// They have nothing in common.
    Apart,
    /// Someone involved should look at it.
    Open,
    /// Those involved said that both go on, and nothing was added since.
    Settled,
}
/// Nobody is asked twice about the same overlap, and more of it is never kept from them.
pub fn stand(now: Common, settled: Option<Common>) -> Stand {
    match settled {
        _ if now.is_nothing() => Stand::Apart,
        Some(before) if !now.is_more_than(before) => Stand::Settled,
        _ => Stand::Open,
    }
}

/// What someone hears about the other work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hears {
    /// What it is, who works on it, and what they have done.
    Everything,
    /// Only that there is some.
    ThatThereIsSome,
    Nothing,
}
/// `is_private` if the place of the other work is closed to those who were not let in.
pub fn hears(may_read: bool, is_private: bool) -> Hears {
    match (may_read, is_private) {
        (true, _) => Hears::Everything,
        (false, false) => Hears::ThatThereIsSome,
        (false, true) => Hears::Nothing,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// TKT-25: what was settled is not raised again unless more overlaps, and then it always is.
    #[kani::proof]
    fn an_overlap_is_raised_again_only_when_there_is_more_of_it() {
        let (now, before): (Common, Common) = (kani::any(), kani::any());
        assert_eq!(stand(now, None) == Stand::Open, !now.is_nothing());
        // Less than what they looked at, or the same.
        if now.code | before.code == before.code && (before.asks || !now.asks) {
            assert_ne!(stand(now, Some(before)), Stand::Open);
        } else {
            assert_eq!(stand(now, Some(before)), Stand::Open);
        }
    }

    /// TKT-25: whoever may not read the other work learns nothing of what it is, and of private work
    /// not even that it is there.
    #[kani::proof]
    fn other_work_is_named_only_to_those_who_may_read_it() {
        let (may_read, is_private): (bool, bool) = (kani::any(), kani::any());
        let h = hears(may_read, is_private);
        assert_eq!(h == Hears::Everything, may_read);
        assert_eq!(h == Hears::Nothing, !may_read && is_private);
    }
}
