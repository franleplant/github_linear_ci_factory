//! Pausing one agent by hand (LIFE-8). It takes on nothing new, what it has under way waits, and so does
//! everything that it added or changed (CODE-18). It goes on when nothing holds it any more.

use crate::ops::{answers_for, member};
use crate::{event, operation};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Pause>().command::<Resume>().event::<Paused>().event::<LetGo>()
}
event!(Paused "agent.paused" "Someone paused an agent, or another cause for which it is paused was added." { agent: String });
event!(LetGo "agent.let_go" "A cause for which an agent was paused ended. It works again if that was the last one." { agent: String });

/// What a cause by hand is known by. Each person who pauses it adds one.
const HAND: &str = "hand:";

/// Whether the actor may pause an agent and let it go on: its sponsor, or whoever manages the organization.
pub fn may_pause(v: &View, m: &Member) -> Result<bool, Fault> {
    let itself = v.actor().member == m.id;
    Ok(m.active && !itself && (answers_for(v, m)? || v.level(&Scope::org())? >= Level::Manage))
}
fn allowed(v: &View, agent: &str) -> Result<Member, Fault> {
    let m = member(v, agent)?;
    if !m.active {
        return Err(Fault::conflict("This agent was removed."));
    }
    if !may_pause(v, &m)? {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            "Only the person who answers for this agent, or someone who manages the organization, can pause it or let it go on.",
        ));
    }
    Ok(m)
}
/// Pauses an agent for a cause that the calling area names. Whether the actor may is up to that area,
/// and so is ending it at the time that is set.
pub fn hold(tx: &mut Tx, agent: &str, cause: &str, why: &str, until: Option<u64>) -> Result<(), Fault> {
    tx.hold_agent(agent, cause, why, until)?;
    tx.emit(&Scope::org(), &::access::model::subject(agent), &Paused { agent: agent.into() })
}
/// Ends that cause. What else holds the agent goes on holding it.
pub fn let_go(tx: &mut Tx, agent: &str, cause: &str) -> Result<(), Fault> {
    tx.let_agent_go(agent, cause)?;
    tx.emit(&Scope::org(), &::access::model::subject(agent), &LetGo { agent: agent.into() })
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentPauseIn")]
pub struct PauseIn {
    pub agent: String,
    /// For whoever wonders why it does nothing.
    pub why: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentHeld")]
pub struct Held {
    pub agent: String,
    pub paused: bool,
    /// Everything that holds it itself. It goes on when all of it is over.
    pub holds: Vec<AgentHold>,
}
fn held(v: &View, m: &Member) -> Result<Held, Fault> {
    Ok(Held { agent: m.id.clone(), paused: v.is_paused(m)?, holds: v.holds(&m.id)? })
}
operation!(Pause: PauseIn => Held, "agents.pause", "Pause agent", "Stops one agent until a person lets it go on. It starts nothing new and can do nothing here, its runs wait with their machines held still for up to two hours, and so do the agents and workflows that it added. If it works in a program of its own, that program does not stop.");
impl Command for Pause {
    fn run(tx: &mut Tx, i: PauseIn) -> Result<Held, Fault> {
        let m = allowed(tx, &i.agent)?;
        let why = i.why.trim();
        if why.is_empty() || why.len() > 1_000 {
            return Err(Fault::invalid("Say in up to 1,000 characters why, for whoever wonders why it does nothing."));
        }
        let cause = format!("{HAND}{}", tx.actor().member);
        hold(tx, &m.id, &cause, why, None)?;
        held(tx, &m)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentResumeIn")]
pub struct ResumeIn {
    pub agent: String,
}
operation!(Resume: ResumeIn => Held, "agents.resume", "Let agent go on", "Ends every pause of this agent that someone set by hand. If something else holds it, such as nobody answering for it or an agent that added it, it stays paused, and the answer says so.", NEEDS_PERSON);
impl Command for Resume {
    fn run(tx: &mut Tx, i: ResumeIn) -> Result<Held, Fault> {
        let m = allowed(tx, &i.agent)?;
        let mine: Vec<AgentHold> = tx.holds(&m.id)?.into_iter().filter(|h| h.cause.starts_with(HAND)).collect();
        if mine.is_empty() {
            return Err(Fault::conflict(
                "Nobody paused this agent by hand. Its page says what holds it, if anything does.",
            ));
        }
        for h in mine {
            let_go(tx, &m.id, &h.cause)?;
        }
        held(tx, &m)
    }
}
