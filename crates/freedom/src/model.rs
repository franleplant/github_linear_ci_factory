use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How much can go wrong with a piece of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "FreedomRisk")]
pub enum Risk {
    Low,
    Medium,
    High,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "FreedomWork")]
pub enum Work {
    /// Changes that merged.
    Change,
    /// Tickets that it closed.
    Ticket,
}
/// One piece of an agent's work that is over, and what became of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FreedomOutcome")]
pub struct Outcome {
    pub agent: String,
    pub subject: String,
    pub place: Scope,
    pub work: Work,
    pub risk: Risk,
    /// The version of the agent that did it. Absent if it works in a program of its own.
    pub version: Option<u64>,
    pub at: u64,
    pub reverted_at: Option<u64>,
    /// A person looked at it afterwards, and whether they would have accepted it.
    pub looked: Option<bool>,
    pub looked_at: Option<u64>,
    /// Since when someone says that it brought a fault. No policy counts this, because it is not what a
    /// person agreed to there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brought_at: Option<u64>,
}
impl Outcome {
    /// When it last turned out badly.
    pub fn bad_at(&self) -> Option<u64> {
        let disliked = self.looked_at.filter(|_| self.looked == Some(false));
        [self.reverted_at, disliked, self.brought_at].into_iter().flatten().max()
    }
}
impl Record for Outcome {
    const TABLE: &'static str = "agent_outcome";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.subject.clone(), self.agent.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("agent", (&self.agent, u64::MAX - self.at, &self.subject))];
        // The place is part of it, so that a policy counts only what happened where it holds.
        let bad = self.reverted_at.into_iter().chain(self.looked_at.filter(|_| self.looked == Some(false))).max();
        all.extend(bad.map(|at| index("bad", (&self.agent, &self.place.0, u64::MAX - at, &self.subject))));
        all
    }
}

/// How an agent stands with one policy: whether it fell outside, and up to when a person agreed to what it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FreedomStanding")]
pub struct Standing {
    pub policy: String,
    pub agent: String,
    pub place: Scope,
    /// It fell outside, and nobody gave it back.
    #[serde(default)]
    pub lost: Option<Lost>,
    /// A person last put it, as it was then, inside.
    #[serde(default)]
    pub given: Option<Given>,
    /// Since when its model, instructions or tools are others than those a person agreed to, if one has
    /// not looked since.
    #[serde(default)]
    pub changed: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FreedomLostWhy")]
pub struct Lost {
    pub at: u64,
    /// Whoever took it. Absent if its results did.
    pub by: Option<Author>,
    pub why: String,
    /// The work that led to it.
    pub over: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FreedomGivenWhy")]
pub struct Given {
    pub at: u64,
    pub by: Author,
    pub why: String,
}
impl Record for Standing {
    const TABLE: &'static str = "agent_standing";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.agent.clone(), self.policy.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// A policy that lets agents do something without a person, as far as this area has to know it.
#[derive(Clone, Debug, PartialEq)]
pub struct Terms {
    pub policy: String,
    pub place: Scope,
    /// Such as "Merging into main of shop".
    pub title: String,
    /// The page where it is set.
    pub address: String,
    /// It does something, and does not only report.
    pub on: bool,
    pub work: Work,
    /// Up to which risk.
    pub risk: Risk,
    /// When a person last agreed to its text.
    pub set_at: u64,
    pub most_reverted: Option<u32>,
    pub most_disliked: Option<u32>,
    pub days: u32,
    pub holds_meanwhile: bool,
}
/// A stretch of versions of an agent with the same model, instructions and tools.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FreedomEra")]
pub struct Era {
    pub first: u64,
    pub last: u64,
    /// Since when it was so.
    pub at: u64,
}
type Asking = Result<Option<(String, Value)>, Fault>;
/// What this area does not know itself. `crates/app` fills it in. All are read as the system.
#[derive(Clone, Copy)]
pub struct Ways {
    /// The policies in a place that hold for what this agent does.
    pub policies: fn(&View, &Scope, &str) -> Result<Vec<Terms>, Fault>,
    /// What it was, the latest first. Empty for an agent that works in a program of its own.
    pub eras: fn(&View, &str) -> Result<Vec<Era>, Fault>,
    /// The operation and input that would let this agent do such work without a person, for one to agree to.
    pub more: fn(&View, &Scope, &str, Work, Risk) -> Asking,
}
