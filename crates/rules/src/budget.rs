//! Money set aside before it is spent (G16, FAC-16). Amounts are in millionths of a dollar.
//!
//! A run draws on several budgets at once: its own, its workflow's, its team's, its
//! organization's, and those of the run that started it. Something starts only if every one of
//! them can cover the most it could cost.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Budget {
    pub limit: u64,
    pub spent: u64,
    /// For what is running now, and for cleanup.
    pub aside: u64,
}
impl Budget {
    pub fn new(limit: u64) -> Self {
        Budget { limit, spent: 0, aside: 0 }
    }
    /// What can still be set aside.
    pub fn left(&self) -> u64 {
        self.limit.saturating_sub(self.spent).saturating_sub(self.aside)
    }
    pub fn is_sound(&self) -> bool {
        self.spent.checked_add(self.aside).is_some_and(|used| used <= self.limit)
    }

    /// Before something starts: sets aside the most it can cost, or `None` if that does not fit.
    #[must_use]
    pub fn set_aside(self, most: u64) -> Option<Self> {
        (most <= self.left()).then(|| Budget { aside: self.aside.saturating_add(most), ..self })
    }

    /// After it ended: `most` is what was set aside for it, and `cost` what it came to. A cost
    /// above that is a defect in whoever measured it, and only `most` is counted.
    #[must_use]
    pub fn settle(self, most: u64, cost: u64) -> Self {
        let held = most.min(self.aside);
        Budget { aside: self.aside - held, spent: self.spent.saturating_add(cost.min(held)), ..self }
    }

    /// Changes the limit. It cannot go below what is already spent or set aside, because that
    /// money is gone or promised. The answer then has the lowest limit there can be.
    #[must_use]
    pub fn with_limit(self, limit: u64) -> Self {
        Budget { limit: limit.max(self.spent.saturating_add(self.aside)), ..self }
    }

    /// It starts again from nothing, without the `extra` that was only for the time that is over. What is still
    /// set aside is promised, so as much of the extra stays as that takes. Answers with what stays of it.
    #[must_use]
    pub fn begin_again(self, extra: u64) -> (Self, u64) {
        let usual = self.limit.saturating_sub(extra);
        let limit = usual.max(self.aside);
        (Budget { limit, spent: 0, aside: self.aside }, limit - usual)
    }
}

/// Whether work may spend from a budget now. While someone chose what goes first, nothing else does.
pub fn may_draw(some_goes_first: bool, goes_first: bool) -> bool {
    !some_goes_first || goes_first
}

/// How far a budget is used up, for telling those who look after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Used {
    #[default]
    Little,
    /// Four fifths are spent.
    Most,
    /// Something could not start, because what is left does not cover it.
    Up,
}
/// How far it is used up now. `refused` says that something has just not fitted in.
pub fn used(b: Budget, refused: bool) -> Used {
    let most = u128::from(b.spent) * 5 >= u128::from(b.limit) * 4;
    match () {
        () if refused => Used::Up,
        () if most => Used::Most,
        () => Used::Little,
    }
}
/// What to tell now, if anything, when `told` was the last thing told in this period.
pub fn to_tell(told: Used, now: Used) -> Option<Used> {
    (now > told).then_some(now)
}
/// How much may be spent, and how often that starts again. Without a period it never does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Allowance {
    pub limit: u64,
    pub period: Option<u64>,
}
impl Allowance {
    /// Whether this can allow more than `before` did, at once or over time.
    pub fn is_more_than(self, before: Allowance) -> bool {
        let sooner = match (self.period, before.period) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(now), Some(then)) => now < then,
        };
        self.limit > before.limit || sooner
    }
}
/// Whether someone with manage access may change a budget. An agent never raises one that its own
/// work, or the work of an agent it made, may count against (ACC-12). It may always lower it, and
/// where there was no limit, any limit is lower.
pub fn may_change(by_agent: bool, holds_it: bool, before: Option<Allowance>, after: Allowance) -> bool {
    !(by_agent && holds_it && before.is_some_and(|b| after.is_more_than(b)))
}

/// How many times what is usual a day has to cost before anyone hears of it.
pub const MUCH: u64 = 5;
/// How much more than usual it has to be at the least, in millionths of a dollar. Nobody should have
/// to look because of cents.
pub const LEAST: u64 = 1_000_000;
/// On how many days something has to have cost money before anything is usual.
pub const DAYS: usize = 3;
/// What a day usually costs: the middle one of the days on which anything was spent. A single day that
/// cost much does not change it.
pub fn usual(mut days: Vec<u64>) -> Option<u64> {
    days.sort_unstable();
    (days.len() >= DAYS).then(|| days[(days.len() - 1) / 2])
}
/// Whether whoever answers for something hears that it costs far more today than usual. `known` is
/// the most that it cost on a day when a person last said that this is expected.
pub fn jumped(today: u64, usual: u64, known: Option<u64>) -> bool {
    let much = usual.checked_mul(MUCH).is_some_and(|m| today >= m) && today.saturating_sub(usual) >= LEAST;
    much && known.is_none_or(|k| k.checked_mul(2).is_some_and(|k| today >= k))
}

