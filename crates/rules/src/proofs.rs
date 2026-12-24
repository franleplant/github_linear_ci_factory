//! What a proof of who is running says (CI-21). Another service lets a step in because of it, so it
//! never says more than is certain.

/// How long a proof can be used, in seconds. Clocks can differ by [`BEFORE`].
pub const LASTS: u64 = 600;
/// How long before now it says that it became valid.
pub const BEFORE: u64 = 60;

/// How the first of the runs that led to this one began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Began {
    /// Commits came to a branch. `own` says whether it is one of the workflow's own repository.
    Pushed {
        own: bool,
    },
    PullRequest,
    MergeQueue,
    Schedule,
    ByHand,
    Request,
    /// Anything else that happened.
    Event,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Facts {
    pub began: Began,
    /// It only tries the workflow out, with an event that may be made up.
    pub test: bool,
    /// It carries out a part of a deployment that its target's policy allowed.
    pub deploys: bool,
    /// It has executed or read what nobody accepted (ACC-14).
    pub untrusted: bool,
}

/// What the subject of a proof names, besides the workflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Names {
    Target,
    Branch,
    PullRequest,
    MergeQueue,
    Schedule,
    ByHand,
    Request,
    Event,
    Test,
}

/// `None` if there is no proof at all for this run.
pub fn names(f: Facts) -> Option<Names> {
    if !crate::trust::may_have_secret(true, f.untrusted) {
        return None;
    }
    if f.test {
        return Some(Names::Test);
    }
    if f.deploys {
        return Some(Names::Target);
    }
    Some(match f.began {
        Began::Pushed { own: true } => Names::Branch,
        Began::PullRequest => Names::PullRequest,
        Began::MergeQueue => Names::MergeQueue,
        Began::Schedule => Names::Schedule,
        Began::ByHand => Names::ByHand,
        Began::Request => Names::Request,
        Began::Pushed { own: false } | Began::Event => Names::Event,
    })
}

/// From when until when a proof made at this second can be used.
pub fn valid(now: u64) -> (u64, u64) {
    (now.saturating_sub(BEFORE), now.saturating_add(LASTS))
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// CI-21, all cases: a branch is named only for commits that came to one of the workflow's own
    /// repository, so never for a pull request or the merge queue. A target is named only for a
    /// deployment that was allowed. Neither is named for a test, and nothing for an untrusted run.
    #[kani::proof]
    fn a_proof_names_only_what_is_certain() {
        let f: Facts = kani::any();
        match names(f) {
            None => assert!(f.untrusted),
            Some(n) => {
                assert!(!f.untrusted);
                assert!(f.test == (n == Names::Test));
                assert!(n != Names::Branch || f.began == Began::Pushed { own: true } && !f.deploys);
                assert!(n != Names::Target || f.deploys);
                if !f.test && !f.deploys {
                    assert!((f.began == Began::PullRequest) == (n == Names::PullRequest));
                    assert!((f.began == Began::MergeQueue) == (n == Names::MergeQueue));
                }
            }
        }
    }

    /// CI-21, all times: a proof can be used for minutes and no longer.
    #[kani::proof]
    fn a_proof_lasts_for_minutes() {
        let now: u64 = kani::any();
        let (from, until) = valid(now);
        assert!(from <= now && now <= until && until - from <= 11 * 60);
    }
}
