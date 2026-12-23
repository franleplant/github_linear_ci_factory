//! What evidence is allowed to say about a claim (G6, G7, EV-4 to EV-11, EV-26, MQ-2). The same
//! rules are in `spec/lean/Plumbline/Evidence.lean`.

/// How strong evidence is, weakest first (EV-4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Asserted,
    Reviewed,
    Demonstrated,
    Tested,
    Checked,
    Proved,
}

/// What kind of thing ran. It bounds what a result can establish, whatever its author says (EV-8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// A proof checker looked at a proof for all cases.
    Proof,
    /// Every case within limits was explored.
    Exhaustive,
    /// Chosen, generated or simulated cases ran. Also everything that samples, measures or scans.
    Cases,
    /// Something was recorded.
    Capture,
    /// Someone examined it.
    Review,
    /// Someone says so.
    Statement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    /// It timed out, ended in error, was inconclusive, or was inconsistent. Never supports.
    Undecided,
}

/// What a check reports about itself, as read from its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ran {
    pub method: Method,
    /// It ran to its end, and its output is all there.
    pub finished: bool,
    pub passed: bool,
    /// How many cases it looked at, where the method counts them.
    pub looked_at_something: bool,
    /// A step of the proof was left out, such as `sorry`.
    pub unproved_step: bool,
    /// It stopped before it had seen every case within its limits.
    pub partial: bool,
    /// The tool is one whose output is understood, or that the repository trusts to say this.
    pub recognised: bool,
}

/// What a result establishes: its level and outcome.
pub fn established(r: Ran) -> (Level, Outcome) {
    let level = match r.method {
        Method::Proof if r.recognised => Level::Proved,
        Method::Exhaustive if r.recognised && !r.partial => Level::Checked,
        Method::Proof | Method::Exhaustive | Method::Cases => Level::Tested,
        Method::Capture => Level::Demonstrated,
        Method::Review => Level::Reviewed,
        Method::Statement => Level::Asserted,
    };
    // An unfinished proof shows nothing. A failure found before the end is still a failure.
    let hollow = !r.looked_at_something || (r.method == Method::Proof && r.unproved_step);
    let outcome = match (r.passed, r.finished) {
        (true, true) if !hollow => Outcome::Pass,
        (false, true) => Outcome::Fail,
        _ => Outcome::Undecided,
    };
    (level, outcome)
}

/// Whether evidence describes what is being looked at (G6, EV-9): it ran on exactly these
/// contents, or the check can show that everything it read is the same.
pub fn is_current(same_contents: bool, inputs_then: Option<u64>, inputs_now: Option<u64>) -> bool {
    same_contents || (inputs_then.is_some() && inputs_then == inputs_now)
}

/// Results of one check on the same contents, one after the other (EV-11, MQ-5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Settled {
    /// No result that says anything yet.
    #[default]
    Open,
    Passed,
    Failed,
    /// It failed, and a retry within the limit passed.
    PassedAfterRetry,
    /// The same contents gave different results.
    Inconsistent,
}
impl Settled {
    /// Takes in the next result. `retry` says that it ran as a retry within the limit of the
    /// policy, and repeated the failing case where one was recorded.
    pub fn then(self, o: Outcome, retry: bool) -> Settled {
        match (self, o) {
            (s, Outcome::Undecided) => s,
            (Settled::Inconsistent, _) => Settled::Inconsistent,
            (Settled::Open, Outcome::Pass) => Settled::Passed,
            (Settled::Open | Settled::Failed, Outcome::Fail) => Settled::Failed,
            (Settled::Passed, Outcome::Pass) => Settled::Passed,
            (Settled::PassedAfterRetry, Outcome::Pass) => Settled::PassedAfterRetry,
            (Settled::Failed, Outcome::Pass) if retry => Settled::PassedAfterRetry,
            _ => Settled::Inconsistent,
        }
    }
    /// What the check says about these contents. A policy can refuse a pass that took a retry.
    pub fn outcome(self, retries_count: bool) -> Outcome {
        match self {
            Settled::Passed => Outcome::Pass,
            Settled::PassedAfterRetry if retries_count => Outcome::Pass,
            Settled::Failed => Outcome::Fail,
            _ => Outcome::Undecided,
        }
    }
}

