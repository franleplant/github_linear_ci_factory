use crate::model::*;
use crate::stand::{stand, standing};
use kernel::*;
use rules::freedom as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The latest pieces of work that are counted. That there are more is said.
const MOST: usize = 2_000;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FreedomIn {
    pub agent: String,
}
/// How work of one kind turned out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FreedomTally {
    pub ended: u32,
    pub reverted: u32,
    /// People looked at this many afterwards.
    pub looked: u32,
    /// And would not have accepted this many.
    pub disliked: u32,
    /// Someone named this many as the cause of a fault.
    #[serde(default)]
    pub brought: u32,
    /// How many turned out badly, each counted once.
    pub bad: u32,
}
impl FreedomTally {
    fn add(&mut self, o: &Outcome) {
        let (r, d) = (o.reverted_at.is_some(), o.looked == Some(false));
        self.ended += 1;
        self.reverted += u32::from(r);
        self.looked += u32::from(o.looked.is_some());
        self.disliked += u32::from(d);
        self.brought += u32::from(o.brought_at.is_some());
        self.bad += u32::from(o.bad_at().is_some());
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FreedomSays {
    TooFew,
    More,
    Stay,
    Less,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FreedomStand {
    Inside,
    Fell,
    Changed,
}
/// A policy that lets it do this without a person, or would.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FreedomPolicy {
    pub policy: String,
    pub title: String,
    pub address: String,
    /// It does something. Otherwise it only reports.
    pub on: bool,
    pub stand: FreedomStand,
    /// Why it does not hold.
    pub why: Option<String>,
    pub over: Vec<String>,
    /// It holds, but the agent changed since a person agreed, so one should look again.
    pub ask_again: bool,
    pub standing: Option<Standing>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FreedomPropose {
    pub op: String,
    pub input: Value,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FreedomRow {
    pub place: Scope,
    pub work: Work,
    pub risk: Risk,
    /// Since its model, instructions and tools are what they are now.
    pub now: FreedomTally,
    /// Before that.
    pub earlier: FreedomTally,
    /// What the record since then speaks for.
    pub says: FreedomSays,
    /// It can do this without a person now.
    pub alone: bool,
    pub policies: Vec<FreedomPolicy>,
    /// What a person could set to let it, if the record speaks for that.
    pub propose: Option<FreedomPropose>,
    /// You manage the place, so you can decide.
    pub can_decide: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Freedom {
    pub agent: String,
    pub rows: Vec<FreedomRow>,
    /// What it was, the latest first. Empty if it works in a program of its own. Nobody here can know then
    /// when it changes.
    pub eras: Vec<Era>,
    /// With fewer pieces of work than this, nothing speaks for more.
    pub enough: u32,
    /// There is older work that is not counted.
    pub cut: bool,
}
operation!(Show: FreedomIn => Freedom, "freedom.show", "What it may do alone", "How an agent's work turned out, by place, kind and risk, next to what it may do without a person, and whether the record speaks for more or less. Counts changes that merged and tickets that it closed, in places you can read.");
impl Query for Show {
    fn run(v: &View, i: FreedomIn) -> Result<Freedom, Fault> {
        let agent = v.get::<Member>(&i.agent)?.filter(|m| m.is_agent());
        let agent = agent.ok_or_else(|| Fault::not_found("such agent"))?.id;
        let ways = *v.service::<Ways>()?;
        let eras =
            v.as_system("since when an agent is what it is, which everyone may know", |v| (ways.eras)(v, &agent))?;
        let since = eras.first().map(|e| e.first);
        let all = v.by::<Outcome>("agent", &(&agent,), None, MOST)?;
        let mut rows = BTreeMap::<(Scope, Work, Risk), (FreedomTally, FreedomTally)>::new();
        for o in &all.items {
            let (now, earlier) = rows.entry((o.place.clone(), o.work, o.risk)).or_default();
            let old = o.version.zip(since).is_some_and(|(did, since)| did < since);
            if old { earlier } else { now }.add(o);
        }
        let mut out = Freedom { agent, rows: vec![], eras, enough: rule::ENOUGH, cut: all.next.is_some() };
        for ((place, work, risk), (now, earlier)) in rows {
            let can_decide = v.level(&place)? >= Level::Manage;
            let says = rule::says(rule::Record { ended: now.ended, bad: now.bad });
            let row = v.as_system("policies of a place that they can read", |v| {
                let mut policies = Vec::new();
                for t in (ways.policies)(v, &place, &out.agent)? {
                    if t.work != work || t.risk < risk {
                        continue;
                    }
                    policies.push(policy(v, t, &out.agent, &out.eras)?);
                }
                let alone = policies.iter().any(|p| p.on && p.stand == FreedomStand::Inside);
                let known = policies.iter().any(|p| p.on);
                // One that it fell out of is given back, and not set a second time.
                let propose = match says {
                    rule::Says::More if !alone && !known => (ways.more)(v, &place, &out.agent, work, risk)?,
                    _ => None,
                };
                let propose = propose.map(|(op, input)| FreedomPropose { op, input });
                Ok::<_, Fault>((policies, alone, propose))
            })?;
            let (policies, alone, propose) = row;
            let says = match says {
                rule::Says::TooFew => FreedomSays::TooFew,
                rule::Says::More => FreedomSays::More,
                rule::Says::Stay => FreedomSays::Stay,
                rule::Says::Less => FreedomSays::Less,
            };
            out.rows.push(FreedomRow { place, work, risk, now, earlier, says, alone, policies, propose, can_decide });
        }
        Ok(out)
    }
}
fn policy(v: &View, t: Terms, agent: &str, eras: &[Era]) -> Result<FreedomPolicy, Fault> {
    let now = stand(v, &t, agent)?;
    let standing = standing(v, agent, &t.policy)?;
    let agreed = standing.iter().filter_map(|s| s.given.as_ref()).map(|g| g.at).chain([t.set_at]).max();
    Ok(FreedomPolicy {
        ask_again: now.stand == rule::Stand::Inside && eras.len() > 1 && agreed.is_some_and(|a| eras[0].at > a),
        policy: t.policy,
        title: t.title,
        address: t.address,
        on: t.on,
        stand: match now.stand {
            rule::Stand::Inside => FreedomStand::Inside,
            rule::Stand::Fell => FreedomStand::Fell,
            rule::Stand::Changed => FreedomStand::Changed,
        },
        why: now.why,
        over: now.over,
        standing,
    })
}
/// Agents that lost their freedom in a place or changed, whose policies this member manages. For the page
/// that says what needs a person.
pub fn waiting(v: &View, most: usize) -> Result<Vec<Standing>, Fault> {
    let mut out = Vec::new();
    for s in v.list::<Standing>(&(), None, usize::MAX)?.items {
        if (s.changed.is_some() || s.lost.as_ref().is_some_and(|l| l.by.is_none()))
            && v.level(&s.place)? >= Level::Manage
        {
            out.push(s);
            if out.len() == most {
                break;
            }
        }
    }
    Ok(out)
}
