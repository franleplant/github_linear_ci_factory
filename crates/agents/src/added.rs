//! Agents that agents added or changed (CODE-18). The kernel limits and pauses them. Here is what a
//! person sees of it and how they take one over, and what happens to work that is under way.

use crate::ops::{Agent, member};
use crate::work::{self, Phase, Session};
use crate::{event, operation};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use workflows::engine;
use workflows::model::{PauseCause, Run, Workflow};

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<TakeOver>().event::<TakenOver>().event::<ByAgent>().reaction(on_event)
}
event!(TakenOver "agent.taken_over" "A person took over an agent that an agent had added or changed." { agent: String, by: String });
event!(ByAgent "agent.changed_by_agent" "An agent added another one, or changed what it is. Whoever answers for it is told." { agent: String, by: String, new: bool });

/// The budgets that pay for what an agent does: its own, and that of every agent that added or changed
/// it, directly or through others.
pub(crate) fn budgets(v: &View, agent: &str) -> Result<Vec<String>, Fault> {
    let more = v.added_by(agent)?;
    Ok(std::iter::once(agent).chain(more.iter().map(String::as_str)).map(work::budget_of).collect())
}
/// Why an agent cannot work now.
pub(crate) fn why_paused(v: &View, m: &Member) -> Result<String, Fault> {
    // Its name and why are for those who can see the agent.
    if v.level(&Scope::org())? < Level::Read {
        return Ok("This agent is paused. Whoever answers for it can let it go on.".into());
    }
    if let Some(h) = v.holds(&m.id)?.first() {
        return Ok(format!("{} is paused: {} Whoever answers for it can let it go on.", m.name, h.reason()));
    }
    Ok(match v.held_by(m)? {
        Some(by) => format!(
            "{} is paused, because {}, which added or changed it, is paused or gone. A person who manages the organization can take it over.",
            m.name, by.name
        ),
        None => format!("{} is paused, because nobody answers for it. Someone can take that on.", m.name),
    })
}

