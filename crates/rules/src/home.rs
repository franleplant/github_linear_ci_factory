//! What comes first of everything that needs someone (NAV-2).

use core::cmp::Ordering;

/// Something that needs someone, and what stands still until they do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Need {
    /// Something may be going wrong right now: an open flag, or a failure in production.
    pub alarm: bool,
    /// People wait for it.
    pub people: bool,
    /// Agents wait for it.
    pub agents: bool,
    /// Tickets and other pieces of work wait for it.
    pub work: bool,
    /// It was marked as urgent, or its day has come.
    pub urgent: bool,
    /// When it began to need them.
    pub since: u64,
}

/// `Less` if the first comes before the second: what may be going wrong, then what people wait for,
/// then what agents wait for, then what other work waits for, then the rest. Within each, what has
/// waited longest comes first, so that nothing is overtaken for ever. Only where nobody waits does
/// what is urgent come before that.
pub fn order(a: &Need, b: &Need) -> Ordering {
    let rank = |n: &Need| match n {
        Need { alarm: true, .. } => 0,
        Need { people: true, .. } => 1,
        Need { agents: true, .. } => 2,
        Need { work: true, .. } => 3,
        _ => 4,
    };
    let hurry = |n: &Need| rank(n) > 2 && n.urgent;
    rank(a).cmp(&rank(b)).then(hurry(b).cmp(&hurry(a))).then(a.since.cmp(&b.since))
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// NAV-2. All inputs: what may be going wrong comes first, then what people wait for, then what
    /// agents wait for, and of two that are alike in this the one that waited longer.
    #[kani::proof]
    fn trouble_comes_first_then_people_then_agents_each_by_how_long() {
        let (a, b): (Need, Need) = (kani::any(), kani::any());
        if a.alarm && !b.alarm {
            assert!(order(&a, &b) == Ordering::Less);
        }
        if a.alarm == b.alarm && !a.alarm {
            if a.people && !b.people {
                assert!(order(&a, &b) == Ordering::Less);
            }
            if !a.people && !b.people && a.agents && !b.agents {
                assert!(order(&a, &b) == Ordering::Less);
            }
        }
        let alike = a.alarm && b.alarm
            || !a.alarm && !b.alarm && (a.people && b.people || !a.people && !b.people && a.agents && b.agents);
        if alike {
            assert!(order(&a, &b) == a.since.cmp(&b.since));
        }
    }

    /// NAV-2. All inputs: it is an order, so the same things are always listed the same way.
    #[kani::proof]
    fn it_is_an_order() {
        let (a, b, c): (Need, Need, Need) = (kani::any(), kani::any(), kani::any());
        assert!(order(&a, &b) == order(&b, &a).reverse());
        if order(&a, &b) != Ordering::Greater && order(&b, &c) != Ordering::Greater {
            assert!(order(&a, &c) != Ordering::Greater);
        }
    }
}
