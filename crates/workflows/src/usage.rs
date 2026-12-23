//! What runs took: time, cost, waiting and how they ended, for each workflow and day (CI-18). It is
//! added up when a run ends, so that a question about a year reads a few hundred records.

use crate::definition::{Definition, Kind};
use crate::engine::version;
use crate::model::*;
use crate::ops::operation;
use crate::results::Unsteady;
use kernel::record::index;
use kernel::*;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Get>()
}

const DAY: u64 = 86_400_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UsageSum")]
pub struct Sum {
    pub runs: u64,
    pub succeeded: u64,
    pub failed: u64,
    pub cancelled: u64,
    /// Milliseconds that steps worked, added up also where they worked at once. Steps that wait for a
    /// time, a person or another workflow are left out.
    pub worked: u64,
    /// Milliseconds that work was ready and had to wait: for its turn, or for a machine.
    pub waited: u64,
    /// In millionths of a dollar.
    pub cost: u64,
}
impl Sum {
    fn add(&mut self, o: &Sum) {
        self.runs += o.runs;
        self.succeeded += o.succeeded;
        self.failed += o.failed;
        self.cancelled += o.cancelled;
        self.worked += o.worked;
        self.waited += o.waited;
        self.cost += o.cost;
    }
}
/// The runs of one workflow that ended on one day.
#[derive(Clone, Serialize, Deserialize)]
struct Tally {
    workflow: String,
    /// Days since 1970, in UTC.
    day: u64,
    place: Scope,
    sum: Sum,
    /// Milliseconds that each step ran, by its name in the workflow.
    steps: BTreeMap<String, u64>,
}
impl Record for Tally {
    const TABLE: &'static str = "workflow_usage";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.workflow.clone(), self.day)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("place", (&self.place.0, self.day)), index("day", (self.day,))]
    }
}

/// Counts a run that has just ended.
pub(crate) fn count(tx: &mut Tx, run: &Run, steps: &[StepRun]) -> Result<(), Fault> {
    let day = tx.now() / DAY;
    let none = || Tally {
        workflow: run.workflow.clone(),
        day,
        place: run.place.clone(),
        sum: Sum::default(),
        steps: BTreeMap::new(),
    };
    let mut t = tx.get::<Tally>(&(run.workflow.clone(), day))?.unwrap_or_else(none);
    let is = |s: RunState| u64::from(run.trial.is_none() && run.state == s);
    t.sum.add(&Sum {
        // A test is no sign of how well the workflow does, but it costs what it costs.
        runs: u64::from(run.trial.is_none()),
        succeeded: is(RunState::Succeeded),
        failed: is(RunState::Failed),
        cancelled: is(RunState::Cancelled),
        worked: 0,
        waited: run.waited + run.started_at.unwrap_or(tx.now()).saturating_sub(run.created_at),
        cost: steps.iter().map(|s| s.cost).sum(),
    });
    // The step itself stands for its items, which would count twice.
    let idle = |s: &StepRun| matches!(s.kind, Kind::Wait | Kind::Ask | Kind::Workflow);
    let counts =
        |s: &&StepRun| s.items.is_none() && s.reused_from.is_none() && s.state != StepState::Skipped && !idle(s);
    for s in steps.iter().filter(counts) {
        if let (Some(from), Some(to)) = (s.started_at, s.ended_at) {
            let ms = to.saturating_sub(from);
            t.sum.worked += ms;
            *t.steps.entry(s.id.clone()).or_default() += ms;
        }
    }
    tx.put(&t)
}

