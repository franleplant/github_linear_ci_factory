use kernel::record::index;
use kernel::*;
use rules::spot as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WorkRisk")]
pub enum Risk {
    Low,
    Medium,
    High,
}
impl From<Risk> for rule::Risk {
    fn from(r: Risk) -> Self {
        match r {
            Risk::Low => rule::Risk::Low,
            Risk::Medium => rule::Risk::Medium,
            Risk::High => rule::Risk::High,
        }
    }
}
/// The share of the work of each risk that is picked, in percent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SpotCheckShares")]
pub struct Shares {
    pub low: u8,
    pub medium: u8,
    pub high: u8,
}
impl From<Shares> for rule::Shares {
    fn from(s: Shares) -> Self {
        rule::Shares { low: s.low, medium: s.medium, high: s.high }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SpotCheckPolicy")]
pub struct Policy {
    /// The organization, a team or a repository.
    pub place: Scope,
    pub shares: Shares,
    pub version: u64,
    pub set_by: Author,
    pub set_at: u64,
}
impl Record for Policy {
    const TABLE: &'static str = "spot_policy";
    type Key = String;
    fn key(&self) -> String {
        self.place.0.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SpotCheckLook")]
pub struct Seen {
    pub by: Author,
    pub at: u64,
    /// They would have accepted it.
    pub accept: bool,
    pub why: String,
    /// They worked on it or answer for an agent that did, because nobody else could look.
    pub took_part: bool,
}
/// Work that ended without a person having looked at it, picked or not.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SpotCheck")]
pub struct Check {
    /// Such as `pull:12` or `ticket:k3f9`.
    pub subject: String,
    /// Which end of it, such as the commit that was merged.
    pub version: String,
    pub place: Scope,
    pub risk: Risk,
    /// The agents that did it.
    pub agents: BTreeSet<String>,
    pub at: u64,
    /// The share that was picked for this risk then, in percent.
    pub share: u8,
    /// From 0 to 9,999. It was picked if that is below 100 times the share.
    pub draw: u16,
    pub picked: bool,
    /// Proof of the draw: which key of the server signed `text`, and the signature. The draw is the first four
    /// bytes of its SHA-256, as a number, modulo 10,000.
    pub key: String,
    pub signature: String,
    pub text: String,
    /// The person who was asked to look, if there is someone.
    pub asked: Option<String>,
    pub seen: Option<Seen>,
}
impl Check {
    pub fn id(&self) -> String {
        format!("{}@{}", self.subject, self.version)
    }
}
impl Record for Check {
    const TABLE: &'static str = "spot_check";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.subject.clone(), self.version.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let latest = u64::MAX - self.at;
        let mut all = vec![index("latest", (latest,))];
        if self.picked && self.seen.is_none() {
            all.push(index("open", (latest,)));
            all.extend(self.asked.iter().map(|a| index("asked", (a, latest))));
        }
        all.extend(self.agents.iter().map(|a| index("agent", (a, latest))));
        all
    }
}

/// Work that just ended without a person having looked at it.
pub struct Work {
    pub subject: String,
    pub version: String,
    pub place: Scope,
    pub risk: Risk,
    pub agents: BTreeSet<String>,
}
type Signed = Result<(String, [u8; 64]), Fault>;
/// Where work ends. `crates/app` fills it in.
pub struct Sources {
    pub wants: fn(&View, &Event) -> Result<bool, Fault>,
    pub ended: fn(&View, &Event) -> Result<Option<Work>, Fault>,
    /// Everyone who worked on it or decided about it, apart from the agents.
    pub part: fn(&View, subject: &str) -> Result<BTreeSet<String>, Fault>,
    /// Signs in the name of the server: the key it used, and the signature.
    pub sign: fn(&View, &[u8]) -> Signed,
}
