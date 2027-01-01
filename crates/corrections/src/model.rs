use crate::belief::{PutRight, Resting, RestsOnIt};
use crate::earlier::{Found, Look};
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
    /// Here, for every agent in a team or in one inside it, wherever it runs.
    Team,
    /// Here, for every agent of the organization.
    Everyone,
    /// A rule that Plumbline enforces, by the proposal for it. Propose that with `rules.propose` first.
    Rule { proposal: String },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Kept {
    pub at: KeptAt,
    /// The team, if it is for one.
    #[serde(default)]
    pub team: Option<String>,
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
    /// What it was corrected about, such as `pull:12`, `run:k3f9`, `message:k3f9` or `flag:k3f9`.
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
    /// What the agent had taken for granted and is wrong, in its words, if that is what was corrected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guess: Option<String>,
    pub kept: Option<Kept>,
    pub ended: Option<Ended>,
}
impl Correction {
    pub fn subject(&self) -> String {
        format!("correction:{}", self.id)
    }
    /// Kept for a team or for everyone, and so told to each of its agents.
    pub fn is_for_many(&self) -> bool {
        self.kept.as_ref().is_some_and(|k| matches!(k.at, KeptAt::Team | KeptAt::Everyone))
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
        let mut all = vec![
            index("latest", (latest,)),
            index("agent", (&self.agent, latest)),
            index("about", (&self.about, latest)),
        ];
        // Those that hold for many, by the team. No team stands for everyone.
        match self.kept.as_ref().filter(|_| self.ended.is_none()).map(|k| (&k.at, k.team.as_deref())) {
            Some((KeptAt::Team, Some(team))) => all.push(index("many", (team, &self.id))),
            Some((KeptAt::Everyone, _)) => all.push(index("many", ("", &self.id))),
            _ => {}
        }
        all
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

/// An agent was told a correction that holds for many.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Told {
    pub correction: String,
    pub agent: String,
    /// The last time, if its text changed or it ended since.
    pub at: u64,
}
impl Record for Told {
    const TABLE: &'static str = "correction_told";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.correction.clone(), self.agent.clone())
    }
    /// Nobody reads it there. It is shown with the correction.
    fn scope(&self) -> Scope {
        Scope("corrections".into())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("agent", (&self.agent, u64::MAX - self.at))]
    }
}

/// A finished ticket or a merged change is done again because of a correction. A change is not offered again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Repaired {
    pub correction: String,
    /// Such as `pull:12` or `ticket:k3f9`.
    pub about: String,
    /// Where that happens.
    pub ticket: String,
    pub by: Author,
    pub at: u64,
}
impl Record for Repaired {
    const TABLE: &'static str = "correction_repaired";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.correction.clone(), self.about.clone())
    }
    /// Nobody reads it there. It names a ticket that not everyone who sees the correction can see.
    fn scope(&self) -> Scope {
        Scope("corrections".into())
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
/// Something that a person asked an agent to change, in one sentence of theirs.
pub struct Asked {
    /// The change, such as `pull:12`.
    pub about: String,
    pub agent: String,
    pub at: u64,
    pub text: String,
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
    /// The team, if it is for one.
    #[serde(default)]
    pub team: Option<String>,
    /// The agents that will read it from then on, as far as you know them.
    pub reaches: BTreeSet<String>,
    /// You may decide this.
    pub may: bool,
}
type Changed = Result<Option<String>, Fault>;
/// When something happened, if that is watched for.
type Times = Result<Option<Vec<u64>>, Fault>;
type Finished = Result<(Vec<crate::earlier::EarlierWork>, bool), Fault>;
/// Pairs of a merged change and the ticket in which it is repaired.
type Tickets = Result<Vec<(String, String)>, Fault>;
type Merged = fn(&View, &Correction, who: &BTreeSet<String>, since: u64, &Look) -> Result<Found, Fault>;
/// Where corrections can be kept. `crates/app` fills it in.
pub struct Places {
    /// The work of an agent behind an object, if the actor can read it.
    pub work: fn(&View, about: &str) -> Result<Option<Work>, Fault>,
    /// Where it can be kept, the narrowest first.
    pub choices: fn(&View, &Correction) -> Result<Vec<Choice>, Fault>,
    /// Puts it there as the actor, whose rights there decide. Gives the pull request that brings it, if one does.
    pub keep: fn(&mut Tx, &Correction, &KeptAt, team: Option<&str>) -> Changed,
    /// Puts another text in its place there, or nothing.
    pub change: fn(&mut Tx, &Correction, &Kept, Option<&str>) -> Changed,
    pub stands: fn(&View, &Correction, &Kept) -> Result<Standing, Fault>,
    /// When some agents did the same as what was corrected, if Plumbline watches for that.
    pub like: fn(&View, &Correction, &BTreeSet<String>) -> Times,
    /// What this person asked agents to change lately, the latest first, as far as the actor can read it.
    pub asked: fn(&View, person: &str) -> Result<Vec<Asked>, Fault>,
    /// The tickets that these agents finished since then, the latest first, as far as the actor can read them,
    /// and whether there are more.
    pub finished: fn(&View, who: &BTreeSet<String>, since: u64) -> Finished,
    /// The changes of these agents that merged since then, were made before they heard of it, and name the same.
    pub merged: Merged,
    /// Has merged changes repaired by the agents that made them. Gives the ticket of each.
    pub repair: fn(&mut Tx, &Correction, work: &[&str]) -> Tickets,
    /// Has a finished ticket done again, by the agent that had it, for this reason.
    pub redo: fn(&mut Tx, about: &str, why: &str) -> Result<(), Fault>,
    /// Whether the actor can open this finished ticket again.
    pub may_redo: fn(&View, about: &str) -> Result<bool, Fault>,
    /// Whether this ticket is done, if the actor can see it.
    pub is_done: fn(&View, ticket: &str) -> Result<Option<bool>, Fault>,
    /// Tells an agent something in the tasks that it is at. Whether it is at any.
    pub tell: fn(&mut Tx, agent: &str, text: &str) -> Result<bool, Fault>,
    /// The run that began with this event, if it did.
    pub start: fn(&View, &Event) -> Result<Option<Start>, Fault>,
    /// What was taken for granted in this work, as far as the actor may know it.
    pub believed: fn(&View, about: &str) -> Result<Vec<String>, Fault>,
    /// What takes the same for granted and nobody put right yet, this work first.
    pub resting: fn(&View, about: &str, guess: &str) -> Result<Resting, Fault>,
    /// Has all of this put right, each where it is, as the actor, whose rights there decide. Gives
    /// the ticket of each merged change.
    pub put_right: fn(&mut Tx, &Correction, &[RestsOnIt]) -> Tickets,
    /// Gives what was put right the new text in place of the old one, where the actor may write.
    pub reword: fn(&mut Tx, &Correction, &PutRight, new: &str) -> Result<(), Fault>,
    /// What became of it, if the actor can see it.
    pub came: fn(&View, &Correction, &PutRight) -> Result<Option<RestsOnIt>, Fault>,
    /// Whether the actor may be told that there is something here, without what.
    pub may_know_of: fn(&View, about: &str) -> Result<bool, Fault>,
}
