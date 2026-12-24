use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Where a correction is kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeptAt {
    /// What the agent remembers from task to task.
    Memory,
    /// What the agent is told before every task.
    Instructions,
    /// The guidance of a repository, for everyone who works there.
    Guidance { repo: String, path: String },
    /// A rule that Plumbline enforces, by the proposal for it. Propose that with `rules.propose` first.
    Rule { proposal: String },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Kept {
    pub at: KeptAt,
    /// The person who agreed.
    pub by: Author,
    pub when: u64,
    /// The pull request that brings it into the repository, as `pull:12`.
    pub through: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CorrectionEnded")]
pub struct Ended {
    pub by: Author,
    pub at: u64,
    pub why: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Correction {
    pub id: String,
    /// The agent that was corrected.
    pub agent: String,
    /// What it was corrected about, such as `pull:12`, `run:k3f9` or `message:k3f9`.
    pub about: String,
    /// Where that is. Only those who can read it see the correction.
    pub place: Scope,
    /// The run that was corrected, if it is known.
    pub run: Option<String>,
    /// What should hold from now on, exactly as the agent will read it.
    pub text: String,
    pub by: Author,
    pub at: u64,
    /// Whoever said it cannot change anything there, so it is only a proposal from outside.
    pub untrusted: bool,
    /// An earlier correction that says much the same, and holds.
    pub again: Option<String>,
    pub kept: Option<Kept>,
    pub ended: Option<Ended>,
}
impl Correction {
    pub fn subject(&self) -> String {
        format!("correction:{}", self.id)
    }
}
impl Record for Correction {
    const TABLE: &'static str = "correction";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let latest = u64::MAX - self.at;
        vec![index("latest", (latest,)), index("agent", (&self.agent, latest)), index("about", (&self.about, latest))]
    }
}

/// A run began with a correction in what it was told.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Given {
    pub run: String,
    pub correction: String,
    pub at: u64,
}
impl Record for Given {
    const TABLE: &'static str = "correction_given";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.correction.clone())
    }
    /// Nobody reads it there. It is shown with the correction and with the run.
    fn scope(&self) -> Scope {
        Scope("corrections".into())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("correction", (&self.correction, u64::MAX - self.at))]
    }
}

/// What an agent was corrected about.
pub struct Work {
    pub agent: String,
    pub place: Scope,
    pub run: Option<String>,
}
/// How a run began.
pub struct Start {
    pub run: String,
    pub agent: String,
    /// All that it was told before its task.
    pub told: String,
}
/// Whether a correction is where it was put.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// It waits for its pull request to merge, or for its rule to be agreed to.
    Waits,
    Holds,
    /// Someone took it out there, or its pull request or rule was declined.
    Gone,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CorrectionChoice")]
pub struct Choice {
    pub at: KeptAt,
    /// The agents that will read it from then on, as far as you know them.
    pub reaches: BTreeSet<String>,
    /// You may decide this.
    pub may: bool,
}
type Changed = Result<Option<String>, Fault>;
/// Where corrections can be kept. `crates/app` fills it in.
pub struct Places {
    /// The work of an agent behind an object, if the actor can read it.
    pub work: fn(&View, about: &str) -> Result<Option<Work>, Fault>,
    /// Where it can be kept, the narrowest first.
    pub choices: fn(&View, &Correction) -> Result<Vec<Choice>, Fault>,
    /// Puts it there as the actor, whose rights there decide. Gives the pull request that brings it, if one does.
    pub keep: fn(&mut Tx, &Correction, &KeptAt) -> Result<Option<String>, Fault>,
    /// Puts another text in its place there, or nothing.
    pub change: fn(&mut Tx, &Correction, &Kept, Option<&str>) -> Changed,
    pub stands: fn(&View, &Correction, &Kept) -> Result<Standing, Fault>,
    /// The run that began with this event, if it did.
    pub start: fn(&View, &Event) -> Result<Option<Start>, Fault>,
}
