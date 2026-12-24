//! How a pull request moves (LIFE-1), and which approvals of it count (PR-5, PR-6).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Draft,
    Open,
    Queued,
    Merged,
    Closed,
}

/// What would move it. Each is one or two rows of the table in LIFE-1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    MarkedReady,
    MarkedDraft,
    /// Added to the merge queue, by someone or by auto-merge.
    Queued,
    /// Its entry left the queue without merging.
    LeftQueue,
    /// Its entry merged.
    QueueMerged,
    /// Merged where no queue is needed, by someone or by auto-merge.
    MergedDirectly,
    Closed,
    Reopened {
        as_draft: bool,
    },
}

/// Who moves it, and what is true at that moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moving {
    pub author: bool,
    /// They have write access to the repository now.
    pub write: bool,
    /// Plumbline does it, acting on an event.
    pub system: bool,
    /// Nothing in PR-4 is outstanding.
    pub nothing_missing: bool,
    /// The branch changes only through the queue.
    pub needs_queue: bool,
    /// The branch the change comes from exists.
    pub branch_exists: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Nothing leads there from the state it is in.
    NotFromHere,
    NotAllowed,
    /// Something in PR-4 is outstanding.
    NotReady,
    NeedsQueue,
    NoBranch,
}

/// The state it moves to, or why it does not.
pub fn moved(from: State, cause: Cause, m: Moving) -> Result<State, Refused> {
    use State::*;
    let to = match (from, cause) {
        (Draft, Cause::MarkedReady) => Open,
        (Open, Cause::MarkedDraft) => Draft,
        (Open, Cause::Queued) => Queued,
        (Queued, Cause::LeftQueue) => Open,
        (Queued, Cause::QueueMerged) | (Open, Cause::MergedDirectly) => Merged,
        (Draft | Open | Queued, Cause::Closed) => Closed,
        (Closed, Cause::Reopened { as_draft: true }) => Draft,
        (Closed, Cause::Reopened { as_draft: false }) => Open,
        _ => return Err(Refused::NotFromHere),
    };
    let allowed = match cause {
        Cause::MarkedReady | Cause::MarkedDraft | Cause::Closed | Cause::Reopened { .. } => m.author || m.write,
        Cause::Queued | Cause::MergedDirectly => m.write || m.system,
        Cause::LeftQueue | Cause::QueueMerged => m.system,
    };
    if !allowed {
        return Err(Refused::NotAllowed);
    }
    match cause {
        Cause::MergedDirectly if m.needs_queue => Err(Refused::NeedsQueue),
        Cause::Queued | Cause::MergedDirectly if !m.nothing_missing => Err(Refused::NotReady),
        Cause::Reopened { .. } if !m.branch_exists => Err(Refused::NoBranch),
        _ => Ok(to),
    }
}

/// What a branch's rule says about approvals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// Approvals by agents count, for the paths this change touches.
    pub agents: bool,
    /// Agents with the same sponsor are independent of each other, and of a team that sponsors them.
    pub same_sponsor: bool,
    /// Approvals by those who asked for the work, or sponsor it, do not count.
    pub not_by_askers: bool,
    /// An approval goes on counting after new commits.
    pub keep: bool,
}

/// What is true about an approval now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Approval {
    /// The reviewer has write access now.
    pub write: bool,
    /// Given by an agent, or by a program acting for a person.
    pub agent: bool,
    /// The reviewer contributed commits.
    pub contributed: bool,
    /// The reviewer is an agent that took part in producing the change, or was started by a run
    /// that did.
    pub took_part: bool,
    /// The reviewer is an agent that added or changed one that contributed, was added or changed by
    /// it, or has an agent behind it that is also behind one that contributed.
    pub related: bool,
    /// The reviewer is an agent, and the person who sponsors it contributed.
    pub sponsor_contributed: bool,
    /// The reviewer is an agent whose sponsor also stands behind the change: a team with someone in it
    /// who contributed, or the sponsor of an agent that did.
    pub same_sponsor: bool,
    /// The reviewer asked for the work, or sponsors an agent that did it.
    pub asked: bool,
    /// It was given for exactly the commits that would be merged.
    pub current: bool,
}

/// Why an approval does not count. Where there are several reasons, the one no rule can lift
/// comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Discounted {
    NoWrite,
    Contributed,
    TookPart,
    Related,
    SponsorContributed,
    Agent,
    SameSponsor,
    Asked,
    Outdated,
}

pub fn counts(p: Policy, a: Approval) -> Result<(), Discounted> {
    if !a.write {
        Err(Discounted::NoWrite)
    } else if a.contributed {
        Err(Discounted::Contributed)
    } else if a.took_part {
        Err(Discounted::TookPart)
    } else if a.related {
        Err(Discounted::Related)
    } else if a.sponsor_contributed {
        Err(Discounted::SponsorContributed)
    } else if a.agent && !p.agents {
        Err(Discounted::Agent)
    } else if a.same_sponsor && !p.same_sponsor {
        Err(Discounted::SameSponsor)
    } else if a.asked && p.not_by_askers {
        Err(Discounted::Asked)
    } else if !a.current && !p.keep {
        Err(Discounted::Outdated)
    } else {
        Ok(())
    }
}