/// One piece of evidence, as it bears on one claim now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub level: Level,
    pub outcome: Outcome,
    /// See [`is_current`].
    pub current: bool,
    /// A run of ours made it. Otherwise it was sent in, and is only reported (EV-8).
    pub ours: bool,
    /// Policy names the source of reported evidence as accepted.
    pub source_accepted: bool,
    /// It is about a model.
    pub model: bool,
    /// Other current evidence ties the model to the code (EV-6).
    pub tied: bool,
    /// A review by someone who took part in the change.
    pub by_producer: bool,
    /// An independent reviewer accepted that it matches the claim (EV-26).
    pub matched: bool,
    /// Someone with write access accepted this report against the claim (EV-5).
    pub against: bool,
}
impl Evidence {
    /// It may set the headline.
    pub fn counts(self) -> bool {
        self.current
            && self.outcome == Outcome::Pass
            && (self.ours || self.source_accepted)
            && (!self.model || self.tied)
    }
    pub fn contradicts(self) -> bool {
        self.current && self.outcome == Outcome::Fail && (self.ours || self.against)
    }
    /// It is enough by itself for the claim to be supported, if nothing contradicts it.
    pub fn supports(self) -> bool {
        self.counts() && self.level > Level::Asserted && !(self.level == Level::Reviewed && self.by_producer)
    }
}

/// Everything known about a claim, taken in one piece of evidence at a time, in any order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    contradicted: bool,
    /// The strongest that counts, and whether its match to the claim was accepted.
    best: Option<(Level, bool)>,
    supported: bool,
    /// The strongest that support comes from, whose match was accepted.
    best_matched: Option<Level>,
}

/// The first line about a claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Headline {
    Failing,
    /// Nothing that counts.
    Nothing,
    /// `matched` false adds "match not reviewed".
    Shown {
        level: Level,
        matched: bool,
    },
}

impl Standing {
    pub fn and(self, e: Evidence) -> Standing {
        let mut s = self;
        s.contradicted |= e.contradicts();
        if e.counts() {
            s.best = Some(match s.best {
                Some((l, m)) if l > e.level => (l, m),
                Some((l, m)) if l == e.level => (l, m || e.matched),
                _ => (e.level, e.matched),
            });
        }
        s.supported |= e.supports();
        if e.supports() && e.matched {
            s.best_matched = s.best_matched.max(Some(e.level));
        }
        s
    }
    pub fn headline(self) -> Headline {
        match self.best {
            _ if self.contradicted => Headline::Failing,
            None => Headline::Nothing,
            Some((level, matched)) => Headline::Shown { level, matched },
        }
    }
    pub fn is_supported(self) -> bool {
        self.supported && !self.contradicted
    }
    /// Whether it is enough for a policy that asks for a level, and possibly for a match that an
    /// independent reviewer accepted (EV-21, EV-26).
    pub fn meets(self, at_least: Level, matched: bool) -> bool {
        let best = if matched { self.best_matched } else { self.best.map(|b| b.0) };
        self.is_supported() && best.is_some_and(|l| l >= at_least)
    }
}

