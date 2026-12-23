//! What happens to one field of something that is kept here and in another service, when both can
//! change it (ADM-6, ADM-7).
//!
//! What each side had when they were last brought together is remembered. The two can differ even
//! then, because not every service can say the same things: a status there may have no counterpart
//! here. So a side has changed the field if it differs from what that side had.

/// What to do about one field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    /// Nothing changed, or both sides came to the same.
    Same,
    /// Only the other side changed it, so theirs is taken here.
    Take,
    /// Only this side changed it, so it stays, and is sent there if the two are kept in step.
    Keep,
    /// Both changed it, each to something else. A person decides, and until then nothing changes.
    Conflict,
}

/// One field on one side: what it was when the sides were last brought together, and what it is.
#[derive(Clone, Copy, Debug)]
pub struct Side<'a, T: ?Sized> {
    pub before: &'a T,
    pub now: &'a T,
}
impl<T: PartialEq + ?Sized> Side<'_, T> {
    fn changed(&self) -> bool {
        self.before != self.now
    }
}

pub fn settle<T: PartialEq + ?Sized>(ours: Side<T>, theirs: Side<T>) -> Settled {
    match (ours.changed(), theirs.changed()) {
        (false, false) => Settled::Same,
        _ if ours.now == theirs.now => Settled::Same,
        (false, true) => Settled::Take,
        (true, false) => Settled::Keep,
        (true, true) => Settled::Conflict,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// A side whose value would be replaced had not changed it, two different changes are always a
    /// conflict, and nothing is done where nothing changed.
    #[kani::proof]
    fn no_change_is_ever_replaced_unseen() {
        let (a, ours, b, theirs): (u8, u8, u8, u8) = (kani::any(), kani::any(), kani::any(), kani::any());
        match settle(Side { before: &a, now: &ours }, Side { before: &b, now: &theirs }) {
            Settled::Same => assert!(ours == theirs || (ours == a && theirs == b)),
            Settled::Take => assert!(ours == a && theirs != b),
            Settled::Keep => assert!(theirs == b && ours != a),
            Settled::Conflict => assert!(ours != a && theirs != b && ours != theirs),
        }
    }

    /// Once theirs was taken and that is remembered, looking again finds nothing to do, also when
    /// what is kept here is not quite what they have.
    #[kani::proof]
    fn taking_it_twice_changes_nothing_more() {
        let (kept, theirs): (u8, u8) = (kani::any(), kani::any());
        assert!(settle(Side { before: &kept, now: &kept }, Side { before: &theirs, now: &theirs }) == Settled::Same);
    }
}
