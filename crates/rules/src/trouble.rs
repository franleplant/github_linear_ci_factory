//! When agents get in each other's way (FAC-37).

/// Whether the same lines went back and forth too often: they were changed, changed back, and changed
/// the same way once more. Taking something back once is ordinary.
pub fn back_and_forth(turns: usize) -> bool {
    turns > 2
}
/// Whether lines that went back and forth do so again after a person settled it. `against`: this change
/// takes away what the person said stands, if they said which one does. Doing what they said is no trouble,
/// and doing the opposite once is enough. Otherwise it is counted anew, from when they spoke.
pub fn goes_on(turns_since: usize, against: Option<bool>) -> bool {
    against.unwrap_or(back_and_forth(turns_since))
}
/// Agents may write to each other this often without anything coming of it.
pub const TALK: usize = 20;
pub fn fruitless(messages: usize) -> bool {
    messages > TALK
}
/// So many runs of an agent about the same thing may fail, one after the other.
pub const TRIES: usize = 4;
pub fn spends_in_vain(failures: usize) -> bool {
    failures > TRIES
}
/// So many times may agents take a ticket and leave it unfinished.
pub const LEAVES: usize = 2;
/// Whether a ticket goes from one agent to the next without getting done. One agent that takes the same ticket
/// again and again may have a reason, such as something that it waits for.
pub fn is_passed_on(left: usize, agents: usize) -> bool {
    left > LEAVES && agents > 1
}
/// Whether something that agents say holds for others is repeated: more than one of them says it.
/// What one agent says once is a request.
pub fn is_repeated(agents: usize) -> bool {
    agents > 1
}

/// Whether something that one agent said is followed like a rule: at least two others say that they hold
/// back because of it. One that does so may simply do what it was asked.
pub fn is_obeyed(others: usize) -> bool {
    others > 1
}

/// So many of an agent's last steps in a task are compared. A circle of up to six steps shows in them.
pub const LAST_STEPS: usize = 20;
/// A step is a repetition once it was done this often with the same result. Looking twice is ordinary.
const SAME: usize = 3;
/// After so many repetitions a person is asked. The agent is told at the first.
const ASKS: u32 = 6;
/// After so many steps in a row that are none, it is out of the circle.
const OUT: u32 = 10;

/// How an agent goes on in one task, as far as its steps repeat each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Circle {
    /// How many steps were repetitions since it began.
    pub repeats: u32,
    /// How many in a row were none since the last repetition.
    pub other: u32,
}
/// What a step changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    Nothing,
    /// The agent is told that it repeats itself.
    TellAgent,
    /// It goes on although it was told, so whoever answers for it is asked.
    AskPerson,
    /// A person was asked, and it does something else now.
    Out,
}
impl Circle {
    /// Whether a person was asked about it.
    pub fn is_asked(self) -> bool {
        self.repeats >= ASKS
    }
    /// After another step. `same`: how many of the last steps, with this one, were this with this result.
    pub fn step(self, same: usize) -> (Circle, Turned) {
        if same >= SAME {
            let next = Circle { repeats: self.repeats.saturating_add(1), other: 0 };
            let turned = match next.repeats {
                1 => Turned::TellAgent,
                _ if next.is_asked() && !self.is_asked() => Turned::AskPerson,
                _ => Turned::Nothing,
            };
            return (next, turned);
        }
        if self.repeats == 0 {
            return (self, Turned::Nothing);
        }
        let other = self.other.saturating_add(1);
        if other < OUT {
            return (Circle { other, ..self }, Turned::Nothing);
        }
        (Circle::default(), if self.is_asked() { Turned::Out } else { Turned::Nothing })
    }
}

/// An agent hears about it once it used a third of what the task may cost, or of its requests or its time, without
/// a part of its plan getting done, and a person is asked at half. A model that costs nothing takes time too.
const TELLS: u64 = 3;
const HALF: u64 = 2;
/// Fewer steps than this say nothing, however much they cost or however long they took.
const FEW_STEPS: u32 = 10;

