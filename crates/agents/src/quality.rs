//! How good the work of workflows and agents turned out to be (FAC-22): what became of the changes
//! they made, how much time people spent on them, and what a merged change cost.
//!
//! Changes live in another area, which tells this one through [`note`]. Work is counted in the week
//! in which it began, so that its cost and what came of it are in the same place.

use crate::operation;
use crate::ops::Agent;
use crate::work::Session;
use kernel::record::index;
use kernel::*;
use rules::agents as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use workflows::model::{Money, Run, Workflow};

pub(crate) fn register(r: Registry) -> Registry {
    // Those from 0.1.0 are not in the index by run.
    r.query::<Results>().put_again::<Change>("agent changes by run", None)
}
const WEEK: u64 = 7 * 24 * 3_600_000;
/// The most runs or changes that are counted. More than that is said in the answer.
const MOST: usize = 5000;
const SHOWN: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Became {
    /// Nobody decided about it yet.
    Open,
    Merged,
    /// It was merged, and taken back later.
    Reverted,
    /// It was closed without being merged.
    Abandoned,
}
/// A change that a run made, and what became of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChangeByRun")]
pub struct Change {
    /// Such as `pull:12`.
    pub subject: String,
    pub place: Scope,
    pub run: String,
    pub workflow: String,
    /// The version of the workflow.
    pub version: u64,
    pub agent: Option<String>,
    pub agent_version: Option<u64>,
    pub became: Became,
    /// How often a reviewer asked for changes.
    pub sent_back: u64,
    /// About how long people spent on it, in milliseconds, going by when they did something.
    pub human: u64,
    /// When each of them last did something.
    #[serde(default)]
    pub seen: BTreeMap<String, u64>,
    pub at: u64,
}
impl Record for Change {
    const TABLE: &'static str = "agent_change";
    type Key = String;
    fn key(&self) -> String {
        self.subject.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("workflow", (&self.workflow, u64::MAX - self.at, &self.subject))];
        all.push(index("run", (&self.run, &self.subject)));
        all.extend(self.agent.iter().map(|a| index("agent", (a, u64::MAX - self.at, &self.subject))));
        all
    }
}

/// Something that happened to a change.
pub struct Told {
    pub subject: String,
    pub place: Scope,
    /// Who made it, and in which run.
    pub author: Author,
    /// What it is now, apart from being taken back.
    pub became: Became,
    pub taken_back: bool,
    /// A reviewer just asked for changes.
    pub sent_back: bool,
}
/// Takes in what happened to a change, done by the actor. Changes that no run made are left out.
pub fn note(tx: &mut Tx, t: Told) -> Result<(), Fault> {
    let Some(run) = t.author.run.clone() else { return Ok(()) };
    let actor = tx.actor().clone();
    let now = tx.now();
    tx.as_system("what became of work is counted, whoever decides about it", |tx| {
        let known = tx.get::<Change>(&t.subject)?;
        let mut c = match known {
            Some(c) => c,
            None => {
                let Some(r) = tx.get::<Run>(&run)? else { return Ok(()) };
                let agent = tx.get::<Agent>(&t.author.member)?;
                Change {
                    subject: t.subject,
                    place: t.place,
                    run,
                    workflow: r.workflow,
                    version: r.version,
                    agent: agent.as_ref().map(|a| a.id.clone()),
                    agent_version: agent.map(|a| a.version),
                    became: Became::Open,
                    sent_back: 0,
                    human: 0,
                    seen: BTreeMap::new(),
                    at: now,
                }
            }
        };
        c.became = match t.became {
            Became::Merged if t.taken_back || c.became == Became::Reverted => Became::Reverted,
            b => b,
        };
        c.sent_back += u64::from(t.sent_back);
        // Only what a person did themselves, and not a run or a program for them.
        let person = actor.run.is_none()
            && actor.author().client.is_none()
            && tx.get::<Member>(&actor.member)?.is_some_and(|m| m.is_active_person());
        if person {
            c.human += rule::attention(c.seen.get(&actor.member).copied(), now);
            c.seen.insert(actor.member, now);
        }
        tx.put(&c)
    })
}

