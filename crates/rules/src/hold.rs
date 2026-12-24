//! Legal holds (ADM-14): what is kept although it is deleted, changed or past its time.

/// What a hold is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum On {
    /// What someone wrote, wherever it is.
    Person,
    /// Whatever is at a place, whoever wrote it.
    Place,
}
/// How something that is about to change or go relates to a hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Old {
    /// Whoever the hold is on wrote it.
    pub theirs: bool,
    /// It is at the place that the hold is on.
    pub there: bool,
    /// It is only its owner's to see, such as a draft or an inbox. No export has that.
    pub private_to_one: bool,
}
/// What happens to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Change {
    /// All of it goes.
    Removed,
    /// Something it said is not in it any more.
    Lost,
    /// Everything it said is still there.
    Added,
}

/// Whether a copy of the old version is kept.
pub fn keeps(on: On, old: Old, change: Change) -> bool {
    let covered = match on {
        On::Person => old.theirs,
        On::Place => old.there,
    };
    covered && !old.private_to_one && change != Change::Added
}

/// Who may set, confirm, end or see holds: an owner who is a person, and to change one, only in
/// person and not through a program.
pub fn may(owner: bool, person: bool, in_person: bool, changes: bool) -> bool {
    owner && person && (in_person || !changes)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// While something is under a hold, nothing it said is lost by any change.
    #[kani::proof]
    fn nothing_under_a_hold_is_lost() {
        let (on, old, change): (On, Old, Change) = (kani::any(), kani::any(), kani::any());
        let covered = if on == On::Person { old.theirs } else { old.there };
        kani::cover!(keeps(on, old, change));
        if covered && !old.private_to_one && change != Change::Added {
            assert!(keeps(on, old, change));
        }
        // Nothing else is kept, because deleting has to delete what no hold is on.
        if keeps(on, old, change) {
            assert!(covered && !old.private_to_one);
        }
    }

    #[kani::proof]
    fn only_owners_in_person_change_holds() {
        let (owner, person, here, changes): (bool, bool, bool, bool) = kani::any();
        kani::cover!(may(owner, person, here, true));
        if may(owner, person, here, changes) {
            assert!(owner && person && (here || !changes));
        }
    }
}
