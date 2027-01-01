//! Retiring an agent (FAC-36, LIFE-8). Its access ends, what it had open goes to someone else, and
//! what it did stays on record under its name.

use crate::Areas;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What becomes of something open when its agent is retired.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LeftHow {
    /// It is assigned to whoever takes over, or to nobody.
    PassedOn,
    /// It stays open, and whoever takes over is asked to look at it.
    StaysOpen,
    /// It is stopped, and cleans up first.
    Stopped,
    /// Nobody has to answer it any more.
    Withdrawn,
    /// It is paused until someone who manages it takes it over.
    Paused,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "LeftWork")]
pub struct Left {
    /// The object, such as `ticket:k3f9`.
    pub about: String,
    pub title: String,
    pub how: LeftHow,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OpenWorkIn {
    pub agent: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OpenWorkOut {
    /// What it has open, as far as you can see it, with what becomes of each if it is retired.
    pub work: Vec<Left>,
    /// How much more there is that you cannot see. Only for whoever may retire it.
    pub unseen: Option<usize>,
    /// Whether you may retire it.
    pub may_retire: bool,
}
operation!(OpenWork: OpenWorkIn => OpenWorkOut, "fleet.open_work", "Open work", "What an agent has open: tickets, pull requests, tasks, questions, and workflows it answers for, with what becomes of each if the agent is retired.");
impl Query for OpenWork {
    fn run(v: &View, i: OpenWorkIn) -> Result<OpenWorkOut, Fault> {
        let agent = agent(v, &i.agent)?;
        let open = v.service::<Areas>()?.open;
        let work = open(v, &agent)?;
        let may_retire = ::access::members::may_retire(v, &agent)?;
        let all = match may_retire {
            true => Some(v.as_system("only how much more there is, for whoever may end it", |v| open(v, &agent))?),
            false => None,
        };
        Ok(OpenWorkOut { unseen: all.map(|a| a.len().saturating_sub(work.len())), work, may_retire })
    }
}
pub(crate) fn agent(v: &View, id: &str) -> Result<Member, Fault> {
    v.get::<Member>(&id.to_owned())?.filter(Member::is_agent).ok_or_else(|| Fault::not_found("such agent"))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RetireIn {
    pub agent: String,
    /// Why. It stays on the agent's page.
    pub why: String,
    /// Who takes over its open work: a person, or another agent. Tickets go to them where they can
    /// change them, and otherwise back to everyone. Nobody, if left out.
    #[serde(default)]
    pub to: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Retired {
    pub agent: Member,
    /// What it had open and you could see.
    pub work: Vec<Left>,
}
operation!(Retire: RetireIn => Retired, "fleet.retire", "Retire agent", "Ends an agent for good. Its access and tokens end at once, its tasks are stopped, and its open work goes to whoever you name. What it did stays, and its name is not used again. Only a person can do it: whoever answers for the agent, or manages members.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for Retire {
    fn run(tx: &mut Tx, i: RetireIn) -> Result<Retired, Fault> {
        let old = agent(tx, &i.agent)?;
        if !old.active {
            return Err(Fault::conflict("This agent is retired already."));
        }
        if !::access::members::may_retire(tx, &old)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only whoever answers for this agent, or someone who manages members, can retire it.",
            ));
        }
        let why = i.why.trim();
        if why.is_empty() || why.chars().count() > 500 {
            return Err(Fault::invalid("Say why, in up to 500 characters. It stays on the agent's page."));
        }
        let to = match &i.to {
            Some(to) if *to == old.id => {
                return Err(Fault::invalid("An agent cannot take over from itself. Choose another one."));
            }
            Some(to) => match tx.get::<Member>(to)?.filter(|m| m.active) {
                Some(m) if tx.is_paused(&m)? => {
                    return Err(Fault::conflict(format!(
                        "{} is paused, so it cannot take over anything. Let it go on first, or choose another agent.",
                        m.name
                    )));
                }
                Some(m) => Some(m),
                None => return Err(Fault::not_found("such member")),
            },
            None => None,
        };
        let areas = tx.service::<Areas>()?;
        let (open, stopped, hand_over) = (areas.open, areas.stopped, areas.hand_over);
        if tx.as_system("only to refuse", |tx| stopped(tx, &old))?.is_some() {
            return Err(Fault::conflict(
                "This agent has tasks under an emergency stop, and retiring it would clean up after them. Lift the stop first, or cancel those tasks.",
            ));
        }
        let work = open(tx, &old)?;
        tx.as_system("whoever may end an agent decides who goes on with its work", |tx| {
            hand_over(tx, &old, to.as_ref())?;
            ::access::members::remove(tx, old.clone(), Some(why.to_owned()))
        })?;
        Ok(Retired { agent: agent(tx, &old.id)?, work })
    }
}
