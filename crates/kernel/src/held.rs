//! What holds an agent (LIFE-8). Every cause is kept, also when the agent is paused already, and it
//! works again only when none is left. That its sponsor left, or that an agent which counts for it is
//! held itself, is worked out each time and not kept here.

use crate::access::{Author, Member, Scope};
use crate::op::{Fault, RefusalCode};
use crate::record::Record;
use crate::tx::{State, Tx, View};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One cause for which an agent is paused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AgentHold {
    pub agent: String,
    /// What it is known by: `hand` and who did it, or the name that the area gives it that holds it.
    pub cause: String,
    pub why: String,
    pub by: Author,
    pub at: u64,
    /// A person set it, so only a person ends it, or the time that they set.
    pub by_person: bool,
    /// When whatever set it ends it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
}
impl AgentHold {
    /// Why, as a sentence that another can follow.
    pub fn reason(&self) -> String {
        let why = self.why.trim();
        if why.ends_with(['.', '!', '?']) { why.to_owned() } else { format!("{why}.") }
    }
}
impl Record for AgentHold {
    const TABLE: &'static str = "agent_hold";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.agent.clone(), self.cause.clone())
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
pub(crate) fn all(state: &State, agent: &str) -> Result<Vec<AgentHold>, Fault> {
    state.list::<AgentHold>(&(agent,))
}
impl View<'_> {
    /// Everything that was recorded as holding this agent itself.
    pub fn holds(&self, agent: &str) -> Result<Vec<AgentHold>, Fault> {
        all(self.state, agent)
    }
}
impl Tx<'_> {
    /// Whether the actor is a person who acts themselves.
    fn by_person(&self) -> Result<bool, Fault> {
        let me = self.actor();
        Ok(me.run.is_none() && self.state.get::<Member>(&me.member)?.is_some_and(|m| m.is_active_person()))
    }
    /// Notes a cause that holds an agent. Whether the actor may do that is up to the caller.
    pub fn hold_agent(&mut self, agent: &str, cause: &str, why: &str, until: Option<u64>) -> Result<(), Fault> {
        let by_person = self.by_person()?;
        let old = self.state.get::<AgentHold>(&(agent.to_owned(), cause.to_owned()))?;
        // It stays what the person said, with their name.
        if !by_person && rules::agents::hold_again(old.map(|o| o.by_person), by_person) {
            return Ok(());
        }
        let (by, at) = (self.actor().author(), self.now());
        let h = AgentHold { agent: agent.into(), cause: cause.into(), why: why.into(), by, at, by_person, until };
        self.as_system("a cause for which an agent is held, kept beside it", |tx| tx.put(&h))
    }
    /// Ends one cause. The agent works again once none is left. One that a person set ends only by a
    /// person, or when its time has come.
    pub fn let_agent_go(&mut self, agent: &str, cause: &str) -> Result<(), Fault> {
        let Some(h) = self.state.get::<AgentHold>(&(agent.to_owned(), cause.to_owned()))? else { return Ok(()) };
        if !rules::agents::may_end_pause(h.by_person, self.by_person()?, h.until.is_some_and(|u| self.now() >= u)) {
            return Err(Fault::refuse(
                RefusalCode::NeedsPerson,
                "A person paused this agent, so only a person can let it go on.",
            ));
        }
        self.as_system("a cause for which an agent is held, kept beside it", |tx| tx.remove(&h))
    }
}
