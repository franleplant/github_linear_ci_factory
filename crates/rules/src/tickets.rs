//! The life of a ticket (LIFE-3, PLAN-10, TKT-3, TKT-24, G4).

/// The fixed categories. A team's own statuses each belong to one of them (PLAN-1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Triage,
    Backlog,
    NotStarted,
    InProgress,
    InReview,
    Done,
    Cancelled,
    Duplicate,
}
use Category::*;

impl Category {
    pub const ALL: [Category; 8] = [Triage, Backlog, NotStarted, InProgress, InReview, Done, Cancelled, Duplicate];

    pub fn is_closed(self) -> bool {
        matches!(self, Done | Cancelled | Duplicate)
    }
    /// A ticket has a holder exactly while it is in one of these.
    pub fn is_held(self) -> bool {
        matches!(self, InProgress | InReview)
    }
}

/// What moves a ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Accepted from triage, planned, or taken out of the plan again.
    Planned,
    Claimed,
    /// The hold ran out or was given back.
    HoldEnded,
    TakenOver,
    /// A pull request that closes it is open for review, or was handed back for it.
    ReviewStarted,
    /// Nothing is open for review and the holder has something left to supply.
    ReviewEnded,
    /// PLAN-10 is met.
    Completed,
    /// The holder says it is done, without a pull request.
    Finished,
    Cancelled,
    MarkedDuplicate,
    /// By hand, or because its change was reverted.
    Reopened,
    /// Someone with manage access set the status. Any move is theirs to make.
    ByHand,
}

/// LIFE-3 as a table. What is not listed is refused.
pub fn may_move(from: Category, to: Category, cause: Cause) -> bool {
    match cause {
        Cause::Planned => {
            matches!((from, to), (Triage, Backlog | NotStarted) | (Backlog, NotStarted) | (NotStarted, Backlog))
        }
        Cause::Claimed => matches!((from, to), (NotStarted, InProgress)),
        Cause::HoldEnded => from.is_held() && matches!(to, NotStarted),
        Cause::TakenOver => from.is_held() && matches!(to, InProgress),
        Cause::ReviewStarted => !from.is_closed() && matches!(to, InReview),
        Cause::ReviewEnded => matches!((from, to), (InReview, InProgress)),
        Cause::Completed => !from.is_closed() && matches!(to, Done),
        Cause::Finished => matches!((from, to), (InProgress, Done)),
        Cause::Cancelled => !from.is_closed() && matches!(to, Category::Cancelled),
        Cause::MarkedDuplicate => !from.is_closed() && matches!(to, Duplicate),
        Cause::Reopened => from.is_closed() && matches!(to, NotStarted),
        Cause::ByHand => true,
    }
}

/// What decides whether a ticket can be started now (G4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub category: Category,
    /// Someone has a hold on it that has not run out.
    pub held: bool,
    /// The latest time that it or a parent is put off until. 0 if neither is.
    pub put_off: u64,
    /// It waits on something unfinished: a ticket, a pull request, a run, or a decision.
    pub waiting: bool,
}
pub fn is_ready(s: Standing, now: u64) -> bool {
    matches!(s.category, NotStarted) && !s.held && s.put_off <= now && !s.waiting
}

/// Where a ready ticket stands in line, lowest first (TKT-9, FAC-34). What is urgent comes before
/// everything, then what belongs to a goal that someone put first, then the rest. Within each, its
/// own priority counts.
pub fn turn(priority: u8, put_first: bool) -> (u8, u8) {
    let group = match (priority, put_first) {
        (0, _) => 0,
        (_, true) => 1,
        _ => 2,
    };
    (group, priority)
}

/// Whether an acceptance criterion has what its ticket asks for (TKT-3).
pub fn criterion_met(needs_support: bool, needs_acceptance: bool, supported: bool, accepted: bool) -> bool {
    (!needs_support && !needs_acceptance) || (supported && (!needs_acceptance || accepted))
}

/// The pull requests that close a ticket, taken together. Those closed without merging are left
/// out, and so are an outsider's that nobody accepted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub merged: bool,
    /// At least one is open or queued.
    pub in_review: bool,
    /// At least one is a draft.
    pub draft: bool,
    /// One of those open waits on its author, because of requested changes, a failed check, a
    /// conflict, missing evidence, or removal from the queue.
    pub needs_work: bool,
}

/// What an event does to a ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Stay,
    Complete,
    /// In review, with the hold's clock running only if the holder has something to do.
    Review {
        clock_runs: bool,
    },
    /// Back to the holder, clock running.
    Work,
}

/// Status follows events (PLAN-10, TKT-24). `criteria` says that TKT-3 is met, `free` that nothing
/// the ticket waits on is unfinished, and `handed_back` that the holder has just supplied what a
/// pull request needed.
pub fn after_event(category: Category, c: Changes, criteria: bool, free: bool, handed_back: bool) -> Next {
    if category.is_closed() {
        return Next::Stay;
    }
    let all_merged = c.merged && !c.in_review && !c.draft;
    if all_merged && criteria && free {
        return Next::Complete;
    }
    if !category.is_held() {
        return Next::Stay;
    }
    if all_merged && criteria {
        // Only others are left to wait for, and it completes by itself.
        return Next::Review { clock_runs: false };
    }
    match category {
        InReview if c.in_review => Next::Review { clock_runs: c.needs_work },
        InReview => Next::Work,
        InProgress if c.in_review && handed_back && !c.needs_work => Next::Review { clock_runs: false },
        _ => Next::Stay,
    }
}

