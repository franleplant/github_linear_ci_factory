//! What the merge queue does next (G1, MQ-2 to MQ-6, LIFE-2).
//!
//! The queue is a row of groups, and behind them entries that wait for a place. Each group is
//! tested on top of the branch and of every group ahead of it, so a verdict is about the exact
//! contents the branch would have once that group lands. This only says what to do next. Whether
//! the branch may then move is decided once more by [`crate::branch::missing`].

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Waiting,
    Testing,
    Passed,
    Merged,
    Removed,
}
/// What would move an entry. Each is one or two rows of the table in LIFE-2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// There is a place for it, and its test begins.
    Started,
    /// Something ahead changed, its group is split, or a check is needed that has not run.
    SentBack,
    Passed,
    Merged,
    Removed,
}
/// The state it moves to. Nothing, if nothing leads there.
pub fn moved(from: State, cause: Cause) -> Option<State> {
    use State::*;
    match (from, cause) {
        (Waiting, Cause::Started) => Some(Testing),
        (Testing | Passed, Cause::SentBack) => Some(Waiting),
        (Testing, Cause::Passed) => Some(Passed),
        (Passed, Cause::Merged) => Some(Merged),
        (Waiting | Testing | Passed, Cause::Removed) => Some(Removed),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Its test has not begun.
    Untested,
    Testing,
    Passed,
    /// It failed for good, or cannot be put on top of what is ahead at all.
    Failed,
}

/// What the tries of one check on one version come to, first one first (MQ-5). Only as many count
/// as the limit allows, so that nobody can go on until it passes.
pub fn judged(tries: &[bool], retries: usize) -> Verdict {
    let counted = &tries[..tries.len().min(retries.saturating_add(1))];
    if counted.iter().any(|passed| *passed) {
        Verdict::Passed
    } else if counted.len() > retries {
        Verdict::Failed
    } else {
        Verdict::Testing
    }
}
/// Whether a pause or a freeze still holds. One without an end holds until someone lifts it.
pub fn holds(until: Option<u64>, now: u64) -> bool {
    until.is_none_or(|end| now < end)
}
/// Whether someone may set a pause or a freeze that ends then. No end is further away than
/// `longest`. What an agent sets has to end by itself, and not before `agents_from`, which
/// [`agents_again`] gave after the one before it (MQ-10, FAC-28).
pub fn may_halt(by_agent: bool, until: Option<u64>, now: u64, longest: u64, agents_from: Option<u64>) -> bool {
    let their_turn = !by_agent || agents_from.is_none_or(|from| from <= now);
    their_turn
        && match until {
            Some(end) => now < end && end - now <= longest,
            None => !by_agent,
        }
}
/// From when an agent can stop a queue again after an agent's pause or freeze that ends at `end`,
/// unless a person lets one do so earlier (FAC-28).
pub fn agents_again(end: u64, apart: u64) -> u64 {
    end.saturating_add(apart)
}

/// What a run did with a test that failed before for a pull request in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Repeat {
    Passed,
    FailedAgain,
    /// Whoever was to try it ended without doing so.
    LeftOut,
    /// Whoever is to try it has not ended.
    Awaited,
}
/// What a check that passed is worth, given what became in its run of all that failed before (MQ-5).
/// A test that is left out decides, because trying the same contents again leaves it out again.
/// Then one that failed again, which is known before the others end.
pub fn worth(all: &[Repeat]) -> Repeat {
    for r in [Repeat::LeftOut, Repeat::FailedAgain, Repeat::Awaited] {
        if all.contains(&r) {
            return r;
        }
    }
    Repeat::Passed
}

/// Versions stand on each other, and it is known of some whether they had a test. Which of them may
/// have brought it: those after the last that did not have it, up to the first that did. Nothing if
/// it may always have been there. The first version is what all of them stand on.
pub fn brought(had: &[Option<bool>]) -> Option<core::ops::RangeInclusive<usize>> {
    let there = had.iter().position(|h| *h == Some(true))?;
    let not = had[..there].iter().rposition(|h| *h == Some(false))?;
    Some(not + 1..=there)
}

/// Several checks together.
pub fn both(a: Verdict, b: Verdict) -> Verdict {
    match (a, b) {
        (Verdict::Failed, _) | (_, Verdict::Failed) => Verdict::Failed,
        (Verdict::Passed, Verdict::Passed) => Verdict::Passed,
        (Verdict::Untested, Verdict::Untested) => Verdict::Untested,
        _ => Verdict::Testing,
    }
}

/// Entries that are tested and land together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    pub size: usize,
    pub verdict: Verdict,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    /// Nobody paused the queue.
    pub open: bool,
    /// Merging is not frozen either.
    pub merging: bool,
    /// How many groups may be tested at the same time.
    pub at_once: usize,
}

