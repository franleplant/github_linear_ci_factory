//! Telling whoever answers for an agent or a workflow that it suddenly costs far more than it usually
//! does (ADM-3), on the day it happens and long before a budget is used up. The rule is
//! `rules::budget::jumped`. What a day usually costs is kept for each of them, so that nothing has to
//! be added up with every request to a model.

use crate::model::*;
use crate::ops::operation;
use crate::spending::{DAY, DayOf, Spent};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use rules::budget;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How far back anything counts as usual, in days.
const BACK: u64 = 28;
/// For how long a jump is shown when nobody does anything about it.
const SHOWN: u64 = 14;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Jumps>().command::<Expected>().reaction(dealt_with)
}

/// What something cost on each day on which it cost anything.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Pace {
    /// `agent:…`, or `workflow:…` for what no agent spent.
    pub of: String,
    /// Days since 1970 in UTC, and what each cost in millionths of a dollar.
    pub days: BTreeMap<u64, u64>,
    #[serde(default)]
    pub jump: Option<Jump>,
    /// What a person said is expected, and until when that counts.
    #[serde(default)]
    pub known: Option<KnownCost>,
}
/// It cost far more than usual, and nobody did anything about it yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CostJump")]
pub struct Jump {
    /// The first day on which it did.
    pub day: u64,
    pub at: u64,
    /// What a day cost before.
    pub usual: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KnownCost {
    /// The most that it cost on a day until then.
    pub most: u64,
    pub day: u64,
    pub by: Author,
}
impl Record for Pace {
    const TABLE: &'static str = "pace";
    type Key = String;
    fn key(&self) -> String {
        self.of.clone()
    }
    /// It adds up what was spent in all places, so only those who answer for it are shown it.
    fn scope(&self) -> Scope {
        Scope("pace".into())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        if self.jump.is_some() { vec![index("jump", (true,))] } else { vec![] }
    }
}

/// Called with everything that is written down as spent.
pub(crate) fn write_down(tx: &mut Tx, on: &Spent, day: u64, cost: u64) -> Result<(), Fault> {
    let of = match (on.agent.as_str(), on.workflow.as_str()) {
        ("", "") => return Ok(()),
        ("", w) => format!("workflow:{w}"),
        (a, _) => format!("agent:{a}"),
    };
    let mut p = match tx.get::<Pace>(&of)? {
        Some(mut p) => {
            *p.days.entry(day).or_default() += cost;
            p
        }
        None => Pace { days: before(tx, on, day)?, of: of.clone(), jump: None, known: None },
    };
    p.days.retain(|d, _| d + BACK >= day);
    p.known = p.known.filter(|k| k.day + BACK >= day);
    p.jump = p.jump.filter(|j| j.day + SHOWN >= day);
    let usual = budget::usual(p.days.range(..day).map(|(_, c)| *c).collect());
    if let Some(usual) = usual.filter(|_| p.jump.is_none())
        && budget::jumped(p.days[&day], usual, p.known.as_ref().map(|k| k.most))
    {
        p.jump = Some(Jump { day, at: tx.now(), usual });
        let place = if on.agent.is_empty() { on.place.clone() } else { Scope::org() };
        tx.emit(&place, &of, &CostJumped { of: of.clone() })?;
    }
    tx.put(&p)
}
/// What it cost before anyone kept this, today included.
fn before(v: &View, on: &Spent, day: u64) -> Result<BTreeMap<u64, u64>, Fault> {
    let mut days = BTreeMap::new();
    for d in v.by_from::<DayOf>("day", &(), &(day.saturating_sub(BACK),), usize::MAX)?.items {
        let same = if on.agent.is_empty() {
            d.on.agent.is_empty() && d.on.workflow == on.workflow
        } else {
            d.on.agent == on.agent
        };
        if same {
            *days.entry(d.day).or_default() += d.cost;
        }
    }
    Ok(days)
}

/// Pausing it, or saying what it may cost, answers what was told.
fn dealt_with(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let of = match e.kind.as_str() {
        "agent.paused" => format!("agent:{}", e.data["agent"].as_str().unwrap_or_default()),
        "workflow.paused" => format!("workflow:{}", e.data["workflow"].as_str().unwrap_or_default()),
        "budget.set" => e.data["budget"].as_str().unwrap_or_default().to_owned(),
        _ => return Ok(()),
    };
    tx.as_system("whoever may do that may end this", |tx| know(tx, &of))
}
fn know(tx: &mut Tx, of: &str) -> Result<(), Fault> {
    let Some(p) = tx.get::<Pace>(&of.to_owned())?.filter(|p| p.jump.is_some()) else { return Ok(()) };
    let most = p.days.values().copied().max().unwrap_or_default();
    let known = Some(KnownCost { most, day: tx.now() / DAY, by: tx.actor().author() });
    tx.put(&Pace { jump: None, known, ..p })?;
    let place = match of.split_once(':') {
        Some(("workflow", w)) => tx.get::<Workflow>(&w.to_owned())?.map(|w| w.place),
        _ => None,
    };
    tx.emit(&place.unwrap_or_else(Scope::org), of, &CostExpected { of: of.to_owned() })
}

/// Whether the actor answers for an agent or a workflow.
pub fn answers(v: &View, of: &str) -> Result<bool, Fault> {
    let me = &v.actor().member;
    let of_member = |m: &Member| {
        Ok::<_, Fault>(match &m.sponsor {
            Some(Subject::Member(s)) => s == me,
            Some(Subject::Team(t)) => v.is_in_team(me, t)?,
            None => false,
        })
    };
    v.as_system("only whether they answer for it", |v| {
        let member = |id: &str| v.get::<Member>(&id.to_owned());
        Ok(match of.split_once(':') {
            Some(("agent", a)) => member(a)?.filter(|m| m.active).map_or(Ok(false), |m| of_member(&m))?,
            Some(("workflow", w)) => match v.get::<Workflow>(&w.to_owned())?.filter(|w| w.status != Status::Removed) {
                Some(w) => w.owner == *me || member(&w.owner)?.map_or(Ok(false), |m| of_member(&m))?,
                None => false,
            },
            _ => false,
        })
    })
}
/// Whether the actor may do something about it, and so sees what it costs everywhere.
fn may(v: &View, of: &str) -> Result<bool, Fault> {
    let place = match of.split_once(':') {
        Some(("workflow", w)) => match v.get::<Workflow>(&w.to_owned())?.filter(|w| w.status != Status::Removed) {
            Some(w) => w.place,
            None => return Ok(false),
        },
        Some(("agent", a)) if v.get::<Member>(&a.to_owned())?.is_some_and(|m| m.active) => Scope::org(),
        _ => return Ok(false),
    };
    Ok(v.level(&place)? >= Level::Manage || (v.level(&place)? >= Level::Read && answers(v, of)?))
}

/// Something that costs far more than it usually does. Amounts are in millionths of a dollar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Jumped {
    /// `agent:…` or `workflow:…`.
    pub of: String,
    pub name: String,
    /// When that was noticed.
    pub at: u64,
    /// When the first such day began, in UTC.
    pub since: u64,
    /// What it cost on a day before, on days on which it cost anything.
    pub usual: u64,
    /// The most that it cost on a day since.
    pub most: u64,
    /// All that it cost since then, that day included.
    pub sum: u64,
}
/// Those that the actor may do something about, what cost most first.
pub fn open(v: &View) -> Result<Vec<Jumped>, Fault> {
    let all = v.as_system("who may see each is asked below", |v| {
        v.by::<Pace>("jump", &(true,), None, usize::MAX).map(|p| p.items)
    })?;
    let mut found = Vec::new();
    for p in all {
        let Some(j) = p.jump.filter(|j| j.day + SHOWN >= v.now() / DAY) else { continue };
        if !may(v, &p.of)? {
            continue;
        }
        let since = p.days.range(j.day..).map(|(_, c)| *c);
        let (most, sum) = (since.clone().max().unwrap_or_default(), since.sum());
        let name = match p.of.split_once(':') {
            Some(("workflow", w)) => v.get::<Workflow>(&w.to_owned())?.map(|w| w.name),
            Some((_, a)) => v.get::<Member>(&a.to_owned())?.map(|m| m.name),
            None => None,
        };
        found.push(Jumped {
            of: p.of,
            name: name.unwrap_or_default(),
            at: j.at,
            since: j.day * DAY,
            usual: j.usual,
            most,
            sum,
        });
    }
    found.sort_by_key(|j| std::cmp::Reverse(j.sum));
    Ok(found)
}

