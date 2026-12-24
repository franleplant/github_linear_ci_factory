//! Messages to customers that their wish came true (PLAN-17).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Sending {
    /// A person does it themselves.
    pub in_person: bool,
    /// It is a run of a workflow that a person let send messages.
    pub allowed_workflow: bool,
    /// It was neither sent nor dropped before.
    pub is_draft: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Send {
    Now,
    NeedsPerson,
    /// It was sent or dropped before.
    Over,
}
pub fn send(s: Sending) -> Send {
    if !s.in_person && !s.allowed_workflow {
        Send::NeedsPerson
    } else if !s.is_draft {
        Send::Over
    } else {
        Send::Now
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// PLAN-17: nothing goes to a customer without a person, or a workflow that a person allowed to,
    /// and nothing goes twice.
    #[kani::proof]
    fn a_customer_hears_only_what_a_person_or_an_allowed_workflow_sends() {
        let s: Sending = kani::any();
        assert_eq!(send(s) == Send::Now, s.is_draft && (s.in_person || s.allowed_workflow));
    }
}
