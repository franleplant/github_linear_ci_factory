//! How a deployment moves (LIFE-7), and how a target has at most one under way.
//!
//! The table in PRODUCT.md is complete: a move that is not listed is refused.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Deployment {
    /// For the target to be free.
    Waiting,
    Approval,
    InProgress,
    Paused,
    Live,
    RollingBack,
    RolledBack,
    Failed,
    /// A later one is live.
    Replaced,
    Rejected,
    Withdrawn,
}
impl Deployment {
    /// It has the target to itself.
    pub fn holds_target(self) -> bool {
        use Deployment::*;
        matches!(self, Approval | InProgress | Paused | RollingBack)
    }
    /// Its commands may run, so it may be given what belongs to the target (WF-17). While it is
    /// paused, the part that had begun is finished.
    pub fn is_under_way(self) -> bool {
        use Deployment::*;
        matches!(self, InProgress | Paused | RollingBack)
    }
    pub fn is_final(self) -> bool {
        use Deployment::*;
        matches!(self, RolledBack | Failed | Rejected | Withdrawn)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum DeployMove {
    /// It is its turn.
    Begin,
    /// Everyone the policy asks for agreed.
    Approve,
    Refuse,
    /// An urgent one goes first.
    GiveWay,
    Pause,
    Resume,
    /// Every part is out and healthy.
    Finish,
    /// A health check failed, a part could not be rolled out, or someone asked for it.
    RollBack,
    /// Going back ended.
    WentBack {
        ok: bool,
    },
    /// A later one became live.
    Replace,
    /// The one after it was rolled back to it.
    Return,
    /// A newer one took its place, or it was cancelled.
    Withdraw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct DeployFacts {
    /// No other deployment holds the target.
    pub free: bool,
    /// The policy asks for approval, and it is not complete.
    pub needs_approval: bool,
    /// There is an earlier version to go back to.
    pub can_return: bool,
}

pub fn deployment(from: Deployment, by: DeployMove, facts: DeployFacts) -> Option<Deployment> {
    use {DeployMove as M, Deployment::*};
    Some(match (from, by) {
        (Waiting, M::Begin) if !facts.free => return None,
        (Waiting, M::Begin) if facts.needs_approval => Approval,
        (Waiting, M::Begin) => InProgress,
        (Approval, M::Approve) if !facts.needs_approval => InProgress,
        (Approval, M::Refuse) => Rejected,
        (Approval, M::GiveWay) => Waiting,
        (InProgress, M::Pause) => Paused,
        (Paused, M::Resume) => InProgress,
        (InProgress, M::Finish) => Live,
        (InProgress | Paused, M::RollBack) => {
            if facts.can_return {
                RollingBack
            } else {
                Failed
            }
        }
        (Live, M::RollBack) if facts.can_return && facts.free => RollingBack,
        (RollingBack, M::WentBack { ok }) => {
            if ok {
                RolledBack
            } else {
                Failed
            }
        }
        (Live, M::Replace) => Replaced,
        (Replaced, M::Return) => Live,
        (Waiting | Approval, M::Withdraw) => Withdrawn,
        _ => return None,
    })
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// LIFE-7, all cases: only a deployment that is replaced can come back.
    #[kani::proof]
    fn a_deployment_that_ended_stays_ended() {
        let (from, by, facts): (Deployment, DeployMove, DeployFacts) = (kani::any(), kani::any(), kani::any());
        if from.is_final() {
            assert!(deployment(from, by, facts).is_none());
        }
        if from == Deployment::Replaced {
            assert!(matches!(deployment(from, by, facts), None | Some(Deployment::Live)));
        }
    }

    /// CI-12, all cases: nothing goes out before the approvals the policy asks for, also not by
    /// waiting, pausing or giving way first.
    #[kani::proof]
    fn nothing_goes_out_without_the_approval_it_needs() {
        let (from, by, facts): (Deployment, DeployMove, DeployFacts) = (kani::any(), kani::any(), kani::any());
        if let Some(to) = deployment(from, by, facts)
            && to.is_under_way()
            && !from.is_under_way()
            && from != Deployment::Live
        {
            assert!(!facts.needs_approval);
        }
    }

    /// LIFE-7, all cases of one move: whoever takes the target finds it free. So if it had at most
    /// one before, it has at most one after.
    #[kani::proof]
    fn a_target_has_one_deployment_under_way() {
        let (from, by, facts): (Deployment, DeployMove, DeployFacts) = (kani::any(), kani::any(), kani::any());
        if let Some(to) = deployment(from, by, facts)
            && to.holds_target()
            && !from.holds_target()
        {
            assert!(facts.free);
        }
    }

    /// CI-13, all cases: nothing is called live but what went out whole, or was returned to.
    #[kani::proof]
    fn only_a_whole_deployment_is_live() {
        let (from, by, facts): (Deployment, DeployMove, DeployFacts) = (kani::any(), kani::any(), kani::any());
        if deployment(from, by, facts) == Some(Deployment::Live) {
            assert!(
                (from == Deployment::InProgress && by == DeployMove::Finish)
                    || (from == Deployment::Replaced && by == DeployMove::Return)
            );
        }
    }
}