/// Another change put back what this one had changed, so it did not last, though nobody reverted it.
pub fn undone(tx: &mut Tx, subject: &str) -> Result<(), Fault> {
    if let Some(mut c) = tx.get::<Change>(&subject.to_owned())?.filter(|c| c.became == Became::Merged) {
        c.became = Became::Reverted;
        tx.put(&c)?;
    }
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Quality {
    /// Runs or tasks that began.
    pub runs: u64,
    /// In millionths of a dollar.
    pub cost: u64,
    pub open: u64,
    /// Merged, and not taken back.
    pub merged: u64,
    pub reverted: u64,
    pub abandoned: u64,
    /// Changes for which a reviewer asked for more at least once.
    pub sent_back: u64,
    /// About how long people spent on the changes, in milliseconds.
    pub human: u64,
}
impl Quality {
    fn add(&mut self, c: &Change) {
        match c.became {
            Became::Open => self.open += 1,
            Became::Merged => self.merged += 1,
            Became::Reverted => self.reverted += 1,
            Became::Abandoned => self.abandoned += 1,
        }
        self.sent_back += u64::from(c.sent_back > 0);
        self.human += c.human;
    }
    fn ran(&mut self, cost: u64) {
        self.runs += 1;
        self.cost += cost;
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct QualityWeek {
    /// The end of these 7 days. The last ones end now.
    pub until: u64,
    pub quality: Quality,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct QualityVersion {
    pub version: u64,
    pub quality: Quality,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct QualityIn {
    /// Either a workflow, or an agent.
    #[serde(default)]
    pub workflow: Option<String>,
    #[serde(default)]
    pub agent: Option<String>,
    /// How far to look back, up to 52. 12 if left out.
    #[serde(default)]
    pub weeks: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct QualityOut {
    pub total: Quality,
    /// What everything cost for each change that was merged and stayed, in millionths of a dollar.
    /// Absent if there is none.
    pub cost_of_merged: Option<u64>,
    /// Oldest first. Work counts in the week in which it began.
    pub weeks: Vec<QualityWeek>,
    /// Latest first.
    pub versions: Vec<QualityVersion>,
    /// The latest changes.
    pub changes: Vec<Change>,
    /// There was more than could be counted.
    pub cut: bool,
}
operation!(Results: QualityIn => QualityOut, "agents.quality", "Quality of work", "What became of the changes that a workflow or an agent made: how many were merged, taken back, sent back by a reviewer or abandoned, about how much time people spent on them, and what a merged change cost. Only work in places you can read is counted.");
impl Query for Results {
    fn run(v: &View, i: QualityIn) -> Result<QualityOut, Fault> {
        let weeks = i.weeks.unwrap_or(12).clamp(1, 52);
        let now = v.now();
        let from = now.saturating_sub(weeks * WEEK);
        let (index, id) = match (i.workflow, i.agent) {
            (Some(w), None) => {
                v.get::<Workflow>(&w)?.ok_or_else(|| Fault::not_found("such workflow"))?;
                ("workflow", w)
            }
            (None, Some(a)) => {
                v.get::<Agent>(&a)?.ok_or_else(|| Fault::not_found("such agent"))?;
                ("agent", a)
            }
            _ => return Err(Fault::invalid("Name either a workflow or an agent.")),
        };
        // When each piece of work began, by which version, and what it cost.
        let (began, mut cut) = if index == "workflow" { runs(v, &id, from)? } else { tasks(v, &id, from)? };
        let changes = v.by::<Change>(index, &(&id,), None, MOST)?;
        cut |= changes.next.is_some() && changes.items.last().is_some_and(|c| c.at >= from);
        let mut changes = changes.items;
        changes.retain(|c| c.at >= from);

        let mut out = QualityOut {
            total: Quality::default(),
            cost_of_merged: None,
            weeks: (0..weeks)
                .rev()
                .map(|back| QualityWeek { until: now.saturating_sub(back * WEEK), quality: Quality::default() })
                .collect(),
            versions: Vec::new(),
            changes: Vec::new(),
            cut,
        };
        let mut versions = BTreeMap::<u64, Quality>::new();
        let mut each = |at: u64, version: u64, add: &dyn Fn(&mut Quality)| {
            add(&mut out.total);
            add(versions.entry(version).or_default());
            let back = usize::try_from((now - at.min(now)) / WEEK).unwrap_or(usize::MAX);
            if let Some(w) = out.weeks.iter_mut().rev().nth(back) {
                add(&mut w.quality);
            }
        };
        for (at, version, cost) in began {
            each(at, version, &|q| q.ran(cost));
        }
        for c in &changes {
            let version = if index == "workflow" { c.version } else { c.agent_version.unwrap_or_default() };
            each(c.at, version, &|q| q.add(c));
        }
        out.cost_of_merged = out.total.cost.checked_div(out.total.merged);
        out.versions =
            versions.into_iter().rev().map(|(version, quality)| QualityVersion { version, quality }).collect();
        changes.truncate(SHOWN);
        // Who looked at it when is for nobody else.
        changes.iter_mut().for_each(|c| c.seen.clear());
        out.changes = changes;
        Ok(out)
    }
}
type Began = (Vec<(u64, u64, u64)>, bool);
fn runs(v: &View, workflow: &str, from: u64) -> Result<Began, Fault> {
    let all = v.by::<Run>("workflow", &(workflow,), None, MOST)?;
    let cut = all.next.is_some() && all.items.last().is_some_and(|r| r.created_at >= from);
    let mut out = Vec::new();
    for r in all.items.into_iter().filter(|r| r.created_at >= from) {
        let cost = v.get::<Money>(&format!("run:{}", r.id))?.map_or(0, |m| m.spent);
        out.push((r.created_at, r.version, cost));
    }
    Ok((out, cut))
}
fn tasks(v: &View, agent: &str, from: u64) -> Result<Began, Fault> {
    let all =
        v.as_system("only of runs that they may see, below", |v| v.by::<Session>("agent", &(agent,), None, MOST))?;
    let mut out = Vec::new();
    let mut last = u64::MAX;
    for s in all.items {
        if let Some(r) = v.get::<Run>(&s.run)?.filter(|r| !r.rehearsal) {
            last = r.created_at;
            if r.created_at >= from {
                out.push((r.created_at, s.version, s.cost));
            }
        }
    }
    Ok((out, all.next.is_some() && last >= from))
}