operation!(Jumps: JumpsIn => JumpsOut, "usage.jumps", "Costs far more than usual", "Agents and workflows that cost at least five times as much in one day as they usually do, and at least a dollar more. You see those that you answer for or manage, until someone pauses them, limits them, or says that it is expected.");
#[derive(Default, Serialize, Deserialize, JsonSchema)]
pub struct JumpsIn {
    /// Only this one, such as `agent:k3f9`.
    #[serde(default)]
    pub of: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct JumpsOut {
    /// What cost most first.
    pub items: Vec<Jumped>,
}
impl Query for Jumps {
    fn run(v: &View, i: JumpsIn) -> Result<JumpsOut, Fault> {
        let items = open(v)?.into_iter().filter(|j| i.of.as_ref().is_none_or(|o| *o == j.of)).collect();
        Ok(JumpsOut { items })
    }
}

operation!(Expected: WhichCost => Settled, "usage.expected", "This cost is expected", "Says that an agent or workflow is meant to cost as much as it does now. Nobody is told again unless a day costs twice as much as the dearest one so far, or four weeks have passed. Only a person can do it.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichCost {
    /// `agent:…` or `workflow:…`.
    pub of: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CostIsExpected")]
pub struct Settled {
    pub of: String,
}
impl Command for Expected {
    fn run(tx: &mut Tx, i: WhichCost) -> Result<Settled, Fault> {
        let me = tx.actor().member.clone();
        if !tx.get::<Member>(&me)?.is_some_and(|m| m.is_active_person()) {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person can say that a cost is expected. Ask whoever answers for this agent or workflow.",
            ));
        }
        if !open(tx)?.iter().any(|j| j.of == i.of) {
            return Err(Fault::conflict(
                "Nothing here costs far more than usual now, or it is not yours to decide. `usage.jumps` lists what waits for you.",
            ));
        }
        tx.as_system("checked above", |tx| know(tx, &i.of))?;
        Ok(Settled { of: i.of })
    }
}
