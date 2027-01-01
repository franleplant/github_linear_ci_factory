//! What the run of an agent waits for, whom that takes, and whether that is whoever looks (FAC-21). All that
//! waits for the same says the same, so that twenty agents that wait can be a few lines.

use ::inbox::home::AgentWork;
use agents::{at_limit, circles, flow::AtWork, lacks, outage, stopped::Cause};
use kernel::access::names::LevelName;
use kernel::*;
use workflows::engine::{REQUESTS, TASK, TIME};
use workflows::model::{PauseCause, PausedBy};

/// What it takes, and who can do it.
struct Hold {
    needs: String,
    who: Vec<String>,
    /// Where it is done, if that is not the work itself.
    at: Option<String>,
}

/// Says it on the line of the work, if something holds the run.
pub(crate) fn say(v: &View, agent: &str, r: &AtWork, w: &mut AgentWork) -> Result<(), Fault> {
    let Some(h) = hold(v, agent, r)? else { return Ok(()) };
    w.for_you = h.who.contains(&v.actor().member);
    (w.needs, w.waits_for, w.asked) = (Some(h.needs), h.who, h.at);
    Ok(())
}
fn hold(v: &View, agent: &str, r: &AtWork) -> Result<Option<Hold>, Fault> {
    // A model that does not answer is said only if nothing else holds it.
    let first = r.paused.iter().find(|p| p.cause != PauseCause::Model).or(r.paused.first());
    if let Some(p) = first {
        return paused(v, agent, r, p).map(Some);
    }
    if let Some(a) = &r.lacks {
        let level = match Level::from(a.level) {
            Level::Manage => "Manage",
            Level::Write => "Write",
            _ => "Read",
        };
        let place = v.get::<kernel::access::Place>(&a.place.0)?.map(|p| p.name);
        let needs = match place.filter(|_| a.level != LevelName::None) {
            Some(place) => format!("{level} access to {place}"),
            None => "Access to a place that you cannot see".into(),
        };
        return Ok(Some(Hold { needs, who: lacks::who_answers(v, a)?, at: Some(a.subject()) }));
    }
    if let Some((id, cause)) = &r.service {
        let place = Scope(format!("connection:{id}"));
        let name = v.get::<kernel::access::Place>(&place.0)?.map_or_else(|| "A service".into(), |p| p.name);
        let needs = match cause {
            Cause::Key => format!("{name} does not let agents in"),
            Cause::Silent => format!("{name} does not answer"),
        };
        let who = v.as_system("only who can put it right", |v| managers(v, &place))?;
        return Ok(Some(Hold { needs, who, at: Some(place.0) }));
    }
    if r.circling && !r.blocked {
        let who = at_limit::who_answers(v, &r.run, agent)?;
        let needs = "Gets nowhere, and needs to hear what to do".into();
        return Ok(Some(Hold { needs, who, at: Some(circles::subject(&r.run)) }));
    }
    if !r.blocked {
        return Ok(None);
    }
    // Such as a step of which nobody knows how it went. What it asked is said by whoever reads the questions.
    let needs = "Someone who looks at what it did".into();
    Ok(Some(Hold { needs, who: managers(v, &r.place)?, at: Some(format!("run:{}", r.run)) }))
}
fn managers(v: &View, place: &Scope) -> Result<Vec<String>, Fault> {
    Ok(v.who_manages(place)?.into_iter().filter(|m| m.is_active_person()).map(|m| m.id).collect())
}
fn paused(v: &View, agent: &str, r: &AtWork, p: &PausedBy) -> Result<Hold, Fault> {
    let by = || p.by.iter().map(|b| b.member.clone()).collect::<Vec<_>>();
    // There it can be resumed, and says what else holds it.
    let mut at = Some(format!("run:{}", r.run));
    let (needs, who) = match p.cause {
        PauseCause::Person => ("Paused by hand", by()),
        PauseCause::Budget => return money(v, agent, r),
        PauseCause::Emergency => ("All agents here are stopped", by()),
        PauseCause::Steered => {
            at = r.steering.as_ref().map(|s| format!("steering:{s}")).or(at);
            ("Agent work here is paused", by())
        }
        PauseCause::Owner => ("Someone who takes over its workflow", managers(v, &r.place)?),
        PauseCause::Author => ("Someone who accepts what an agent changed", managers(v, &r.place)?),
        PauseCause::Parent => ("The work that this is a part of is paused", vec![]),
        PauseCause::Model => return model(v, r),
    };
    Ok(Hold { needs: needs.into(), who, at })
}
/// The limit of the task itself, or a budget that it shares with others.
fn money(v: &View, agent: &str, r: &AtWork) -> Result<Hold, Fault> {
    let needs = match r.short.as_deref() {
        Some(REQUESTS) => "More requests to its model",
        Some(TIME) => "More time",
        _ => "More money to spend",
    };
    let needs = needs.to_owned();
    let of_run = format!("run:{}", r.run);
    Ok(match r.short.as_deref() {
        Some(b) if ![TASK, REQUESTS, TIME, &of_run].contains(&b) => {
            let who = match b.strip_prefix("agent:") {
                Some(a) => approvals::answer_for(v, a)?,
                None => vec![],
            };
            let place = match b.split_once(':') {
                Some(("team" | "repo", _)) => Scope(b.into()),
                Some(("workflow", _)) => r.place.clone(),
                _ => Scope::org(),
            };
            let at = format!("budget:{b}");
            let whose = crate::inbox::title(v, &at)?.unwrap_or_else(|| "Its budget".into());
            // Someone chose already, so nobody is waited for.
            if v.get::<workflows::model::Money>(&b.to_owned())?.is_some_and(|m| m.has_first(v.now())) {
                return Ok(Hold { needs: format!("{whose} goes to other work first"), who: vec![], at: Some(at) });
            }
            let who = if who.is_empty() { managers(v, &place)? } else { who };
            Hold { needs: format!("{whose} is used up"), who, at: Some(at) }
        }
        _ => {
            let who = at_limit::who_answers(v, &r.run, agent)?;
            Hold { needs, who, at: Some(at_limit::subject(&r.run)) }
        }
    })
}
/// Those who manage the organization are asked only once it has not answered for a while.
fn model(v: &View, r: &AtWork) -> Result<Hold, Fault> {
    for (o, p) in outage::known(v)? {
        let its = v.as_system("only whether this run is one of them", |v| {
            Ok(outage::waiting(v, &o)?.iter().any(|(waits, _)| waits.id == r.run))
        })?;
        if its {
            let (who, at) = (managers(v, &Scope::org())?, Some(format!("provider:{}", p.id)));
            return Ok(Hold { needs: format!("{} does not answer", p.name), who, at });
        }
    }
    Ok(Hold { needs: "Its model does not answer".into(), who: vec![], at: None })
}
