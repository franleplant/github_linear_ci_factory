//! When a branch may move (G1, CODE-8, CODE-17, MQ-1). Every move of every branch is decided here:
//! a push, an edit on screen, a direct merge, and the merge queue.

/// What the rules for a branch ask for, all of them together. Nothing, if it has none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Demands {
    /// Some check has to pass.
    pub checks: bool,
    /// The queue is the only way in.
    pub queue: bool,
    pub approvals: bool,
    pub evidence: bool,
    /// Not everyone with write access may push.
    pub restricted: bool,
    /// No commit with two parents.
    pub linear: bool,
    pub signed: bool,
    /// Nothing that was on the branch may be taken off it.
    pub keep_history: bool,
    /// The branch may not be deleted.
    pub keep: bool,
}

impl Demands {
    /// Both sets of rules apply, so each demand of either does.
    pub fn and(self, other: Demands) -> Demands {
        Demands {
            checks: self.checks || other.checks,
            queue: self.queue || other.queue,
            approvals: self.approvals || other.approvals,
            evidence: self.evidence || other.evidence,
            restricted: self.restricted || other.restricted,
            linear: self.linear || other.linear,
            signed: self.signed || other.signed,
            keep_history: self.keep_history || other.keep_history,
            keep: self.keep || other.keep,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// By someone directly: with Git, or by editing on screen.
    Push,
    /// By merging one pull request where no queue is needed.
    Merge,
    Queue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Create,
    /// Everything that was on the branch is still on it.
    Forward,
    /// Something that was on the branch no longer is.
    Rewrite,
    Delete,
}

/// Where the result of a check comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A run of ours.
    Run,
    /// Another service sent it in (CI-19).
    Reported {
        /// The rule for the branch names exactly this service for exactly this check.
        named: bool,
    },
    /// A run of ours of the check as the change itself defines it (CODE-17).
    Edited {
        /// A person who manages the repository accepted exactly that change.
        accepted: bool,
    },
}
/// Ends the name under which a changed definition of a check says what it finds. No check can have
/// such a name of its own.
pub const AS_CHANGED: &str = " (as changed)";
/// Whether a result satisfies a check that a rule requires, on the contents it is about.
pub fn result_counts(passed: bool, source: Source) -> bool {
    passed && !matches!(source, Source::Reported { named: false } | Source::Edited { accepted: false })
}

/// A move someone asks for, and what is true about it at that moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub route: Route,
    pub kind: Kind,
    /// Every required check passed on exactly the contents the branch would have.
    pub checks_passed: bool,
    pub approved: bool,
    pub evidenced: bool,
    /// Someone whom the rules name waived approvals and evidence, with a recorded reason.
    pub waived: bool,
    /// The rules let this actor push.
    pub may_push: bool,
    pub linear: bool,
    pub signed: bool,
    /// It changes who owns code, what is critical, or a workflow, on a branch where that counts.
    pub changes_rules: bool,
    /// Someone who may change those rules accepted exactly this.
    pub rules_accepted: bool,
}

/// What stands in the way. Nothing does if all are false.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    pub checks: bool,
    pub queue: bool,
    pub approvals: bool,
    pub evidence: bool,
    pub may_push: bool,
    pub linear: bool,
    pub signed: bool,
    pub history: bool,
    pub delete: bool,
    pub rules: bool,
}
impl Missing {
    pub fn is_nothing(self) -> bool {
        self == Missing::default()
    }
}