operation!(Get: UsageIn => Usage, "usage.get", "Usage", "Time, cost, waiting time and results of runs, by workflow, place and day, with suggestions for reducing them.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UsageIn {
    /// Everything you can see, if you name neither a place nor a workflow.
    #[serde(default)]
    pub place: Option<Scope>,
    #[serde(default)]
    pub workflow: Option<String>,
    /// Up to today. 30 if left out, and 366 at most.
    #[serde(default)]
    pub days: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Usage {
    pub all: Sum,
    /// The most expensive first, and by time where the cost is the same.
    pub by_workflow: Vec<UsageOf>,
    pub by_place: Vec<UsageOf>,
    /// The oldest first. Days without a run are left out.
    pub by_day: Vec<UsageOfDay>,
    pub suggestions: Vec<Suggestion>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UsageOf {
    /// The workflow's identifier, or the place.
    pub id: String,
    pub name: String,
    pub sum: Sum,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UsageOfDay {
    /// When the day began, in UTC.
    pub at: u64,
    pub sum: Sum,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UsageSuggestion")]
pub struct Suggestion {
    pub workflow: String,
    pub name: String,
    pub text: String,
}

impl Query for Get {
    fn run(v: &View, i: UsageIn) -> Result<Usage, Fault> {
        let today = v.now() / DAY;
        let from = (today + 1).saturating_sub(i.days.unwrap_or(30).clamp(1, 366));
        let tallies: Vec<Tally> = match (&i.workflow, &i.place) {
            (Some(w), None) => v.list::<Tally>(&(w,), None, usize::MAX)?.items,
            (None, Some(p)) => {
                v.require(p, Level::Read)?;
                v.by_from("place", &(&p.0,), &(&p.0, from), usize::MAX)?.items
            }
            (None, None) => v.by_from("day", &(), &(from,), usize::MAX)?.items,
            _ => return Err(Fault::invalid("Give either a workflow or a place, not both.")),
        };
        let mut all = Sum::default();
        let (mut works, mut places) = (BTreeMap::<String, (Sum, BTreeMap<String, u64>)>::new(), BTreeMap::new());
        let mut days = BTreeMap::<u64, Sum>::new();
        for t in tallies.iter().filter(|t| t.day >= from) {
            all.add(&t.sum);
            let (sum, steps) = works.entry(t.workflow.clone()).or_default();
            sum.add(&t.sum);
            for (id, ms) in &t.steps {
                *steps.entry(id.clone()).or_default() += ms;
            }
            places.entry(t.place.0.clone()).or_insert_with(Sum::default).add(&t.sum);
            days.entry(t.day).or_default().add(&t.sum);
        }
        let (mut by_workflow, mut suggestions) = (Vec::new(), Vec::new());
        for (id, (sum, steps)) in works {
            let Some(w) = v.get::<Workflow>(&id)? else { continue };
            if w.status != Status::Removed {
                let d = version(v, &w.id, w.version)?.definition;
                let unsteady = v.list::<Unsteady>(&(&w.id,), None, 100)?.items;
                let unsteady = unsteady.iter().filter(|u| u.last_at / DAY >= from && u.aside.is_none()).count();
                let say = |text| Suggestion { workflow: w.id.clone(), name: w.name.clone(), text };
                suggestions.extend(suggest(&sum, &steps, &d, unsteady).into_iter().map(say));
            }
            by_workflow.push(UsageOf { id, name: w.name, sum });
        }
        let mut by_place: Vec<_> =
            places.into_iter().map(|(id, sum)| UsageOf { name: id.clone(), id, sum }).collect::<Vec<_>>();
        for list in [&mut by_workflow, &mut by_place] {
            list.sort_by_key(|u| std::cmp::Reverse((u.sum.cost, u.sum.worked)));
        }
        let by_day = days.into_iter().map(|(day, sum)| UsageOfDay { at: day * DAY, sum }).collect();
        Ok(Usage { all, by_workflow, by_place, by_day, suggestions })
    }
}

/// What would save the most, as far as the numbers say. Nothing for a few runs, which say little.
fn suggest(sum: &Sum, steps: &BTreeMap<String, u64>, d: &Definition, unsteady: usize) -> Vec<String> {
    let mut all = Vec::new();
    if sum.runs < 5 {
        return all;
    }
    if sum.waited > sum.worked / 2 && sum.waited / sum.runs > 30_000 {
        let share = 100 * sum.waited / (sum.waited + sum.worked).max(1);
        all.push(format!(
            "{share}% of the time went into waiting for a turn or a machine. Attach another machine, or raise limits.at_once."
        ));
    }
    if unsteady > 0 && sum.failed > 0 {
        let what = if unsteady == 1 { "A test".to_owned() } else { format!("{unsteady} tests") };
        all.push(format!(
            "{what} passed and failed on the same contents, which makes people run it again. Fix it, or set it aside."
        ));
    }
    let time: u64 = steps.values().sum();
    if let Some((id, ms)) = steps.iter().max_by_key(|(_, ms)| **ms)
        && *ms > time / 2
        && ms / sum.runs > 60_000
        && let Some(s) = d.step(id).filter(|s| s.run.is_some())
    {
        let share = 100 * ms / time.max(1);
        if s.cache.is_empty() && s.reuse.is_empty() {
            all.push(format!(
                "The step {id} takes {share}% of the time and starts from nothing each time. Give it a cache for what it installs, or reuse for the files it depends on."
            ));
        } else if s.split.is_none() && s.check.is_some() {
            all.push(format!(
                "The step {id} takes {share}% of the time. If it runs tests, split divides them over machines."
            ));
        }
    }
    if sum.cancelled > sum.runs / 3 {
        all.push(format!(
            "{} of {} runs were cancelled. If newer ones make them useless, limits.overlap = \"cancel_older\" stops them sooner.",
            sum.cancelled, sum.runs
        ));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_name_what_costs_most_and_say_nothing_about_little() {
        let d = crate::definition::read("name = 'W'\n[[steps]]\nid = 'a'\nrun = 'x'\n[[steps]]\nid = 'b'\nrun = 'y'\n")
            .unwrap();
        let sum = Sum { runs: 10, succeeded: 6, failed: 4, worked: 2_000_000, waited: 3_000_000, ..Sum::default() };
        let steps = BTreeMap::from([("a".to_owned(), 1_800_000), ("b".to_owned(), 200_000)]);
        let all = suggest(&sum, &steps, &d, 1);
        assert_eq!(all.len(), 3, "{all:?}");
        assert!(all[0].starts_with("60%") && all[2].contains("The step a takes 90%"), "{all:?}");
        let quick = Sum { runs: 10, succeeded: 10, worked: 60_000, waited: 1000, ..Sum::default() };
        assert!(suggest(&quick, &BTreeMap::from([("a".to_owned(), 60_000)]), &d, 0).is_empty());
        assert!(suggest(&Sum { runs: 4, ..sum }, &steps, &d, 1).is_empty());
    }
}
