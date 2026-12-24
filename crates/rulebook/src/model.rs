use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A rule in plain words, for people who decide about it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleReads")]
pub struct Reads {
    /// What it is about, such as "Branch main".
    pub title: String,
    /// What it asks for, one thing in each sentence.
    pub says: Vec<String>,
    /// Where in Plumbline it is set.
    pub address: String,
}

/// What stands behind a rule that an area keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleRecord")]
pub struct Rule {
    /// Its kind, and which one, such as `branch_rule:k3f9a`.
    pub id: String,
    pub place: Scope,
    /// Every version, the one in force last.
    pub steps: Vec<Step>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleStep")]
pub struct Step {
    pub version: u64,
    /// None if it was brought in from elsewhere without one.
    pub reason: Option<String>,
    pub proposed_by: Author,
    /// The person who agreed, who can be the same.
    pub agreed_by: String,
    /// Milliseconds since 1970.
    pub at: u64,
    /// This ended the rule.
    pub removed: bool,
}
impl Rule {
    pub fn subject(&self) -> String {
        format!("rule:{}", self.id)
    }
    pub fn last(&self) -> Option<&Step> {
        self.steps.last()
    }
    /// The version in force, if it is.
    pub fn in_force(&self) -> Option<u64> {
        self.last().filter(|s| !s.removed).map(|s| s.version)
    }
}
impl Record for Rule {
    const TABLE: &'static str = "rulebook_rule";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleProposalState")]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    Open,
    /// It is a rule now.
    Agreed,
    /// It was a proposal to end a rule, and that rule ended.
    CarriedOut,
    Declined,
    /// Taken back, or the rule it would change is another one by now.
    Dropped,
}
/// A rule that someone would like. It binds nobody.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleProposal")]
pub struct Proposal {
    pub id: String,
    pub place: Scope,
    /// Goes up by one with each change to the text.
    pub version: u64,
    /// The operation that sets it, and what it takes.
    pub op: String,
    pub input: Value,
    pub reason: String,
    /// The rule that it changes, and the version of it that the text was written for.
    pub rule: Option<String>,
    pub written_for: Option<u64>,
    pub by: Author,
    pub at: u64,
    pub state: ProposalState,
    /// Who closed it, and what they said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<Closed>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleProposalClosed")]
pub struct Closed {
    pub by: Author,
    pub at: u64,
    pub reason: String,
}
impl Proposal {
    pub fn subject(&self) -> String {
        format!("rule_proposal:{}", self.id)
    }
}
impl Record for Proposal {
    const TABLE: &'static str = "rulebook_proposal";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("state", (self.state == ProposalState::Open, u64::MAX - self.at, &self.id))];
        all.extend(self.rule.iter().map(|r| index("rule", (r, u64::MAX - self.at, &self.id))));
        all
    }
}

/// Someone does not see why a rule is there, or thinks that it is wrong.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleQuestion")]
pub struct Question {
    pub id: String,
    pub rule: String,
    pub place: Scope,
    pub text: String,
    pub by: Author,
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Closed>,
}
impl Record for Question {
    const TABLE: &'static str = "rulebook_question";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.rule.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {$(
        #[derive(Serialize, JsonSchema)]
        pub struct $name { $(pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
        }
    )+};
}
events! {
    RuleChanged "rule.changed" "A person set, changed, confirmed or ended a rule." { rule: String, version: u64, ended: bool }
    RuleProposed "rule.proposed" "Someone proposed a rule, or changed the text of a proposal. It binds nobody yet." { proposal: String, version: u64 }
    ProposalClosed "rule.proposal_closed" "A proposed rule was agreed to, declined or dropped." { proposal: String, agreed: bool }
    RuleQuestioned "rule.questioned" "Someone asked about a rule, or was answered." { rule: String, question: String, answered: bool }
}
