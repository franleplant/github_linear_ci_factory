//! Work that ends without a person having looked at it (FAC-33): changes that merge, and tickets that
//! agents close. See `spotchecks::Sources`.

use crate::exchanges::is_agent;
use ::pulls::Pull;
use ::pulls::model::Review;
use ::pulls::unattended::{self, Risk as ChangeRisk};
use ::spotchecks::{Risk, Sources, Work};
use kernel::*;
use std::collections::BTreeSet;
use tickets::model::{Category, Pull as Closing, Ticket};
use workflows::vault::Vault;

pub fn sources() -> Sources {
    Sources { wants, ended, part, sign }
}
fn sign(v: &View, bytes: &[u8]) -> Result<(String, [u8; 64]), Fault> {
    Ok(v.service::<Vault>()?.sign(bytes))
}
fn wants(_: &View, e: &Event) -> Result<bool, Fault> {
    Ok(matches!(e.kind.as_str(), "pull.merged" | "ticket.closed"))
}
fn ended(v: &View, e: &Event) -> Result<Option<Work>, Fault> {
    if e.kind == "pull.merged" {
        let id = e.data["pull"].as_u64().unwrap_or_default();
        return v.get::<Pull>(&id)?.map_or(Ok(None), |p| merged(v, &p));
    }
    let id = e.data["ticket"].as_str().unwrap_or_default().to_owned();
    v.get::<Ticket>(&id)?.map_or(Ok(None), |t| closed(v, &t))
}
/// Which of them are people, and which are agents.
pub(crate) fn sorted(
    v: &View,
    all: impl IntoIterator<Item = Author>,
) -> Result<(BTreeSet<String>, BTreeSet<String>), Fault> {
    let (mut people, mut agents) = (BTreeSet::new(), BTreeSet::new());
    for a in all {
        // What a run or a program does in someone's name, they did not look at.
        if is_agent(v, &a.member)? {
            agents.insert(a.member);
        } else if a.run.is_none() && a.client.is_none() {
            people.insert(a.member);
        }
    }
    Ok((people, agents))
}
/// Everyone who worked on a change, reviewed it or merged it.
fn of_pull(v: &View, p: &Pull) -> Result<Vec<Author>, Fault> {
    let mut all = vec![p.author.clone()];
    all.extend(p.contributors.iter().map(|c| Author {
        member: c.member.clone(),
        run: c.run.clone(),
        ..p.author.clone()
    }));
    all.extend(v.list::<Review>(&(p.id,), None, usize::MAX)?.items.into_iter().map(|r| r.by));
    all.extend(p.landed.iter().map(|l| l.by.clone()));
    Ok(all)
}
/// How risky a change was. One that cannot be read any more counts as risky.
pub(crate) fn risk_of(v: &View, p: &Pull) -> Result<Risk, Fault> {
    Ok(match unattended::risk_of(v, p)? {
        Some(ChangeRisk::Low) => Risk::Low,
        Some(ChangeRisk::Medium) => Risk::Medium,
        _ => Risk::High,
    })
}
fn merged(v: &View, p: &Pull) -> Result<Option<Work>, Fault> {
    let (people, agents) = sorted(v, of_pull(v, p)?)?;
    let Some(l) = p.landed.as_ref().filter(|_| people.is_empty() && !agents.is_empty()) else { return Ok(None) };
    let risk = risk_of(v, p)?;
    Ok(Some(Work { subject: p.subject(), version: l.commit.to_string(), place: p.scope(), risk, agents }))
}
/// Whoever did something to a ticket since it was made. Who asked for it did not look at the result.
fn of_ticket(v: &View, t: &Ticket) -> Result<Vec<Author>, Fault> {
    let all = v.history(&t.subject(), None, 200)?;
    Ok(all
        .into_iter()
        .filter(|h| h.event.kind == "ticket.closed" || h.event.kind == "ticket.noted")
        .map(|h| h.actor.author())
        .collect())
}
pub(crate) fn closed(v: &View, t: &Ticket) -> Result<Option<Work>, Fault> {
    if t.category != Category::Done || !v.by::<Closing>("closes", &(&t.id,), None, 1)?.items.is_empty() {
        // A change that did it is looked at itself.
        return Ok(None);
    }
    let (people, agents) = sorted(v, of_ticket(v, t)?)?;
    if !people.is_empty() || agents.is_empty() {
        return Ok(None);
    }
    // 1 is urgent and 2 is high.
    let risk = if (1..=2).contains(&t.priority) { Risk::Medium } else { Risk::Low };
    let version = t.closed_at.unwrap_or_default().to_string();
    Ok(Some(Work { subject: t.subject(), version, place: t.scope(), risk, agents }))
}
fn part(v: &View, subject: &str) -> Result<BTreeSet<String>, Fault> {
    let all = match subject.split_once(':') {
        Some(("pull", id)) => match id.parse().ok().map(|n| v.get::<Pull>(&n)).transpose()?.flatten() {
            Some(p) => of_pull(v, &p)?,
            None => vec![],
        },
        Some(("ticket", id)) => match v.get::<Ticket>(&id.to_owned())? {
            Some(t) => of_ticket(v, &t)?,
            None => vec![],
        },
        _ => vec![],
    };
    Ok(all.into_iter().map(|a| a.member).collect())
}
