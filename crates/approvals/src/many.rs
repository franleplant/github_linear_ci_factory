//! What agents ask a person first, for whoever looks after many of them: all of them at once, one step for
//! many of them, and what an agent asks first when it is new.

use crate::agent::{AsksFirst, SetForAgent, SetForAgentIn, Stand, Ways, may_set, stands};
use crate::model::*;
use crate::ops::{knows, say};
use crate::record::{SoFar, StepRecord};
use crate::steps::{self, STEP};
use kernel::*;
use rulebook::Behind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The most agents that one change covers.
const MOST: usize = 1000;

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AllAgentStepsIn")]
pub struct OfAgentsIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StepInShort")]
pub struct InShort {
    /// What a rule names it by, such as `step:publish`.
    pub name: String,
    pub stand: Stand,
    /// The agent's own rule names it.
    pub own: bool,
    /// Places where a rule for everyone there has it ask, as far as you can see them.
    pub asks_in: Vec<Scope>,
    /// How this went so far. Absent if there is nothing to go by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<StepRecord>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OneAgentSteps")]
pub struct OneOfMany {
    pub agent: String,
    /// Those that it can take, and those that its own rule names.
    pub steps: Vec<InShort>,
    /// You can set what this agent asks first.
    pub can_change: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StepOfAgents {
    pub name: String,
    pub title: String,
    /// Kinds of changes that `activity.list` knows, to see who did this lately.
    pub events: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AllAgentSteps")]
pub struct OfAgents {
    pub steps: Vec<StepOfAgents>,
    pub agents: Vec<OneOfMany>,
}
operation!(OfAgentsSteps: OfAgentsIn => OfAgents, "approvals.of_agents", "What all agents ask first", "For every agent, which steps it takes by itself and which it takes only after a person approved exactly that. Steps that an agent cannot take are left out. `record` says how each went so far, and `record.propose` what that speaks for.");
impl Query for OfAgentsSteps {
    fn run(v: &View, _: OfAgentsIn) -> Result<OfAgents, Fault> {
        let tools = v.service::<Ways>()?.tools;
        let policies = v.list::<Policy>(&(), None, usize::MAX)?.items;
        let mut agents = Vec::new();
        for m in v.list::<Member>(&(), None, usize::MAX)?.items.into_iter().filter(|m| m.is_agent() && m.active) {
            let (own, decided) = v.get::<AsksFirst>(&m.id)?.map(|x| (x.operations, x.decided)).unwrap_or_default();
            let so_far = SoFar::of(v, &m.id)?;
            let all = stands(v, &m.id, &own, &policies, tools)?;
            let all = all.into_iter().filter(|s| s.stand != Stand::Cannot || s.own);
            let steps = all.map(|s| InShort {
                record: so_far.record(&s, &decided),
                name: format!("{STEP}{}", s.kind.name),
                stand: s.stand,
                own: s.own,
                asks_in: s.asks_in,
            });
            agents.push(OneOfMany { steps: steps.collect(), can_change: may_set(v, &m.id)?, agent: m.id });
        }
        let steps = steps::STEPS.iter().map(|k| StepOfAgents {
            name: format!("{STEP}{}", k.name),
            title: k.title.into(),
            events: k.events.iter().map(|&e| e.into()).collect(),
        });
        Ok(OfAgents { steps: steps.collect(), agents })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SetAsksFirstForManyIn")]
pub struct SetForAgentsIn {
    /// The kind of step, such as `step:publish`, or an operation.
    pub step: String,
    /// These agents ask first from now on.
    #[serde(default)]
    pub ask: BTreeSet<String>,
    /// These decide by themselves from now on, as far as no rule for a place has them ask.
    #[serde(default)]
    pub alone: BTreeSet<String>,
    /// Why, for whoever wonders later. The agents are told too.
    pub reason: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SetAsksFirstForMany")]
pub struct SetForAgentsOut {
    /// The agents for which this changed something.
    pub changed: Vec<String>,
}
operation!(SetForAgents: SetForAgentsIn => SetForAgentsOut, "approvals.set_for_agents", "Set which agents ask first", "Says for one kind of step which agents take it only after a person approved exactly that, and which decide by themselves. What else each of them asks first stays. Only a person who answers for all of these agents, or who manages the organization, can do this.", NEEDS_PERSON);
impl Command for SetForAgents {
    fn run(tx: &mut Tx, i: SetForAgentsIn) -> Result<SetForAgentsOut, Fault> {
        if i.ask.len() + i.alone.len() > MOST {
            return Err(Fault::invalid(format!("Name at most {MOST} agents at once.")));
        }
        if let Some(both) = i.ask.intersection(&i.alone).next() {
            return Err(Fault::invalid(format!("Name {both} once: it either asks first or decides by itself.")));
        }
        let mut changed = Vec::new();
        for (agent, asks) in i.ask.iter().map(|a| (a, true)).chain(i.alone.iter().map(|a| (a, false))) {
            let mut operations = tx.get::<AsksFirst>(agent)?.map(|x| x.operations).unwrap_or_default();
            let is_new = if asks { operations.insert(i.step.clone()) } else { operations.remove(&i.step) };
            if is_new {
                SetForAgent::run(tx, SetForAgentIn { agent: agent.clone(), operations, reason: i.reason.clone() })?;
                changed.push(agent.clone());
            }
        }
        if changed.is_empty() {
            return Err(Fault::invalid("This changes nothing. Name an agent that does it differently now."));
        }
        Ok(SetForAgentsOut { changed })
    }
}

/// What an agent asks first from the day it is added. Each new one gets it as a rule of its own, so
/// changing this later changes nothing for those that are there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NewAgentsAskFirst")]
pub struct NewAskFirst {
    /// Always `org`. An organization has one.
    pub place: Scope,
    /// Steps such as `step:publish`, and operations as in a rule for a place.
    pub operations: BTreeSet<String>,
    /// Goes up by one with each change.
    pub version: u64,
}
const FOR_NEW: &str = "asks_first_new";
const RULE: &str = "asks_first_new:org";
impl Record for NewAskFirst {
    const TABLE: &'static str = "asks_first_new";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.place.0.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}
/// What new agents ask first, as it is now.
pub fn for_new(v: &View) -> Result<BTreeSet<String>, Fault> {
    Ok(v.get::<NewAskFirst>(&Scope::org().0)?.map(|x| x.operations).unwrap_or_default())
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NewAgentStepsIn")]
pub struct ForNewIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NewAgentSteps")]
pub struct ForNewOut {
    /// Steps such as `step:publish`, and operations. Empty if a new agent asks nobody first.
    pub operations: BTreeSet<String>,
    /// Kinds of steps that this can name.
    pub steps: Vec<crate::steps::Step>,
    /// You can change this.
    pub can_change: bool,
    /// Who set it and why.
    pub behind: Vec<Behind>,
}
operation!(ForNew: ForNewIn => ForNewOut, "approvals.for_new", "What new agents ask first", "Which steps an agent takes only after a person approved exactly that, from the day it is added.");
impl Query for ForNew {
    fn run(v: &View, _: ForNewIn) -> Result<ForNewOut, Fault> {
        let operations = for_new(v)?;
        let rules: Vec<String> = (!operations.is_empty()).then(|| RULE.to_owned()).into_iter().collect();
        Ok(ForNewOut {
            behind: rulebook::behind(v, &rules)?,
            can_change: v.level(&Scope::org())? >= Level::Manage,
            steps: steps::all(),
            operations,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SetNewAgentsAskFirstIn")]
pub struct SetForNewIn {
    /// All of them, such as `step:publish` or `tickets.update`. None lets new agents begin without asking.
    pub operations: BTreeSet<String>,
    /// Why. It stands on the page of each agent that begins with this.
    pub reason: String,
}
operation!(SetForNew: SetForNewIn => NewAskFirst, "approvals.set_for_new", "Set what new agents ask first", "Says which steps an agent takes only after a person approved exactly that, from the day it is added. Agents that are there already do not change. Whoever answers for a new agent can change it for that one. Only a person who manages the organization can do this.", NEEDS_PERSON);
impl Command for SetForNew {
    fn run(tx: &mut Tx, i: SetForNewIn) -> Result<NewAskFirst, Fault> {
        knows(tx, &i.operations)?;
        let old = tx.get::<NewAskFirst>(&Scope::org().0)?;
        let removed = i.operations.is_empty();
        if removed && old.as_ref().is_none_or(|p| p.operations.is_empty()) {
            return Err(Fault::invalid("Name at least one step."));
        }
        let version = old.map_or(0, |p| p.version) + 1;
        let saving = rulebook::Saving { id: RULE.into(), place: Scope::org(), version, reason: &i.reason, removed };
        rulebook::saved(tx, saving)?;
        let p = NewAskFirst { place: Scope::org(), operations: i.operations, version };
        tx.put(&p)?;
        tx.emit(&Scope::org(), &format!("rule:{RULE}"), &NewAskFirstSet { version })?;
        Ok(p)
    }
}
/// An agent was added. Call it as the system: whoever added it did not choose this, and may not be
/// allowed to set it.
pub fn begins(tx: &mut Tx, member: &str) -> Result<(), Fault> {
    let operations = for_new(tx)?;
    let is_new_agent = tx.get::<Member>(&member.to_owned())?.is_some_and(|m| m.is_agent() && m.active);
    if operations.is_empty() || !is_new_agent {
        return Ok(());
    }
    let Some(why) = tx.get::<rulebook::Rule>(&RULE.to_owned())?.and_then(|r| r.last().cloned()) else {
        return Ok(());
    };
    let p = AsksFirst { agent: member.to_owned(), operations, version: 1, decided: BTreeMap::new() };
    tx.put(&p)?;
    rulebook::brought(
        tx,
        rulebook::Brought {
            id: AsksFirst::rule(member),
            place: Scope::org(),
            removed: false,
            reason: why.reason,
            by: why.proposed_by,
            agreed_by: Some(why.agreed_by),
        },
    )?;
    let e = AsksFirstSet { agent: member.to_owned(), version: 1 };
    tx.emit(&Scope::org(), &format!("rule:{}", AsksFirst::rule(member)), &e)
}

/// For proposing such a rule, and for the page that lists all rules.
pub const RULES_FOR_NEW: rulebook::Kind =
    rulebook::Kind { name: FOR_NEW, ops: &[SetForNew::NAME], about, set, now, copy: None, also: None };
fn read(input: &Value) -> Result<SetForNewIn, Fault> {
    serde_json::from_value(input.clone())
        .map_err(|e| Fault::invalid(format!("This does not say which steps new agents ask first: {e}.")))
}
fn about(v: &View, _: &str, input: &Value) -> Result<rulebook::About, Fault> {
    let i = read(input)?;
    knows(v, &i.operations)?;
    Ok(rulebook::About { place: Scope::org(), rule: Some(RULE.into()), reads: reads(v, &i.operations) })
}
fn set(tx: &mut Tx, _: &str, input: Value) -> Result<String, Fault> {
    SetForNew::run(tx, read(&input)?).map(|_| RULE.into())
}
fn now(v: &View, _: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    Ok(reads(v, &for_new(v)?))
}
fn reads(v: &View, operations: &BTreeSet<String>) -> rulebook::Reads {
    let mut says: Vec<String> = operations.iter().map(|o| say(v, o)).collect();
    if says.is_empty() {
        says = vec!["This rule ends.".into()];
    }
    rulebook::Reads { title: "What new agents ask first".into(), says, address: "/agents/alone".into() }
}
