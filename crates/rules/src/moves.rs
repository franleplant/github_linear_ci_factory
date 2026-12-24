//! When work with an agent may move between someone's own machine and Plumbline (FAC-38).

/// Work that was sent here is to go on here, or work done here is to go on elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Moving {
    /// It is the person whose client sent it, or who may steer it, and not a program for them.
    pub person: bool,
    /// Nobody answered it before, or it is still under way.
    pub open: bool,
    /// What they were shown is what would move.
    pub shown: bool,
    /// They could do such work at that place themselves.
    pub could: bool,
    pub held: Held,
}
/// Who holds the ticket that the work is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Held {
    /// There is no ticket, or nobody holds it and it can be started.
    Free,
    /// Whoever the work comes from.
    BySender,
    ByOther,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Not {
    NeedsPerson,
    Closed,
    Other,
    MayNot,
    /// Someone else works on that ticket.
    Held,
}
pub fn moves(m: Moving) -> Result<(), Not> {
    if !m.person {
        Err(Not::NeedsPerson)
    } else if !m.open {
        Err(Not::Closed)
    } else if !m.shown {
        Err(Not::Other)
    } else if !m.could {
        Err(Not::MayNot)
    } else if m.held == Held::ByOther {
        Err(Not::Held)
    } else {
        Ok(())
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-38. All cases: work moves only once, by a person who saw exactly what moves and could do it
    /// themselves, and never while someone else holds its ticket.
    #[kani::proof]
    fn work_moves_only_as_a_person_saw_it_and_never_beside_another_holder() {
        let m: Moving = kani::any();
        let all = m.person && m.open && m.shown && m.could;
        assert_eq!(moves(m).is_ok(), all && !matches!(m.held, Held::ByOther));
    }
}
