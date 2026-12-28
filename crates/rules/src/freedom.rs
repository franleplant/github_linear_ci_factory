//! What an agent's record says about how freely it may work (FAC-35).

/// Work of one kind that is over, and how much of it turned out badly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Record {
    pub ended: u32,
    /// It was taken back, brought a fault, or a person who looked would not have accepted it.
    pub bad: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
    /// Nothing can be said yet. This is no reason for more freedom.
    TooFew,
    More,
    Stay,
    Less,
}
/// With fewer cases than this, a record never speaks for more freedom.
pub const ENOUGH: u32 = 20;

/// More takes enough cases with at most one in twenty bad. Less takes two bad ones that are at least one
/// in five, however few cases there are.
pub fn says(r: Record) -> Says {
    let (ended, bad) = (u64::from(r.ended), u64::from(r.bad.min(r.ended)));
    if bad >= 2 && bad * 5 >= ended {
        Says::Less
    } else if r.ended < ENOUGH {
        Says::TooFew
    } else if bad * 20 <= ended {
        Says::More
    } else {
        Says::Stay
    }
}

/// What a record says about one kind of step, from how such work turned out and from what people
/// answered when the agent asked before it. If either speaks against more, the other does not outweigh it.
pub fn step(done: Record, asked: Record) -> Says {
    let both = [says(done), says(asked)];
    [Says::Less, Says::Stay, Says::More].into_iter().find(|s| both.contains(s)).unwrap_or(Says::TooFew)
}

/// What decides whether a policy that a person set still lets this agent work without a person.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Standing {
    /// It fell outside before, and nobody gave it back.
    pub lost: bool,
    /// Bad results of each kind within the time that the policy names, since it was last given back.
    pub reverted: u32,
    pub disliked: u32,
    /// After how many of them it falls outside. Never, if absent.
    pub most_reverted: Option<u32>,
    pub most_disliked: Option<u32>,
    /// Its model, instructions and tools are those that a person agreed to.
    pub same: bool,
    /// The policy goes on holding for a changed agent until a person has answered.
    pub holds_meanwhile: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Inside,
    /// Its results put it outside. Only a person puts it back.
    Fell,
    /// It is not the agent any more that a person agreed to.
    Changed,
}
pub fn stand(s: Standing) -> Stand {
    let reached = |most: Option<u32>, n: u32| most.is_some_and(|most| n >= most.max(1));
    if s.lost || reached(s.most_reverted, s.reverted) || reached(s.most_disliked, s.disliked) {
        Stand::Fell
    } else if !s.same && !s.holds_meanwhile {
        Stand::Changed
    } else {
        Stand::Inside
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_good_ones_are_no_reason_and_a_few_bad_ones_are() {
        let at = |ended, bad| says(Record { ended, bad });
        assert_eq!(at(0, 0), Says::TooFew);
        assert_eq!(at(19, 0), Says::TooFew);
        assert_eq!(at(20, 0), Says::More);
        assert_eq!(at(20, 1), Says::More);
        assert_eq!(at(20, 2), Says::Stay);
        assert_eq!(at(1, 1), Says::TooFew);
        assert_eq!(at(5, 2), Says::Less);
        assert_eq!(at(20, 4), Says::Less);
    }
    #[test]
    fn approvals_do_not_make_up_for_bad_work() {
        let at = |ended, bad| Record { ended, bad };
        assert_eq!(step(at(0, 0), at(20, 0)), Says::More);
        assert_eq!(step(at(3, 0), at(20, 0)), Says::More);
        assert_eq!(step(at(7, 2), at(40, 0)), Says::Less);
        assert_eq!(step(at(40, 0), at(20, 2)), Says::Stay);
        assert_eq!(step(at(3, 0), at(4, 1)), Says::TooFew);
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Many approvals do not make up for work that went badly, and good work not for refusals.
    #[kani::proof]
    fn a_step_is_free_only_if_nothing_speaks_against_it() {
        let (done, asked): (Record, Record) = (kani::any(), kani::any());
        kani::assume(done.ended < 10_000 && asked.ended < 10_000);
        let against = |r| matches!(says(r), Says::Less | Says::Stay);
        if step(done, asked) == Says::More {
            assert!(!against(done) && !against(asked));
            assert!(says(done) == Says::More || says(asked) == Says::More);
        }
        assert!((step(done, asked) == Says::Less) == (says(done) == Says::Less || says(asked) == Says::Less));
    }

    /// Too few cases never speak for more, and one more bad result never speaks for more than before.
    #[kani::proof]
    fn a_record_speaks_for_more_only_with_enough_good_work() {
        let r: Record = kani::any();
        kani::assume(r.ended < 10_000 && r.bad < r.ended);
        if says(r) == Says::More {
            assert!(r.ended >= ENOUGH && r.bad * 20 <= r.ended);
        }
        let worse = says(Record { bad: r.bad + 1, ..r });
        if says(r) != Says::More {
            assert!(worse != Says::More);
        }
        if says(r) == Says::Less {
            assert!(worse == Says::Less);
        }
    }

    /// Whoever lost it stays outside whatever happens since, and a policy that says so puts nobody back.
    #[kani::proof]
    fn freedom_lost_comes_back_only_from_a_person() {
        let s: Standing = kani::any();
        if s.lost {
            assert!(stand(s) == Stand::Fell);
        }
        if stand(s) == Stand::Inside {
            assert!(!s.lost && (s.same || s.holds_meanwhile));
            assert!(s.most_reverted.is_none_or(|m| s.reverted < m.max(1)));
            assert!(s.most_disliked.is_none_or(|m| s.disliked < m.max(1)));
        }
    }
}