/// The one thing to do next. Groups are named by their place, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// The first group lands.
    Land,
    /// This group is a single entry, and it is responsible for the failure.
    Remove(usize),
    /// Someone in this group is responsible. The first `keep` entries become a group of their own.
    /// The rest stay a group with the same contents, and so with the same verdict.
    Split {
        group: usize,
        keep: usize,
    },
    Test(usize),
    Nothing,
}

pub fn next(groups: &[Group], now: Now) -> Next {
    if let Some(g) = groups.first()
        && g.verdict == Verdict::Passed
        && now.open
        && now.merging
    {
        return Next::Land;
    }
    // A failure says something about a group only when everything ahead of it is good without it.
    if let Some(i) = groups.iter().position(|g| g.verdict != Verdict::Passed)
        && groups[i].verdict == Verdict::Failed
    {
        let size = groups[i].size;
        return if size < 2 { Next::Remove(i) } else { Next::Split { group: i, keep: size / 2 } };
    }
    if now.open && under_test(groups) < now.at_once {
        // What stands behind a failure will have to be tested again without it.
        for (i, g) in groups.iter().enumerate() {
            match g.verdict {
                Verdict::Failed => break,
                Verdict::Untested => return Next::Test(i),
                _ => {}
            }
        }
    }
    Next::Nothing
}
fn under_test(groups: &[Group]) -> usize {
    groups.iter().filter(|g| g.verdict == Verdict::Testing).count()
}

/// How large groups are (MQ-3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sizes {
    pub least: usize,
    pub most: usize,
}
/// How many of the entries that wait for a place become the next group. `long_enough`: the first
/// of them has waited as long as anyone has to for company.
pub fn gather(groups: &[Group], waiting: usize, long_enough: bool, sizes: Sizes, now: Now) -> usize {
    let hopeless = groups.iter().any(|g| g.verdict == Verdict::Failed);
    let begun = groups.iter().any(|g| g.verdict == Verdict::Untested);
    if !now.open || hopeless || begun || under_test(groups) >= now.at_once {
        return 0;
    }
    if waiting >= sizes.least || long_enough { waiting.min(sizes.most.max(1)) } else { 0 }
}

