//! What it means for someone's agents that another person or a team answers for them from now on (ACC-5). Each can
//! do what the new one can, and no more, so where the new one has less, the agents lose something. This says so
//! before anyone decides, and keeps what was handed over, so that whoever took them on finds them in one place.

use crate::members::known;
use crate::model::*;
use crate::teams::{GiveAccess, GiveAccessIn};
use kernel::access::names::LevelName;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const WHY: &str = "what agents would lose, shown only where whoever asks can see the place";

/// A place where some of the agents could do less.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LostPlace {
    pub place: Scope,
    pub name: String,
    /// The most that any of them can do there now.
    pub now: LevelName,
    /// What they could do there afterwards.
    pub then: LevelName,
    pub agents: Vec<String>,
    /// Whether you can give the new one the same access there.
    pub can_give: bool,
}

/// Agents that went to someone else together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct HandedOn {
    pub id: String,
    /// Who answered for them before.
    pub from: String,
    pub to: Subject,
    pub by: Author,
    pub at: u64,
    pub agents: Vec<String>,
    /// Where some of them can do less since then, as far as you can see the place.
    pub less: Vec<LostPlace>,
}
impl Record for HandedOn {
    const TABLE: &'static str = "agents_handed_on";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        // It says who has access where, so it is only shown filtered.
        Scope("agents_handed_on".into())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("from", (&self.from, u64::MAX - self.at))]
    }
}

