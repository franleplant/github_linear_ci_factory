//! What plans are worked out from: the longest chain of work that is left, what finishing a ticket
//! lets others do, when a project is likely to be done, and whether a goal moves (TKT-8, PLAN-7 to
//! PLAN-9).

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

/// The same where more work on it now than ever did in one of those weeks: early counts on all of them
/// to stay, and late on none. `chain` and `alone` are those of [`forecast`], because more hands do not
/// shorten what has to be done one after another.
pub fn with_hands(r: Range, now: u64, then: u64, chain: u64, alone: u64) -> Range {
    if then == 0 || now <= then {
        return r;
    }
    let floor = chain.saturating_mul(alone).div_ceil(100).min(r.early);
    Range { early: r.early.saturating_mul(then).div_ceil(now).max(floor), late: r.late }
}

/// Whether someone is told that a goal will miss its day by at least so many days. `told` is by how many
/// they heard before, for the same day. A goal gets a day later with every day on which nothing
/// happens, so they hear it again only once it is twice as late and a week more.
pub fn says_late(told: Option<u64>, days: u64) -> bool {
    days > 0 && told.is_none_or(|t| days.checked_sub(t).is_some_and(|more| more >= t.max(7)))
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

/// What is known about the tickets of a goal (PLAN-7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub open: u64,
    pub done: u64,
    /// Open tickets that someone works on, or that an agent was just asked to review, without waiting
    /// for a person.
    pub working: u64,
    /// Open tickets that someone holds, who gave no sign of life for hours, or that wait for the review
    /// of an agent that has not come for hours.
    pub silent: u64,
    /// Open tickets on which all work of agents is paused.
    pub paused: u64,
    /// Open tickets that wait for a person's answer or review.
    pub waiting: u64,
    /// Open tickets that nobody could begin, because someone decided what comes before them: other
    /// work, a day, or a goal that goes first.
    pub held_back: u64,
    /// When one was last begun, handed on or finished, or the holder of a silent one was last heard, or
    /// the agent asked.
    pub last_move: Option<u64>,
}
impl Facts {
    /// Those of both together.
    #[must_use]
    pub fn and(self, other: Facts) -> Facts {
        Facts {
            open: self.open.saturating_add(other.open),
            done: self.done.saturating_add(other.done),
            working: self.working.saturating_add(other.working),
            silent: self.silent.saturating_add(other.silent),
            paused: self.paused.saturating_add(other.paused),
            waiting: self.waiting.saturating_add(other.waiting),
            held_back: self.held_back.saturating_add(other.held_back),
            last_move: self.last_move.max(other.last_move),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Empty,
    NotBegun,
    Moves,
    Waits,
    Paused,
    Stuck,
    Finished,
}
/// Between two tickets, nobody holds one for a while. Only after a day is that being stuck.
pub const QUIET: u64 = 24 * 3_600_000;
/// Someone who holds one says something now and then. If nobody who holds one does for this long,
/// and nothing else happened, the goal is stuck although its tickets are taken.
pub const SILENT: u64 = 2 * 3_600_000;
/// How long nothing has to happen before a goal is stuck.
const fn patience(f: Facts) -> u64 {
    if f.silent > 0 { SILENT } else { QUIET }
}
/// Whether a goal moves, waits for a person, or is stuck.
pub fn stand(f: Facts, now: u64) -> Stand {
    match f {
        Facts { open: 0, done: 0, .. } => Stand::Empty,
        Facts { open: 0, .. } => Stand::Finished,
        Facts { working: 1.., .. } => Stand::Moves,
        Facts { waiting: 1.., .. } => Stand::Waits,
        Facts { paused: 1.., .. } => Stand::Paused,
        Facts { last_move: None, .. } => Stand::NotBegun,
        Facts { last_move: Some(at), .. } if now.saturating_sub(at) < patience(f) => Stand::Moves,
        _ => Stand::Stuck,
    }
}
/// Whether a goal on which nothing happens only has to wait for its turn. Then there is nothing to
/// repair here, and nobody is told that it is stuck.
pub fn comes_later(f: Facts, s: Stand) -> bool {
    matches!(s, Stand::Stuck | Stand::NotBegun) && f.silent == 0 && f.held_back >= f.open
}

/// What people typed about a goal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Typed {
    pub over: bool,
    /// It ended without being reached, so work that lacks evidence says nothing against that.
    pub given_up: bool,
    /// Planned or paused.
    pub resting: bool,
    pub going: bool,
    pub well: bool,
    pub badly: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubt {
    WorkIsLeft,
    IsWorkedOn,
    IsStuck,
    IsLate,
    IsFinished,
}
/// Where the record says something else. `unsupported` is that a finished ticket lacks evidence.
pub fn doubt(t: Typed, f: Facts, s: Stand, unsupported: bool, late: bool) -> Option<Doubt> {
    if t.over {
        return (f.open > 0 || unsupported && !t.given_up).then_some(Doubt::WorkIsLeft);
    }
    match s {
        Stand::Moves if t.resting && f.working > 0 => Some(Doubt::IsWorkedOn),
        Stand::Stuck if (t.going || t.well) && !comes_later(f, s) => Some(Doubt::IsStuck),
        Stand::Finished if t.badly => Some(Doubt::IsFinished),
        Stand::Finished => None,
        _ => (t.well && late).then_some(Doubt::IsLate),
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

    /// PLAN-9: nobody is told of a goal that can still be in time, everybody hears the first time that it
    /// cannot, and what was told is not told again until it is twice as late and a week more.
    #[kani::proof]
    fn that_a_goal_is_late_is_said_once_and_again_only_when_it_is_much_later() {
        let (told, days): (Option<u64>, u64) = kani::any();
        let says = says_late(told, days);
        assert!(!says || days > 0);
        match told {
            None => assert!(says == (days > 0)),
            Some(t) => assert!(!says || (days >= t && days - t >= 7 && days / 2 >= t)),
        }
        // Whatever was just told is not told again.
        assert!(!says || !says_late(Some(days), days));
    }

    fn facts() -> Facts {
        let (open, done, working, waiting, silent, paused, last_move) = kani::any();
        kani::assume(working <= open && waiting <= open - working);
        kani::assume(silent <= open - working - waiting && paused <= open - working - waiting - silent);
        let held_back = kani::any();
        kani::assume(held_back <= open);
        Facts { open, done, working, waiting, silent, paused, held_back, last_move }
    }
    /// PLAN-7: a goal only comes later when nobody works on it, nobody was asked for anything, nobody
    /// who holds its tickets is silent, and not one ticket that is left could be begun.
    #[kani::proof]
    fn a_goal_comes_later_only_when_nothing_of_it_could_be_begun() {
        let (f, now) = (facts(), kani::any());
        if comes_later(f, stand(f, now)) {
            assert!(f.open > 0 && f.held_back == f.open);
            assert!(f.working == 0 && f.waiting == 0 && f.paused == 0 && f.silent == 0);
        }
    }
    /// PLAN-7: a goal is stuck only when work is left, nobody works on it, nobody was asked for
    /// anything, no work is paused, and nothing moved for a day, or for two hours where those who hold
    /// its tickets are silent. It waits for a person only when one was asked.
    #[kani::proof]
    fn a_goal_is_stuck_only_when_nothing_and_nobody_moves_it() {
        let (f, now) = (facts(), kani::any());
        let s = stand(f, now);
        let idle = f.open > 0 && f.working == 0;
        let quiet = f.last_move.is_some_and(|at| at <= now && now - at >= if f.silent > 0 { SILENT } else { QUIET });
        assert!((s == Stand::Stuck) == (idle && f.waiting == 0 && f.paused == 0 && quiet));
        assert!((s == Stand::Waits) == (idle && f.waiting > 0));
        assert!((s == Stand::Paused) == (idle && f.waiting == 0 && f.paused > 0));
        assert!((s == Stand::Finished) == (f.open == 0 && f.done > 0));
        assert!(f.working == 0 || s == Stand::Moves);
    }
    /// PLAN-7: whatever was typed, a goal that is marked as over is doubted while work is left, and
    /// nothing is doubted that the record does not speak against.
    #[kani::proof]
    fn what_was_typed_is_doubted_only_where_the_record_says_otherwise() {
        let (f, now, unsupported, late) = (facts(), kani::any(), kani::any(), kani::any());
        let (over, given_up, resting, going, well, badly) = kani::any();
        let t = Typed { over, given_up, resting, going, well, badly };
        let s = stand(f, now);
        let d = doubt(t, f, s, unsupported, late);
        assert!(!over || f.open == 0 || d == Some(Doubt::WorkIsLeft));
        assert!(match d {
            Some(Doubt::WorkIsLeft) => over && (f.open > 0 || unsupported),
            Some(Doubt::IsWorkedOn) => resting && f.working > 0,
            Some(Doubt::IsStuck) => (going || well) && s == Stand::Stuck && !comes_later(f, s),
            Some(Doubt::IsLate) => well && late && s != Stand::Finished,
            Some(Doubt::IsFinished) => badly && f.open == 0,
            None => true,
        });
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
        /// More hands only move the early end, and never by more than there are more of them.
        #[test]
        fn more_hands_only_bring_the_early_end_forward(
            early in 0u64..500, more in 0u64..500, now in 0u64..40, then in 0u64..40, chain in 0u64..20, alone in 0u64..300
        ) {
            let r = Range { early, late: early + more };
            let s = with_hands(r, now, then, chain, alone);
            prop_assert!(s.early <= r.early && s.late == r.late);
            prop_assert!(s.early * now.max(then) >= r.early * then);
            prop_assert!(now > then || s == r);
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

    /// Nothing happens on a goal for two years, and it gets a day later each day.
    #[test]
    fn a_goal_that_gets_later_each_day_is_told_eight_times_in_two_years() {
        let mut told = None;
        let mut on = Vec::new();
        for days in 0..730 {
            if says_late(told, days) {
                told = Some(days);
                on.push(days);
            }
        }
        assert_eq!(on, [1, 8, 16, 32, 64, 128, 256, 512]);
    }
}
