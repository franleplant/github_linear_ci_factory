//! What plans are worked out from: the longest chain of work that is left, what finishing a ticket
//! lets others do, and when a project is likely to be done (TKT-8, PLAN-8, PLAN-9).

/// The heaviest chain through work that waits on other work, first the one to start with.
/// `waits_on[i]` lists what `i` waits on. Work in a circle is left out, though rules refuse circles.
pub fn longest_chain(waits_on: &[Vec<usize>], weight: &[u64]) -> Vec<usize> {
    let n = waits_on.len().min(weight.len());
    // For each: the weight of the heaviest chain that ends with it, and what comes before it there.
    let mut best: Vec<(u64, Option<usize>)> = vec![(0, None); n];
    for i in in_order(waits_on) {
        let before =
            waits_on[i].iter().copied().filter(|b| *b < n && best[*b].0 > 0).max_by_key(|b| (best[*b].0, n - b));
        // Everything counts for something, so that a chain of unestimated work is still a chain.
        best[i] = (weight[i].max(1).saturating_add(before.map_or(0, |b| best[b].0)), before);
    }
    let mut chain = Vec::new();
    let mut at = (0..n).filter(|i| best[*i].0 > 0).max_by_key(|i| (best[*i].0, n - i));
    while let Some(i) = at {
        chain.push(i);
        at = best[i].1;
    }
    chain.reverse();
    chain
}

/// Everything so that what it waits on comes before it. Work in a circle, or behind one, is absent.
fn in_order(waits_on: &[Vec<usize>]) -> Vec<usize> {
    let n = waits_on.len();
    let mut left: Vec<usize> = waits_on.iter().map(|w| w.iter().filter(|b| **b < n).count()).collect();
    let mut holds_up = vec![Vec::new(); n];
    for (i, w) in waits_on.iter().enumerate() {
        for b in w.iter().filter(|b| **b < n) {
            holds_up[*b].push(i);
        }
    }
    let mut order: Vec<usize> = (0..n).filter(|i| left[*i] == 0).collect();
    let mut at = 0;
    while at < order.len() {
        for next in &holds_up[order[at]] {
            left[*next] -= 1;
            if left[*next] == 0 {
                order.push(*next);
            }
        }
        at += 1;
    }
    order
}

/// What would have nothing left to wait on if only `done` were finished.
pub fn unblocked_by(waits_on: &[Vec<usize>], done: usize) -> Vec<usize> {
    let only = |w: &Vec<usize>| !w.is_empty() && w.iter().all(|b| *b == done);
    (0..waits_on.len()).filter(|i| *i != done && only(&waits_on[*i])).collect()
}

/// How many weeks the rest will take, if weeks go on as they did: at best and at worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub early: u64,
    pub late: u64,
}
/// `weeks` is how much was finished in each past week. `chain` is how much of what is left has to be
/// done one after another, and `alone` how much one thing in a chain takes, in weeks times 100.
/// Nothing is returned when too little is known to say anything honest.
///
/// Early takes the pace of a good week, better than three in four. Late takes that of a bad one.
pub fn forecast(weeks: &[u64], left: u64, chain: u64, alone: u64) -> Option<Range> {
    if left == 0 {
        return Some(Range { early: 0, late: 0 });
    }
    if weeks.len() < 3 || weeks.iter().all(|w| *w == 0) {
        return None;
    }
    let mut sorted = weeks.to_vec();
    sorted.sort_unstable();
    let last = sorted.len() - 1;
    let (bad, good) = (sorted[last / 4], sorted[last - last / 4]);
    // A quarter of the weeks can have been empty. Then a bad week is the average one, halved.
    let total: u64 = sorted.iter().fold(0, |a, b| a.saturating_add(*b));
    let count = sorted.len() as u64;
    let time = |left: u64, pace_times: u64, per: u64| left.saturating_mul(per).div_ceil(pace_times.max(1));
    let floor = chain.saturating_mul(alone).div_ceil(100);
    let early = time(left, good.max(1), 1).max(floor);
    let late = if bad > 0 { time(left, bad, 1) } else { time(left, total, count.saturating_mul(2)) };
    Some(Range { early, late: late.max(early) })
}

/// How far one ticket has come, as a share: `(part, whole)`. What can be shown counts, and a status
/// that someone set counts only when there is nothing better: no criteria and no changes.
pub fn credit(done: bool, criteria: u64, supported: u64, changes: u64, merged: u64) -> (u64, u64) {
    let (criteria, changes) = (criteria.min(1 << 20), changes.min(1 << 20));
    let (supported, merged) = (supported.min(criteria), merged.min(changes));
    match (criteria, changes) {
        (0, 0) => (u64::from(done), 1),
        (0, _) => (merged, changes),
        (_, 0) => (supported, criteria),
        // Both count the same.
        _ => (supported * changes + merged * criteria, 2 * criteria * changes),
    }
}