/// What the new one can do at a place.
fn level_of(v: &View, who: &Subject, place: &Scope) -> Result<Level, Fault> {
    match who {
        Subject::Member(m) => v.level_for(&Actor::member(m, "system"), place),
        Subject::Team(t) => v.level_of_team(t, place),
    }
}
/// What an agent was given, by itself and through its teams.
fn given(v: &View, agent: &str) -> Result<BTreeMap<Scope, Level>, Fault> {
    let mut subjects = vec![Subject::Member(agent.to_owned())];
    subjects.extend(v.teams_of(agent)?.into_iter().map(Subject::Team));
    let mut all: BTreeMap<Scope, Level> = BTreeMap::new();
    for s in subjects {
        for g in v.by::<Grant>("subject", &s.parts(), None, usize::MAX)?.items {
            let has = all.entry(g.scope).or_insert(Level::None);
            *has = (*has).max(g.level);
        }
    }
    Ok(all)
}
/// Where agents could do less with a new one than now, or than before they paused, by place. Every place is in it,
/// so filter it with `seen`.
pub(crate) fn lost(v: &View, agents: &[Member], to: &Subject) -> Result<Vec<LostPlace>, Fault> {
    v.as_system(WHY, |v| {
        let mut all: BTreeMap<Scope, (Level, Level, Vec<String>)> = BTreeMap::new();
        let mut levels: BTreeMap<Scope, Level> = BTreeMap::new();
        for a in agents {
            // Whoever left takes nothing back from what the agent was given.
            let before = match &a.sponsor {
                Some(Subject::Member(m)) if !v.get::<Member>(m)?.is_some_and(|m| m.active) => None,
                other => other.as_ref(),
            };
            for (place, mut has) in given(v, &a.id)? {
                if let Some(s) = before {
                    has = has.min(level_of(v, s, &place)?);
                }
                let then = match levels.get(&place) {
                    Some(l) => *l,
                    None => *levels.entry(place.clone()).or_insert(level_of(v, to, &place)?),
                };
                if then < has {
                    let one = all.entry(place).or_insert((has, then, vec![]));
                    one.0 = one.0.max(has);
                    one.2.push(a.id.clone());
                }
            }
        }
        let mut found = Vec::new();
        for (place, (now, then, agents)) in all {
            // Without a place there is nothing left to do there.
            let Some(p) = v.get::<Place>(&place.0)? else { continue };
            let (now, then) = (LevelName::from(now), LevelName::from(then));
            found.push(LostPlace { place, name: p.name, now, then, agents, can_give: false });
        }
        Ok(found)
    })
}
/// Only the places that whoever asks can see. That there are others is not said (ACC-7).
fn seen(v: &View, all: Vec<LostPlace>, to: &Subject) -> Result<Vec<LostPlace>, Fault> {
    let guest = match to {
        Subject::Member(m) => {
            v.as_system(WHY, |v| v.get::<Member>(m))?.is_some_and(|m| m.role == rules::access::Role::Guest)
        }
        Subject::Team(_) => false,
    };
    let mut kept = Vec::new();
    for mut l in all {
        let mine = v.level(&l.place)?;
        if mine >= Level::Read {
            l.can_give = mine >= Level::Manage && !(guest && l.now == LevelName::Manage);
            kept.push(l);
        }
    }
    Ok(kept)
}
/// The agents that someone answers for, or did when they left.
pub(crate) fn agents_of(v: &View, from: &str) -> Result<Vec<Member>, Fault> {
    let mut all = v.as_system(WHY, |v| v.by::<Member>("sponsor", &("member", from), None, usize::MAX))?.items;
    all.retain(|a| a.active && a.is_agent());
    Ok(all)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BeforeIn {
    /// Whoever answers for the agents now, or did when they left.
    pub from: String,
    /// Who would answer for them.
    pub to: Subject,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BeforeOut {
    pub agents: u64,
    /// Where some of them could do less, as far as you can see the place.
    pub less: Vec<LostPlace>,
}
operation!(Before: BeforeIn => BeforeOut, "access.before_hand_over", "Before you hand over agents", "Says where someone's agents could do less if another person or a team answered for them, because that one has less access. Nothing changes. `access.hand_over` and `access.remove_member` can give the new one the same access there.");
impl Query for Before {
    fn run(v: &View, i: BeforeIn) -> Result<BeforeOut, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let from = known(v, &i.from)?;
        if let Subject::Member(m) = &i.to {
            known(v, m)?;
        }
        let agents = agents_of(v, &from.id)?;
        let less = seen(v, lost(v, &agents, &i.to)?, &i.to)?;
        Ok(BeforeOut { agents: agents.len() as u64, less })
    }
}

/// Gives the new one the same access at the places where the actor may, before they answer for the agents.
pub(crate) fn give(tx: &mut Tx, agents: &[Member], to: &Subject) -> Result<(), Fault> {
    let less = lost(tx, agents, to)?;
    for l in seen(tx, less, to)?.into_iter().filter(|l| l.can_give) {
        GiveAccess::run(tx, GiveAccessIn { place: l.place, to: to.clone(), level: l.now, why: None })?;
    }
    Ok(())
}
/// Keeps that these agents went to someone, and says so once for all of them.
pub(crate) fn keep(
    tx: &mut Tx,
    from: &str,
    to: &Subject,
    agents: &[Member],
    less: Vec<LostPlace>,
) -> Result<(), Fault> {
    let one = HandedOn {
        id: tx.new_id(),
        from: from.to_owned(),
        to: to.clone(),
        by: tx.actor().author(),
        at: tx.now(),
        agents: agents.iter().map(|a| a.id.clone()).collect(),
        less,
    };
    let e = AgentsHandedOver { from: from.to_owned(), to: to.clone(), agents: agents.len() as u64 };
    tx.as_system("part of a change that was allowed", |tx| tx.put(&one))?;
    tx.emit(&Scope::org(), &subject(from), &e)
}
/// What went from someone to others, the latest first, without the agents that were retired since or that went on to
/// somebody else, and only with places that whoever asks can see.
pub(crate) fn of(v: &View, from: &str) -> Result<Vec<HandedOn>, Fault> {
    let all = v.as_system(WHY, |v| v.by::<HandedOn>("from", &(from,), None, 20))?.items;
    let mut found = Vec::new();
    let mut had: BTreeSet<String> = BTreeSet::new();
    for mut h in all {
        let mut agents = Vec::new();
        for a in h.agents {
            let theirs = known(v, &a).is_ok_and(|m| m.active && m.sponsor.as_ref() == Some(&h.to));
            if theirs && had.insert(a.clone()) {
                agents.push(a);
            }
        }
        h.agents = agents;
        if h.agents.is_empty() {
            continue;
        }
        // What was given to them since then is not missing any more.
        let mut less = Vec::new();
        for l in seen(v, h.less, &h.to)? {
            let there = v.as_system(WHY, |v| level_of(v, &h.to, &l.place))?;
            if there < Level::from(l.now) {
                less.push(l);
            }
        }
        h.less = less;
        for l in &mut h.less {
            l.agents.retain(|a| h.agents.contains(a));
        }
        h.less.retain(|l| !l.agents.is_empty());
        found.push(h);
    }
    Ok(found)
}
