//! What one agent asks a person before it does, wherever it works. Whoever answers for the agent sets
//! it, and so can whoever manages the organization. The same people answer when it asks.

use crate::model::*;
use crate::ops::{knows, say};
use crate::record::{SoFar, StepRecord};
use crate::steps::{self, STEP, STEPS, Where};
use kernel::access::Place;
use kernel::*;
use rulebook::Behind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Tools = Result<Option<Vec<String>>, Fault>;
/// What this area does not know of an agent itself. `crates/app` fills it in.
#[derive(Clone, Copy)]
pub struct Ways {
    /// The operations that an agent was given, such as `tickets.*`. None if it works in a program of its own.
    pub tools: fn(&View, &str) -> Tools,
    /// The merged changes that it had a part in, newest first, at most [`crate::COUNTED`] of them.
    pub changes: fn(&View, &str) -> Result<Vec<crate::TurnedOut>, Fault>,
    /// Since when it is what it is, in milliseconds since 1970. What came before says nothing about it.
    pub same_since: fn(&View, &str) -> Result<u64, Fault>,
}

/// What one agent has to ask for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentAsksFirst")]
pub struct AsksFirst {
    pub agent: String,
    /// Steps such as `step:publish`, and operations as in a rule for a place.
    pub operations: BTreeSet<String>,
    /// Goes up by one with each change.
    pub version: u64,
    /// When someone last decided each step, one way or the other. Its record counts from there, so that
    /// nobody is asked again about what they just decided.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub decided: BTreeMap<String, u64>,
}
pub(crate) const RULE: &str = "asks_first";
impl AsksFirst {
    /// As the rule book knows it.
    pub fn rule(agent: &str) -> String {
        format!("{RULE}:{agent}")
    }
}
impl Record for AsksFirst {
    const TABLE: &'static str = "asks_first";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.agent.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// The people who answer for an agent: its sponsor, or everyone in the team that is.
pub fn answer_for(v: &View, agent: &str) -> Result<Vec<String>, Fault> {
    v.as_system("only who answers for an agent, which everyone may know", |v| {
        let sponsor = v.get::<Member>(&agent.to_owned())?.filter(Member::is_agent).and_then(|a| a.sponsor);
        let all = match sponsor {
            Some(Subject::Member(m)) => vec![m],
            Some(Subject::Team(t)) => v.everyone_in(&t)?.into_iter().collect(),
            None => vec![],
        };
        let mut people = Vec::new();
        for id in all {
            if v.get::<Member>(&id)?.is_some_and(|m| m.is_active_person()) {
                people.push(id);
            }
        }
        Ok(people)
    })
}
/// The rules of the agents behind a member that name what was just done: its own, those of the agents that
/// added or changed it, and those of an agent that it helps. Otherwise an agent could have another one do it.
pub(crate) fn rules_for(v: &View, who: &Actor, operation: &str, happened: &[Event]) -> Result<Vec<String>, Fault> {
    let mut agents = BTreeSet::new();
    for m in std::iter::once(&who.member).chain(&who.helps) {
        agents.extend(kernel::access::makers(v, m)?);
    }
    let mut out = Vec::new();
    for a in agents {
        if v.get::<AsksFirst>(&a)?.is_some_and(|x| names(&x.operations, operation, happened)) {
            out.push(AsksFirst::rule(&a));
        }
    }
    Ok(out)
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SetAsksFirstIn")]
pub struct SetForAgentIn {
    pub agent: String,
    /// All of them, such as `step:publish` or `tickets.update`. None ends the rule.
    pub operations: BTreeSet<String>,
    /// Why, for whoever wonders later. The agent is told too.
    pub reason: String,
}
operation!(SetForAgent: SetForAgentIn => AsksFirst, "approvals.set_for_agent", "Set what an agent asks first", "Says which steps this one agent takes only after a person approved exactly that, wherever it works. Only a person who answers for the agent, or who manages the organization, can do this.", NEEDS_PERSON);
impl Command for SetForAgent {
    fn run(tx: &mut Tx, i: SetForAgentIn) -> Result<AsksFirst, Fault> {
        sensible(tx, &i)?;
        let old = tx.get::<AsksFirst>(&i.agent)?;
        let removed = i.operations.is_empty();
        if removed && old.as_ref().is_none_or(|p| p.operations.is_empty()) {
            return Err(Fault::invalid("Name at least one step."));
        }
        let version = old.as_ref().map_or(0, |p| p.version) + 1;
        let (was, mut decided) = old.map(|p| (p.operations, p.decided)).unwrap_or_default();
        decided.extend(was.symmetric_difference(&i.operations).map(|o| (o.clone(), tx.now())));
        let id = AsksFirst::rule(&i.agent);
        let saving = rulebook::Saving { id: id.clone(), place: Scope::org(), version, reason: &i.reason, removed };
        rulebook::saved(tx, saving)?;
        let p = AsksFirst { agent: i.agent, operations: i.operations, version, decided };
        tx.as_system("the rule book just checked that they may set it", |tx| {
            tx.put(&p)?;
            tx.emit(&Scope::org(), &format!("rule:{id}"), &AsksFirstSet { agent: p.agent.clone(), version })
        })?;
        Ok(p)
    }
}
fn sensible(v: &View, i: &SetForAgentIn) -> Result<Member, Fault> {
    let agent = v.get::<Member>(&i.agent)?.filter(|m| m.is_agent() && m.active);
    let agent = agent.ok_or_else(|| Fault::not_found("such agent"))?;
    knows(v, &i.operations)?;
    Ok(agent)
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentStepsIn")]
pub struct OfAgentIn {
    pub agent: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "AgentStepStand")]
pub enum Stand {
    /// It does this by itself.
    Alone,
    /// It asks a person each time.
    Asks,
    /// It has no access with which it could, or was not given the means.
    Cannot,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentTakesStep")]
pub struct OfStep {
    /// What a rule names it by, such as `step:publish`.
    pub name: String,
    pub title: String,
    pub stand: Stand,
    /// Kinds of changes that `activity.list` knows, to see when it last did this.
    pub events: Vec<String>,
    /// This agent's own rule names it.
    pub own: bool,
    /// Places where a rule for everyone there has it ask, as far as you can see them.
    pub asks_in: Vec<Scope>,
    /// Why it has to ask, and who can change that.
    pub behind: Vec<Behind>,
    /// How this went so far. Absent if there is nothing to go by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<StepRecord>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentSteps")]
pub struct OfAgent {
    pub agent: String,
    pub steps: Vec<OfStep>,
    /// What its own rule names besides those steps, such as `tickets.update`.
    pub others: Vec<String>,
    /// You can set what this agent asks first.
    pub can_change: bool,
}
operation!(OfAgentSteps: OfAgentIn => OfAgent, "approvals.of_agent", "What an agent asks first", "Which steps an agent takes by itself, which it takes only after a person approved exactly that, and which it cannot take, with the rule behind each and how it went so far. `record.propose` says what that speaks for: only a person decides it, with `approvals.set_for_agent`.");
impl Query for OfAgentSteps {
    fn run(v: &View, i: OfAgentIn) -> Result<OfAgent, Fault> {
        let agent = v.get::<Member>(&i.agent)?.filter(Member::is_agent);
        let agent = agent.ok_or_else(|| Fault::not_found("such agent"))?;
        let (own, decided) = v.get::<AsksFirst>(&agent.id)?.map(|x| (x.operations, x.decided)).unwrap_or_default();
        let so_far = SoFar::of(v, &agent.id)?;
        let tools = v.service::<Ways>()?.tools;
        let policies = v.list::<Policy>(&(), None, usize::MAX)?.items;
        let mut steps = Vec::new();
        for s in stands(v, &agent.id, &own, &policies, tools)? {
            steps.push(OfStep {
                record: so_far.record(&s, &decided),
                name: format!("{STEP}{}", s.kind.name),
                title: s.kind.title.into(),
                stand: s.stand,
                events: s.kind.events.iter().map(|&e| e.into()).collect(),
                own: s.own,
                asks_in: s.asks_in,
                behind: rulebook::behind(v, &s.rules)?,
            });
        }
        let can_change = agent.active && may_set(v, &agent.id)?;
        let others = own.into_iter().filter(|o| steps::named(o).is_none()).collect();
        Ok(OfAgent { agent: agent.id, steps, others, can_change })
    }
}
/// How it is with one kind of step and one agent.
pub(crate) struct Stands {
    pub kind: &'static steps::Kind,
    pub stand: Stand,
    pub own: bool,
    pub asks_in: Vec<Scope>,
    /// The rules that have it ask.
    pub rules: Vec<String>,
}
type ToolsOf = fn(&View, &str) -> Tools;
/// `own` is what its own rule names, and `policies` are the rules for places that the actor can see.
pub(crate) fn stands(
    v: &View,
    agent: &str,
    own: &BTreeSet<String>,
    policies: &[Policy],
    tools: ToolsOf,
) -> Result<Vec<Stands>, Fault> {
    let (tools, reach) = v.as_system("only which kinds of steps an agent can take, and not where", |v| {
        Ok::<_, Fault>((tools(v, agent)?, reach(v, agent)?))
    })?;
    let mut out = Vec::new();
    for k in &STEPS {
        let name = format!("{STEP}{}", k.name);
        // A rule that names every way to take the step names the step.
        let all = |ops: &BTreeSet<String>| ops.contains(&name) || k.operations.iter().all(|o| names(ops, o, &[]));
        let is_own = all(own);
        let mut rules: Vec<String> = is_own.then(|| AsksFirst::rule(agent)).into_iter().collect();
        let mut asks_in = Vec::new();
        let mut everywhere = false;
        for p in policies.iter().filter(|p| all(&p.operations)) {
            if p.place == Scope::org() {
                everywhere = true;
            } else if reach.places.contains(&p.place.0) {
                asks_in.push(p.place.clone());
            } else {
                continue;
            }
            rules.push(Policy::rule(&p.place));
        }
        let given = tools.as_ref().is_none_or(|t| k.operations.iter().any(|o| t.iter().any(|x| fits(x, o))));
        let stand = match given && reach.of(k.needs.0) >= k.needs.1 {
            false => Stand::Cannot,
            true if is_own || everywhere => Stand::Asks,
            true => Stand::Alone,
        };
        out.push(Stands { kind: k, stand, own: is_own, asks_in, rules });
    }
    Ok(out)
}
pub(crate) fn may_set(v: &View, agent: &str) -> Result<bool, Fault> {
    Ok(v.level(&Scope::org())? >= Level::Manage || answer_for(v, agent)?.contains(&v.actor().member))
}
/// `tickets.*` or `*` or the operation itself.
fn fits(tool: &str, operation: &str) -> bool {
    tool == operation
        || tool == "*"
        || tool.strip_suffix('*').is_some_and(|t| t.ends_with('.') && operation.starts_with(t))
}
/// The most that an agent can do in a team, a repository, or anywhere.
struct Reach {
    team: Level,
    repo: Level,
    any: Level,
    places: BTreeSet<String>,
}
impl Reach {
    fn of(&self, w: Where) -> Level {
        match w {
            Where::Team => self.team,
            Where::Repo => self.repo,
            Where::Anywhere => self.any,
        }
    }
}
fn reach(v: &View, agent: &str) -> Result<Reach, Fault> {
    let who = Actor::member(agent, "api");
    let mut r =
        Reach { team: Level::None, repo: Level::None, any: v.level_for(&who, &Scope::org())?, places: BTreeSet::new() };
    // Whoever writes in the organization can still only write where they were let in, except its managers.
    if r.any < Level::Manage {
        r.any = Level::None;
    }
    for place in writes_where(v, agent, r.any)? {
        let level = v.level_for(&who, &place)?;
        if level < Level::Write {
            continue;
        }
        let kind = place.0.split(':').next().unwrap_or_default();
        match kind {
            "team" | "project" => r.team = r.team.max(level),
            "repo" => r.repo = r.repo.max(level),
            _ => continue,
        }
        r.any = r.any.max(level);
        r.places.insert(place.0);
    }
    Ok(r)
}
/// The places where an agent could write at all: those that it or a team of its was given. Only whoever
/// manages the organization writes in others too. To ask about every place for every agent takes seconds.
fn writes_where(v: &View, agent: &str, in_all: Level) -> Result<BTreeSet<Scope>, Fault> {
    if in_all >= Level::Manage {
        return Ok(v.list::<Place>(&(), None, usize::MAX)?.items.into_iter().map(|p| p.scope).collect());
    }
    let mut out = BTreeSet::new();
    let teams = v.teams_of(agent)?;
    for s in teams.iter().map(|t| ("team", t.as_str())).chain([("member", agent)]) {
        for g in v.by::<Grant>("subject", &s, None, usize::MAX)?.items {
            if g.level >= Level::Write && !out.contains(&g.scope) && v.get::<Place>(&g.scope.0)?.is_some() {
                out.insert(g.scope);
            }
        }
    }
    Ok(out)
}

/// For proposing such a rule, and for the page that lists all rules.
pub const RULES_FOR_AGENTS: rulebook::Kind =
    rulebook::Kind { name: RULE, ops: &[SetForAgent::NAME], about, set, now, copy: None, also: Some(answer_for) };
fn read(input: &Value) -> Result<SetForAgentIn, Fault> {
    serde_json::from_value(input.clone())
        .map_err(|e| Fault::invalid(format!("This does not say which steps an agent asks first: {e}.")))
}
fn about(v: &View, _: &str, input: &Value) -> Result<rulebook::About, Fault> {
    let i = read(input)?;
    let agent = sensible(v, &i)?;
    // Always named, because who can agree depends on the agent.
    let rule = Some(AsksFirst::rule(&agent.id));
    Ok(rulebook::About { place: Scope::org(), rule, reads: reads(v, &agent.id, &agent.name, &i.operations) })
}
fn set(tx: &mut Tx, _: &str, input: Value) -> Result<String, Fault> {
    Ok(AsksFirst::rule(&SetForAgent::run(tx, read(&input)?)?.agent))
}
fn now(v: &View, r: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let agent = r.id.split_once(':').map_or("", |(_, a)| a).to_owned();
    let name = v.get::<Member>(&agent)?.map_or(agent.clone(), |m| m.name);
    let own = v.get::<AsksFirst>(&agent)?.map(|x| x.operations).unwrap_or_default();
    Ok(reads(v, &agent, &name, &own))
}
fn reads(v: &View, agent: &str, name: &str, operations: &BTreeSet<String>) -> rulebook::Reads {
    let mut says: Vec<String> = operations.iter().map(|o| say(v, o)).collect();
    if says.is_empty() {
        says = vec!["This rule ends.".into()];
    }
    rulebook::Reads { title: format!("What {name} asks first"), says, address: format!("/agents/a/{agent}") }
}
/// Ends the rule of an agent that was retired.
pub fn gone(tx: &mut Tx, agent: &str) -> Result<(), Fault> {
    rulebook::ended(tx, &AsksFirst::rule(agent), "The agent was retired.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_fits_its_operation_or_its_whole_area() {
        assert!(
            fits("code.create_release", "code.create_release")
                && fits("code.*", "code.create_release")
                && fits("*", "a.b")
        );
        assert!(
            !fits("cod*", "code.delete")
                && !fits("tickets.*", "code.delete")
                && !fits("code.create", "code.create_release")
        );
    }
}
