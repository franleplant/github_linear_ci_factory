//! What waits for the money of a budget that is used up, for whoever decides what the rest of it goes to (FAC-16):
//! how far each is, what it still needs, and what waits for it.

use crate::at_limit::{about, name_of, session, words};
use crate::{operation, work};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use workflows::model::{Money, Run};
use workflows::ops::may_share;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Waiting>()
}
/// How a piece of work stands in line, by what it is about. `crates/app` fills it in, because tickets know that.
pub struct InLine(pub fn(&View, &str) -> Result<Stands, Fault>);
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StandsInLine")]
pub struct Stands {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// It is urgent, or belongs to a goal that someone put first.
    pub comes_first: bool,
    /// How many open tickets wait for it, as far as you can see them.
    pub holds_up: u64,
}
/// One piece of work that waits, or that goes first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WaitsForMoney {
    pub run: String,
    pub name: String,
    /// What it is about, such as `ticket:k3f9`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(flatten)]
    pub stands: Stands,
    /// What it cost so far, in millionths of a dollar.
    pub cost: u64,
    /// How many parts of its plan are done, and how many it has. 0 if it made no plan, or you may not see it.
    pub done: u64,
    pub parts: u64,
    /// What the rest may cost, if each part of its plan costs as much as those that are done. Absent if nobody can
    /// tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<u64>,
    /// So much has to be there for its next step, which mostly costs less.
    pub next: u64,
    /// Someone chose that it goes first.
    pub goes_first: bool,
    /// It waits now.
    pub waits: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    /// When it is given up if it still waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WaitingIn {
    /// `org`, `team:…`, `repo:…`, `workflow:…` or `agent:…`.
    pub budget: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WaitingOut {
    pub budget: Money,
    /// What still fits in it.
    pub left: u64,
    /// You can decide what goes on, with `budgets.let_go_on`.
    pub can_decide: bool,
    /// What goes first, and then what is urgent, what others wait for, and what needs the least.
    pub work: Vec<WaitsForMoney>,
    /// So many more wait that you cannot see, such as people's own assistants. Said only if you can decide.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unseen: u64,
    /// What has to be there for the next steps of those.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unseen_next: u64,
}
#[allow(clippy::trivially_copy_pass_by_ref)] // as serde asks for it
fn is_zero(n: &u64) -> bool {
    *n == 0
}
operation!(Waiting: WaitingIn => WaitingOut, "budgets.waiting", "What waits for money", "The work that waits because a budget is used up, or because other work goes first: what each cost, how far it is, what the rest may cost, and what waits for it. Let some or all of it go on with budgets.let_go_on.");
impl Query for Waiting {
    fn run(v: &View, i: WaitingIn) -> Result<WaitingOut, Fault> {
        known(v, &i.budget)?.ok_or_else(|| Fault::not_found("such budget"))
    }
}
pub fn known(v: &View, budget: &str) -> Result<Option<WaitingOut>, Fault> {
    let Some(m) = v.get::<Money>(&budget.to_owned())?.map(|m| m.at(v.now())) else { return Ok(None) };
    let mut work = Vec::new();
    for r in v.by::<Run>("open", &(), None, usize::MAX)?.items {
        let waits = r.is_short().is_some_and(|(short, ..)| short == m.id);
        let goes_first = m.first.contains(&r.id);
        if waits || goes_first {
            work.push(one(v, &r, waits, goes_first)?);
        }
    }
    work.sort_by_key(|w| {
        let s = &w.stands;
        (!w.goes_first, !s.comes_first, Reverse(s.holds_up), w.rest.unwrap_or(u64::MAX))
    });
    let can_decide = may_share(v, &m)?;
    let (unseen, unseen_next) = if can_decide { out_of_sight(v, &m, &work)? } else { (0, 0) };
    Ok(Some(WaitingOut { left: m.budget().left(), can_decide, budget: m, work, unseen, unseen_next }))
}
/// How many wait in places that the reader cannot see, and what their next steps take. Nothing else about them.
fn out_of_sight(v: &View, m: &Money, seen: &[WaitsForMoney]) -> Result<(u64, u64), Fault> {
    v.as_system("only how many, and how much, for whoever decides about the money", |v| {
        let (mut many, mut next) = (0, 0_u64);
        for r in v.by::<Run>("open", &(), None, usize::MAX)?.items {
            let waits = r.is_short().is_some_and(|(short, ..)| short == m.id);
            if waits && !seen.iter().any(|w| w.run == r.id) {
                many += 1;
                next = next.saturating_add(session(v, &r.id)?.map_or(0, |s| work::next_costs(&s)));
            }
        }
        Ok((many, next))
    })
}
fn one(v: &View, r: &Run, waits: bool, goes_first: bool) -> Result<WaitsForMoney, Fault> {
    let s = v.as_system("what may be told of it is checked below", |v| session(v, &r.id))?;
    let about = about(r);
    let stands = match &about {
        Some(a) => (v.service::<InLine>()?.0)(v, a)?,
        None => Stands::default(),
    };
    let cost = v.get::<Money>(&format!("run:{}", r.id))?.map_or(0, |m| m.spent);
    let (mut done, mut parts, mut next, mut name) = (0, 0, 0, r.name.clone());
    if let Some(s) = &s {
        if words(v, r, s)?.told {
            (done, parts) = (s.plan.iter().filter(|m| m.done).count() as u64, s.plan.len() as u64);
        }
        next = work::next_costs(s);
        if let Some(a) = v.get::<Member>(&s.agent)? {
            name = name_of(r, &a.name);
        }
    }
    let rest = (done > 0 && parts > done).then(|| cost.saturating_mul(parts - done) / done);
    Ok(WaitsForMoney {
        run: r.id.clone(),
        name,
        about,
        agent: s.map(|s| s.agent),
        stands,
        cost,
        done,
        parts,
        rest,
        next,
        goes_first,
        waits,
        since: r.is_short().filter(|_| waits).map(|(_, since, _)| since),
        until: r.is_short().filter(|_| waits).map(|(.., until)| until),
    })
}
/// How much more these need than is `left`, in whole dimes. Their next steps have to fit in as well. Nobody can tell
/// what those that are out of sight still need, so `unseen_next` counts as for work without a plan.
pub fn lacking(work: &[&WaitsForMoney], unseen_next: u64, left: u64) -> u64 {
    const DIME: u64 = 100_000;
    let all: u64 = work.iter().map(|w| w.rest.unwrap_or(w.next)).sum();
    let steps: u64 = work.iter().map(|w| w.next).sum();
    all.saturating_add(steps).saturating_add(unseen_next.saturating_mul(2)).saturating_sub(left).div_ceil(DIME) * DIME
}
