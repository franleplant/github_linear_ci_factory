use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// Which operations need a person's approval at a place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ApprovalPolicy")]
pub struct Policy {
    /// `org` for everywhere, or a place such as `repo:k3f9a`.
    pub place: Scope,
    /// Names such as `pulls.merge`, `chat.*` for a whole area, or `step:publish` for a kind of step.
    pub operations: BTreeSet<String>,
    /// Goes up by one with each change.
    pub version: u64,
}
impl Policy {
    /// As the rule book knows it.
    pub fn rule(place: &Scope) -> String {
        format!("approval_policy:{}", place.0)
    }
}
/// Whether a rule names an operation, or a step that was taken with it.
pub(crate) fn names(rule: &BTreeSet<String>, operation: &str, happened: &[Event]) -> bool {
    let area = operation.split_once('.').map_or(operation, |(a, _)| a);
    rule.contains(operation)
        || rule.contains(&format!("{area}.*"))
        || rule.iter().any(|o| crate::steps::named(o).is_some_and(|k| k.is_in(happened)))
}
impl Record for Policy {
    const TABLE: &'static str = "approval_policy";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.place.0.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ApprovalState")]
pub enum State {
    /// Nobody has answered yet.
    Waiting,
    /// It may be done once.
    Approved,
    Refused,
    /// It was done.
    Used,
    /// Nobody answered in time, what it was about changed, or it was approved and not done in time.
    Lapsed,
}
impl From<State> for rules::approval::State {
    fn from(s: State) -> Self {
        match s {
            State::Waiting => Self::Waiting,
            State::Approved => Self::Approved,
            State::Refused => Self::Refused,
            State::Used => Self::Used,
            State::Lapsed => Self::Lapsed,
        }
    }
}

/// One thing that would happen.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WouldHappen")]
pub struct Would {
    /// The event, such as `ticket.closed`.
    pub event: String,
    /// What it would happen to, such as `ticket:k3f9`. None for something new.
    pub to: Option<String>,
    /// The last change to that when this was asked. If it changes after that, the approval lapses.
    pub version: u64,
}

/// A request to do one thing, and what a person said to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Approval")]
pub struct Approval {
    pub id: String,
    /// Where it would happen, or `org`.
    pub place: Scope,
    /// The rules that ask for it, as in `rules.get`.
    pub rules: Vec<String>,
    pub operation: String,
    /// What the operation would be given. What may be a secret is replaced by dots.
    pub input: Value,
    /// Identifies the operation with all of its input.
    pub action: String,
    pub would: Vec<Would>,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    pub state: State,
    /// The question that people were asked. No other one counts as an answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    /// It is about telling others what came from `place`, and not about a rule (FAC-27). Whoever can
    /// read that place can approve it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tells: bool,
    /// Who answered, when and why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answered>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ApprovalAnswer")]
pub struct Answered {
    pub by: String,
    pub at: u64,
    pub comment: String,
}
impl Approval {
    pub fn subject(&self) -> String {
        format!("approval:{}", self.id)
    }
}
impl Record for Approval {
    const TABLE: &'static str = "approval";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![
            index("action", (&self.by.member, &self.action, u64::MAX - self.at, &self.id)),
            index("open", (self.state != State::Waiting, u64::MAX - self.at, &self.id)),
        ]
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {$(
        #[derive(Serialize, JsonSchema)]
        pub struct $name { $(pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
            const AUDITED: bool = true;
        }
    )+};
}
events! {
    PolicySet "approval.policy_set" "A person changed which actions need an approval." { place: Scope, version: u64 }
    AsksFirstSet "approval.agent_set" "A person changed what one agent has to ask for before it does it." { agent: String, version: u64 }
    NewAskFirstSet "approval.new_agents_set" "A person changed what a new agent has to ask for before it does it." { version: u64 }
    ApprovalAsked "approval.asked" "Something needs a person's approval before it is done." { approval: String, operation: String, run: Option<String> }
    ApprovalAnswered "approval.answered" "A person approved or refused one action, or the request lapsed." { approval: String, state: State }
    ApprovalUsed "approval.used" "An approved action was done. The approval does not count again." { approval: String }
}
