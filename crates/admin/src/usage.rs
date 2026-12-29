//! What the organization uses and what it costs, on one page: models, machines and storage, by
//! team, repository, workflow, agent and person (ADM-3).
//!
//! Spending is written down as it happens: see `workflows::spending`. Storage is measured once a
//! day, by going through the records that name contents, a few at a time.

use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use workflows::model::{Money, Workflow};
use workflows::spending::{self, DAY, What};

const MEASURE: &str = "storage.measure";
/// Records looked at in one step.
const FEW: usize = 500;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Costs>().reaction(daily).timer(MEASURE, measure)
}

/// Some of the records that name contents: where each belongs, and how large it is. The app says
/// which there are, one table after another.
pub struct Sizes {
    pub tables: Vec<Read>,
}
pub type Read = fn(&View, after: Option<&str>, limit: usize) -> Result<Sized, Fault>;
pub struct Sized {
    pub items: Vec<(Scope, u64)>,
    pub next: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StorageUsed")]
pub struct Used {
    pub files: u64,
    pub bytes: u64,
}
impl Used {
    fn add(&mut self, o: Used) {
        self.files += o.files;
        self.bytes += o.bytes;
    }
}

/// What was stored on one day, by place. What belongs to a conversation or to a person counts for
/// the organization, so that it says nothing about private places.
#[derive(Clone, Serialize, Deserialize)]
struct Stored {
    day: u64,
    places: BTreeMap<String, Used>,
}
impl Record for Stored {
    const TABLE: &'static str = "stored";
    type Key = u64;
    fn key(&self) -> u64 {
        // The latest is the first.
        u64::MAX - self.day
    }
    fn scope(&self) -> Scope {
        Scope("measures".into())
    }
}
/// The measuring that goes on now, or did last.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Storing {
    began: u64,
    table: usize,
    after: Option<String>,
    places: BTreeMap<String, Used>,
}
impl Record for Storing {
    const TABLE: &'static str = "storing";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope("measures".into())
    }
}

/// Begins to measure with the first thing that happens on a day.
fn daily(tx: &mut Tx, _: &Event) -> Result<(), Fault> {
    let now = tx.now();
    tx.as_system("storage is measured whoever is here", |tx| {
        if tx.get::<Storing>(&())?.is_some_and(|s| s.began / DAY == now / DAY) {
            return Ok(());
        }
        tx.put(&Storing { began: now, ..Storing::default() })?;
        tx.at(MEASURE, &Scope::org(), Value::from(now), now).map(drop)
    })
}
fn measure(tx: &mut Tx, began: &Value) -> Result<(), Fault> {
    let Some(mut s) = tx.get::<Storing>(&())?.filter(|s| *began == s.began) else { return Ok(()) };
    let Some(read) = tx.service::<Sizes>()?.tables.get(s.table) else {
        return tx.put(&Stored { day: s.began / DAY, places: s.places });
    };
    let some = read(tx, s.after.as_deref(), FEW)?;
    for (place, bytes) in some.items {
        let kind = place.0.split(':').next().unwrap_or_default();
        let place = if matches!(kind, "team" | "repo") { place } else { Scope::org() };
        s.places.entry(place.0).or_default().add(Used { files: 1, bytes });
    }
    s.after = some.next;
    if s.after.is_none() {
        s.table += 1;
    }
    tx.put(&s)?;
    tx.at(MEASURE, &Scope::org(), Value::from(s.began), tx.now()).map(drop)
}