/// Who added an agent and what it added, for its page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentTree")]
pub struct Tree {
    /// The agents that added it or changed what it is, since a person last took it over. It does no
    /// more than they may, spends from their budgets too, and pauses when one of them does.
    pub by: Vec<String>,
    /// The one of them because of which it is paused now.
    pub held_by: Option<String>,
    /// The agents that it added or changed, directly.
    pub agents: Vec<String>,
    /// The workflows that it added or changed.
    pub workflows: Vec<MadeWorkflow>,
    pub can_take_over: bool,
    /// Places that it has access to and you do not, or not as much. It could do less there once you
    /// took it over.
    pub beyond_you: Vec<Scope>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MadeWorkflow {
    pub id: String,
    pub name: String,
}
fn may_take_over(v: &View) -> Result<bool, Fault> {
    let person = v.get::<Member>(&v.actor().member.clone())?.is_some_and(|m| m.is_active_person());
    Ok(person && v.level(&Scope::org())? >= Level::Manage)
}
pub(crate) fn tree(v: &View, m: &Member) -> Result<Tree, Fault> {
    let by = v.counting_for(&m.id)?;
    let made = workflows::authors::made_by(v, &m.id)?;
    let can_take_over = m.active && !by.is_empty() && may_take_over(v)?;
    let mut beyond_you = Vec::new();
    if can_take_over {
        for p in v.beyond(&m.id)? {
            // That there is such a place is not said to someone who cannot see it.
            if v.level(&p)? >= Level::Read {
                beyond_you.push(p);
            }
        }
    }
    Ok(Tree {
        held_by: v.held_by(m)?.map(|m| m.id),
        agents: v.changed_by(&m.id)?,
        workflows: made.into_iter().map(|(id, name)| MadeWorkflow { id, name }).collect(),
        by,
        can_take_over,
        beyond_you,
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentTakeOverIn")]
pub struct TakeOverIn {
    pub agent: String,
    /// The version that you read, for an agent that Plumbline runs. If it was changed since, nothing
    /// happens.
    #[serde(default)]
    pub version: Option<u64>,
}
operation!(TakeOver: TakeOverIn => Member, "agents.take_over", "Take over agent", "Accepts an agent as it stands. The agents that added or changed it do not count any more, so it no longer pauses with them or spends from their budgets. From then on it can do at most what you can do now.", NEEDS_PERSON);
impl Command for TakeOver {
    fn run(tx: &mut Tx, i: TakeOverIn) -> Result<Member, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        let m = member(tx, &i.agent)?;
        if !m.active {
            return Err(Fault::conflict("This agent was removed."));
        }
        if !may_take_over(tx)? {
            return Err(Fault::refuse(RefusalCode::Forbidden, "Only a person can take over an agent."));
        }
        let now = tx.get::<Agent>(&m.id)?.map(|a| a.version);
        if now.is_some() && now != i.version {
            return Err(Fault::conflict(
                "Say which version of the agent you read. If it was changed since, read it again and take that over.",
            ));
        }
        tx.take_over_agent(&m.id)?;
        let e = TakenOver { agent: m.id.clone(), by: tx.actor().member.clone() };
        tx.emit(&Scope::org(), &::access::model::subject(&m.id), &e)?;
        Ok(m)
    }
}

/// Keeps that whoever acts added or changed an agent, and tells its sponsor if that was an agent.
pub(crate) fn changed(tx: &mut Tx, agent: &str, new: bool) -> Result<(), Fault> {
    tx.changed_agent(agent)?;
    let by = tx.actor().member.clone();
    if by != agent && tx.get::<Member>(&by)?.is_some_and(|m| m.is_agent()) {
        let e = ByAgent { agent: agent.into(), by, new };
        tx.emit(&Scope::org(), &::access::model::subject(agent), &e)?;
    }
    Ok(())
}

/// Someone left, or answers for an agent now or no longer, or took one over, or paused one. What agents have under way
/// pauses with them, and goes on when nothing holds it.
fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let one = ["agent.taken_over", "agent.paused", "agent.let_go"].contains(&e.kind.as_str());
    let kinds = ["member.removed", "team.left", "team.joined", "agent.sponsor_changed"];
    if !one && !kinds.contains(&e.kind.as_str()) {
        return Ok(());
    }
    if let Some(agent) = e.data["agent"].as_str().filter(|_| one) {
        let mut all: BTreeSet<String> = tx.added(agent)?;
        all.insert(agent.to_owned());
        all.iter().try_for_each(|a| workflows::authors::agent_changed(tx, a))?;
    }
    for r in tx.by::<Run>("open", &(), None, usize::MAX)?.items {
        let ours = r.pause.as_ref().is_some_and(|p| p.has(PauseCause::Author));
        // What was given to an agent runs in a workflow of its own.
        let owner = tx.get::<Workflow>(&r.workflow)?.map(|w| tx.get::<Member>(&w.owner)).transpose()?.flatten();
        let owner = owner.filter(|m| m.active && m.is_agent());
        let mut works = owner.is_some();
        let mut held = owner.map(|m| tx.is_paused(&m)).transpose()?.unwrap_or(false);
        for s in tx.list::<Session>(&(&r.id,), None, usize::MAX)?.items {
            // What it paused itself goes on as well, although nothing is at work in it now.
            let live = || Ok::<_, Fault>(engine::Doing::load(tx, &r.id)?.live(&s.attempt()).is_some());
            if s.phase != Phase::Ended && (ours || live()?) {
                works = true;
                held |= match tx.get::<Member>(&s.agent)? {
                    Some(m) if m.active => tx.is_paused(&m)?,
                    _ => true,
                };
            }
        }
        if held && !ours {
            engine::pause(tx, &r.id, PauseCause::Author, None)?;
        } else if works && !held && ours {
            // It stays paused if something else holds it.
            engine::over(tx, &r, PauseCause::Author)?;
        }
    }
    Ok(())
}
