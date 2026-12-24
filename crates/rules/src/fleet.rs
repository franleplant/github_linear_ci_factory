//! What to point out about agents in a list of all of them (FAC-36).

/// How many times the usual cost of a result is much.
pub const MUCH: u64 = 3;
/// How many agents have to have results before anything is usual.
pub const ENOUGH: usize = 3;
/// How many things have to wait for someone before they do not keep up.
pub const BEHIND: u64 = 3;

/// Whether an agent costs much for what comes of it. `usual` is what one result usually costs. An
/// agent without results is measured as if it had one.
#[must_use]
pub fn costs_much(cost: u64, results: u64, usual: u64) -> bool {
    usual > 0 && cost > usual.saturating_mul(MUCH).saturating_mul(if results == 0 { 1 } else { results })
}

/// Whether two lists of words, each sorted and without repetition, are nearly the same: at least
/// four of five words in either are in both. Short ones have to be equal.
#[must_use]
pub fn alike(a: &[&str], b: &[&str]) -> bool {
    const SHORT: usize = 5;
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a.len() < SHORT || b.len() < SHORT {
        return a == b;
    }
    let (mut i, mut j, mut both) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(b[j]) {
            core::cmp::Ordering::Less => i += 1,
            core::cmp::Ordering::Greater => j += 1,
            core::cmp::Ordering::Equal => {
                both += 1;
                i += 1;
                j += 1;
            }
        }
    }
    both * 5 >= (a.len() + b.len() - both) * 4
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-36. All inputs: more results never make an agent stand out for its cost, and more cost
    /// never hides it.
    #[kani::proof]
    fn cost_stands_out_only_for_less_or_dearer_work() {
        // Kept small, because products of large numbers are slow to decide.
        let (cost, results, usual) =
            (u64::from(kani::any::<u16>()), u64::from(kani::any::<u8>()), u64::from(kani::any::<u8>()));
        if costs_much(cost, results, usual) {
            let less = u64::from(kani::any::<u8>());
            kani::assume(less <= results);
            assert!(costs_much(cost, less, usual));
            let more = u64::from(kani::any::<u16>());
            kani::assume(more >= cost);
            assert!(costs_much(more, results, usual));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_differences_in_what_an_agent_is_told_do_not_hide_that_it_is_the_same() {
        let a = ["a", "bug", "each", "find", "label", "new", "of", "read", "report", "the"];
        let mut b = a;
        b[9] = "this";
        assert!(alike(&a, &a) && alike(&a, &b) && alike(&b, &a));
        assert!(!alike(&a, &a[..6]));
        assert!(alike(&["review"], &["review"]) && !alike(&["review"], &["review", "tests"]));
        assert!(!alike(&[], &[]), "nothing is known about either");
    }

    #[test]
    fn an_agent_without_results_is_measured_as_if_it_had_one() {
        assert!(costs_much(301, 0, 100) && !costs_much(300, 1, 100) && !costs_much(600, 2, 100));
        assert!(!costs_much(1_000, 0, 0), "nothing is usual yet");
    }
}