/// Whether making `from` wait on `on` would close a circle. `waits_on[i]` lists what `i` waits on.
pub fn closes_circle(waits_on: &[Vec<usize>], from: usize, on: usize) -> bool {
    let mut seen = vec![false; waits_on.len()];
    let mut next = vec![on];
    while let Some(i) = next.pop() {
        if i == from {
            return true;
        }
        if i < seen.len() && !seen[i] {
            seen[i] = true;
            next.extend(&waits_on[i]);
        }
    }
    false
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// PLAN-8: a ticket counts in full only when every criterion is supported and every change that
    /// closes it has merged, whatever its status says.
    #[kani::proof]
    fn a_ticket_counts_in_full_only_when_everything_can_be_shown() {
        let (done, criteria, supported, changes, merged): (bool, u8, u8, u8, u8) = kani::any();
        // Shares of small numbers say everything there is to say, and larger ones take minutes.
        kani::assume(criteria < 16 && supported < 16 && changes < 16 && merged < 16);
        let (part, whole) = credit(done, criteria.into(), supported.into(), changes.into(), merged.into());
        assert!(whole > 0 && part <= whole);
        let all = supported >= criteria && merged >= changes && (done || criteria > 0 || changes > 0);
        assert!((part == whole) == all);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Any graph without circles: each waits only on earlier ones, and then all are renamed.
    fn graph() -> impl Strategy<Value = (Vec<Vec<usize>>, Vec<u64>)> {
        (1usize..9).prop_flat_map(|n| {
            let edges = proptest::collection::vec(proptest::bool::weighted(0.3), n * n);
            let names = Just((0..n).collect::<Vec<_>>()).prop_shuffle();
            (edges, names, proptest::collection::vec(0u64..5, n)).prop_map(move |(edges, names, weight)| {
                let mut waits = vec![Vec::new(); n];
                for i in 0..n {
                    for j in 0..i {
                        if edges[i * n + j] {
                            waits[names[i]].push(names[j]);
                        }
                    }
                }
                (waits, weight)
            })
        })
    }
    fn heaviest(waits: &[Vec<usize>], weight: &[u64], i: usize) -> u64 {
        weight[i].max(1) + waits[i].iter().map(|b| heaviest(waits, weight, *b)).max().unwrap_or(0)
    }
    proptest! {
        #[test]
        fn the_longest_chain_is_a_chain_and_none_is_longer((waits, weight) in graph()) {
            let chain = longest_chain(&waits, &weight);
            for pair in chain.windows(2) {
                prop_assert!(waits[pair[1]].contains(&pair[0]));
            }
            let is: u64 = chain.iter().map(|i| weight[*i].max(1)).sum();
            prop_assert_eq!(is, (0..waits.len()).map(|i| heaviest(&waits, &weight, i)).max().unwrap());
        }
        #[test]
        fn a_circle_ends_the_search_and_is_left_out(waits in proptest::collection::vec(proptest::collection::vec(0usize..6, 0..4), 6)) {
            let chain = longest_chain(&waits, &[1; 6]);
            for pair in chain.windows(2) {
                prop_assert!(waits[pair[1]].contains(&pair[0]));
            }
        }
        #[test]
        fn a_forecast_is_a_range_and_less_work_never_takes_longer(
            weeks in proptest::collection::vec(0u64..30, 0..20), left in 0u64..500, less in 0u64..500, chain in 0u64..20, alone in 0u64..300
        ) {
            let less = less.min(left);
            if let (Some(all), Some(some)) = (forecast(&weeks, left, chain, alone), forecast(&weeks, less, chain, alone)) {
                prop_assert!(all.early <= all.late);
                prop_assert!(some.early <= all.early && some.late <= all.late);
            }
        }
        /// Weeks that all went the same leave nothing to guess.
        #[test]
        fn a_steady_pace_is_forecast_exactly(pace in 1u64..30, left in 1u64..500, n in 3usize..20) {
            let r = forecast(&vec![pace; n], left, 0, 0).unwrap();
            prop_assert_eq!((r.early, r.late), (left.div_ceil(pace), left.div_ceil(pace)));
        }
    }
    proptest! {
        #[test]
        fn a_circle_is_found_exactly_when_there_is_one((waits, _) in graph(), from in 0usize..9, on in 0usize..9) {
            let (from, on) = (from % waits.len(), on % waits.len());
            let mut then = waits.clone();
            then[from].push(on);
            prop_assert_eq!(closes_circle(&waits, from, on), in_order(&then).len() < then.len());
        }
    }
    #[test]
    fn little_history_gives_no_forecast() {
        assert_eq!(forecast(&[5, 5], 10, 0, 0), None);
        assert_eq!(forecast(&[0, 0, 0, 0], 10, 0, 0), None);
        assert_eq!(forecast(&[], 0, 0, 0), Some(Range { early: 0, late: 0 }));
    }
}
