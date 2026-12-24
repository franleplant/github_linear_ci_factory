//! Access reviews (ACC-16): who may confirm what, and what happens to what nobody confirmed.

/// Someone who wants to answer for one entry of a review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answering {
    /// A person, here themselves.
    pub in_person: bool,
    /// They manage what it is about, or sponsor the agent.
    pub manages: bool,
    /// It is their own access.
    pub own: bool,
    /// Another person could answer.
    pub others: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotTheirs {
    NeedsPerson,
    NeedsManage,
    /// Someone else has to confirm it.
    Own,
}
/// Nobody confirms their own access, unless there is no one else.
pub fn may_answer(a: Answering) -> Result<(), NotTheirs> {
    if !a.manages {
        Err(NotTheirs::NeedsManage)
    } else if a.own && a.others {
        Err(NotTheirs::Own)
    } else if !a.in_person {
        Err(NotTheirs::NeedsPerson)
    } else {
        Ok(())
    }
}

/// What becomes of an entry when the time for the review is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtTheEnd {
    /// Someone answered in time.
    Answered,
    /// It stays, and administrators see that nobody confirmed it.
    Listed,
    Ends,
}
/// `ends`: policy says that what nobody confirms ends. `last_owner`: it is the access of the only
/// owner who is a person, which never ends this way (ACC-13).
pub fn at_the_end(answered: bool, ends: bool, last_owner: bool) -> AtTheEnd {
    match (answered, ends && !last_owner) {
        (true, _) => AtTheEnd::Answered,
        (false, true) => AtTheEnd::Ends,
        (false, false) => AtTheEnd::Listed,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// ACC-16. All cases: whoever confirms is a person who manages it, and confirms their own access
    /// only if nobody else could.
    #[kani::proof]
    fn nobody_confirms_their_own_access() {
        let a = Answering { in_person: kani::any(), manages: kani::any(), own: kani::any(), others: kani::any() };
        assert!(may_answer(a).is_ok() == (a.in_person && a.manages && !(a.own && a.others)));
    }

    /// ACC-16, ACC-13. All cases: only what nobody answered for ends, only if policy says so, and
    /// never the access of the last owner.
    #[kani::proof]
    fn a_review_never_ends_the_last_owner() {
        let (answered, ends, last): (bool, bool, bool) = (kani::any(), kani::any(), kani::any());
        let is_over = at_the_end(answered, ends, last) == AtTheEnd::Ends;
        assert!(!is_over || (!answered && ends && !last));
        assert!((at_the_end(answered, ends, last) == AtTheEnd::Answered) == answered);
    }
}
