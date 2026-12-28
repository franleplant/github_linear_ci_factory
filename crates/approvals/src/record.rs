//! How a kind of step went so far for one agent, and what that speaks for (FAC-35): the changes that were
//! merged and how they turned out, and what people answered when it asked first. It only proposes. A person
//! decides, and the record counts anew from there.

use crate::agent::{Stand, Stands, Ways};
use crate::model::*;
use crate::steps::STEP;
use kernel::*;
use rules::freedom as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The latest pieces of work, and answers, that are looked at.
pub const COUNTED: usize = 1_000;
/// How many of those that went badly are named.
const NAMED: usize = 5;

/// A merged change, and since when it is known to have been a bad one.
pub struct TurnedOut {
    pub subject: String,
    pub at: u64,
    pub bad_at: Option<u64>,
}
/// How one kind of step went, since someone last decided it for this agent, and since the agent is what it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StepRecord {
    /// Changes that it had a part in and that merged. Only for merging.
    pub merged: u32,
    /// Of those, how many were taken back, brought a fault, or were not accepted by someone who looked.
    pub bad: u32,
    /// The latest of the bad ones, such as `pull:12`.
    pub over: Vec<String>,
    /// How often a person approved it when the agent asked.
    pub approved: u32,
    pub refused: u32,
    /// What the record speaks for, if that is not how it is now: `asks` or `alone`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub propose: Option<Stand>,
}
/// What one agent did and was answered, as far as the reader can see it.
pub(crate) struct SoFar {
    same_since: u64,
    changes: Vec<TurnedOut>,
    answers: Vec<Approval>,
}
impl SoFar {
    pub fn of(v: &View, agent: &str) -> Result<Self, Fault> {
        let ways = *v.service::<Ways>()?;
        let changes = (ways.changes)(v, agent)?;
        let mut answers = v.by::<Approval>("action", &(agent,), None, COUNTED)?.items;
        answers.retain(|a| !a.tells && a.answer.is_some());
        let nothing = changes.is_empty() && answers.is_empty();
        let same_since = if nothing {
            0
        } else {
            v.as_system("since when an agent is what it is, which everyone may know", |v| (ways.same_since)(v, agent))?
        };
        Ok(Self { same_since, changes, answers })
    }
    /// `decided` is when someone last decided each step.
    pub fn record(&self, s: &Stands, decided: &BTreeMap<String, u64>) -> Option<StepRecord> {
        let since = decided.get(&format!("{STEP}{}", s.kind.name)).copied().unwrap_or_default().max(self.same_since);
        let mut r = StepRecord::default();
        if s.kind.name == "merge" {
            // A change from before that turned out badly since is news as well.
            for c in self.changes.iter().filter(|c| c.at.max(c.bad_at.unwrap_or_default()) >= since) {
                r.merged += 1;
                if c.bad_at.is_some() {
                    r.bad += 1;
                    r.over.push(c.subject.clone());
                }
            }
            r.over.truncate(NAMED);
        }
        for a in &self.answers {
            let is_later = a.answer.as_ref().is_some_and(|x| x.at >= since);
            if !is_later || !a.would.iter().any(|w| s.kind.events.contains(&w.event.as_str())) {
                continue;
            }
            match a.state {
                State::Approved | State::Used => r.approved += 1,
                State::Refused => r.refused += 1,
                State::Waiting | State::Lapsed => {}
            }
        }
        if r == StepRecord::default() {
            return None;
        }
        let done = rule::Record { ended: r.merged, bad: r.bad };
        let asked = rule::Record { ended: r.approved + r.refused, bad: r.refused };
        r.propose = match (rule::step(done, asked), s.stand) {
            (rule::Says::Less, Stand::Alone) => Some(Stand::Asks),
            // A rule for everyone in a place is not about this agent.
            (rule::Says::More, Stand::Asks) if s.own => Some(Stand::Alone),
            _ => None,
        };
        Some(r)
    }
}
