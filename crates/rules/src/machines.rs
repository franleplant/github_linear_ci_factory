//! Which machines can do a step, and when a step has to be told that none can (CI-22).

/// What a step asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Asks {
    /// It names a kind or a group, and takes nothing else.
    pub names: bool,
    /// It may also run where no container shuts it in.
    pub directly: bool,
    pub processors: u64,
    pub megabytes: u64,
}

/// A machine, as that step sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Has {
    /// It is of the kind or in the group that the step names.
    pub named: bool,
    /// It runs steps in Linux containers, which is what a step expects that names nothing.
    pub usual: bool,
    /// Steps run on it directly, and nothing shuts them in.
    pub bare: bool,
    /// Not known for one that has not said.
    pub processors: Option<u64>,
    pub megabytes: Option<u64>,
}

pub fn is_of_kind(a: Asks, h: Has) -> bool {
    if a.names { h.named } else { h.usual }
}
pub fn is_large_enough(a: Asks, h: Has) -> bool {
    h.processors.is_none_or(|p| p >= a.processors) && h.megabytes.is_none_or(|m| m >= a.megabytes)
}
/// A step runs directly on a machine only if it names it and may do so.
pub fn can_do(a: Asks, h: Has) -> bool {
    is_of_kind(a, h) && is_large_enough(a, h) && (!h.bare || (a.names && a.directly))
}

/// What becomes of a step that is ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// One of the machines here will take it.
    Waits,
    /// It names nothing, and somebody still has to attach the first machine.
    WaitsForFirst,
    /// Nobody provides what it asks for.
    NoSuchKind,
    /// None is large enough.
    TooLarge,
    /// Those that are would run it directly, which it may not.
    NotDirectly,
}
/// Given all the machines that work for its place.
pub fn offer(a: Asks, here: impl IntoIterator<Item = Has>) -> Offer {
    let mut o = if a.names { Offer::NoSuchKind } else { Offer::WaitsForFirst };
    for h in here {
        o = match o {
            Offer::Waits => Offer::Waits,
            _ if can_do(a, h) => Offer::Waits,
            Offer::NotDirectly => Offer::NotDirectly,
            _ if is_of_kind(a, h) && is_large_enough(a, h) => Offer::NotDirectly,
            _ if is_of_kind(a, h) => Offer::TooLarge,
            Offer::WaitsForFirst => Offer::NoSuchKind,
            o => o,
        };
    }
    o
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// CI-22: a step waits if a machine here can do it, or if there is no machine yet and it names none.
    /// Otherwise it is told at once, and told the right reason.
    #[kani::proof]
    #[kani::unwind(5)]
    fn a_step_waits_only_for_a_machine_that_can_do_it() {
        let a: Asks = kani::any();
        let all: [Has; 3] = kani::any();
        let here = &all[..kani::any_where(|n| *n <= 3)];
        let can = here.iter().any(|h| can_do(a, *h));
        let of_kind = here.iter().any(|h| is_of_kind(a, *h));
        let fits = here.iter().any(|h| is_of_kind(a, *h) && is_large_enough(a, *h));
        assert!(match offer(a, here.iter().copied()) {
            Offer::Waits => can,
            Offer::WaitsForFirst => here.is_empty() && !a.names,
            Offer::NoSuchKind => !of_kind && (a.names || !here.is_empty()),
            Offer::TooLarge => of_kind && !fits,
            Offer::NotDirectly => fits && !can,
        });
    }

    /// Nothing runs where nothing shuts it in, unless it names that kind and may do so.
    #[kani::proof]
    fn nothing_runs_directly_by_accident() {
        let (a, h): (Asks, Has) = (kani::any(), kani::any());
        assert!(!(h.bare && can_do(a, h)) || (a.names && h.named && a.directly));
    }

    /// What a machine says about its size never lets a smaller one do more.
    #[kani::proof]
    fn a_larger_machine_can_do_all_that_a_smaller_one_can() {
        let a: Asks = kani::any();
        let small: Has = kani::any();
        let (p, m): (u64, u64) = (kani::any(), kani::any());
        kani::assume(small.processors.is_some_and(|q| p >= q) && small.megabytes.is_some_and(|n| m >= n));
        let large = Has { processors: Some(p), megabytes: Some(m), ..small };
        assert!(!can_do(a, small) || can_do(a, large));
    }
}
