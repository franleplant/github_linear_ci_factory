//! Changes that wait for the review of agents, and for no person (PLAN-7). An agent that was asked may
//! never come, so whoever counts on it has to hear that nothing happens.

use ::pulls::count::would_count;
use ::pulls::model::Review;
use ::pulls::ready::{Asking, Waits, standing};
use ::pulls::{Pull, State};
use kernel::*;

/// Agents that were asked to review a change and have not yet.
pub struct ByAgents {
    /// When the last of them was asked.
    pub since: u64,
}
impl ByAgents {
    /// Whether it was so long ago that nobody should count on it any more.
    pub fn is_late(&self, now: u64) -> bool {
        now.saturating_sub(self.since) >= rules::plan::SILENT
    }
}

/// The members who were asked to review it and have not done so since, with when they were asked.
pub fn still_to_review(v: &View, p: &Pull) -> Result<Vec<(String, u64)>, Fault> {
    let given = v.list::<Review>(&(p.id,), None, usize::MAX)?.items;
    let waits = p.reviewers.iter().filter_map(|a| match &a.who {
        Subject::Member(m) if !given.iter().any(|r| r.by.member == *m && r.at >= a.at) => Some((m.clone(), a.at)),
        _ => None,
    });
    Ok(waits.collect())
}

/// Nothing if a person has to do something: one was asked, the approval of an agent would not do, or there
/// are enough of them.
pub fn waits(v: &View, p: &Pull) -> Result<Option<ByAgents>, Fault> {
    let has_team = p.reviewers.iter().any(|a| matches!(a.who, Subject::Team(_)));
    if p.state != State::Open || p.needs_work || has_team || !p.owners_asked.is_empty() {
        return Ok(None);
    }
    let mut last = None;
    for (who, at) in still_to_review(v, p)? {
        let Some(m) = v.get::<Member>(&who)? else { continue };
        if !m.is_agent() {
            return Ok(None);
        }
        if m.active && would_count(v, p, &Author { member: who, client: None, run: None })?.is_ok() {
            last = last.max(Some(at));
        }
    }
    let Some(since) = last else { return Ok(None) };
    // With enough approvals, what is left is not theirs to do.
    let missing = standing(v, p, &Asking::default())?.items;
    Ok(missing.iter().any(|i| matches!(i.waits, Waits::Reviewers)).then_some(ByAgents { since }))
}

/// For the goals that a change serves. See `tickets::standing::ByAgents`.
pub fn for_goals(v: &View, pull: &str) -> Result<Option<u64>, Fault> {
    let Ok(id) = pull.parse::<u64>() else { return Ok(None) };
    let Some(p) = v.get::<Pull>(&id)? else { return Ok(None) };
    Ok(waits(v, &p)?.map(|w| w.since))
}
