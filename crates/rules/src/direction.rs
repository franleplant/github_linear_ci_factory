//! Changing what a goal is, or stopping work on it (PLAN-16). Someone proposes what happens to each
//! ticket, and nothing happens until a person agrees to exactly what they were shown.

/// One ticket of a change of direction, for someone who agrees to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Agreeing {
    /// They do it themselves, and not an agent or a program for them.
    pub in_person: bool,
    /// Nobody dropped the change of direction.
    pub open: bool,
    /// All the work they were shown, and what is proposed for it, is as it was shown.
    pub as_shown: bool,
    /// They could do this to the ticket, and to the runs that work on it, by themselves.
    pub may_change: bool,
    /// Someone agreed to it before.
    pub done: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carry {
    /// Nothing at all happens.
    Refuse(Not),
    /// It is carried out now.
    Now,
    /// It waits for someone who may.
    Send,
    /// It was carried out before.
    Leave,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Not {
    NeedsPerson,
    Closed,
    Changed,
}
pub fn carry(a: Agreeing) -> Carry {
    if !a.in_person {
        Carry::Refuse(Not::NeedsPerson)
    } else if !a.open {
        Carry::Refuse(Not::Closed)
    } else if !a.as_shown {
        Carry::Refuse(Not::Changed)
    } else if a.done {
        Carry::Leave
    } else if a.may_change {
        Carry::Now
    } else {
        Carry::Send
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// PLAN-16: a ticket changes only for a person who may change it, and who was shown exactly what
    /// is there. What they may not change is sent on, and nothing is done twice.
    #[kani::proof]
    fn a_goal_changes_only_what_a_person_saw_and_may_change() {
        let a: Agreeing = kani::any();
        let shown = a.in_person && a.open && a.as_shown;
        assert_eq!(carry(a) == Carry::Now, shown && a.may_change && !a.done);
        assert_eq!(carry(a) == Carry::Send, shown && !a.may_change && !a.done);
        assert_eq!(matches!(carry(a), Carry::Refuse(_)), !shown);
    }
}