/// Whether evidence counts for an entry in the merge queue (MQ-2, EV-9). `on_entering` is about the
/// pull request's own version when it was queued, `combined` about what would land.
pub fn counts_in_queue(repeatable: bool, on_entering: Evidence, combined: Evidence) -> bool {
    if repeatable { combined.counts() } else { on_entering.counts() }
}
/// The part of [`counts_in_queue`] that depends on the version: which of the two a piece of evidence
/// has to describe to be current there.
pub fn current_in_queue(repeatable: bool, own_version: bool, combined: bool) -> bool {
    if repeatable { combined } else { own_version }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn level() -> Level {
        match kani::any::<u8>() % 6 {
            0 => Level::Asserted,
            1 => Level::Reviewed,
            2 => Level::Demonstrated,
            3 => Level::Tested,
            4 => Level::Checked,
            _ => Level::Proved,
        }
    }
    fn outcome() -> Outcome {
        match kani::any::<u8>() % 3 {
            0 => Outcome::Pass,
            1 => Outcome::Fail,
            _ => Outcome::Undecided,
        }
    }
    fn evidence() -> Evidence {
        Evidence {
            level: level(),
            outcome: outcome(),
            current: kani::any(),
            ours: kani::any(),
            source_accepted: kani::any(),
            model: kani::any(),
            tied: kani::any(),
            by_producer: kani::any(),
            matched: kani::any(),
            against: kani::any(),
        }
    }
    fn ran() -> Ran {
        Ran {
            method: match kani::any::<u8>() % 6 {
                0 => Method::Proof,
                1 => Method::Exhaustive,
                2 => Method::Cases,
                3 => Method::Capture,
                4 => Method::Review,
                _ => Method::Statement,
            },
            finished: kani::any(),
            passed: kani::any(),
            looked_at_something: kani::any(),
            unproved_step: kani::any(),
            partial: kani::any(),
            recognised: kani::any(),
        }
    }

    /// G7. The level shown was earned: some evidence of exactly that level is current, passed, is
    /// ours or from an accepted source, and is about the code or tied to it. Nothing stronger that
    /// counts is left out, and nothing contradicts the claim.
    #[kani::proof]
    fn a_level_is_shown_only_if_evidence_earned_it() {
        let all = [evidence(), evidence(), evidence()];
        let s = all.into_iter().fold(Standing::default(), Standing::and);
        if let Headline::Shown { level, matched } = s.headline() {
            let earned = |e: &Evidence| {
                e.level == level
                    && e.current
                    && e.outcome == Outcome::Pass
                    && (e.ours || e.source_accepted)
                    && (!e.model || e.tied)
            };
            assert!(all.iter().any(earned));
            assert_eq!(matched, all.iter().any(|e| earned(e) && e.matched));
            assert!(all.iter().all(|e| !e.counts() || e.level <= level));
            assert!(all.iter().all(|e| !e.contradicts()));
        }
    }

    /// EV-5. Whatever else there is, a claim that something current contradicts is failing.
    #[kani::proof]
    fn a_contradicted_claim_is_failing_and_never_supported() {
        let all = [evidence(), evidence(), evidence()];
        let s = all.into_iter().fold(Standing::default(), Standing::and);
        let against = all.iter().any(|e| e.contradicts());
        assert_eq!(against, s.headline() == Headline::Failing);
        if against {
            assert!(!s.is_supported() && !s.meets(level(), kani::any()));
        }
    }

    /// EV-4. Support takes evidence above "asserted" that is not only a producer's own review.
    #[kani::proof]
    fn support_needs_more_than_the_producers_word() {
        let all = [evidence(), evidence(), evidence()];
        let s = all.into_iter().fold(Standing::default(), Standing::and);
        let enough =
            |e: &Evidence| e.counts() && e.level != Level::Asserted && !(e.level == Level::Reviewed && e.by_producer);
        assert_eq!(s.is_supported(), all.iter().any(enough) && !all.iter().any(|e| e.contradicts()));
    }

    /// EV-21, EV-26. A policy is met only by evidence that is strong enough, and accepted as a
    /// match where that is asked for.
    #[kani::proof]
    fn a_policy_is_met_only_by_evidence_that_meets_it() {
        let all = [evidence(), evidence(), evidence()];
        let s = all.into_iter().fold(Standing::default(), Standing::and);
        let (at_least, matched) = (level(), kani::any());
        if s.meets(at_least, matched) {
            assert!(all.iter().any(|e| e.counts() && e.level >= at_least && (!matched || e.matched)));
            assert!(s.is_supported());
        }
    }

    /// The step that extends the harnesses above from three pieces of evidence to any number: from
    /// any state, one more changes the answer only as it should, and never takes support away
    /// except by contradicting.
    #[kani::proof]
    fn one_more_piece_changes_only_what_it_should() {
        let s = Standing {
            contradicted: kani::any(),
            best: kani::any::<bool>().then(|| (level(), kani::any())),
            supported: kani::any(),
            best_matched: kani::any::<bool>().then(level),
        };
        let e = evidence();
        let t = s.and(e);
        assert_eq!(t.contradicted, s.contradicted || e.contradicts());
        assert_eq!(t.supported, s.supported || e.supports());
        let (before, after) = (s.best.map(|b| b.0), t.best.map(|b| b.0));
        assert_eq!(after, if e.counts() { before.max(Some(e.level)) } else { before });
        if let Some((l, m)) = t.best {
            let was = s.best.is_some_and(|(k, m)| k == l && m);
            assert_eq!(m, was || (e.counts() && e.matched && e.level == l));
        }
        let also = (e.supports() && e.matched).then_some(e.level);
        assert_eq!(t.best_matched, s.best_matched.max(also));
        // The order does not matter.
        let f = evidence();
        assert_eq!(s.and(e).and(f), s.and(f).and(e));
    }

    /// G6. Evidence from other contents is current only if its inputs are known and the same.
    #[kani::proof]
    fn evidence_is_current_only_for_the_same_contents_or_inputs() {
        let (same, then, now) = (kani::any(), kani::any(), kani::any());
        if is_current(same, then, now) {
            assert!(same || (then.is_some() && now.is_some() && then == now));
        }
        assert!(!is_current(false, None, None));
    }

    /// EV-7, EV-8. "Proved" takes a proof checker that is recognised, that finished, and that found
    /// no step left out. "Checked" takes a search of every case.
    #[kani::proof]
    fn a_check_establishes_no_more_than_it_did() {
        let r = ran();
        let (level, outcome) = established(r);
        if outcome == Outcome::Pass {
            assert!(r.finished && r.passed && r.looked_at_something);
            if level == Level::Proved {
                assert!(r.method == Method::Proof && r.recognised && !r.unproved_step);
            }
            if level == Level::Checked {
                assert!(r.method == Method::Exhaustive && r.recognised && !r.partial);
            }
        }
        if outcome == Outcome::Fail {
            assert!(!r.passed && r.finished);
        }
    }

    /// EV-11. A check that failed on some contents counts as passed on them only through a retry
    /// that the policy allows. One that passed before it failed never does.
    #[kani::proof]
    #[kani::unwind(6)]
    fn a_failure_is_settled_only_by_a_retry_that_passes() {
        let mut s = Settled::default();
        let (mut passed, mut failed, mut passed_first, mut retried) = (false, false, false, false);
        for _ in 0..4 {
            let (o, retry) = (outcome(), kani::any());
            s = s.then(o, retry);
            match o {
                Outcome::Pass => {
                    retried |= failed && retry;
                    passed_first |= !failed;
                    passed = true;
                }
                Outcome::Fail => failed = true,
                Outcome::Undecided => {}
            }
        }
        let retries_count = kani::any();
        match s.outcome(retries_count) {
            Outcome::Pass => assert!(passed && (!failed || (retries_count && retried && !passed_first))),
            Outcome::Fail => assert!(failed && !passed),
            Outcome::Undecided => {}
        }
    }

    /// MQ-2. What a run can repeat has to hold for the combined version itself.
    #[kani::proof]
    fn repeatable_evidence_is_never_carried_into_the_queue() {
        let (entered, combined) = (evidence(), evidence());
        if counts_in_queue(true, entered, combined) {
            assert!(combined.current);
        }
        if counts_in_queue(false, entered, combined) {
            assert!(entered.current);
        }
    }

    /// MQ-2. Choosing the version for one piece of evidence is the same as the rule about both.
    #[kani::proof]
    fn evidence_in_the_queue_describes_the_version_it_has_to() {
        let (e, own, combined, repeatable) = (evidence(), kani::any(), kani::any(), kani::any());
        let on = |current| Evidence { current, ..e };
        let chosen = on(current_in_queue(repeatable, own, combined));
        assert_eq!(chosen.counts(), counts_in_queue(repeatable, on(own), on(combined)));
        if repeatable && !combined {
            assert!(!chosen.counts() && !chosen.contradicts());
        }
    }
}