/// What the actor can see of a goal: its name, and how many of its tickets were done since a time. The
/// app fills it in.
pub struct Goals(pub fn(&View, &str, u64) -> Result<Option<GoalSeen>, Fault>);
#[derive(Default)]
pub struct GoalSeen {
    pub name: String,
    pub done: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CostOfGoal {
    /// Such as `project:k3f9`.
    pub id: String,
    /// Empty if you cannot see the goal.
    pub name: String,
    pub cost: Cost,
    /// Tickets of the goal that were done in these days, by anyone.
    pub done: u64,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CostsIn {
    /// A team or repository, such as `team:core`. Everything you can see, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    /// Up to today. 30 if left out, and 366 at most.
    #[serde(default)]
    pub days: Option<u64>,
    /// Only for this goal, such as `project:k3f9`: `goals` then has all that was ever spent on it.
    #[serde(default)]
    pub goal: Option<String>,
}
/// Amounts are in millionths of a dollar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Cost {
    pub models: u64,
    pub machines: u64,
}
impl Cost {
    fn add(&mut self, what: What, cost: u64) {
        match what {
            What::Model => self.models += cost,
            What::Machine => self.machines += cost,
        }
    }
    fn all(self) -> u64 {
        self.models + self.machines
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CostOf {
    /// The identifier of the workflow, agent or person, or the place. Empty for what belongs to none.
    pub id: String,
    pub name: String,
    pub cost: Cost,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CostOfDay {
    /// When the day began, in UTC.
    pub at: u64,
    pub cost: Cost,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StorageOf {
    pub id: String,
    pub name: String,
    pub used: Used,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Storage {
    /// When it was measured, which is once a day. Absent if it was not yet.
    pub at: Option<u64>,
    /// The largest first.
    pub places: Vec<StorageOf>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CostsOut {
    pub all: Cost,
    /// The most expensive first, here and in the lists below.
    pub teams: Vec<CostOf>,
    pub repositories: Vec<CostOf>,
    pub workflows: Vec<CostOf>,
    pub agents: Vec<CostOf>,
    /// Whoever asked for the work or started it, or answers for the agent or workflow that did.
    pub people: Vec<CostOf>,
    /// The goals that runs worked for when they spent it.
    #[serde(default)]
    pub goals: Vec<CostOfGoal>,
    /// The oldest first. Days that cost nothing are left out.
    pub days: Vec<CostOfDay>,
    pub storage: Storage,
    /// Those that are most used up first.
    pub budgets: Vec<Money>,
}
pub struct Costs;
impl Operation for Costs {
    const NAME: &'static str = "usage.costs";
    const TITLE: &'static str = "Costs";
    const ABOUT: &'static str = "What was spent on models and machines, by team, repository, workflow, agent and person, how much is stored, and how far budgets are used up.";
    type In = CostsIn;
    type Out = CostsOut;
}
impl Query for Costs {
    fn run(v: &View, i: CostsIn) -> Result<CostsOut, Fault> {
        if let Some(p) = &i.place {
            v.require(p, Level::Read)?;
        }
        let from = (v.now() / DAY + 1).saturating_sub(i.days.unwrap_or(30).clamp(1, 366));
        let mut all = Cost::default();
        let mut by: [BTreeMap<String, Cost>; 5] = Default::default();
        let mut days = BTreeMap::<u64, Cost>::new();
        for d in spending::since(v, i.place.as_ref(), from)? {
            let (what, cost) = (d.on.what, d.cost);
            all.add(what, cost);
            days.entry(d.day).or_default().add(what, cost);
            let [teams, repositories, workflows, agents, people] = &mut by;
            match d.on.place.0.split_once(':') {
                Some(("team", _)) => teams.entry(d.on.place.0.clone()).or_default().add(what, cost),
                Some(("repo", _)) => repositories.entry(d.on.place.0.clone()).or_default().add(what, cost),
                _ => {}
            }
            workflows.entry(d.on.workflow).or_default().add(what, cost);
            agents.entry(d.on.agent).or_default().add(what, cost);
            people.entry(d.on.person).or_default().add(what, cost);
        }
        let mut goals = BTreeMap::<String, Cost>::new();
        for g in spending::on_goals(v, i.goal.as_deref(), from)? {
            if i.place.as_ref().is_none_or(|p| *p == g.place) {
                let c = goals.entry(g.goal).or_default();
                c.add(What::Model, g.models);
                c.add(What::Machine, g.machines);
            }
        }
        let ever = i.goal.is_some();
        let mut on_goals = Vec::new();
        for (id, cost) in goals {
            let since = if ever { 0 } else { from * DAY };
            let known = v.service::<Goals>().map_or(Ok(None), |g| (g.0)(v, &id, since))?;
            let GoalSeen { name, done } = known.unwrap_or_default();
            on_goals.push(CostOfGoal { id, name, cost, done });
        }
        on_goals.sort_by_key(|g| std::cmp::Reverse(g.cost.all()));
        let named = |all: BTreeMap<String, Cost>, name: &dyn Fn(&str) -> Result<String, Fault>| {
            let mut list = Vec::new();
            for (id, cost) in all {
                list.push(CostOf { name: name(&id)?, id, cost });
            }
            list.sort_by_key(|c| std::cmp::Reverse(c.cost.all()));
            Ok::<_, Fault>(list)
        };
        let place = |id: &str| place_name(v, id);
        let member = |id: &str| Ok(v.get::<Member>(&id.to_owned())?.map(|m| m.name).unwrap_or_default());
        let workflow = |id: &str| Ok(v.get::<Workflow>(&id.to_owned())?.map(|w| w.name).unwrap_or_default());
        let [teams, repositories, workflows, agents, people] = by;
        let mut budgets = Vec::new();
        for m in v.list::<Money>(&(), None, usize::MAX)?.items {
            let about = i.place.as_ref().is_none_or(|p| m.place == *p);
            if about && !m.id.starts_with("run:") {
                budgets.push(m.at(v.now()));
            }
        }
        let share = |m: &Money| u128::from(m.spent + m.aside) * 1000 / u128::from(m.limit.max(1));
        budgets.sort_by_key(|m| std::cmp::Reverse(share(m)));
        Ok(CostsOut {
            all,
            teams: named(teams, &place)?,
            repositories: named(repositories, &place)?,
            workflows: named(workflows, &workflow)?,
            agents: named(agents, &member)?,
            people: named(people, &member)?,
            goals: on_goals,
            days: days.into_iter().map(|(d, cost)| CostOfDay { at: d * DAY, cost }).collect(),
            storage: storage(v, i.place.as_ref())?,
            budgets,
        })
    }
}
fn place_name(v: &View, id: &str) -> Result<String, Fault> {
    Ok(v.get::<Place>(&id.to_owned())?.map_or_else(|| id.to_owned(), |p| p.name))
}
fn storage(v: &View, place: Option<&Scope>) -> Result<Storage, Fault> {
    let read = |v: &View| v.list::<Stored>(&(), None, 1);
    let Some(last) = v.as_system("each place is looked at below", read)?.items.pop() else {
        return Ok(Storage { at: None, places: Vec::new() });
    };
    let mut places = Vec::new();
    for (id, used) in last.places {
        let scope = Scope(id.clone());
        if place.is_none_or(|p| *p == scope) && v.level(&scope)? >= Level::Read {
            places.push(StorageOf { name: place_name(v, &id)?, id, used });
        }
    }
    places.sort_by_key(|p| std::cmp::Reverse(p.used.bytes));
    Ok(Storage { at: Some(last.day * DAY), places })
}
