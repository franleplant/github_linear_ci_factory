//! First use (NAV-10): what a new organization can begin with, and a sample project that shows each
//! area with real content. What is in the sample is for the app to say, because it is of all areas.

use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "SampleState")]
pub enum State {
    Making,
    Ready,
    Removing,
    /// It is gone. It can be made again.
    Removed,
    Failed {
        why: String,
    },
}
/// The sample project of an organization. Everything in it is made by ordinary operations, one after
/// the other, so it is as real as anything else there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SampleProject")]
pub struct Sample {
    pub state: State,
    pub by: Author,
    pub at: u64,
    /// How many steps are done.
    pub step: usize,
    /// What was made, by what it is in the sample: `repo`, `pull`, `ticket`, `channel` and so on.
    pub made: BTreeMap<String, String>,
    /// Whoever asked for it did so signed in, and not through a program. Then the repository accepts
    /// what the sample's agent reports, which only a person can decide.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_person: bool,
}
impl Record for Sample {
    const TABLE: &'static str = "sample_project";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
impl Sample {
    pub fn moves(&self) -> bool {
        matches!(self.state, State::Making | State::Removing)
    }
}

/// What the organization has already, as far as whoever asks can see.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FirstUseHas")]
pub struct Has {
    pub team: bool,
    /// A repository besides the one of the sample.
    pub repository: bool,
    /// A model provider, which agents that work here need.
    pub provider: bool,
    pub agent: bool,
    /// Any change was merged here, also in the sample. Those that an import brought do not count.
    pub merged: bool,
    /// An agent made one of the changes that were merged here, also in the sample.
    #[serde(default)]
    pub merged_from_agent: bool,
    /// Somebody besides whoever asks.
    #[serde(default)]
    pub others: bool,
    /// A repository besides the one of the sample, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// An import that brought code which nobody accepted, so agents that read it can change nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_accept: Option<String>,
    /// A workflow is on that belongs to a repository, so changes there are tested.
    #[serde(default)]
    pub checks: bool,
    /// A machine is attached, and its runner program was started. Without one nothing is tested, and
    /// no agent touches code.
    #[serde(default)]
    pub machine: bool,
    /// The agent that begins when it is given a ticket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builder: Option<String>,
    /// The newest run of the workflow in which that agent works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The newest open pull request by an agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<u64>,
}
/// Given by the app.
pub struct Look(pub fn(&View, sample: Option<&Sample>) -> Result<Has, Fault>);

#[derive(Serialize, JsonSchema)]
#[schemars(rename = "SampleChanged")]
pub struct Changed {
    pub ready: bool,
}
impl EventType for Changed {
    const KIND: &'static str = "sample.changed";
    const ABOUT: &'static str = "The sample project was made, or removed.";
}

pub(crate) fn register(r: Registry) -> Registry {
    r.event::<Changed>().query::<Get>().command::<Make>().command::<Remove>()
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StartIn")]
pub struct GetIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FirstUse")]
pub struct FirstUse {
    pub has: Has,
    pub sample: Option<Sample>,
    /// Whether you can make a sample project, and remove it.
    pub yours: bool,
}
operation!(Get: GetIn => FirstUse, "start.get", "First steps", "What a new organization has already, and its sample project, if there is one.");
impl Query for Get {
    fn run(v: &View, _: GetIn) -> Result<FirstUse, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let sample = v.get::<Sample>(&())?;
        let has = (v.service::<Look>()?.0)(v, sample.as_ref())?;
        Ok(FirstUse { has, sample, yours: v.level(&Scope::org())? >= Level::Manage })
    }
}

operation!(Make: GetIn => Sample, "start.make_sample", "Make sample project", "Makes a small project with real content in each area: a repository, tickets, a pull request by an agent with evidence, a channel, a decision and a document. It has a team of its own, and can be removed again.");
impl Command for Make {
    fn run(tx: &mut Tx, _: GetIn) -> Result<Sample, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        only_a_person(tx)?;
        let mut made = BTreeMap::new();
        if let Some(s) = tx.get::<Sample>(&())? {
            match s.state {
                State::Removed => made = s.made,
                // What was made stays, and it goes on from there.
                State::Failed { .. } => {
                    let s = Sample { state: State::Making, in_person: s.in_person && tx.actor().in_person, ..s };
                    tx.put(&s)?;
                    tx.emit(&Scope::org(), "sample", &Changed { ready: false })?;
                    return Ok(s);
                }
                _ => {
                    return Err(Fault::conflict(
                        "There is a sample project already. Remove it first to make a new one.",
                    ));
                }
            }
        }
        let (by, in_person) = (tx.actor().author(), tx.actor().in_person);
        let s = Sample { state: State::Making, by, at: tx.now(), step: 0, made, in_person };
        tx.put(&s)?;
        tx.emit(&Scope::org(), "sample", &Changed { ready: false })?;
        Ok(s)
    }
}
operation!(Remove: GetIn => Sample, "start.remove_sample", "Remove sample project", "Deletes the repository of the sample, cancels its tickets, and puts its channel and document away. Its team stays, empty.", DESTRUCTIVE);
impl Command for Remove {
    fn run(tx: &mut Tx, _: GetIn) -> Result<Sample, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        only_a_person(tx)?;
        let s = tx.get::<Sample>(&())?.filter(|s| s.state != State::Removed);
        let s = s.ok_or_else(|| Fault::not_found("sample project"))?;
        if s.moves() {
            return Err(Fault::conflict("The sample project is still being worked on. Wait a moment."));
        }
        // Whoever removes it answers for that, and need not be who made it.
        let s = Sample { state: State::Removing, by: tx.actor().author(), step: 0, ..s };
        tx.put(&s)?;
        tx.emit(&Scope::org(), "sample", &Changed { ready: false })?;
        Ok(s)
    }
}
/// It is then made in the name of whoever asked, who has to be able to answer for an agent.
fn only_a_person(tx: &Tx) -> Result<(), Fault> {
    let me = tx.get::<Member>(&tx.actor().member)?;
    if me.is_some_and(|m| !m.is_agent()) && tx.actor().run.is_none() {
        return Ok(());
    }
    Err(Fault::refuse(
        RefusalCode::Forbidden,
        "A person has to ask for this, because the sample is made in their name.",
    ))
}
