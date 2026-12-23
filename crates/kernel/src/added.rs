//! Agents that added another agent or changed what it is, and how that limits it (CODE-18, ACC-12).
//!
//! Such an agent counts until a person takes the other one over. While it counts, the other does at
//! most what it may do itself now and could do when it made the change, and pauses with it.

use crate::access::{Actor, Caps, Member, Scope};
use crate::op::Fault;
use crate::record::{Record, index};
use crate::tx::{State, Tx, View};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// That someone counts for an agent. It says where they have access, so nobody reads it whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Counts {
    pub agent: String,
    /// An agent that added or changed it, or the person who took it over.
    pub by: String,
    /// Everything that they could do then.
    pub could: Caps,
}
impl Record for Counts {
    const TABLE: &'static str = "agent_counts";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.agent.clone(), self.by.clone())
    }
    fn scope(&self) -> Scope {
        Scope("agent_counts".into())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("by", (&self.by, &self.agent))]
    }
}

/// Everything that counts for an agent, directly or through others.
pub(crate) fn all(state: &State, agent: &str) -> Result<Vec<Counts>, Fault> {
    let (mut found, mut seen, mut next) = (Vec::new(), BTreeSet::new(), vec![agent.to_owned()]);
    while let Some(id) = next.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        for c in state.list::<Counts>(&(&id,))? {
            next.push(c.by.clone());
            found.push(c);
        }
    }
    Ok(found)
}

impl View<'_> {
    /// The agents that count for an agent because they added it or changed what it is, directly or
    /// through others, without itself. What it spends counts against their budgets too.
    pub fn added_by(&self, agent: &str) -> Result<BTreeSet<String>, Fault> {
        let mut agents = BTreeSet::new();
        for c in all(self.state, agent)?.into_iter().filter(|c| c.by != agent) {
            if self.state.get::<Member>(&c.by)?.is_some_and(|m| m.is_agent()) {
                agents.insert(c.by);
            }
        }
        Ok(agents)
    }
    /// The agents that count for an agent themselves, and not only through others.
    pub fn counting_for(&self, agent: &str) -> Result<Vec<String>, Fault> {
        let mut agents = Vec::new();
        for c in self.state.list::<Counts>(&(agent,))? {
            if self.state.get::<Member>(&c.by)?.is_some_and(|m| m.is_agent()) {
                agents.push(c.by);
            }
        }
        Ok(agents)
    }
    /// The agents for which this one counts itself, and not only through others.
    pub fn changed_by(&self, agent: &str) -> Result<Vec<String>, Fault> {
        let all = self.as_system("which agents are its work is no secret", |v| {
            v.by::<Counts>("by", &(agent,), None, usize::MAX)
        })?;
        Ok(all.items.into_iter().map(|c| c.agent).collect())
    }
    /// The places where an agent can do more now than the actor can. For deciding: the actor may not
    /// know of all of them.
    pub fn beyond(&self, agent: &str) -> Result<Vec<Scope>, Fault> {
        let theirs = crate::access::could(self.state, &Actor::member(agent, "run"), &[])?;
        let own = Scope::member(agent);
        let mut more = Vec::new();
        for (place, level) in theirs.places.into_iter().filter(|(p, _)| *p != own) {
            if self.level_for(self.actor(), &place)? < level {
                more.push(place);
            }
        }
        Ok(more)
    }
    /// The agents for which this one counts, directly or through others, without itself.
    pub fn added(&self, agent: &str) -> Result<BTreeSet<String>, Fault> {
        let (mut found, mut next) = (BTreeSet::new(), vec![agent.to_owned()]);
        while let Some(id) = next.pop() {
            for c in
                self.as_system("which agents pause with it", |v| v.by::<Counts>("by", &(&id,), None, usize::MAX))?.items
            {
                if c.agent != agent && found.insert(c.agent.clone()) {
                    next.push(c.agent);
                }
            }
        }
        Ok(found)
    }
}
impl Tx<'_> {
    /// Call this when the actor added an agent or changed what it is. Every agent that has a part in
    /// what the actor does counts for it from now on.
    pub fn changed_agent(&mut self, agent: &str) -> Result<(), Fault> {
        let me = self.actor().clone();
        for by in [Some(&me.member), me.owner.as_ref()].into_iter().flatten().chain(&me.helps) {
            if by == agent || !self.state.get::<Member>(by)?.is_some_and(|m| m.is_agent()) {
                continue;
            }
            let mut could = self.could(&me, &[])?;
            if let Some(old) = self.state.get::<Counts>(&(agent.to_owned(), by.clone()))? {
                could = could.and(&old.could);
            }
            self.keep_count(Counts { agent: agent.into(), by: by.clone(), could })?;
        }
        Ok(())
    }
    /// The actor, a person, takes an agent over as it stands. Whoever counted for it before does not any
    /// more, and it does at most what this person could do now.
    pub fn take_over_agent(&mut self, agent: &str) -> Result<(), Fault> {
        for c in self.state.list::<Counts>(&(agent,))? {
            self.as_system("whoever takes it over may, which was decided before", |tx| tx.remove(&c))?;
        }
        let me = self.actor().clone();
        let could = self.could(&me, &[])?;
        self.keep_count(Counts { agent: agent.into(), by: self.actor().member.clone(), could })
    }
    fn keep_count(&mut self, c: Counts) -> Result<(), Fault> {
        self.as_system("a limit on the agent, kept beside it", |tx| tx.put(&c))
    }
}