/// What a request for changes waits for (PR-4). It holds up the merge until its reviewer is
/// satisfied or someone sets it aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    No,
    /// For the author to answer it.
    Author,
    /// For the reviewer to look again.
    Reviewer,
}
/// `latest`: the reviewer has not approved since. `answered`: there
/// are new commits, or the author asked for another look.
pub fn holds_up(write: bool, latest: bool, set_aside: bool, answered: bool) -> Holds {
    match (write && latest && !set_aside, answered) {
        (false, _) => Holds::No,
        (true, false) => Holds::Author,
        (true, true) => Holds::Reviewer,
    }
}

/// Who may set a review aside (PR-4, FAC-28): its reviewer, and those who manage the repository. What
/// an agent holds up can be let go by anyone whose own approval of the change would count too.
pub fn may_set_aside(own: bool, manages: bool, held_by_agent: bool, approval: Result<(), Discounted>) -> bool {
    own || manages || (held_by_agent && approval.is_ok())
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Nobody who worked on a change gets rid of someone else's review by being allowed to approve,
    /// and a person's review is never set aside that way.
    #[kani::proof]
    fn who_worked_on_it_cannot_set_a_review_aside() {
        let bit = || kani::any::<bool>();
        let p = Policy { agents: bit(), same_sponsor: bit(), not_by_askers: bit(), keep: bit() };
        let a = Approval {
            write: bit(),
            agent: bit(),
            contributed: bit(),
            took_part: bit(),
            related: bit(),
            sponsor_contributed: bit(),
            same_sponsor: bit(),
            asked: bit(),
            current: bit(),
        };
        let held_by_agent = bit();
        if may_set_aside(false, false, held_by_agent, counts(p, a)) {
            assert!(held_by_agent && a.write && !a.contributed && !a.took_part && !a.related);
            assert!(!a.sponsor_contributed);
        }
    }

    fn state() -> State {
        match kani::any::<u8>() % 5 {
            0 => State::Draft,
            1 => State::Open,
            2 => State::Queued,
            3 => State::Merged,
            _ => State::Closed,
        }
    }
    fn cause() -> Cause {
        match kani::any::<u8>() % 8 {
            0 => Cause::MarkedReady,
            1 => Cause::MarkedDraft,
            2 => Cause::Queued,
            3 => Cause::LeftQueue,
            4 => Cause::QueueMerged,
            5 => Cause::MergedDirectly,
            6 => Cause::Closed,
            _ => Cause::Reopened { as_draft: kani::any() },
        }
    }
    fn moving() -> Moving {
        Moving {
            author: kani::any(),
            write: kani::any(),
            system: kani::any(),
            nothing_missing: kani::any(),
            needs_queue: kani::any(),
            branch_exists: kani::any(),
        }
    }

    /// G2, LIFE-1. Any five moves: a pull request merges at most once, and nothing follows.
    #[kani::proof]
    #[kani::unwind(6)]
    fn merged_is_final_and_happens_once() {
        let (mut s, mut merges) = (state(), 0);
        kani::assume(s != State::Merged);
        for _ in 0..5 {
            if let Ok(next) = moved(s, cause(), moving()) {
                assert!(s != State::Merged);
                merges += u32::from(next == State::Merged);
                s = next;
            }
        }
        assert!(merges <= 1);
    }

    /// G2, LIFE-1. All cases: it merges directly only when nothing is missing, by someone who may,
    /// and never past a queue. It enters the queue only when nothing is missing.
    #[kani::proof]
    fn nothing_merges_with_something_missing() {
        let (from, cause, m) = (state(), cause(), moving());
        match moved(from, cause, m) {
            Ok(State::Merged) => {
                assert!((from == State::Queued && m.system) || (m.nothing_missing && !m.needs_queue));
                assert!(m.write || m.system);
            }
            Ok(State::Queued) => assert!(m.nothing_missing && (m.write || m.system) && from == State::Open),
            _ => {}
        }
    }

    fn policy() -> Policy {
        Policy { agents: kani::any(), same_sponsor: kani::any(), not_by_askers: kani::any(), keep: kani::any() }
    }
    fn approval() -> Approval {
        Approval {
            write: kani::any(),
            agent: kani::any(),
            contributed: kani::any(),
            took_part: kani::any(),
            related: kani::any(),
            sponsor_contributed: kani::any(),
            same_sponsor: kani::any(),
            asked: kani::any(),
            current: kani::any(),
        }
    }

    /// PR-6. All cases: whatever the policy, nobody's approval of their own work counts.
    #[kani::proof]
    fn nobody_approves_their_own_work() {
        let (p, a) = (policy(), approval());
        if counts(p, a).is_ok() {
            assert!(!a.contributed && !a.took_part && !a.related && a.write);
            assert!(!a.sponsor_contributed);
            assert!(!a.agent || p.agents);
            assert!(!a.same_sponsor || p.same_sponsor);
            assert!(a.current || p.keep);
        }
    }

    /// PR-5, PR-6. All cases: a stricter policy never counts more.
    #[kani::proof]
    fn a_stricter_policy_never_counts_more() {
        let (p, a) = (policy(), approval());
        let strict = Policy {
            agents: p.agents && kani::any::<bool>(),
            same_sponsor: p.same_sponsor && kani::any::<bool>(),
            not_by_askers: p.not_by_askers || kani::any::<bool>(),
            keep: p.keep && kani::any::<bool>(),
        };
        if counts(strict, a).is_ok() {
            assert!(counts(p, a).is_ok());
        }
    }
}