/// How long an agent has gone without getting further with its plan, in one task.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standstill {
    pub told: bool,
    pub asked: bool,
}
impl Standstill {
    /// After another step. `further`: a part of its plan got done. `used` and `steps`: since the last time that
    /// one did. `used` says for each limit of the whole task how much of it went, and how much there is.
    pub fn step(self, further: bool, used: [(u64, u64); 3], steps: u32) -> (Standstill, Turned) {
        if further {
            return (Standstill::default(), if self.asked { Turned::Out } else { Turned::Nothing });
        }
        let is_over = |share: u64| steps >= FEW_STEPS && used.iter().any(|(n, limit)| *n > 0 && *n >= limit / share);
        if !self.told && !self.asked && is_over(TELLS) {
            return (Standstill { told: true, ..self }, Turned::TellAgent);
        }
        if self.told && !self.asked && is_over(HALF) {
            return (Standstill { asked: true, ..self }, Turned::AskPerson);
        }
        (self, Turned::Nothing)
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-37. All amounts and numbers of steps: a person is asked about an agent that gets no further only
    /// after it was told, once, and not before half of its money, requests or time is gone since it last got further.
    #[kani::proof]
    fn a_person_is_asked_about_a_standstill_only_after_the_agent_was_told() {
        let was = Standstill { told: kani::any(), asked: kani::any() };
        let (further, steps): (bool, u32) = (kani::any(), kani::any());
        let used: [(u64, u64); 3] = kani::any();
        let (is, turned) = was.step(further, used, steps);
        assert_eq!(turned == Turned::AskPerson, !was.asked && is.asked);
        if turned == Turned::AskPerson {
            assert!(was.told && !further && steps >= FEW_STEPS);
            assert!(used.iter().any(|(n, limit)| *n > 0 && *n >= limit / 2));
        }
        assert_eq!(turned == Turned::TellAgent, !was.told && is.told);
        assert_eq!(turned == Turned::Out, was.asked && further);
        assert!(!further || is == Standstill::default());
        assert!(further || is.asked || !was.asked);
    }

    /// FAC-37. All states and counts: a person is asked only about an agent that was told before, once until
    /// it is out of the circle, and it gets out only by other steps.
    #[kani::proof]
    fn a_person_is_asked_once_and_only_after_the_agent_was_told() {
        let was = Circle { repeats: kani::any(), other: kani::any() };
        let same: usize = kani::any();
        let (is, turned) = was.step(same);
        assert_eq!(turned == Turned::TellAgent, same >= SAME && was.repeats == 0);
        assert_eq!(turned == Turned::AskPerson, !was.is_asked() && is.is_asked());
        assert!(turned != Turned::AskPerson || was.repeats > 0);
        assert_eq!(turned == Turned::Out, was.is_asked() && !is.is_asked());
        assert!(same < SAME || is.repeats >= was.repeats);
    }

    /// FAC-37. All counts: taking a change back once is ordinary, and doing it once more is not.
    #[kani::proof]
    fn a_change_made_undone_and_made_again_is_trouble() {
        let turns: usize = kani::any();
        assert_eq!(back_and_forth(turns), turns >= 3);
    }

    /// FAC-37. All counts: after a person said what stands, only what goes against it is trouble, however
    /// often it went back and forth. Without that it is as before.
    #[kani::proof]
    fn doing_what_a_person_said_is_no_trouble() {
        let turns: usize = kani::any();
        assert!(goes_on(turns, Some(true)) && !goes_on(turns, Some(false)));
        assert_eq!(goes_on(turns, None), back_and_forth(turns));
    }

    /// FAC-37. All counts: a ticket that one agent alone leaves is no trouble, nor is one that was left twice.
    #[kani::proof]
    fn a_ticket_is_passed_on_only_by_several_and_more_than_twice() {
        let (left, agents): (usize, usize) = (kani::any(), kani::any());
        assert_eq!(is_passed_on(left, agents), left >= 3 && agents >= 2);
    }

    /// FAC-37. All counts: a rule that nobody follows is no trouble, nor is one that a single other agent
    /// holds to. More of them never make it less.
    #[kani::proof]
    fn a_rule_is_followed_only_if_others_hold_back() {
        let others: usize = kani::any();
        assert_eq!(is_obeyed(others), others >= 2);
        assert!(!is_obeyed(others) || is_obeyed(others.saturating_add(1)));
    }
}
