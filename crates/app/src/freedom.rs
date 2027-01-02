//! What became of agents' work, and which policies let it go on without a person (FAC-35). See
//! `freedom::Ways`.

use crate::spotchecks::{closed, risk_of, sorted};
use ::freedom::{Ended, Era, Risk, Terms, Ways, Work};
use ::pulls::Pull;
use ::pulls::unattended::{self, ChangedAgent, Mode, Policy, Risk as ChangeRisk};
use code::Repo;
use kernel::tx::Happened;
use kernel::*;
use rules::freedom::Stand;
use serde_json::{Value, json};
use tickets::model::Ticket;

pub fn ways() -> Ways {
    Ways { policies, eras, more }
}
/// How the changes turned out that an agent took part in and that are merged, for `approvals::Ways`.
pub fn changes(v: &View, agent: &str) -> Result<Vec<approvals::TurnedOut>, Fault> {
    let all = ::freedom::latest(v, agent, Work::Change, approvals::COUNTED)?;
    Ok(all.into_iter().map(|o| approvals::TurnedOut { bad_at: o.bad_at(), at: o.at, subject: o.subject }).collect())
}
/// Since when an agent is what it is. From the beginning if it never changed, or if nobody can tell.
pub fn same_since(v: &View, agent: &str) -> Result<u64, Fault> {
    let all = eras(v, agent)?;
    Ok(if all.len() > 1 { all[0].at } else { 0 })
}
fn terms(v: &View, p: Policy) -> Result<Terms, Fault> {
    let place = Scope::repo(&p.repo);
    let repo = v.get::<Repo>(&p.repo)?.map(|r| r.name).unwrap_or_default();
    let r = &p.limits.record;
    Ok(Terms {
        title: format!("Merging without a person into {} of {repo}", p.limits.pattern),
        address: format!("/code/{repo}/rules"),
        place,
        on: p.limits.mode == Mode::On,
        work: Work::Change,
        risk: risk(p.limits.risk),
        set_at: p.set_at,
        most_reverted: r.reverted,
        most_disliked: r.disliked,
        days: r.days,
        holds_meanwhile: r.changed == ChangedAgent::Holds,
        policy: p.id,
    })
}
fn risk(r: ChangeRisk) -> Risk {
    match r {
        ChangeRisk::Low => Risk::Low,
        ChangeRisk::Medium => Risk::Medium,
        ChangeRisk::High => Risk::High,
    }
}
fn policies(v: &View, place: &Scope, agent: &str) -> Result<Vec<Terms>, Fault> {
    unattended::that_name(v, place, agent)?.into_iter().map(|p| terms(v, p)).collect()
}
/// For every agent that worked on it, so that nobody gets around a policy by having another open it.
pub fn outside(v: &View, l: &Policy, p: &Pull) -> Result<Option<String>, Fault> {
    if crate::left_over::given_up(v, p)? {
        return Ok(Some("It may not be wanted any more, so a person has to say that it should merge.".into()));
    }
    if !crate::left_over::reworded(v, p)?.is_empty() {
        return Ok(Some(
            "An agent or a program changed what a person had asked for in its ticket, so a person has to say that this is right."
                .into(),
        ));
    }
    let everyone = [p.author.member.clone()].into_iter().chain(p.contributors.iter().map(|c| c.member.clone()));
    let everyone: std::collections::BTreeSet<String> = everyone.collect();
    let t = terms(v, l.clone())?;
    for m in everyone {
        if crate::exchanges::is_agent(v, &m)? {
            let now = ::freedom::stand(v, &t, &m)?;
            if now.stand != Stand::Inside {
                return Ok(now.why);
            }
        }
    }
    Ok(None)
}
fn eras(v: &View, agent: &str) -> Result<Vec<Era>, Fault> {
    let all = agents::ops::eras(v, agent)?;
    Ok(all.into_iter().map(|e| Era { first: e.first, last: e.last, at: e.at }).collect())
}
fn more(v: &View, place: &Scope, agent: &str, work: Work, risk: Risk) -> Result<Option<(String, Value)>, Fault> {
    let repo = match place.0.strip_prefix("repo:") {
        Some(id) if work == Work::Change => v.get::<Repo>(&id.to_owned())?,
        _ => None,
    };
    // What is critical goes on waiting for a person, unless one thinks of it themselves.
    let risk = match risk {
        Risk::Low => "low",
        Risk::Medium => "medium",
        Risk::High => return Ok(None),
    };
    Ok(repo.map(|r| {
        let policy = json!({
            "pattern": r.default_branch,
            "mode": "on",
            "risk": risk,
            "authors": [Subject::Member(agent.into())],
            "record": { "reverted": 2, "disliked": 2, "days": 7, "changed": "waits" },
        });
        (unattended::Set::NAME.to_owned(), json!({ "repo": r.name, "policy": policy }))
    }))
}
pub fn connect(r: Registry) -> Registry {
    r.follower("freedom", wants, hear)
}
fn wants(_: &View, e: &Event) -> Result<bool, Fault> {
    let known =
        ["pull.merged", "pull.reverted", "ticket.closed", "spot_check.looked", "agent.saved", "ticket.cause_named"];
    Ok(known.contains(&e.kind.as_str()))
}
fn hear(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    let text = |k: &str| e.data[k].as_str().unwrap_or_default().to_owned();
    let pull = || tx.get::<Pull>(&e.data["pull"].as_u64().unwrap_or_default());
    match e.kind.as_str() {
        "pull.merged" => {
            let Some(p) = pull()? else { return Ok(()) };
            let everyone = [p.author.clone()].into_iter();
            let others = p.contributors.iter().map(|c| Author {
                member: c.member.clone(),
                run: c.run.clone(),
                ..p.author.clone()
            });
            let (_, agents) = sorted(tx, everyone.chain(others))?;
            let risk = of_check(risk_of(tx, &p)?);
            for agent in agents {
                let (subject, place) = (p.subject(), p.scope());
                ::freedom::ended(tx, Ended { agent, subject, place, work: Work::Change, risk })?;
            }
            Ok(())
        }
        "pull.reverted" => match pull()? {
            Some(p) => ::freedom::reverted(tx, &p.subject()),
            None => Ok(()),
        },
        "ticket.cause_named" => match pull()? {
            Some(p) => {
                let is = tickets::cause::brought_a_fault(tx, p.id)?;
                ::freedom::brought(tx, &p.subject(), is)
            }
            None => Ok(()),
        },
        "ticket.closed" => {
            let Some(t) = tx.get::<Ticket>(&text("ticket"))? else { return Ok(()) };
            let Some(w) = closed(tx, &t)? else { return Ok(()) };
            for agent in w.agents {
                let risk = of_check(w.risk);
                let (subject, place) = (w.subject.clone(), w.place.clone());
                ::freedom::ended(tx, Ended { agent, subject, place, work: Work::Ticket, risk })?;
            }
            Ok(())
        }
        "spot_check.looked" => {
            let subject = text("subject");
            let all = tx.list::<::spotchecks::Check>(&(&subject,), None, usize::MAX)?.items;
            let seen = all.into_iter().filter_map(|c| c.seen).max_by_key(|s| s.at);
            seen.map_or(Ok(()), |s| ::freedom::looked(tx, &subject, s.accept))
        }
        _ => ::freedom::changed(tx, &text("agent")),
    }
}
fn of_check(r: ::spotchecks::Risk) -> Risk {
    match r {
        ::spotchecks::Risk::Low => Risk::Low,
        ::spotchecks::Risk::Medium => Risk::Medium,
        ::spotchecks::Risk::High => Risk::High,
    }
}
/// Another agent's change put this one back (FAC-37), so it did not last.
pub fn undone(tx: &mut Tx, subject: &str) -> Result<(), Fault> {
    agents::quality::undone(tx, subject)?;
    ::freedom::reverted(tx, subject)
}
