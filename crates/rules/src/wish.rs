//! Whose wish a piece of work serves (G17, NAV-15).

/// What a new run comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Origin {
    /// A person asked for it.
    pub person: bool,
    /// Another run started it or asked for it, and that run is on record.
    pub run: bool,
    /// People made its workflow, and someone answers for that. A workflow that Plumbline keeps for
    /// what an agent is given directly does not count, because nobody chose what it does.
    pub workflow: bool,
    /// An agent that works from outside asked for it by itself, and someone answers for that agent. What
    /// came before is not known here, and the run is marked for that.
    pub outside: bool,
}
/// Whether a run may begin. Without any of these nobody could say later whose wish it was.
pub fn may_begin(o: Origin) -> bool {
    o.person || o.run || o.workflow || o.outside
}

/// How what a piece of work is for stands now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    AsAsked,
    /// Someone changed what was asked for after the work began.
    Changed,
    /// It was closed, so nobody waits for the work any more.
    Over,
}
/// All of these are moments. `over` is when what it is for ended, `changed` when what it asks for
/// was last changed by someone else, and `wanted` when a person last said that the work should go on.
/// `reacts` says that ending may be what the work was started by, so only what came later counts.
pub fn stands(began: u64, reacts: bool, over: Option<u64>, changed: Option<u64>, wanted: Option<u64>) -> Stands {
    let later = |at: u64, than: Option<u64>| than.is_none_or(|t| at > t);
    if over.is_some_and(|at| later(at, wanted) && (!reacts || at > began)) {
        return Stands::Over;
    }
    if changed.is_some_and(|at| at > began && later(at, wanted)) {
        return Stands::Changed;
    }
    Stands::AsAsked
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// G17. Up to 6 runs, each started by an earlier one or by nothing: if every one of them was
    /// allowed to begin, going back from any of them ends at something other than a run.
    #[kani::proof]
    #[kani::unwind(8)]
    fn every_run_leads_back_to_someone() {
        let runs: [(Origin, usize); 6] = kani::any();
        for (i, (o, by)) in runs.iter().enumerate() {
            // A run can only be started by one that was there before it.
            kani::assume(may_begin(*o) && o.run == (*by < i));
        }
        let mut at: usize = kani::any_where(|i| *i < 6);
        while runs[at].0.run {
            at = runs[at].1;
        }
        let end = runs[at].0;
        assert!(end.person || end.workflow || end.outside);
    }

    /// NAV-15. All inputs: saying that work should go on settles all that came before, and nothing
    /// that comes after. What ended or changed before the work began never counts for work that such
    /// an end can start.
    #[kani::proof]
    fn a_person_settles_what_was_and_not_what_comes() {
        let (began, reacts, over, changed) = (kani::any(), kani::any(), kani::any(), kani::any());
        let wanted: u64 = kani::any();
        let is = stands(began, reacts, over, changed, Some(wanted));
        if over.is_none_or(|at| at <= wanted) && changed.is_none_or(|at| at <= wanted) {
            assert!(is == Stands::AsAsked);
        }
        if over.is_some_and(|at| at > wanted && at > began) {
            assert!(is == Stands::Over);
        }
        if over.is_none_or(|at| at <= began) && changed.is_none_or(|at| at <= began) {
            assert!(stands(began, true, over, changed, None) == Stands::AsAsked);
        }
        assert!(stands(began, reacts, None, None, None) == Stands::AsAsked);
    }
}