/// The most that `millis` of work can cost at `per_minute`, rounded up, so that what is set aside
/// is never too little.
pub fn cost(millis: u64, per_minute: u64) -> u64 {
    let exact = (u128::from(millis) * u128::from(per_minute)).div_ceil(60_000);
    u64::try_from(exact).unwrap_or(u64::MAX)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// ADM-3. All cases: whoever looks after a budget is told once that most of it is spent and
    /// once that it is used up, in this order, whatever happens in between.
    #[kani::proof]
    fn each_step_is_told_once() {
        let first: Used = kani::any();
        let (a, b): (Used, Used) = (kani::any(), kani::any());
        let after = to_tell(first, a).unwrap_or(first);
        assert!(after >= a && after >= first);
        // The same again says nothing more.
        assert!(to_tell(after, a).is_none());
        if let Some(next) = to_tell(after, b) {
            assert!(next > after && next > first);
        }
    }
    /// ADM-3. All cases: it is told as soon as four fifths are spent, and not before.
    #[kani::proof]
    fn most_is_four_fifths() {
        let b: Budget = sound();
        let told = to_tell(Used::Little, used(b, false));
        assert!(told.is_some() == (u128::from(b.spent) * 5 >= u128::from(b.limit) * 4));
    }

    /// ADM-3. All cases: it is told when a day costs five times as much as usual and at least a dollar
    /// more, not again for what a person called expected until it doubles, and never for less.
    #[kani::proof]
    fn far_more_than_usual_is_told_and_less_is_not() {
        let (today, usual, known): (u64, u64, Option<u64>) = kani::any();
        let told = jumped(today, usual, known);
        let much =
            u128::from(today) >= u128::from(usual) * u128::from(MUCH) && today >= usual && today - usual >= LEAST;
        let doubled = known.is_none_or(|k| u128::from(today) >= u128::from(k) * 2);
        assert!(told == (much && doubled));
        // What was just called expected is not told again.
        assert!(!jumped(today, usual, Some(today)));
    }

    fn sound() -> Budget {
        let b: Budget = kani::any();
        kani::assume(b.is_sound());
        b
    }

    /// G16. All cases of one step: spending and setting aside never pass the limit.
    #[kani::proof]
    fn a_budget_is_never_passed() {
        let b = sound();
        let (most, cost) = (kani::any(), kani::any());
        if let Some(after) = b.set_aside(most) {
            assert!(after.is_sound() && after.aside == b.aside + most);
        }
        assert!(b.settle(most, cost).is_sound());
        assert!(b.with_limit(most).is_sound());
    }

    /// G16, FAC-16. All cases: what was added for one period is gone after it, but for what is still promised,
    /// and no promise is broken.
    #[kani::proof]
    fn extra_money_is_only_for_one_period() {
        let b = sound();
        let extra: u64 = kani::any();
        kani::assume(extra <= b.limit);
        let (after, stays) = b.begin_again(extra);
        assert!(after.is_sound() && after.aside == b.aside && after.spent == 0);
        assert!(stays <= extra && after.limit - stays == b.limit - extra);
        assert!(stays == 0 || after.left() == 0);
    }

    /// G16. All cases of one step: what was set aside comes back, less what it cost.
    #[kani::proof]
    fn set_aside_spent_and_left_add_up() {
        let b = sound();
        let (most, cost): (u64, u64) = (kani::any(), kani::any());
        kani::assume(cost <= most);
        if let Some(during) = b.set_aside(most) {
            let after = during.settle(most, cost);
            assert!(after.aside == b.aside && after.spent == b.spent + cost);
            assert!(after.left() == b.left() - cost);
        }
    }

    /// G16. Refused only when it does not fit.
    #[kani::proof]
    fn what_fits_is_not_refused() {
        let b = sound();
        let most: u64 = kani::any();
        assert!(b.set_aside(most).is_some() == (most <= b.limit - b.spent - b.aside));
    }

    /// ACC-12. Limits: any amounts, and periods with up to 1,000 turns in the time looked at.
    #[kani::proof]
    fn an_agent_never_gets_more_from_its_own_budget() {
        let (before, after): (Allowance, Allowance) = (kani::any(), kani::any());
        kani::assume(may_change(true, true, Some(before), after));
        assert!(after.limit <= before.limit);
        // However often each has started again by some moment, the new one did so no more often.
        let turns = |a: Allowance, n: u64| a.period.is_some_and(|p| u128::from(p) * u128::from(n) <= 31_622_400_000);
        let n: u64 = kani::any();
        kani::assume(n > 0 && n <= 1_000);
        assert!(!turns(after, n) || turns(before, n));
    }
    /// ACC-12. Limits: none, all inputs of the rule.
    #[kani::proof]
    fn a_person_changes_a_budget_and_an_agent_lowers_it() {
        let (holds, before): (bool, Option<Allowance>) = (kani::any(), kani::any());
        let after: Allowance = kani::any();
        assert!(may_change(false, holds, before, after));
        let lower = before.is_none_or(|b| after.limit <= b.limit && after.period == b.period);
        assert!(!lower || may_change(true, holds, before, after));
    }
}

#[cfg(test)]
mod tests {
    use super::cost;
    use proptest::prelude::*;

    proptest! {
        /// Kani cannot multiply 64 bits in reasonable time, so this one is tried with random amounts.
        #[test]
        fn a_shorter_run_never_costs_more_than_was_set_aside(a: u32, b: u32, rate: u32) {
            let (short, long) = (u64::from(a.min(b)), u64::from(a.max(b)));
            prop_assert!(cost(short, rate.into()) <= cost(long, rate.into()));
            prop_assert!(cost(long, rate.into()) * 60_000 >= long * u64::from(rate));
        }
    }
}