/// An entry, as far as its place in line goes (MQ-6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// Higher goes first.
    pub priority: u8,
    /// Ahead of everyone, and past every limit (MQ-10).
    pub urgent: bool,
    /// How many times something that came later went ahead of it.
    pub overtaken: u32,
}
/// Whether `new`, which came later, goes ahead of `old`.
pub fn goes_ahead(new: Place, old: Place, limit: u32) -> bool {
    !old.urgent && (new.urgent || (new.priority > old.priority && old.overtaken < limit))
}
/// Where in `line` something goes that stood behind all of it: it passes one after the other until
/// it meets one that it may not pass.
pub fn place(line: &[Place], new: Place, limit: u32) -> usize {
    let mut at = line.len();
    while at > 0 && goes_ahead(new, line[at - 1], limit) {
        at -= 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Now = Now { open: true, merging: true, at_once: 2 };

    /// MQ-3, MQ-4: whoever is bad alone, or together with one ahead of them, is the one removed,
    /// and everyone else lands, whatever the sizes of the groups.
    #[test]
    fn only_those_responsible_are_removed_and_the_rest_land() {
        // An entry is bad if the bit for itself, or for a partner that is on the branch, says so.
        for n in 1..=7_usize {
            for bad in 0..1_u32 << n {
                for most in 1..=4 {
                    for clash in 0..n {
                        run(n, bad, most, clash);
                    }
                }
            }
        }
    }
    fn run(n: usize, bad: u32, most: usize, clash: usize) {
        let fails = |on: &[usize]| {
            on.iter().any(|e| bad >> e & 1 == 1) || (clash > 0 && on.contains(&0) && on.contains(&clash))
        };
        let (mut waiting, mut groups): (Vec<usize>, Vec<(Vec<usize>, Verdict)>) = ((0..n).collect(), vec![]);
        let (mut branch, mut removed) = (Vec::new(), Vec::<usize>::new());
        let sizes = Sizes { least: 1, most };
        for _ in 0..200 {
            let row: Vec<Group> = groups.iter().map(|g| Group { size: g.0.len(), verdict: g.1 }).collect();
            match next(&row, NOW) {
                Next::Land => branch.extend(groups.remove(0).0),
                Next::Test(i) => groups[i].1 = Verdict::Testing,
                Next::Split { group, keep } => {
                    let rest = groups[group].0.split_off(keep);
                    groups[group].1 = Verdict::Untested;
                    groups.insert(group + 1, (rest, Verdict::Failed));
                }
                Next::Remove(i) => {
                    removed.extend(&groups[i].0);
                    let behind: Vec<usize> = groups.drain(i..).skip(1).flat_map(|g| g.0).collect();
                    waiting.splice(0..0, behind);
                }
                Next::Nothing => {
                    let size = gather(&row, waiting.len(), false, sizes, NOW);
                    if size > 0 {
                        groups.push((waiting.drain(..size).collect(), Verdict::Untested));
                    } else if let Some(i) = groups.iter().rposition(|g| g.1 == Verdict::Testing) {
                        // The last one started is the first to finish, which is the hardest order.
                        let on: Vec<usize> =
                            branch.iter().chain(groups[..=i].iter().flat_map(|g| &g.0)).copied().collect();
                        groups[i].1 = if fails(&on) { Verdict::Failed } else { Verdict::Passed };
                    } else {
                        break;
                    }
                }
            }
            assert!(!fails(&branch), "{n} {bad:b} {most} {clash}: {branch:?}");
        }
        let mut good = Vec::new();
        for e in 0..n {
            good.push(e);
            if fails(&good) {
                good.pop();
            }
        }
        assert_eq!(branch, good, "{n} {bad:b} {most} {clash}: removed {removed:?}");
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    const MANY: usize = 4;
    fn verdict() -> Verdict {
        match kani::any::<u8>() % 4 {
            0 => Verdict::Untested,
            1 => Verdict::Testing,
            2 => Verdict::Passed,
            _ => Verdict::Failed,
        }
    }
    fn group() -> Group {
        let size = kani::any();
        kani::assume(size > 0);
        Group { size, verdict: verdict() }
    }
    fn row() -> ([Group; MANY], usize) {
        let n = kani::any();
        kani::assume(n <= MANY);
        ([group(), group(), group(), group()], n)
    }
    fn now() -> Now {
        Now { open: kani::any(), merging: kani::any(), at_once: kani::any() }
    }

    /// G1, MQ-4, MQ-10. Up to four groups of any size: only the first group lands, only after it
    /// passed, and never while the queue is paused or frozen. Whoever is removed or split failed,
    /// with everything ahead of it passed.
    #[kani::proof]
    #[kani::unwind(6)]
    fn only_what_passed_lands_and_only_the_responsible_leave() {
        let ((all, n), now) = (row(), now());
        let groups = &all[..n];
        match next(groups, now) {
            Next::Land => assert!(groups[0].verdict == Verdict::Passed && now.open && now.merging),
            Next::Remove(i) | Next::Split { group: i, .. } => {
                assert!(groups[i].verdict == Verdict::Failed);
                assert!(groups[..i].iter().all(|g| g.verdict == Verdict::Passed));
            }
            Next::Test(i) => {
                assert!(now.open && groups[i].verdict == Verdict::Untested);
                assert!(under_test(groups) < now.at_once);
            }
            Next::Nothing => {}
        }
        match next(groups, now) {
            Next::Remove(i) => assert!(groups[i].size == 1),
            Next::Split { group, keep } => assert!(keep > 0 && keep < groups[group].size),
            _ => {}
        }
    }

    /// MQ-6. Up to four groups: with no test running, an open queue that has groups always has
    /// something to do, and an empty one takes in whoever has waited long enough.
    #[kani::proof]
    #[kani::unwind(6)]
    fn an_open_queue_never_stands_still() {
        let ((all, n), now) = (row(), now());
        let groups = &all[..n];
        kani::assume(now.open && now.merging && now.at_once > 0);
        if under_test(groups) == 0 && n > 0 {
            assert!(next(groups, now) != Next::Nothing);
        }
        let (waiting, sizes) = (kani::any(), Sizes { least: kani::any(), most: kani::any() });
        let size = gather(&[], waiting, true, sizes, now);
        assert!(size <= waiting && (size > 0) == (waiting > 0));
    }

    /// MQ-10. All inputs: what an agent sets holds now, and no longer than the longest time.
    #[kani::proof]
    fn what_an_agent_halts_goes_on_by_itself() {
        let (until, now, longest, from): (Option<u64>, u64, u64, Option<u64>) =
            (kani::any(), kani::any(), kani::any(), kani::any());
        if may_halt(true, until, now, longest, from) {
            assert!(holds(until, now));
            let later: u64 = kani::any();
            kani::assume(later >= now && later - now >= longest);
            assert!(!holds(until, later));
        }
        // A person may do whatever an agent may, leave the end open, and need not wait.
        assert!(!may_halt(true, until, now, longest, from) || may_halt(false, until, now, longest, from));
        assert!(may_halt(false, None, now, longest, from));
    }

    /// FAC-28. All inputs: when an agent stopped a queue, no agent stops it again until the time
    /// between them has passed since that ended, however it is asked.
    #[kani::proof]
    fn agents_leave_a_queue_alone_between_their_halts() {
        let (end, now, longest, apart): (u64, u64, u64, u64) = (kani::any(), kani::any(), kani::any(), kani::any());
        // The end of time is never reached.
        kani::assume(now < u64::MAX);
        let next: Option<u64> = kani::any();
        if may_halt(true, next, now, longest, Some(agents_again(end, apart))) {
            assert!(now >= end && now - end >= apart);
        }
    }

    /// MQ-5. Up to four tests: a check counts only when each that failed before has passed, and
    /// what was decided against it does not change when those still awaited end.
    #[kani::proof]
    #[kani::unwind(6)]
    fn a_check_counts_only_when_all_that_failed_passed() {
        let all: [Repeat; 4] = kani::any();
        let n: usize = kani::any();
        kani::assume(n <= 4);
        let now = worth(&all[..n]);
        assert!((now == Repeat::Passed) == all[..n].iter().all(|r| *r == Repeat::Passed));
        assert!((now == Repeat::Awaited) <= all[..n].contains(&Repeat::Awaited));
        let mut later = all;
        for r in &mut later {
            if *r == Repeat::Awaited {
                *r = kani::any();
                kani::assume(*r != Repeat::Awaited);
            }
        }
        let then = worth(&later[..n]);
        assert!(then != Repeat::Awaited);
        if matches!(now, Repeat::LeftOut | Repeat::FailedAgain) {
            assert!(then != Repeat::Passed);
        }
    }

    /// MQ-5. Up to five tries: a pass counts only within the limit, and more tries never change
    /// what was decided.
    #[kani::proof]
    #[kani::unwind(7)]
    fn more_tries_never_change_a_verdict() {
        let tries: [bool; 5] = kani::any();
        let (n, retries): (usize, usize) = (kani::any(), kani::any());
        kani::assume(n < 5);
        let before = judged(&tries[..n], retries);
        if before != Verdict::Testing {
            assert!(judged(&tries[..n + 1], retries) == before);
        }
        let i: usize = kani::any();
        kani::assume(i < n);
        if before == Verdict::Passed {
            assert!((0..n).any(|i| tries[i] && i <= retries));
        }
        if tries[i] && i <= retries {
            assert!(before == Verdict::Passed);
        }
    }

    /// MQ-4, MQ-5. A test is only put down to versions of which one did bring it, whatever is not
    /// known, and one that was there all along is put down to none.
    #[kani::proof]
    #[kani::unwind(7)]
    fn a_test_is_put_down_to_whoever_brought_it() {
        let (truth, known): ([bool; 5], [bool; 5]) = (kani::any(), kani::any());
        let mut had = [None; 5];
        for i in 0..5 {
            had[i] = known[i].then_some(truth[i]);
        }
        let Some(r) = brought(&had) else { return };
        assert!(*r.start() > 0 && r.start() <= r.end());
        let mut one = false;
        for i in 1..5 {
            one |= r.contains(&i) && truth[i] && !truth[i - 1];
        }
        assert!(one);
        assert!(truth != [true; 5]);
    }

    fn a_place() -> Place {
        Place { priority: kani::any(), urgent: kani::any(), overtaken: kani::any() }
    }
    /// MQ-6, MQ-10. A line of four: nothing goes ahead of an entry at its limit, or of one with the
    /// same priority, except an urgent fix, and nothing at all goes ahead of an urgent fix.
    #[kani::proof]
    #[kani::unwind(6)]
    fn nobody_is_overtaken_past_the_limit() {
        let line = [a_place(), a_place(), a_place(), a_place()];
        let (new, limit) = (a_place(), kani::any());
        let at = place(&line, new, limit);
        let i: usize = kani::any();
        kani::assume(at <= i && i < 4);
        assert!(!line[i].urgent);
        assert!(new.urgent || (line[i].overtaken < limit && line[i].priority < new.priority));
    }

    /// LIFE-2. All cases: only what passed merges, and merged and removed are final.
    #[kani::proof]
    fn merged_and_removed_are_final() {
        let from = match kani::any::<u8>() % 5 {
            0 => State::Waiting,
            1 => State::Testing,
            2 => State::Passed,
            3 => State::Merged,
            _ => State::Removed,
        };
        let cause = match kani::any::<u8>() % 5 {
            0 => Cause::Started,
            1 => Cause::SentBack,
            2 => Cause::Passed,
            3 => Cause::Merged,
            _ => Cause::Removed,
        };
        let to = moved(from, cause);
        if matches!(from, State::Merged | State::Removed) {
            assert!(to.is_none());
        }
        if to == Some(State::Merged) {
            assert!(from == State::Passed);
        }
    }
}
