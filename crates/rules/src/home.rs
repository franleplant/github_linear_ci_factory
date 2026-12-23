//! What comes first of everything that needs someone (NAV-2).

use core::cmp::Ordering;

/// Something that needs someone, and what stands still until they do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    /// How many people wait for it.
    pub people: u64,
    /// How many agents wait for it.
    pub agents: u64,
    /// How many tickets and other pieces of work wait for it.
    pub work: u64,
    /// It was marked as urgent, or its day has come.
    pub urgent: bool,
    /// When it began to need them.
    pub since: u64,
}

/// `Less` if the first comes before the second: people held up before agents, agents before other
/// work, and that before what holds nobody up. Then what is urgent, then what holds up more, then
/// what has waited longest.
pub fn order(a: &Need, b: &Need) -> Ordering {
    let holds = |n: &Need| (n.people > 0, n.agents > 0, n.work > 0);
    holds(b)
        .cmp(&holds(a))
        .then(b.urgent.cmp(&a.urgent))
        .then((b.people, b.agents, b.work).cmp(&(a.people, a.agents, a.work)))
        .then(a.since.cmp(&b.since))
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn any() -> Need {
        Need { people: kani::any(), agents: kani::any(), work: kani::any(), urgent: kani::any(), since: kani::any() }
    }

    /// NAV-2. All inputs: what holds a person up comes before what holds up none, and waiting
    /// longer, being urgent or holding up more never moves anything back.
    #[kani::proof]
    fn whoever_is_held_up_decides_what_comes_first() {
        let (a, b) = (any(), any());
        if a.people > 0 && b.people == 0 {
            assert!(order(&a, &b) == Ordering::Less);
        }
        if (a.people > 0) == (b.people > 0) && a.agents > 0 && b.agents == 0 {
            assert!(order(&a, &b) == Ordering::Less);
        }
        let mut more = a;
        more.people = kani::any();
        more.agents = kani::any();
        more.work = kani::any();
        more.urgent = kani::any();
        more.since = kani::any();
        kani::assume(more.people >= a.people && more.agents >= a.agents && more.work >= a.work);
        kani::assume((more.urgent || !a.urgent) && more.since <= a.since);
        assert!(order(&more, &a) != Ordering::Greater);
    }

    /// NAV-2. All inputs: it is an order, so the same things are always listed the same way.
    #[kani::proof]
    fn it_is_an_order() {
        let (a, b, c) = (any(), any(), any());
        assert!(order(&a, &b) == order(&b, &a).reverse());
        assert!((order(&a, &b) == Ordering::Equal) == (a == b));
        if order(&a, &b) != Ordering::Greater && order(&b, &c) != Ordering::Greater {
            assert!(order(&a, &c) != Ordering::Greater);
        }
    }
}
