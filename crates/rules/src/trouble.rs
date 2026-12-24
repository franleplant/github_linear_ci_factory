//! When agents get in each other's way (FAC-37).

/// Whether the same lines went back and forth too often: they were changed, changed back, and changed
/// the same way once more. Taking something back once is ordinary.
pub fn back_and_forth(turns: usize) -> bool {
    turns > 2
}
/// Agents may write to each other this often without anything coming of it.
pub const TALK: usize = 20;
pub fn fruitless(messages: usize) -> bool {
    messages > TALK
}
/// So many runs of an agent about the same thing may fail, one after the other.
pub const TRIES: usize = 4;
pub fn spends_in_vain(failures: usize) -> bool {
    failures > TRIES
}
/// Whether something that agents say holds for others is repeated: more than one of them says it.
/// What one agent says once is a request.
pub fn is_repeated(agents: usize) -> bool {
    agents > 1
}

/// Whether something that one agent said is followed like a rule: at least two others say that they hold
/// back because of it. One that does so may simply do what it was asked.
pub fn is_obeyed(others: usize) -> bool {
    others > 1
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-37. All counts: taking a change back once is ordinary, and doing it once more is not.
    #[kani::proof]
    fn a_change_made_undone_and_made_again_is_trouble() {
        let turns: usize = kani::any();
        assert_eq!(back_and_forth(turns), turns >= 3);
    }

    /// FAC-37. All counts: a rule that nobody follows is no trouble, nor is one that a single other agent
    /// holds to. More of them never make it less.
    #[kani::proof]
    fn a_rule_is_followed_only_if_others_hold_back() {
        let others: usize = kani::any();
        assert_eq!(is_obeyed(others), others >= 2);
        assert!(!is_obeyed(others) || is_obeyed(others.saturating_add(1)));
    }
}