/// What is missing for this move. A branch only moves when nothing is.
pub fn missing(d: Demands, m: Move) -> Missing {
    // Deleting leaves no contents to judge.
    let stays = m.kind != Kind::Delete;
    Missing {
        checks: stays && d.checks && !m.checks_passed,
        queue: stays && d.queue && m.route != Route::Queue,
        approvals: stays && d.approvals && !m.approved && !m.waived,
        evidence: stays && d.evidence && !m.evidenced && !m.waived,
        may_push: d.restricted && m.route == Route::Push && !m.may_push,
        linear: stays && d.linear && !m.linear,
        signed: stays && d.signed && !m.signed,
        history: d.keep_history && m.kind == Kind::Rewrite,
        delete: d.keep && !stays,
        rules: stays && m.changes_rules && !m.rules_accepted,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn demands() -> Demands {
        Demands {
            checks: kani::any(),
            queue: kani::any(),
            approvals: kani::any(),
            evidence: kani::any(),
            restricted: kani::any(),
            linear: kani::any(),
            signed: kani::any(),
            keep_history: kani::any(),
            keep: kani::any(),
        }
    }
    fn a_move() -> Move {
        Move {
            route: match kani::any::<u8>() % 3 {
                0 => Route::Push,
                1 => Route::Merge,
                _ => Route::Queue,
            },
            kind: match kani::any::<u8>() % 4 {
                0 => Kind::Create,
                1 => Kind::Forward,
                2 => Kind::Rewrite,
                _ => Kind::Delete,
            },
            checks_passed: kani::any(),
            approved: kani::any(),
            evidenced: kani::any(),
            waived: kani::any(),
            may_push: kani::any(),
            linear: kani::any(),
            signed: kani::any(),
            changes_rules: kani::any(),
            rules_accepted: kani::any(),
        }
    }

    /// G1. All cases.
    #[kani::proof]
    fn a_branch_never_takes_contents_that_did_not_pass() {
        let (d, m) = (demands(), a_move());
        if missing(d, m).is_nothing() && d.checks && m.kind != Kind::Delete {
            assert!(m.checks_passed);
        }
    }

    /// MQ-1. All cases: nobody gets anything onto a branch that asks for the queue in another way.
    #[kani::proof]
    fn a_branch_with_a_queue_changes_only_through_it() {
        let (d, m) = (demands(), a_move());
        if missing(d, m).is_nothing() && d.queue && m.kind != Kind::Delete {
            assert!(m.route == Route::Queue);
        }
    }

    /// MQ-1, CODE-8. All cases: a waiver covers approvals and evidence and nothing else.
    #[kani::proof]
    fn a_waiver_covers_only_approvals_and_evidence() {
        let (d, m) = (demands(), a_move());
        let without = missing(d, Move { waived: false, ..m });
        let with = missing(d, Move { waived: true, ..m });
        assert!(with == Missing { approvals: false, evidence: false, ..without });
        if with.is_nothing() && d.queue && m.kind != Kind::Delete {
            assert!(m.route == Route::Queue);
        }
    }

    /// CODE-8, ADM-2. All cases: adding a rule never lets more through.
    #[kani::proof]
    fn another_rule_never_allows_more() {
        let (a, b, m) = (demands(), demands(), a_move());
        if missing(a.and(b), m).is_nothing() {
            assert!(missing(a, m).is_nothing() && missing(b, m).is_nothing());
        }
        assert!(a.and(b) == b.and(a));
    }

    /// CODE-17. All cases, whatever a branch's own rules say.
    #[kani::proof]
    fn changing_the_rules_always_needs_acceptance() {
        let (d, m) = (demands(), a_move());
        if missing(d, m).is_nothing() && m.changes_rules && m.kind != Kind::Delete {
            assert!(m.rules_accepted);
        }
    }

    /// G1, CI-19. All cases: a result that failed never counts, and what a service reports counts only
    /// if the rule names it.
    #[kani::proof]
    fn a_reported_result_counts_only_if_the_rule_names_the_service() {
        let named = kani::any();
        assert!(!result_counts(false, Source::Run) && !result_counts(false, Source::Reported { named }));
        assert!(result_counts(true, Source::Run) && result_counts(true, Source::Reported { named }) == named);
    }

    /// G1, CODE-17. All cases: a change never satisfies a check by redefining it, unless someone who
    /// may accept that did.
    #[kani::proof]
    fn a_redefined_check_counts_only_once_accepted() {
        let (passed, accepted) = (kani::any(), kani::any());
        assert!(result_counts(passed, Source::Edited { accepted }) == (passed && accepted));
    }
}
