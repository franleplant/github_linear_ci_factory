//! When one of two versions may be called better (FAC-23). Both did the same tasks, so each task is
//! a pair, and only tasks on which they differ tell anything. A winner is named only if so one-sided
//! a result would come up less than once in 20 times between two versions that are equally good
//! (the exact sign test, both sides counted).

/// Fewer tasks than this name no winner, however clear they look.
pub const FEWEST: u32 = 10;
/// The most tasks that are compared at once.
pub const MOST: usize = 100;

/// How often one version was better than the other at one thing, such as what it cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Pairs {
    pub first: u32,
    pub second: u32,
    pub same: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// There were not enough tasks to say anything.
    TooFew,
    /// Enough tasks, and no difference that chance would not explain.
    NotClear,
    First,
    Second,
}

/// For each number of tasks on which they differ, how many of them one has to win.
/// More than there are if even all of them are too few.
const NEEDED: [u32; MOST + 1] = needed();
const fn needed() -> [u32; MOST + 1] {
    let mut out = [0; MOST + 1];
    // One row of Pascal's triangle after the other. The largest entry for 100 is below 2^97.
    let mut row = [0_u128; MOST + 1];
    row[0] = 1;
    let mut n = 0;
    while n <= MOST {
        if n > 0 {
            let mut i = n;
            while i > 0 {
                row[i] += row[i - 1];
                i -= 1;
            }
        }
        // From the most one-sided result towards the middle, while it stays rare enough:
        // 2 * tail / 2^n < 1 / 20.
        let mut wins = n + 1;
        let mut tail = 0;
        while wins > 0 {
            tail += row[wins - 1];
            if tail * 40 >= 1 << n {
                break;
            }
            wins -= 1;
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            out[n] = wins as u32;
        }
        n += 1;
    }
    out
}

/// Which was better, if that can be said. More than [`MOST`] tasks say nothing.
pub fn verdict(p: Pairs) -> Verdict {
    let differ = u64::from(p.first) + u64::from(p.second);
    let needed = usize::try_from(differ).ok().and_then(|n| NEEDED.get(n));
    let Some(&needed) = needed else { return Verdict::NotClear };
    if differ + u64::from(p.same) < u64::from(FEWEST) {
        Verdict::TooFew
    } else if p.first >= needed {
        Verdict::First
    } else if p.second >= needed {
        Verdict::Second
    } else {
        Verdict::NotClear
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the usual tables of the sign test, two-sided at 5 in 100.
    #[test]
    fn a_winner_needs_as_many_as_the_tables_of_the_sign_test_say() {
        for (n, needed) in
            [(6, 6), (8, 8), (9, 8), (10, 9), (12, 10), (15, 12), (20, 15), (25, 18), (50, 33), (100, 61)]
        {
            assert_eq!(NEEDED[n], needed, "{n}");
        }
        for (n, needed) in NEEDED.iter().enumerate().take(6) {
            assert!(*needed as usize > n);
        }
    }

    /// Two equal versions: over all results that chance can give, how often a winner is named.
    #[test]
    fn equal_versions_are_rarely_told_apart() {
        for n in 1..=MOST {
            let mut all = 1.0_f64;
            let mut named = 0.0;
            for wins in 0..=n {
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                {
                    let p = Pairs { first: wins as u32, second: (n - wins) as u32, same: FEWEST };
                    if matches!(verdict(p), Verdict::First | Verdict::Second) {
                        named += all * 0.5_f64.powi(n as i32);
                    }
                    all = all * (n - wins) as f64 / (wins + 1) as f64;
                }
            }
            assert!(named < 0.05, "{n} tasks: {named}");
        }
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-23. All cases: no winner without enough tasks, and only the one that won most of those on
    /// which they differ.
    #[kani::proof]
    fn no_winner_is_named_without_enough_tasks() {
        let p: Pairs = kani::any();
        match verdict(p) {
            Verdict::First => assert!(p.first > p.second),
            Verdict::Second => assert!(p.second > p.first),
            Verdict::TooFew | Verdict::NotClear => return,
        }
        assert!(p.first.max(p.second) >= 6);
        assert!(u64::from(p.first) + u64::from(p.second) + u64::from(p.same) >= u64::from(FEWEST));
    }

    /// All cases: swapping the versions swaps the answer, so the order says nothing.
    #[kani::proof]
    fn neither_place_is_favoured() {
        let p: Pairs = kani::any();
        let swapped = verdict(Pairs { first: p.second, second: p.first, same: p.same });
        let expected = match verdict(p) {
            Verdict::First => Verdict::Second,
            Verdict::Second => Verdict::First,
            v => v,
        };
        assert_eq!(swapped, expected);
    }
}
