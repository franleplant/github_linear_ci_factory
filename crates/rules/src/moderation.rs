//! Keeping order where people from outside take part (ADM-13): who is blocked, which conversations
//! are locked, and when only those who are invited may speak.

use crate::access::{Level, Standing};

/// What was decided about a place, a conversation in it, and whoever wants to say something there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Order {
    pub blocked: bool,
    /// Only those who are invited take part for now.
    pub invited_only: bool,
    pub locked: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Blocked,
    InvitedOnly,
    Locked,
}

/// What is left of someone's access while they are blocked: they can read what they could read.
pub fn left(has: Standing, blocked: bool) -> Standing {
    if blocked { Standing { level: has.level.min(Level::Read), inside: false } } else { has }
}

/// Whether someone who may otherwise comment can say something now. `has` is what [`left`] left.
pub fn may_speak(has: Standing, o: Order) -> Result<(), Held> {
    if o.blocked {
        return Err(Held::Blocked);
    }
    if o.invited_only && !has.inside {
        return Err(Held::InvitedOnly);
    }
    // Those who work here go on, so that they can settle what it was locked for.
    if o.locked && !(has.inside && has.level >= Level::Write) {
        return Err(Held::Locked);
    }
    Ok(())
}

/// Whether someone can block another. Nobody blocks who manages the same place, so that managers
/// cannot shut each other out.
pub fn may_block(by: Level, whom: Level) -> bool {
    by == Level::Manage && whom < Level::Manage
}

/// Whether hidden content is shown to someone: those who manage the place, and whoever wrote it.
pub fn sees_hidden(level: Level, wrote_it: bool) -> bool {
    level >= Level::Manage || (wrote_it && level >= Level::Read)
}

#[cfg(kani)]
mod proofs {
    use super::*;
    use crate::access::{Action, allowed};

    fn any() -> Standing {
        Standing { level: kani::any(), inside: kani::any() }
    }

    /// ADM-13. All cases: whoever is blocked can do nothing at the place but look, however they
    /// ask, and sees no more than before.
    #[kani::proof]
    fn who_is_blocked_only_reads() {
        let (has, signed_in, in_person, action): (_, bool, bool, u8) = (any(), kani::any(), kani::any(), kani::any());
        let now = left(has, true);
        assert!(now.level <= has.level && !now.inside);
        let action = match action {
            0 => Action::Edit,
            1 => Action::Approve,
            2 => Action::StartWorkflow,
            3 => Action::AnswerDecision,
            4 => Action::AcceptUntrusted,
            5 => Action::ChangeAccess,
            _ => Action::ChangeRules,
        };
        assert!(allowed(action, now, signed_in, in_person).is_err());
        let o = Order { blocked: true, ..kani::any() };
        assert!(may_speak(now, o) == Err(Held::Blocked));
        assert!(allowed(Action::View, now, signed_in, in_person) == allowed(Action::View, has, signed_in, in_person));
    }

    /// ADM-13. All cases: locking and limiting never stop those who work at the place, always stop
    /// those who only see it because it is public, and more order never lets more through.
    #[kani::proof]
    fn order_holds_outsiders_and_not_those_who_work_here() {
        let (has, o): (_, Order) = (any(), kani::any());
        let may = may_speak(has, o).is_ok();
        if has.inside && has.level >= Level::Write && !o.blocked {
            assert!(may);
        }
        if !has.inside && (o.locked || o.invited_only) {
            assert!(!may);
        }
        let more = Order {
            blocked: o.blocked || kani::any(),
            invited_only: o.invited_only || kani::any(),
            locked: o.locked || kani::any(),
        };
        assert!(may || may_speak(has, more).is_err());
        assert!(may_speak(has, Order::default()).is_ok());
    }

    /// ADM-13. All cases: only those who manage a place block someone, never each other and never
    /// themselves.
    #[kani::proof]
    fn managers_do_not_block_each_other() {
        let (by, whom): (Level, Level) = (kani::any(), kani::any());
        assert!(!may_block(by, by));
        assert!(!(may_block(by, whom) && may_block(whom, by)));
        assert!(!may_block(by, whom) || by == Level::Manage);
    }
}
