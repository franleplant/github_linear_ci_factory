//! When something that needs a person's approval may be done (FAC-9). An approval is for one action,
//! exactly as it was shown, and for one time.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum State {
    Waiting,
    Approved,
    Refused,
    /// It was done.
    Used,
    /// It no longer counts: nobody answered, what it was about changed, or it was not used in time.
    Lapsed,
}

/// What was asked before, compared with what is about to be done.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Asked {
    pub state: State,
    /// By the same member, in the same run if it is in one.
    pub same_asker: bool,
    /// The same operation with the same input.
    pub same_action: bool,
    /// Nothing that it touches has changed since, and it touches nothing else.
    pub unchanged: bool,
    /// An approval counts until then.
    pub until: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Do it, and use the approval up if it needed one.
    Go,
    /// Ask a person. What was asked before does not count for this.
    Ask,
    /// A person has been asked and has not answered.
    Wait,
    /// A person said no to exactly this.
    Refused,
}
pub fn next(needed: bool, asked: Option<Asked>, now: u64) -> Next {
    if !needed {
        return Next::Go;
    }
    let Some(a) = asked.filter(|a| a.same_asker && a.same_action && a.unchanged) else { return Next::Ask };
    match a.state {
        State::Waiting => Next::Wait,
        State::Refused => Next::Refused,
        State::Approved if now < a.until => Next::Go,
        State::Approved | State::Used | State::Lapsed => Next::Ask,
    }
}

/// Someone answers.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Decider {
    pub is_person: bool,
    /// They confirmed it themselves, and not a program for them.
    pub in_person: bool,
    /// They manage every place whose rule asks for the approval, and answer for every agent whose own
    /// rule does, or manage the organization. If it is about telling others what
    /// came from a place, they can read that place.
    pub manages: bool,
}
/// What an answer makes of it. None if this answer does not count.
pub fn decide(state: State, approve: bool, who: Decider) -> Option<State> {
    if state != State::Waiting || !who.is_person || !who.in_person || !who.manages {
        return None;
    }
    Some(if approve { State::Approved } else { State::Refused })
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-9. All cases: what needs an approval is done only with one that a person who manages the
    /// place gave themselves, for exactly this action on things as they were shown, in time.
    #[kani::proof]
    fn what_needs_approval_is_done_only_as_a_person_approved_it() {
        let (before, approve, who): (State, bool, Decider) = (kani::any(), kani::any(), kani::any());
        kani::assume(before != State::Approved);
        let state = decide(before, approve, who).unwrap_or(before);
        let a = Asked { state, ..kani::any() };
        let now: u64 = kani::any();
        if next(true, Some(a), now) == Next::Go {
            assert!(before == State::Waiting && approve && who.is_person && who.in_person && who.manages);
            assert!(a.same_asker && a.same_action && a.unchanged && now < a.until);
        }
        assert_ne!(next(true, None, now), Next::Go);
    }

    /// FAC-9. All cases: after it was used, refused, or lapsed, no answer makes it count again.
    #[kani::proof]
    fn an_approval_counts_once() {
        let state: State = kani::any();
        kani::assume(matches!(state, State::Used | State::Refused | State::Lapsed));
        assert_eq!(decide(state, kani::any(), kani::any()), None);
        let a = Asked { state, ..kani::any() };
        assert_ne!(next(true, Some(a), kani::any()), Next::Go);
    }
}
