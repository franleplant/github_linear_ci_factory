//! A question with fixed options that work may wait on (LIFE-6, FAC-8, CHAT-9).

use crate::access::Level;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    /// Which option.
    Answered(usize),
    /// Nobody answered in time, and what was announced for that case applies.
    Expired,
    Withdrawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It was over already. Only the first answer counts.
    Closed,
    NoSuchOption,
    /// Others were asked by name.
    NotAsked,
    NeedsWrite,
    /// A person has to confirm it with their own sign-in.
    NeedsPerson,
}

/// The state at `now`. A deadline that passed counts at once, noticed or not.
pub fn at(state: State, deadline: Option<u64>, now: u64) -> State {
    match (state, deadline) {
        (State::Open, Some(d)) if d <= now => State::Expired,
        _ => state,
    }
}

/// Who may answer, before looking at what they say.
#[derive(Clone, Copy, Debug)]
pub struct Answerer {
    pub level: Level,
    /// `None` when the decision names no one, otherwise whether it names them.
    pub named: Option<bool>,
    pub in_person: bool,
}

pub fn answer(
    state: State,
    deadline: Option<u64>,
    now: u64,
    options: usize,
    choice: usize,
    needs_person: bool,
    who: Answerer,
) -> Result<State, Refused> {
    if at(state, deadline, now) != State::Open {
        return Err(Refused::Closed);
    }
    match who.named {
        Some(false) => return Err(Refused::NotAsked),
        None if who.level < Level::Write => return Err(Refused::NeedsWrite),
        _ => {}
    }
    if who.level < Level::Read {
        return Err(Refused::NotAsked);
    }
    if needs_person && !who.in_person {
        return Err(Refused::NeedsPerson);
    }
    if choice >= options {
        return Err(Refused::NoSuchOption);
    }
    Ok(State::Answered(choice))
}

pub fn withdraw(state: State, deadline: Option<u64>, now: u64) -> Result<State, Refused> {
    match at(state, deadline, now) {
        State::Open => Ok(State::Withdrawn),
        _ => Err(Refused::Closed),
    }
}

/// Whether an option may be what happens when nobody answers. One that approves something may
/// not: silence is never approval. `approves` says so for each option.
pub fn may_be_default(approves: &[bool], option: usize) -> bool {
    option < approves.len() && !approves[option]
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn state() -> State {
        match kani::any::<u8>() % 4 {
            0 => State::Open,
            1 => State::Answered(kani::any()),
            2 => State::Expired,
            _ => State::Withdrawn,
        }
    }
    fn who() -> Answerer {
        let level = match kani::any::<u8>() % 4 {
            0 => Level::None,
            1 => Level::Read,
            2 => Level::Write,
            _ => Level::Manage,
        };
        Answerer { level, named: kani::any(), in_person: kani::any() }
    }

    /// LIFE-6. All cases of one step: nothing leaves answered, expired or withdrawn.
    #[kani::proof]
    fn only_an_open_decision_changes() {
        let (s, deadline, now, later) = (state(), kani::any(), kani::any(), kani::any());
        kani::assume(now <= later);
        if at(s, deadline, now) != State::Open {
            assert!(at(s, deadline, later) == at(s, deadline, now));
            assert!(answer(s, deadline, later, kani::any(), kani::any(), kani::any(), who()).is_err());
            assert!(withdraw(s, deadline, later).is_err());
        }
    }

    /// LIFE-6, ACC-13. All cases.
    #[kani::proof]
    fn an_answer_comes_from_someone_who_may_give_it() {
        let (w, person, options, choice) = (who(), kani::any(), kani::any(), kani::any());
        if let Ok(s) = answer(state(), kani::any(), kani::any(), options, choice, person, w) {
            assert!(s == State::Answered(choice) && choice < options);
            assert!(w.level >= Level::Read && w.named != Some(false));
            assert!(w.named == Some(true) || w.level >= Level::Write);
            assert!(!person || w.in_person);
        }
    }

    /// FAC-8. Limits: up to 6 options.
    #[kani::proof]
    fn silence_never_approves() {
        let approves: [bool; 6] = kani::any();
        let option: usize = kani::any();
        if may_be_default(&approves, option) {
            assert!(!approves[option]);
        }
    }
}
