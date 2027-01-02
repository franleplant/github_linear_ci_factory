//! What someone should know before they give a ticket to an agent (TKT-11, TKT-25, FAC-21). Giving out several says
//! the same in `tickets.free_agents`. Nothing here is refused: whoever gives it decides.

use crate::free::{SameAs, StoppedAt, agents_of, only_title, stopped_at};
use crate::model::*;
use crate::ops::Which;
use crate::overlap::{self, is_taken, same_as};
use crate::standing::may_be_at_it;
use crate::suits::{ForTicket, Lacks, able, nobody};
use crate::{operation, triage};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct BeforeGiving {
    /// It has nothing but a title: no description, no criteria, no ticket above it and no answered question. An agent
    /// would have to guess what is meant. Comments do not count.
    pub only_title: bool,
    /// Another open ticket that someone has and that has nearly the same title. If this is given too, the same is
    /// done twice. Link the two if both are needed, or close one as a duplicate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<SameAs>,
    /// There is such a ticket in a place that you cannot see.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub same_unseen: bool,
    /// Someone had it until their hold ran out, less than two hours after they were last heard from. They may still be
    /// at it, and then the same is done twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub had: Option<Had>,
    /// The agent that had it last stopped there, and nobody went on with it since. Say what is missing as `why` in
    /// `tickets.give` if you give it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<StoppedAt>,
    /// Several agents took it one after the other in the last seven days and left it unfinished, the latest last, and no
    /// person has said anything on it or changed what it asks for since. What stopped them may stop the next one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_by: Vec<String>,
    /// The same agents in the same order, with what each said when it left. Read this before you say what is missing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<LeftIt>,
    /// What keeps every agent of the team that is not paused from doing it, if none can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nobody: Option<Lacks>,
    /// Agents of the team that could do it and are paused, if no other can. Let one go on instead of looking for
    /// another.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paused: Vec<String>,
    /// The agents that take tickets of the team: first those that lack nothing, and of those first whoever has the
    /// least to do.
    pub agents: Vec<ForTicket>,
}
/// An agent that took a ticket and left it unfinished.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LeftIt {
    pub agent: String,
    pub at: u64,
    /// The run it worked in, if Plumbline runs it and you may know of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// Why, in its own words. Left out if it did not say, if that was before a person last spoke here, or if you may not
    /// read where it said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}
operation!(Before: Which => BeforeGiving, "tickets.before_giving", "Before you give it", "What stands against giving a ticket to an agent now: that it is only a title, that someone already has one that asks for the same, that whoever had it may still be at it, that several agents left it one after the other and why, or that no agent can do it and why. And the agents of the team, with what each lacks for it and how many tickets each has already.");
impl Query for Before {
    fn run(v: &View, i: Which) -> Result<BeforeGiving, Fault> {
        let t = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?.at(v.now());
        let same = same_as(v, &t, &triage::Known::default(), is_taken)?;
        let mut same_unseen = false;
        if same.is_none() {
            let all = |v: &View| overlap::all_same_as(v, &t, &triage::Known::default(), is_taken, usize::MAX);
            for o in v.as_system("only that there is one", all)? {
                // A private one is not mentioned, and does not keep another from being mentioned.
                same_unseen |= v.get::<Ticket>(&o.id)?.is_none() && !overlap::is_private(v, &o.scope())?;
            }
        }
        let (mut agents, mut all) = (Vec::new(), Vec::new());
        let (here, resting) = agents_of(v, &t.team)?;
        for agent in here {
            let can = able(v, &agent)?;
            agents.push(ForTicket { lacks: can.lacks(v, &t)?, has: has(v, &agent, &t.id)?, agent });
            all.push(can);
        }
        // Those that come in a tie stay in the order of their names.
        agents.sort_by_key(|f| (f.lacks.needs.len() + f.lacks.repositories.len(), f.has));
        let nobody = nobody(v, &all.iter().collect::<Vec<_>>(), &t)?;
        let mut paused = Vec::new();
        for agent in resting.into_iter().filter(|_| nobody.is_some() || all.is_empty()) {
            if able(v, &agent)?.suits(v, &t)? {
                paused.push(agent);
            }
        }
        let left = left(v, &t.id)?;
        Ok(BeforeGiving {
            only_title: only_title(v, &t)?,
            same_as: same.map(SameAs::from),
            same_unseen,
            had: may_be_at_it(v, &t)?,
            stopped: stopped_at(v, &t)?,
            left_by: left.iter().map(|l| l.agent.clone()).collect(),
            left,
            nobody,
            paused,
            agents,
        })
    }
}
/// Says which agents left a ticket unfinished since a person last said something about it, if they are several.
/// `crates/app` fills it in.
pub struct LeftBy(pub fn(&View, &str) -> Result<Vec<LeftIt>, Fault>);
pub(crate) fn left(v: &View, ticket: &str) -> Result<Vec<LeftIt>, Fault> {
    v.service::<LeftBy>().map_or_else(|_| Ok(vec![]), |f| (f.0)(v, ticket))
}
/// Other tickets that it works on or is to begin, as far as the reader can see them. What waits for a look does not
/// keep it busy.
fn has(v: &View, agent: &str, except: &str) -> Result<u32, Fault> {
    const MOST: usize = 50;
    let held = v.by::<Ticket>("holder", &(agent,), None, MOST)?.items;
    let given = v.by::<Ticket>("assignee", &(agent, false), None, MOST)?.items;
    let busy = held.into_iter().chain(given).map(|t| t.at(v.now())).filter(|t| {
        t.id != except && t.hidden.is_none() && matches!(t.category, Category::NotStarted | Category::InProgress)
    });
    Ok(busy.map(|t| t.id).collect::<std::collections::BTreeSet<_>>().len() as u32)
}
