//! When a rule that someone proposed becomes one that binds others (FAC-28).

/// Someone agrees to a proposed rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Agreeing {
    /// They do it themselves, and not a program for them.
    pub in_person: bool,
    /// They may set such a rule there.
    pub may_change: bool,
    /// Nobody has agreed, declined or taken it back.
    pub open: bool,
    /// The version of the text that they were shown, and the one there is now.
    pub shown: u64,
    pub text: u64,
    /// The version of the rule that the text was written to replace, and the one in force. None for
    /// a rule that is not there.
    pub written_for: Option<u64>,
    pub in_force: Option<u64>,
}
/// Why it does not become a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Not {
    MayNot,
    NeedsPerson,
    Closed,
    /// The text is not the one they were shown.
    OtherText,
    /// The rule that it changes is not the one it was written for.
    OtherRule,
}
pub fn agrees(a: Agreeing) -> Result<(), Not> {
    if !a.may_change {
        Err(Not::MayNot)
    } else if !a.in_person {
        Err(Not::NeedsPerson)
    } else if !a.open {
        Err(Not::Closed)
    } else if a.shown != a.text {
        Err(Not::OtherText)
    } else if a.written_for != a.in_force {
        Err(Not::OtherRule)
    } else {
        Ok(())
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-28. All cases: a proposal binds others only once a person who may set that rule agreed to
    /// exactly this text, for exactly the rule it was written to replace, and only once.
    #[kani::proof]
    fn a_proposal_binds_only_after_a_person_agreed_to_this_text() {
        let a: Agreeing = kani::any();
        let agreed = agrees(a).is_ok();
        assert_eq!(agreed, a.in_person && a.may_change && a.open && a.shown == a.text && a.written_for == a.in_force);
    }
}
