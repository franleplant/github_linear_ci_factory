//! Who decides what an agent needs while the one person who answers for it is away (NAV-14). They let someone else
//! answer for them for a while. That person never becomes the sponsor: they decide only what an area asks them, and
//! whoever was away sees afterwards what that was (NAV-13).

use crate::tokens::answers_for;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const WHY: &str = "who answers for whom, which those hear whom it concerns";

/// Whom people chose to answer for them at the moment. `crates/app` fills it in.
pub struct Instead {
    /// Who answers for this person, if they chose anyone.
    pub by: fn(&View, &str) -> Result<Option<String>, Fault>,
    /// The people this one answers for.
    pub whom: fn(&View, &str) -> Result<Vec<String>, Fault>,
}

/// What was decided about work that someone else answers for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "SettledWhat")]
pub enum What {
    GaveMore,
    Ended,
    Told,
    GaveAccess {
        place: Scope,
    },
    RefusedAccess {
        place: Scope,
    },
    /// Its access token works longer.
    KeptToken,
    /// Its access token may run out.
    LetTokenEnd,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SettledInstead")]
pub struct Settled {
    pub id: String,
    /// Whoever answers for the agent.
    pub whose: String,
    pub agent: String,
    pub run: Option<String>,
    pub what: What,
    pub by: Author,
    pub at: u64,
}
impl Record for Settled {
    const TABLE: &'static str = "settled_instead";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.whose)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // The latest first.
        vec![index("whose", (&self.whose, u64::MAX - self.at))]
    }
}

/// Who someone chose to answer for them at the moment.
pub fn chosen(v: &View, one: &str) -> Result<Option<String>, Fault> {
    v.as_system(WHY, |v| (v.service::<Instead>()?.by)(v, one))
}
/// The one person who answers for an agent. Where a team does, the others in it are there already.
fn sole(v: &View, agent: &str) -> Result<Option<String>, Fault> {
    v.as_system(WHY, |v| {
        let Some(m) = v.get::<Member>(&agent.to_owned())?.filter(|m| m.active && m.is_agent()) else {
            return Ok(None);
        };
        let all: Vec<String> = match m.sponsor {
            Some(Subject::Member(p)) => vec![p],
            Some(Subject::Team(t)) => v.everyone_in(&t)?.into_iter().collect(),
            None => vec![],
        };
        let mut people = Vec::new();
        for id in all {
            if v.get::<Member>(&id)?.is_some_and(|m| m.is_active_person()) {
                people.push(id);
            }
        }
        Ok(people.pop().filter(|_| people.is_empty()))
    })
}
/// The person whoever asks answers for at the moment, if that one alone answers for this agent. Never for a run.
pub fn stands_in(v: &View, agent: &str) -> Result<Option<String>, Fault> {
    let actor = v.actor();
    let Some(one) = sole(v, agent)?.filter(|one| actor.run.is_none() && *one != actor.member) else {
        return Ok(None);
    };
    Ok(chosen(v, &one)?.filter(|to| *to == actor.member).map(|_| one))
}
/// Whether whoever asks alone answers for this agent, and let someone else do so for now.
pub(crate) fn is_handed_over(v: &View, agent: &str) -> Result<bool, Fault> {
    let me = &v.actor().member;
    Ok(sole(v, agent)?.as_ref() == Some(me) && chosen(v, me)?.is_some())
}
/// The agents that whoever asks may have to decide about because someone let them. Each is checked with
/// `stands_in`.
pub(crate) fn others(v: &View) -> Result<Vec<String>, Fault> {
    v.as_system(WHY, |v| {
        let mut all = BTreeSet::new();
        for one in (v.service::<Instead>()?.whom)(v, &v.actor().member)? {
            for a in sponsored(v, &one)? {
                all.insert(a.id);
            }
        }
        Ok(all.into_iter().collect())
    })
}
/// The agents that someone, or a team they are in, answers for.
pub(crate) fn sponsored(v: &View, who: &str) -> Result<Vec<Member>, Fault> {
    let mut all = v.by::<Member>("sponsor", &("member", who), None, usize::MAX)?.items;
    for team in v.teams_of(who)? {
        all.extend(v.by::<Member>("sponsor", &("team", &team), None, usize::MAX)?.items);
    }
    all.retain(|m| m.active && m.is_agent());
    Ok(all)
}
/// Why these agents are for whoever asks, if they answer for none of them. In words.
pub fn because<'a>(v: &View, agents: impl IntoIterator<Item = &'a String>) -> Result<Option<String>, Fault> {
    let mut whose = BTreeSet::new();
    for a in agents {
        if answers_for(v, a)? {
            return Ok(None);
        }
        whose.extend(stands_in(v, a)?);
    }
    let mut names = Vec::new();
    for one in whose {
        names.extend(v.as_system(WHY, |v| v.get::<Member>(&one))?.map(|m| m.name));
    }
    Ok(match names.split_last() {
        None => None,
        Some((one, [])) => Some(format!("You decide this for {one}.")),
        Some((last, rest)) => Some(format!("You decide this for {} and {last}.", rest.join(", "))),
    })
}
/// Keeps what whoever asks decided about an agent, for the one they decided it for.
pub fn decided(tx: &mut Tx, agent: &str, what: What) -> Result<(), Fault> {
    match stands_in(tx, agent)? {
        Some(one) => settled(tx, &[one], agent, None, what),
        None => Ok(()),
    }
}
/// Keeps what someone else decided, for the one person who would have had to.
pub fn settled(tx: &mut Tx, direct: &[String], agent: &str, run: Option<&str>, what: What) -> Result<(), Fault> {
    let [one] = direct else { return Ok(()) };
    if *one == tx.actor().member {
        return Ok(());
    }
    let s = Settled {
        id: tx.new_id(),
        whose: one.clone(),
        agent: agent.to_owned(),
        run: run.map(Into::into),
        what,
        by: tx.actor().author(),
        at: tx.now(),
    };
    tx.as_system("they hear what was decided without them", |tx| tx.put(&s))
}
