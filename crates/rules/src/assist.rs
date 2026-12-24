//! When words from a private conversation with an agent of one's own may go to someone else (FAC-31).

/// What is known when such an agent wants to pass a text on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Passing {
    /// The organization lets people have such agents.
    pub allowed: bool,
    /// The person could give out this work there themselves.
    pub could: bool,
    /// The person wrote exactly these words in the conversation.
    pub own_words: bool,
    /// The person agreed before that something goes to this place.
    pub known: bool,
    /// The person agreed to exactly this text, for this place.
    pub agreed: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Goes,
    /// The person is shown the exact text first.
    Asks,
    Refused,
}
pub fn pass(p: Passing) -> Pass {
    if !p.allowed || !p.could {
        Pass::Refused
    } else if p.agreed || (p.own_words && p.known) {
        Pass::Goes
    } else {
        Pass::Asks
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-31. All cases: a text goes only where the person could have sent it, and only if they agreed to it,
    /// or wrote it themselves and agreed to that place before.
    #[kani::proof]
    fn nothing_leaves_the_conversation_that_the_person_did_not_let_go() {
        let p: Passing = kani::any();
        if pass(p) == Pass::Goes {
            assert!(p.allowed && p.could && (p.agreed || p.own_words));
            assert!(p.agreed || p.known);
        }
        if p.agreed && p.could && p.allowed {
            assert!(pass(p) == Pass::Goes);
        }
    }
}
