//! What was spent, on what, and for whom, a day at a time (ADM-3). Everything that a budget pays
//! for goes through `engine::settle`, which writes it down here in the same commit. So the two
//! never disagree, and a question about a year reads one record for each day and combination.

use crate::model::*;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const DAY: u64 = 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "SpentOn")]
pub enum What {
    /// Requests to a model.
    Model,
    /// Time on machines.
    Machine,
}
/// What some money was spent on. Empty where there is none: a question in the search box belongs
/// to no workflow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Spent {
    pub what: What,
    pub place: Scope,
    #[serde(default)]
    pub workflow: String,
    #[serde(default)]
    pub agent: String,
    /// The person it was done for: who asked for it or started it, or who answers for the agent or
    /// workflow that did.
    #[serde(default)]
    pub person: String,
}
impl Spent {
    /// Something that someone asked a model for outside of any run.
    pub fn asked(place: &Scope, by: &str) -> Self {
        let (workflow, agent) = Default::default();
        Spent { what: What::Model, place: place.clone(), workflow, agent, person: by.into() }
    }
    pub fn by_run(v: &View, run: &Run, what: What) -> Result<Self, Fault> {
        let place = run.place.clone();
        let owner = v.get::<Workflow>(&run.workflow)?.map(|w| w.owner);
        let asked = [run.asked_by.clone(), run.cause.author.as_ref().map(|a| a.member.clone()), owner];
        let person = match asked.into_iter().flatten().find(|m| !m.is_empty()) {
            Some(m) => behind(v, &m)?,
            None => String::new(),
        };
        Ok(Spent { what, place, workflow: run.workflow.clone(), agent: String::new(), person })
    }
}
/// The person themselves, or whoever answers for an agent. Nobody if that is a whole team.
fn behind(v: &View, member: &str) -> Result<String, Fault> {
    v.as_system("who pays is worked out for everyone in the same way", |v| {
        Ok(match v.get::<Member>(&member.to_owned())? {
            Some(m) if m.is_agent() => match m.sponsor {
                Some(Subject::Member(id)) => id,
                _ => String::new(),
            },
            Some(m) => m.id,
            None => String::new(),
        })
    })
}

/// All of one kind that was spent on one day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DayOf {
    /// Days since 1970, in UTC.
    pub day: u64,
    #[serde(flatten)]
    pub on: Spent,
    /// In millionths of a dollar.
    pub cost: u64,
}
impl Record for DayOf {
    const TABLE: &'static str = "spent";
    type Key = (u64, String, String, String, String);
    fn key(&self) -> Self::Key {
        key(self.day, &self.on)
    }
    fn scope(&self) -> Scope {
        self.on.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("place", (&self.on.place.0, self.day)), index("day", (self.day,))]
    }
}
fn key(day: u64, on: &Spent) -> (u64, String, String, String, String) {
    let what = match on.what {
        What::Model => "model",
        What::Machine => "machine",
    };
    (day, on.place.0.clone(), on.workflow.clone(), on.agent.clone(), format!("{what} {}", on.person))
}

/// Which goal a run works for, such as `project:k3f9`, if any. `crates/app` fills it in.
pub struct GoalOf(pub fn(&View, &Run) -> Result<Option<String>, Fault>);

/// What was spent on a goal on one day, by runs of one place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ForGoal {
    /// Such as `project:k3f9`. What it was for when it was spent.
    pub goal: String,
    pub place: Scope,
    /// Days since 1970, in UTC.
    pub day: u64,
    pub models: u64,
    pub machines: u64,
}
impl Record for ForGoal {
    const TABLE: &'static str = "spent_for";
    type Key = (String, u64, String);
    fn key(&self) -> Self::Key {
        (self.goal.clone(), self.day, self.place.0.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("day", (self.day,))]
    }
}
pub(crate) fn write_goal(tx: &mut Tx, run: &Run, what: What, cost: u64) -> Result<(), Fault> {
    let Some(of) = tx.service::<GoalOf>().ok().map(|g| g.0).filter(|_| cost > 0) else { return Ok(()) };
    tx.as_system("what is spent is written down, whoever spends it", |tx| {
        let Some(goal) = of(tx, run)? else { return Ok(()) };
        let new = ForGoal { goal, place: run.place.clone(), day: tx.now() / DAY, models: 0, machines: 0 };
        let mut d = tx.get::<ForGoal>(&new.key())?.unwrap_or(new);
        match what {
            What::Model => d.models = d.models.saturating_add(cost),
            What::Machine => d.machines = d.machines.saturating_add(cost),
        }
        tx.put(&d)
    })
}
/// What was spent on goals since a day, or on one goal ever, by runs in places that the actor can see.
pub fn on_goals(v: &View, goal: Option<&str>, day: u64) -> Result<Vec<ForGoal>, Fault> {
    Ok(match goal {
        Some(g) => v.list::<ForGoal>(&(g,), None, usize::MAX)?.items,
        None => v.by_from("day", &(), &(day,), usize::MAX)?.items,
    })
}

pub(crate) fn write_down(tx: &mut Tx, on: &Spent, cost: u64) -> Result<(), Fault> {
    if cost == 0 {
        return Ok(());
    }
    let day = tx.now() / DAY;
    tx.as_system("what is spent is written down, whoever spends it", |tx| {
        let old = tx.get::<DayOf>(&key(day, on))?.map_or(0, |d| d.cost);
        tx.put(&DayOf { day, on: on.clone(), cost: old.saturating_add(cost) })?;
        crate::jumps::write_down(tx, on, day, cost)
    })
}
/// What was spent since a day, as far as the actor can see it.
pub fn since(v: &View, place: Option<&Scope>, day: u64) -> Result<Vec<DayOf>, Fault> {
    Ok(match place {
        Some(p) => v.by_from("place", &(&p.0,), &(&p.0, day), usize::MAX)?.items,
        None => v.by_from("day", &(), &(day,), usize::MAX)?.items,
    })
}