/// What becomes of an edit to one field that was made offline (TKT-21).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combine {
    Take,
    /// The field already says this.
    Nothing,
    /// Someone else changed it meanwhile. Both are kept, for someone to settle.
    Conflict,
}
/// `position` is where the log was when the copy was made, and `changed_at` where the field last
/// changed.
pub fn combine(position: u64, changed_at: u64, is_same: bool) -> Combine {
    if is_same {
        Combine::Nothing
    } else if changed_at > position {
        Combine::Conflict
    } else {
        Combine::Take
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The moves in LIFE-3, written out from its table and not from the code above.
    #[test]
    fn the_moves_are_those_in_the_lifecycle_table() {
        let causes = [
            Cause::Planned,
            Cause::Claimed,
            Cause::HoldEnded,
            Cause::TakenOver,
            Cause::ReviewStarted,
            Cause::ReviewEnded,
            Cause::Completed,
            Cause::Finished,
            Cause::Cancelled,
            Cause::MarkedDuplicate,
            Cause::Reopened,
        ];
        let table: [(Category, &[Category]); 8] = [
            (Triage, &[Backlog, NotStarted, InReview, Done, Category::Cancelled, Duplicate]),
            (Backlog, &[NotStarted, InReview, Done, Category::Cancelled, Duplicate]),
            (NotStarted, &[Backlog, InProgress, InReview, Done, Category::Cancelled, Duplicate]),
            (InProgress, &[NotStarted, InProgress, InReview, Done, Category::Cancelled, Duplicate]),
            (InReview, &[NotStarted, InProgress, InReview, Done, Category::Cancelled, Duplicate]),
            (Done, &[NotStarted]),
            (Category::Cancelled, &[NotStarted]),
            (Duplicate, &[NotStarted]),
        ];
        for (from, to) in table {
            for t in Category::ALL {
                let moves = causes.iter().any(|c| may_move(from, t, *c));
                assert_eq!(moves, to.contains(&t), "{from:?} to {t:?}");
            }
        }
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn category() -> Category {
        let i: usize = kani::any();
        kani::assume(i < 8);
        Category::ALL[i]
    }
    fn changes() -> Changes {
        Changes { merged: kani::any(), in_review: kani::any(), draft: kani::any(), needs_work: kani::any() }
    }

    /// TKT-21: an edit made offline never replaces something its author had not seen.
    #[kani::proof]
    fn an_offline_edit_never_replaces_what_its_author_had_not_seen() {
        let (position, changed_at, is_same) = (kani::any::<u64>(), kani::any::<u64>(), kani::any());
        let c = combine(position, changed_at, is_same);
        assert!(c != Combine::Take || changed_at <= position);
        assert!((c == Combine::Conflict) == (!is_same && changed_at > position));
    }

    /// G4. All cases: a ticket is ready exactly when the four conditions hold, and time alone can
    /// make it ready and never the reverse.
    #[kani::proof]
    fn ready_means_every_condition_holds() {
        let s = Standing { category: category(), held: kani::any(), put_off: kani::any(), waiting: kani::any() };
        let (now, later): (u64, u64) = (kani::any(), kani::any());
        let ready = is_ready(s, now);
        assert!(ready == (s.category == NotStarted && !s.held && !s.waiting && s.put_off <= now));
        if ready && later >= now {
            assert!(is_ready(s, later));
        }
    }

    /// TKT-9, FAC-34. All cases: putting a goal first never moves its tickets back, never takes them
    /// past something urgent, and keeps the order they have among themselves.
    #[kani::proof]
    fn putting_a_goal_first_keeps_its_own_order_and_lets_urgent_work_pass() {
        let (a, b): (u8, u8) = (kani::any(), kani::any());
        assert!(turn(a, true) <= turn(a, false));
        assert!((turn(a, true) < turn(b, true)) == (a < b));
        assert!((turn(a, false) < turn(b, false)) == (a < b));
        assert!((turn(a, true) < turn(b, false)) == (b > 0));
    }

    /// PLAN-10. All cases: a ticket completes by itself exactly when something merged, nothing that
    /// closes it is left, its criteria are met, and it waits on nothing.
    #[kani::proof]
    fn a_ticket_completes_only_when_everything_is_met() {
        let (from, c, criteria, free) = (category(), changes(), kani::any(), kani::any());
        let next = after_event(from, c, criteria, free, kani::any());
        let met = c.merged && !c.in_review && !c.draft && criteria && free;
        assert!((next == Next::Complete) == (met && !from.is_closed()));
    }

    /// LIFE-3. All cases: an event only makes moves that the table lists.
    #[kani::proof]
    fn events_only_make_listed_moves() {
        let from = category();
        let next = after_event(from, changes(), kani::any(), kani::any(), kani::any());
        assert!(match next {
            Next::Stay => true,
            Next::Complete => may_move(from, Done, Cause::Completed),
            Next::Review { .. } => may_move(from, InReview, Cause::ReviewStarted),
            Next::Work => may_move(from, InProgress, Cause::ReviewEnded),
        });
    }

    /// TKT-24. All cases: while a ticket is in review, its clock is stopped exactly when the holder
    /// has nothing to supply.
    #[kani::proof]
    fn the_clock_runs_only_when_the_holder_has_something_to_do() {
        let (c, criteria, free) = (changes(), kani::any(), kani::any());
        let holder_has_work = if c.in_review { c.needs_work } else { c.draft || !c.merged || !criteria };
        match after_event(InReview, c, criteria, free, kani::any()) {
            Next::Review { clock_runs } => assert!(clock_runs == holder_has_work),
            Next::Work => assert!(holder_has_work),
            Next::Complete => assert!(!holder_has_work),
            Next::Stay => assert!(false),
        }
    }
}
