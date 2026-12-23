//! Whether something a run writes may be where it writes it, given what the run read (FAC-27).

use crate::access::Visibility;

/// Whether everyone who can read `to` can also read `from`, as far as their visibility says. When
/// it does not say, those with access to `to` of their own have to be asked about one by one: the
/// members it was given to, and those who manage every place that is not sealed.
pub fn covers(from: Visibility, to: Visibility) -> Option<bool> {
    match (from, to) {
        (Visibility::Public, _) => Some(true),
        (_, Visibility::Public) => Some(false),
        (Visibility::Private | Visibility::Sealed, Visibility::Organization) => Some(false),
        _ => None,
    }
}

/// One place a run read, and one it is about to write to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Putting {
    pub same_place: bool,
    /// Everyone who can read the second can read the first.
    pub covered: bool,
    /// Someone who manages the first allowed this workflow to publish to the second.
    pub workflow_allowed: bool,
    /// A person approved exactly this, and can read the first.
    pub approved_by_a_reader: bool,
}
pub fn may_put(p: Putting) -> bool {
    p.same_place || p.covered || p.workflow_allowed || p.approved_by_a_reader
}

#[cfg(kani)]
mod proofs {
    use super::*;
    use crate::access::{Level, Role, own_level};

    fn visibility() -> Visibility {
        match kani::any::<u8>() % 4 {
            0 => Visibility::Public,
            1 => Visibility::Organization,
            2 => Visibility::Private,
            _ => Visibility::Sealed,
        }
    }
    fn role() -> Role {
        match kani::any::<u8>() % 5 {
            0 => Role::Owner,
            1 => Role::Admin,
            2 => Role::Member,
            3 => Role::Guest,
            _ => Role::Outsider,
        }
    }
    fn level() -> Level {
        match kani::any::<u8>() % 4 {
            0 => Level::None,
            1 => Level::Read,
            2 => Level::Write,
            _ => Level::Manage,
        }
    }

    /// FAC-27. All cases: where visibility alone says yes, every reader of the one place can read
    /// the other. Where it says nothing, only those who are asked about could be the exception.
    #[kani::proof]
    fn nobody_reads_a_result_without_its_sources() {
        let (from, to, role, given_from, given_to) = (visibility(), visibility(), role(), level(), level());
        let reads_to = own_level(role, to, given_to) >= Level::Read;
        let reads_from = own_level(role, from, given_from) >= Level::Read;
        match covers(from, to) {
            Some(true) => assert!(!reads_to || reads_from),
            Some(false) => {}
            None => {
                let asked = given_to >= Level::Read || matches!(role, Role::Owner | Role::Admin);
                assert!(!reads_to || reads_from || asked);
            }
        }
    }

    /// FAC-27. All cases: without an exception by someone who may make it, only what is covered is
    /// put anywhere else.
    #[kani::proof]
    fn only_the_two_exceptions_pass() {
        let p = Putting {
            same_place: kani::any(),
            covered: kani::any(),
            workflow_allowed: kani::any(),
            approved_by_a_reader: kani::any(),
        };
        if may_put(p) && !p.same_place && !p.covered {
            assert!(p.workflow_allowed || p.approved_by_a_reader);
        }
    }
}
