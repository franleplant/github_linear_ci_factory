//! Who is told of what happens in each area. An area that has something to tell adds its events
//! here, and nothing else: see `inbox::tell`, `inbox::settled`, `inbox::news` and `inbox::over`.
//!
//! It is heard after the commit, in the order of the log, and what is read here is how things are
//! now. So where something can be read, it is, and the event only says when to look.

use ::chat::model::{Alert, Channel, Decision, Outcome, Why as Said};
use ::chat::questions::Question as Topic;
use ::chat::spot::message_by_id;
use ::chat::text::excerpt;
use ::code::packs::fault;
use ::inbox::model::{Item, Kind, Why};
use ::inbox::tell::{managers, team, tell_quietly};
use ::inbox::{Notice, Sources, news, over, settled, tell};
use ::pulls::hand::{About, Handoff, Progress};
use ::pulls::{Pull, State, change};
use agents::flags::Flag;
use evidence::model::Claim;
use kernel::tx::Happened;
use kernel::*;
use objects::{Source, diff};
use rulebook::{Proposal, ProposalState, Question, Rule};
use serde_json::Value;
use tickets::customers::Customer;
use tickets::direction::Direction;
use tickets::documents::{Doc, DocEdit};
use tickets::model::Ticket;
use tickets::projects::Project;
use tickets::recurring::Recurring;
use tickets::remarks::DocComment;
use tickets::targets::Watch;
use workflows::deploy::{self, Deployment};
use workflows::model::{DeploymentState, Run, RunState, Workflow};

pub fn sources() -> Sources {
    Sources { hear, title, is_over, same, sounds_same, around, paths }
}

pub(crate) fn title(v: &View, subject: &str) -> Result<Option<String>, Fault> {
    let Some((kind, id)) = subject.split_once(':') else { return Ok(None) };
    let id = id.to_owned();
    Ok(match kind {
        "ticket" => v.get::<Ticket>(&id)?.map(|t| t.title),
        "topic" => v.get::<Topic>(&id)?.map(|q| q.title),
        "decision" => v.get::<Decision>(&id)?.map(|d| excerpt(&d.question, 120)),
        "message" => message_by_id(v, &id)?.filter(|m| m.deleted_by.is_none()).map(|m| excerpt(&m.text, 120)),
        "channel" => v.get::<Channel>(&id)?.map(|c| ::chat::channels::name_for(v, &c)).transpose()?,
        "schedule" => v.get::<Recurring>(&id)?.map(|r| r.title),
        "project" => v.get::<Project>(&id)?.map(|p| p.name),
        "direction" => match v.get::<Direction>(&id)? {
            Some(d) => v.get::<Project>(&d.project)?.map(|p| p.name),
            None => None,
        },
        "document" => v.get::<Doc>(&id)?.map(|d| d.title),
        "customer" => v.get::<Customer>(&id)?.map(|c| c.name),
        "pull" => id.parse().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten().map(|p| p.title),
        "claim" => v.by::<Claim>("id", &(&id,), None, 1)?.items.pop().map(|c| excerpt(&c.text, 120)),
        "workflow" => v.get::<Workflow>(&id)?.map(|w| w.name),
        "run" => v.get::<Run>(&id)?.map(|r| r.name),
        "steering" => v.get::<::fleet::steer::Steering>(&id)?.map(|s| excerpt(&s.why, 120)),
        "flag" => agents::flags::called(v, &id)?,
        "rule" => v.get::<Rule>(&id)?.map(|r| rulebook::rule_out(v, r)).transpose()?.flatten().map(|r| r.reads.title),
        "proposal" => v.get::<tickets::proposals::Proposal>(&id)?.map(|p| excerpt(&p.goal, 120)),
        "rule_proposal" => {
            v.get::<Proposal>(&id)?.map(|p| rulebook::proposal_out(v, p)).transpose()?.map(|p| p.reads.title)
        }
        "vulnerability" => v.get::<security::Report>(&id)?.map(|r| r.title),
        "member" | "agent" => v.get::<Member>(&id)?.map(|m| m.name),
        "export" => Some("Export".into()),
        "budget" => Some(budget_title(v, &id)?),
        "provider" => v.get::<agents::providers::Provider>(&id)?.map(|p| p.name),
        "connection" => v.get::<agents::connections::Connection>(&id)?.map(|c| c.name),
        "access_ask" => agents::lacks::called(v, &id)?,
        "circles" => v.get::<Run>(&id)?.map(|r| format!("{} gets nowhere", r.name)),
        "task_cost" => v.get::<Run>(&id)?.map(|r| format!("Cost of {}", r.name)),
        "report" => Some("Reported content".into()),
        "hold" => Some("Legal hold".into()),
        "advisory" => v.get::<code::advice::Advice>(&id)?.map(|a| a.text.title),
        "access_review" => v.get::<::access::reviews::Review>(&id)?.map(|_| "Access review".into()),
        "deployment" => v.get::<Deployment>(&id)?.map(|d| format!("{} to {}", d.name, d.target)),
        "repo" => {
            let (id, path) = id.split_once('#').map_or((id.as_str(), None), |(r, p)| (r, Some(p)));
            let repo = v.get::<::code::Repo>(&id.to_owned())?;
            repo.map(|r| path.map_or(r.name.clone(), |p| format!("{}/{p}", r.name)))
        }
        _ => (crate::find::sources().thing)(v, subject)?.map(|t| t.title),
    })
}

fn budget_title(v: &View, id: &str) -> Result<String, Fault> {
    let (kind, own) = id.split_once(':').unwrap_or((id, ""));
    let name = match kind {
        "workflow" => v.get::<Workflow>(&own.to_owned())?.map(|w| w.name),
        "agent" => v.get::<Member>(&own.to_owned())?.map(|m| m.name),
        "team" | "repo" => v.get::<Place>(&id.to_owned())?.map(|p| p.name),
        _ => None,
    };
    Ok(name.map_or_else(|| "The organization's budget".into(), |n| format!("The budget of {n}")))
}
fn is_over(v: &View, subject: &str) -> Result<bool, Fault> {
    let thing = (crate::find::sources().thing)(v, subject)?;
    Ok(thing.and_then(|t| t.is_open()) == Some(false))
}

fn same(v: &View, all: &[String]) -> Result<Vec<Vec<String>>, Fault> {
    alike(v, all, ::chat::alike::together)
}
fn sounds_same(v: &View, all: &[String]) -> Result<Vec<Vec<String>>, Fault> {
    alike(v, all, ::chat::alike::sounding_alike)
}
fn alike(
    v: &View,
    all: &[String],
    together: fn(Vec<Decision>) -> Vec<Vec<Decision>>,
) -> Result<Vec<Vec<String>>, Fault> {
    let mut open = Vec::new();
    for id in all.iter().filter_map(|a| a.strip_prefix("decision:")) {
        open.extend(v.get::<Decision>(&id.to_owned())?.filter(|d| d.state == Outcome::Open));
    }
    let named = |g: Vec<Decision>| g.into_iter().map(|d| format!("decision:{}", d.id)).collect();
    Ok(together(open).into_iter().filter(|g| g.len() > 1).map(named).collect())
}

fn around(v: &View, subject: &str) -> Result<Vec<String>, Fault> {
    let Some((kind, id)) = subject.split_once(':') else { return Ok(vec![]) };
    let id = id.to_owned();
    Ok(match kind {
        "ticket" => v.get::<Ticket>(&id)?.and_then(|t| t.project).map(|p| format!("project:{p}")).into_iter().collect(),
        "document" => v.get::<Doc>(&id)?.map(|d| d.place.0).filter(|p| p.starts_with("project:")).into_iter().collect(),
        "run" => v.get::<Run>(&id)?.map(|r| format!("workflow:{}", r.workflow)).into_iter().collect(),
        _ => vec![],
    })
}

fn paths(v: &View, subject: &str) -> Result<Vec<String>, Fault> {
    let id = subject.strip_prefix("pull:").and_then(|id| id.parse::<u64>().ok());
    let Some(p) = id.map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else { return Ok(vec![]) };
    let (from, to) = match (&p.landed, &p.trial) {
        (Some(l), _) => (Some(l.before), l.commit),
        (None, Some(t)) => (t.base, t.head),
        (None, None) => return Ok(vec![]),
    };
    let reader = change::repo(v, &p.repo)?.reader(v)?;
    let from = from.map(|c| reader.commit(c)).transpose().map_err(fault)?.map(|c| c.tree);
    let to = reader.commit(to).map_err(fault)?.tree;
    Ok(diff::trees(&reader, from, Some(to)).map_err(fault)?.into_iter().map(|c| c.path).collect())
}

fn hear(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let area = h.event.kind.split('.').next().unwrap_or_default();
    match area {
        "ticket" | "project" => ticket(tx, h),
        "document" => document(tx, h),
        "direction" => direction(tx, h),
        "pull" => pull(tx, h),
        "message" | "chat" => said(tx, h),
        "decision" => decision(tx, h),
        "question" => topic(tx, h),
        "rule" => rule(tx, h),
        "steering" => steering(tx, h),
        "agent" if h.event.kind.starts_with("agent.access_") => access_asked(tx, h),
        "agent" if h.event.kind.ends_with("_circles") => circles(tx, h),
        "agent" if matches!(h.event.kind.as_str(), "agent.at_limit" | "agent.given_more") => at_limit(tx, h),
        "run" | "workflow" | "test" | "queue" | "agent" | "agents" | "flag" => automation(tx, h),
        "deployment" => deployment(tx, h),
        "claim" => evidence_wanted(tx, h),
        "export" => export(tx, h),
        "budget" => budget(tx, h),
        "usage" => costs(tx, h),
        "provider" => model(tx, h),
        "connection" if h.event.kind.contains(".stops_") => service(tx, h),
        "moderation" => report(tx, h),
        "hold" => hold(tx, h),
        "access_review" => access_review(tx, h),
        "security" => security(tx, h),
        "overlap" => overlapping(tx, h),
        "customer" => customer_news(tx, h),
        _ => Ok(()),
    }
}

/// Private reports of vulnerabilities, for those who can do something about them and for whoever
/// wrote one (CODE-20).
fn security(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(r) = tx.get::<security::Report>(&text(h, "report"))? else { return Ok(()) };
    let waits = "an answer to the report";
    match h.event.kind.as_str() {
        "security.reported" => {
            for to in managers(tx, &h.event.scope)? {
                let n = asks(h, Kind::Request, "Someone reported a vulnerability in private.", waits);
                tell(tx, h, &to, Why::Manages, &n)?;
            }
            Ok(())
        }
        "security.people_changed" if h.event.data["let_in"] == true => {
            let n = notice(h, Kind::News, "You were let into a private report of a vulnerability.");
            tell(tx, h, &text(h, "member"), Why::Asked, &n)
        }
        "security.fix_merged" => {
            settled(tx, &r.subject(), None, |w| w == waits)?;
            let n = notice(h, Kind::Outcome, "The vulnerability you reported is fixed.");
            tell(tx, h, &r.by.member, Why::Yours, &n)
        }
        "security.report_published" => {
            let n = notice(h, Kind::Outcome, "The advisory for the vulnerability you reported is public.");
            tell(tx, h, &r.by.member, Why::Yours, &n)
        }
        "security.report_closed" => {
            settled(tx, &r.subject(), None, |w| w == waits)?;
            tell(
                tx,
                h,
                &r.by.member,
                Why::Yours,
                &notice(h, Kind::Outcome, "Your private report was closed, with a reason."),
            )
        }
        _ => Ok(()),
    }
}

/// An answer to a private report, for whoever wrote it. What they write is for those who manage it.
fn answered(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let about = text(h, "conversation");
    let Some(id) = about.strip_prefix("vulnerability:") else { return Ok(()) };
    let Some(r) = tx.get::<security::Report>(&id.to_owned())? else { return Ok(()) };
    let n = |kind, what: &str| Notice { about: about.clone(), place: r.scope(), ..notice(h, kind, what) };
    if h.actor.member != r.by.member {
        return tell(tx, h, &r.by.member, Why::Yours, &n(Kind::Mention, "Someone answered your private report."));
    }
    let more = n(Kind::Mention, "Whoever reported this vulnerability wrote more about it.");
    managers(tx, &r.scope())?.iter().try_for_each(|m| tell(tx, h, m, Why::Manages, &more))
}

/// Whoever is asked for stronger evidence, until it is there (EV-22). An agent starts to work instead.
fn evidence_wanted(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let claim = text(h, "claim");
    // Where it can be seen and supplied. A criterion of a ticket has no page of its own.
    let about = match h.event.data["on"].as_str() {
        Some(on) if on.starts_with("pull:") => on.to_owned(),
        _ if tx.by::<Claim>("id", &(&claim,), None, 1)?.items.is_empty() => {
            format!("ticket:{}", claim.rsplit_once('-').map_or(claim.as_str(), |(t, _)| t))
        }
        _ => format!("claim:{claim}"),
    };
    let waits = format!("evidence:{claim}");
    match h.event.kind.as_str() {
        "claim.evidence_wanted" => {
            let n = asks(h, Kind::Request, "You were asked for stronger evidence for a claim.", &waits);
            match h.event.data["assignee"].as_str() {
                Some(to) => tell(tx, h, to, Why::Asked, &Notice { about, ..n }),
                None => Ok(()),
            }
        }
        "claim.evidence_settled" => settled(tx, &about, None, |w| w == waits),
        _ => Ok(()),
    }
}

/// Those who manage what a budget is for hear that it runs out, and until it is raised or begins
/// again that they have to do something (ADM-3).
fn budget(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let id = text(h, "budget");
    let Some(m) = tx.get::<workflows::model::Money>(&id)? else { return Ok(()) };
    let about = &h.event.subject;
    if h.event.kind != "budget.low" {
        return if m.told != workflows::model::Told::Up { settled(tx, about, None, |w| w == "budget") } else { Ok(()) };
    }
    let n = match text(h, "used").as_str() {
        "most" => notice(h, Kind::Outcome, "Four fifths of this budget are spent."),
        _ => asks(
            h,
            Kind::Request,
            "This budget is used up, and work waits for it. Raise it, or let it begin again.",
            "budget",
        ),
    };
    // Whoever answers for an agent may raise its budget too.
    let whose = id.strip_prefix("agent:").map(|a| approvals::answer_for(tx, a)).transpose()?.unwrap_or_default();
    for to in &whose {
        tell(tx, h, to, Why::Yours, &n)?;
    }
    for to in managers(tx, &m.place)?.iter().filter(|m| !whose.contains(m)) {
        tell(tx, h, to, Why::Manages, &n)?;
    }
    Ok(())
}
/// A model does not answer, and work waits for it. Those who can put that right hear of it once (FAC-2).
fn model(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    const MODEL: &str = "model";
    match h.event.kind.as_str() {
        "provider.silent" => {
            let what = "This model provider does not answer, and work waits for it. It goes on by itself once it does.";
            let n = asks(h, Kind::Request, what, MODEL);
            managers(tx, &Scope::org())?.iter().try_for_each(|m| tell(tx, h, m, Why::Manages, &n))
        }
        "provider.answers" => settled(tx, &h.event.subject, None, |w| w == MODEL),
        _ => Ok(()),
    }
}
/// A connected service does not let agents in, or does not answer, and work waits for it. Those who manage the
/// connection hear of it once (FAC-19).
fn service(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    const SERVICE: &str = "service";
    if h.event.kind != "connection.stops_work" {
        return settled(tx, &h.event.subject, None, |w| w == SERVICE);
    }
    let what = "Agents cannot use this service, and their work waits for it. It goes on by itself once they can.";
    let n = asks(h, Kind::Request, what, SERVICE);
    managers(tx, &Scope(h.event.subject.clone()))?.iter().try_for_each(|m| tell(tx, h, m, Why::Manages, &n))
}
/// An agent asked for access that it lacks. Those who can give it hear of it, once for all who lack the same.
fn access_asked(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    const ACCESS: &str = "access";
    if h.event.kind != "agent.access_asked" {
        return settled(tx, &h.event.subject, None, |w| w == ACCESS);
    }
    let what = "An agent you answer for asks for access that its task needs, and waits for it.";
    let n = asks(h, Kind::Request, what, ACCESS);
    let whom = agents::lacks::asks_whom(tx, &text(h, "ask"))?;
    whom.iter().try_for_each(|m| tell(tx, h, m, Why::Yours, &n))
}
/// A task of an agent used up what it may. Whoever decides about it hears of it, once for all that wait for
/// them, until it was given more or ended (FAC-16).
fn at_limit(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    const MORE: &str = "more money";
    let run = text(h, "run");
    let about = agents::at_limit::subject(&run);
    if h.event.kind != "agent.at_limit" {
        return settled(tx, &about, None, |w| w == MORE);
    }
    let what = "A task of an agent used up what it may, and waits. Give it more, or end it.";
    let n = Notice { about, ..asks(h, Kind::Request, what, MORE) };
    let whom = agents::at_limit::asks_whom(tx, &run, &text(h, "agent"))?;
    whom.iter().try_for_each(|m| tell(tx, h, m, Why::Yours, &n))
}
/// An agent gets nowhere, although it was told. Whoever answers for it hears of it, once for all
/// that do so meanwhile, until it goes on (FAC-37).
fn circles(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    const CIRCLES: &str = "circles";
    let run = text(h, "run");
    let about = agents::circles::subject(&run);
    if h.event.kind != "agent.in_circles" {
        return settled(tx, &about, None, |w| w == CIRCLES);
    }
    let what = "An agent gets nowhere, and goes on. Tell it what to do, or end it.";
    let n = Notice { about, ..asks(h, Kind::Request, what, CIRCLES) };
    let whom = agents::circles::asks_whom(tx, &run)?;
    whom.iter().try_for_each(|m| tell(tx, h, m, Why::Yours, &n))
}
/// Whoever answers for an agent or a workflow hears once that it costs far more than usual (ADM-3).
fn costs(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    const COST: &str = "cost";
    let about = &h.event.subject;
    if h.event.kind != "usage.jumped" {
        return settled(tx, about, None, |w| w == COST);
    }
    let what = "It costs far more than usual. Pause it, limit it, or say that this is expected.";
    match about.split_once(':') {
        Some(("workflow", w)) => tell_owner(tx, h, w, Kind::Outcome, what, Some(COST)),
        Some(("agent", a)) => {
            let Some(sponsor) = tx.get::<Member>(&a.to_owned())?.and_then(|m| m.sponsor) else { return Ok(()) };
            let (to, why) = match sponsor {
                Subject::Member(m) => (vec![m], Why::Yours),
                Subject::Team(t) => (team(tx, &t)?, Why::Team(t)),
            };
            for m in to {
                tell(tx, h, &m, why.clone(), &asks(h, Kind::Outcome, what, COST))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
/// Those who manage a place hear of what was reported there. Reports about one thing are one item.
fn report(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(r) = tx.get::<admin::moderation::Report>(&text(h, "report"))? else { return Ok(()) };
    if h.event.kind == "moderation.settled" {
        return over(tx, &h.event.subject).map(drop);
    }
    // Several may be there by the time this hears of the first.
    let open = tx.by::<admin::moderation::Report>("on", &(&r.on,), None, usize::MAX)?.items;
    let first = open.iter().min_by_key(|o| (o.at, &o.id)).is_some_and(|o| o.id == r.id);
    let n = asks(
        h,
        Kind::Request,
        "Someone says that this should not be here. Look at it, and hide it or close the report.",
        "report",
    );
    for to in managers(tx, &r.place)?.into_iter().filter(|_| first) {
        tell(tx, h, &to, Why::Manages, &n)?;
    }
    Ok(())
}
/// Owners say from time to time whether a legal hold is still needed, and nobody else hears of it
/// (ADM-14).
fn hold(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    if h.event.kind != "hold.asked" {
        return over(tx, &h.event.subject).map(drop);
    }
    let what = "This legal hold is up for confirmation. Say whether it is still needed. Until then it stays.";
    let n = asks(h, Kind::Request, what, "hold");
    let owners = tx.list::<Member>(&(), None, usize::MAX)?.items;
    for m in owners.into_iter().filter(|m| m.is_active_person() && m.role == Role::Owner) {
        tell(tx, h, &m.id, Why::Manages, &n)?;
    }
    Ok(())
}
/// Whoever asked is told when it is ready, and everyone before one that has what they wrote in
/// private (ACC-13).
fn export(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(e) = tx.get::<admin::export::Export>(&text(h, "export"))? else { return Ok(()) };
    match h.event.kind.as_str() {
        "export.announced" => {
            let what = "Private channels and direct messages of everyone will be exported, a day from now.";
            for m in tx.list::<Member>(&(), None, usize::MAX)?.items.into_iter().filter(Member::is_active_person) {
                // Guests cannot read what is for the whole organization, and are told as well.
                let n = Notice { place: Scope::member(&m.id), ..notice(h, Kind::Outcome, what) };
                tell(tx, h, &m.id, Why::Asked, &n)?;
            }
            Ok(())
        }
        "export.finished" => {
            let ready = matches!(e.state, admin::export::State::Ready { .. });
            let what = if ready { "This export is ready to download." } else { "This export could not be made." };
            let n = Notice { place: Scope::member(&e.by.member), ..notice(h, Kind::Outcome, what) };
            tell(tx, h, &e.by.member, Why::Yours, &n)
        }
        _ => Ok(()),
    }
}

fn text(h: &Happened, field: &str) -> String {
    match &h.event.data[field] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
/// A notice about the object of the event.
fn notice(h: &Happened, kind: Kind, what: &str) -> Notice {
    Notice { about: h.event.subject.clone(), place: h.event.scope.clone(), what: what.into(), kind, waits_for: None }
}
/// The same, for something that waits for them to do it.
fn asks(h: &Happened, kind: Kind, what: &str, waits_for: &str) -> Notice {
    Notice { waits_for: Some(waits_for.into()), ..notice(h, kind, what) }
}

/// Pausing, stopping or reprioritizing much work of agents at once (FAC-34).
fn steering(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    let about = format!("steering:{}", text(h, "steering"));
    match e.kind.as_str() {
        "steering.asked" => {
            let what = "Someone wants to steer all agent work for something, and part of it is in a place you manage.";
            let n = asks(h, Kind::Request, what, &format!("steer:{}", text(h, "place")));
            managers(tx, &e.scope)?.iter().try_for_each(|m| tell(tx, h, m, Why::Manages, &n))
        }
        "steering.answered" => {
            settled(tx, &about, None, |w| w == format!("steer:{}", text(h, "place")))?;
            let what = match e.data["agreed"] == true {
                true => "Someone who manages a place agreed to what you wanted for the agent work there.",
                false => "Someone who manages a place did not agree to what you wanted for the agent work there.",
            };
            tell(tx, h, &text(h, "to"), Why::Asked, &notice(h, Kind::Outcome, what))
        }
        "steering.ended" => settled(tx, &about, None, |w| w.starts_with("steer:")),
        "steering.told" => {
            let what = match (e.data["over"] == true, text(h, "kind").as_str()) {
                (true, _) => "Agent work for this ticket goes on again. Say in a note what you will do next.",
                (_, "pause") => "Agent work for this ticket is paused. You keep it. Say in a note where it stands.",
                (_, "stop") => "Agent work for this ticket was stopped, and you do not hold it any more.",
                _ => "This ticket has another priority now. Say in a note if that changes what you do.",
            };
            tell(tx, h, &text(h, "member"), Why::Yours, &notice(h, Kind::Outcome, what))
        }
        _ => Ok(()),
    }
}

/// Whoever works on something that overlaps with other work (TKT-25).
fn overlapping(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    if h.event.kind == "overlap.settled" {
        for (side, said) in tickets::overlap::said_of(tx, &text(h, "overlap"))? {
            let n = notice(h, Kind::Outcome, crate::overlap::how(&said));
            if let Some(holder) = &said.holder {
                tell(tx, h, holder, Why::Yours, &Notice { about: side, place: said.place.clone(), ..n })?;
            }
        }
        return Ok(());
    }
    if h.event.kind != "overlap.found" {
        return Ok(());
    }
    let Some(t) = tickets::overlap::to_tell(tx, &text(h, "overlap"), &text(h, "side"))? else { return Ok(()) };
    let n = notice(h, Kind::Outcome, crate::overlap::said(&t));
    // Whoever began the later of the two should know as well, so nobody counts as having done it.
    let h = Happened { actor: Actor::nobody("system"), ..h.clone() };
    tell(tx, &h, &t.holder, Why::Yours, &Notice { about: t.side.clone(), place: t.place.clone(), ..n })
}

/// Whoever is in touch with a customer, until the message to them was sent or dropped (PLAN-17).
fn customer_news(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let waits = format!("news:{}", text(h, "news"));
    match h.event.kind.as_str() {
        "customer.news_drafted" => {
            let what = "What this customer asked for is done. Read the message to them, and send it.";
            // It waits for them also when they did the work themselves.
            let h = Happened { actor: Actor::nobody("system"), ..h.clone() };
            tell(tx, &h, &text(&h, "contact"), Why::Yours, &asks(&h, Kind::Request, what, &waits))
        }
        "customer.news_ended" => settled(tx, &h.event.subject, None, |w| w == waits),
        "customer.removed" => settled(tx, &h.event.subject, None, |_| true),
        _ => Ok(()),
    }
}

/// Changes of a goal, or of work on it, that wait for someone to agree, and those that reached the
/// ticket someone holds (PLAN-16).
fn direction(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    if e.kind == "direction.carried_out" {
        let what = match (text(h, "fate").as_str(), text(h, "work").as_str()) {
            ("cancel", _) => "This ticket was cancelled, because the direction of its project changed.",
            ("aside", _) => {
                "This ticket was set aside, because the direction of its project changed. Stop working on it."
            }
            (_, "stop") => "The direction of this ticket's project changed. Stop working on it.",
            (_, "start_over") => "The direction of this ticket's project changed. Start over with it.",
            ("rewrite", _) => {
                "The direction of this ticket's project changed, and what it asks for with it. Read it again."
            }
            _ => "The direction of this ticket's project changed. Check whether your work still fits.",
        };
        return tell(tx, h, &text(h, "holder"), Why::Yours, &notice(h, Kind::Outcome, what));
    }
    settled(tx, &e.subject, None, |w| w == "agree")?;
    let Some(d) = tx.get::<Direction>(&text(h, "direction"))?.filter(Direction::is_open) else { return Ok(()) };
    let what = match e.kind.as_str() {
        "direction.proposed" => {
            "Someone wants to change the direction of this project. Nothing happens until a person agrees."
        }
        "direction.agreed" => "Part of a change of direction waits for someone who may make it, such as you.",
        _ => return Ok(()),
    };
    let n = asks(h, Kind::Request, what, "agree");
    let mut who = std::collections::BTreeSet::new();
    for place in tickets::direction::waits_at(tx, &d)? {
        who.extend(managers(tx, &place)?);
    }
    if d.goal_done.is_none() {
        who.extend(tx.get::<Project>(&d.project)?.and_then(|p| p.lead));
    }
    who.iter().try_for_each(|m| tell(tx, h, m, Why::Manages, &n))
}

/// Whoever a review of access was put to, until they answered for all of it (ACC-16).
fn access_review(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    let review = text(h, "review");
    match e.kind.as_str() {
        "access_review.started" => {
            let what = "Access is being reviewed. Keep or end what was put to you.";
            let n = asks(h, Kind::Request, what, "answer");
            let to = ::access::reviews::waits_for(tx, &review)?;
            to.iter().try_for_each(|m| tell(tx, h, m, Why::Asked, &n))
        }
        "access_review.answered" => {
            let left = ::access::reviews::waits_for(tx, &review)?;
            let mut told = tx.by::<Item>("about", &(&e.subject,), None, usize::MAX)?.items;
            told.retain(|i| !left.contains(&i.member));
            told.iter().try_for_each(|i| settled(tx, &e.subject, Some(&i.member), |w| w == "answer"))
        }
        "access_review.over" => settled(tx, &e.subject, None, |w| w == "answer"),
        _ => Ok(()),
    }
}

/// Rules that someone proposed or asked about (FAC-28).
fn rule(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    match e.kind.as_str() {
        "rule.proposed" => {
            settled(tx, &e.subject, None, |w| w == "agree")?;
            let n = asks(h, Kind::Request, "This rule was proposed. It counts only if a person agrees.", "agree");
            // A rule for one agent is also for whoever answers for it to settle.
            let rule = tx.get::<Proposal>(&text(h, "proposal"))?.and_then(|p| p.rule);
            let also = rule.map_or(Ok(vec![]), |r| rulebook::others(tx, &r))?;
            let all: std::collections::BTreeSet<_> = managers(tx, &e.scope)?.into_iter().chain(also).collect();
            all.iter().try_for_each(|m| tell(tx, h, m, Why::Manages, &n))
        }
        "rule.proposal_closed" => {
            settled(tx, &e.subject, None, |w| w == "agree")?;
            let Some(p) = tx.get::<Proposal>(&text(h, "proposal"))? else { return Ok(()) };
            let what = match p.state {
                ProposalState::Agreed => "A person agreed to the rule that you proposed. It counts now.",
                ProposalState::CarriedOut => "A person agreed to end the rule, as you proposed. It no longer counts.",
                // They took it back themselves.
                ProposalState::Dropped if tx.actor().member == p.by.member => return Ok(()),
                ProposalState::Dropped => {
                    "The rule that you proposed to change is another one by now, so your proposal was dropped. Propose it again if it is still needed."
                }
                _ => "The rule that you proposed was declined.",
            };
            tell(tx, h, &p.by.member, Why::Yours, &notice(h, Kind::Outcome, what))
        }
        "rule.questioned" => {
            let key = (text(h, "rule"), text(h, "question"));
            let Some(q) = tx.get::<Question>(&key)? else { return Ok(()) };
            let waits = format!("answer:{}", q.id);
            if q.answer.is_some() {
                settled(tx, &e.subject, None, |w| w == waits)?;
                let n = notice(h, Kind::Outcome, "Your question about this rule was answered.");
                return tell(tx, h, &q.by.member, Why::Yours, &n);
            }
            let n = asks(h, Kind::Request, "Someone asked about this rule.", &waits);
            managers(tx, &e.scope)?.iter().try_for_each(|m| tell(tx, h, m, Why::Manages, &n))
        }
        _ => Ok(()),
    }
}

/// An agent made a ticket ask for something else than a person had asked for.
const REWORDED: &str = "reworded";
fn reworded(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(t) = tx.get::<Ticket>(&text(h, "ticket"))? else { return Ok(()) };
    let now = tickets::wording::reworded(tx, &t)?.filter(|r| r.difference.less);
    let Some(now) = now else { return settled(tx, &h.event.subject, None, |w| w == REWORDED) };
    if !now.by.iter().any(|b| b.member == h.actor.member) {
        return Ok(());
    }
    let n = asks(h, Kind::Decision, "An agent or a program changed what you asked for here.", REWORDED);
    for m in &now.whose {
        tell(tx, h, m, Why::Yours, &n)?;
    }
    Ok(())
}
fn ticket(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    let what = match e.kind.as_str() {
        "ticket.assigned" => {
            let to = text(h, "member");
            // Whoever had it before does not have to do it any more.
            let now =
                tx.get::<Ticket>(&text(h, "ticket"))?.filter(|t| !t.category.is_closed()).and_then(|t| t.assignee);
            settled(tx, &e.subject, None, |w| w == "assigned" || w == UNDONE)?;
            if now.as_ref() != Some(&to) {
                return Ok(());
            }
            let n = asks(h, Kind::Request, "This ticket was assigned to you.", "assigned");
            return tell(tx, h, &to, Why::Asked, &n);
        }
        "ticket.cause_named" => {
            let pull = e.data["pull"].as_u64().map(|id| tx.get::<Pull>(&id)).transpose()?.flatten();
            let Some(p) = pull.filter(|_| e.data["brought"] == true) else { return Ok(()) };
            let n = notice(h, Kind::Outcome, "Someone says that a change of yours brought this.");
            tell(tx, h, &p.author.member, Why::Yours, &n)?;
            return tell_sponsor_of(tx, h, &p.author.member, "Someone says that a change of your agent brought this.");
        }
        // They began.
        "ticket.claimed" => {
            settled(tx, &e.subject, None, |w| w == UNDONE)?;
            return settled(tx, &e.subject, Some(&text(h, "holder")), |_| true);
        }
        "ticket.taken_over" => {
            let n = notice(h, Kind::Outcome, "Someone else took this ticket over from you.");
            return tell(tx, h, &text(h, "from"), Why::Yours, &n);
        }
        "ticket.given_to_another" => {
            let n = notice(h, Kind::Outcome, "This ticket was given to an agent instead. Do not go on with it.");
            return tell(tx, h, &text(h, "from"), Why::Yours, &n);
        }
        "ticket.changed" => {
            // One that runs here is told in its run (`bridges::meanwhile`).
            let to = crate::bridges::works_elsewhere(tx, &h.event, &h.actor.member)?;
            let n = notice(h, Kind::Outcome, "What this ticket asks for was changed while you work on it.");
            if let Some(to) = to {
                tell(tx, h, &to, Why::Yours, &n)?;
            }
            return reworded(tx, h);
        }
        "ticket.agreed" => return settled(tx, &e.subject, None, |w| w == REWORDED),
        "ticket.hold_expired" => {
            let n = asks(h, Kind::Outcome, "Your hold on this ticket ran out, so others can take it.", "hold");
            return tell(tx, h, &text(h, "holder"), Why::Yours, &n);
        }
        "ticket.must_wait" => {
            let n = asks(h, Kind::Outcome, "This ticket has to wait for something again.", "wait");
            return tell(tx, h, &text(h, "holder"), Why::Yours, &n);
        }
        "ticket.left_undone" => {
            let Some(g) = tickets::given::of(tx, &text(h, "ticket"))? else { return Ok(()) };
            let Some(to) = g.tells else { return Ok(()) };
            let what = match g.silent {
                Some(_) => "Nothing was heard for hours from the agent that you gave this to.",
                None => "An agent that you gave this to stopped before it was finished.",
            };
            let n = asks(h, Kind::Outcome, what, UNDONE);
            return tell(tx, h, &to, Why::Yours, &n);
        }
        "ticket.shaken" => {
            let Some(t) = tx.get::<Ticket>(&text(h, "ticket"))? else { return Ok(()) };
            let Some(to) = t.shaken.and_then(|s| s.tells) else { return Ok(()) };
            let n = notice(h, Kind::Outcome, "Something that this was built on was opened again.");
            return tell(tx, h, &to, Why::Yours, &n);
        }
        "ticket.ready" => {
            settled(tx, &e.subject, None, |w| w == "wait")?;
            let assignee = tx.get::<Ticket>(&text(h, "ticket"))?.filter(|t| t.hold.is_none()).and_then(|t| t.assignee);
            if let Some(to) = assignee {
                let n = notice(h, Kind::Outcome, "Nothing holds this ticket up any more.");
                tell(tx, h, &to, Why::Yours, &n)?;
            }
            "Nothing holds this ticket up any more."
        }
        "ticket.closed" => {
            over(tx, &e.subject)?;
            let what = match text(h, "category").as_str() {
                "cancelled" => "This ticket was cancelled.",
                "duplicate" => "This ticket was closed as a duplicate of another.",
                _ => {
                    let left = tx.get::<Ticket>(&text(h, "ticket"))?.and_then(|t| t.word).is_some_and(|w| w.left);
                    let what = match left {
                        true => "An agent finished this ticket, and says that something is left.",
                        false => "This ticket was finished.",
                    };
                    return news(tx, h, &e.subject, &e.scope, what);
                }
            };
            // Whoever was at work on it would go on for nothing.
            if let Some(to) = tx.get::<Ticket>(&text(h, "ticket"))?.and_then(|t| t.assignee) {
                tell(tx, h, &to, Why::Yours, &notice(h, Kind::Outcome, what))?;
            }
            what
        }
        "ticket.reopened" => "This ticket was opened again.",
        // The other causes have an event of their own.
        "ticket.moved" => match text(h, "cause").as_str() {
            "claimed" => "Someone began to work on this ticket.",
            "review_started" => "The work on this ticket is ready for review.",
            "planned" | "by_hand" if !matches!(text(h, "to").as_str(), "done" | "cancelled") => {
                "This ticket changed status."
            }
            _ => return Ok(()),
        },
        "ticket.at_risk" => return flagged(tx, h, "This ticket is close to missing a target of its team."),
        "ticket.late" => return flagged(tx, h, "This ticket missed a target of its team."),
        "ticket.review_waits" => return review_waits(tx, h),
        "ticket.keep_on_ended_for" => {
            let n = e.data["agents"].as_u64().unwrap_or_default();
            let of = if n == 1 { "an agent".to_owned() } else { format!("{n} agents") };
            let what = if e.data["replaced"] == true {
                format!("They let {of} go on in their own name that went on by themselves for you.")
            } else {
                format!("They ended that {of} went on by themselves for you.")
            };
            return tell(tx, h, &text(h, "of"), Why::Yours, &notice(h, Kind::Outcome, &what));
        }
        "ticket.repeat_skipped" => return no_ticket_came(tx, h),
        // It works again, someone changed it, or it is gone.
        "ticket.repeated" | "ticket.schedule_saved" => {
            return settled(tx, &e.subject, None, |w| w == SCHEDULE).map(drop);
        }
        "ticket.schedule_removed" => return over(tx, &e.subject).map(drop),
        "ticket.promise_kept" => {
            settled(tx, &e.subject, None, |w| w == target(h))?;
            // Those asked for a review are told of that by the pull request itself.
            return Ok(());
        }
        "ticket.blocker_cancelled" => "Something this ticket waited for was cancelled.",
        "ticket.created" => "This ticket was created.",
        "ticket.submitter_wrote" => {
            let what = "Whoever sent this ticket from outside added something.";
            let t = tx.get::<Ticket>(&text(h, "ticket"))?;
            if let Some(to) = t.and_then(|t| t.hold.map(|h| h.holder).or(t.assignee)) {
                tell(tx, h, &to, Why::Yours, &notice(h, Kind::Mention, what))?;
            }
            what
        }
        "project.update_posted" => "There is an update on how this project is going.",
        "project.look_due" => return look(tx, h),
        "project.looks_again" => {
            settled(tx, &e.subject, None, |w| w == LOOK)?;
            let p = tx.get::<Project>(&text(h, "project"))?;
            if let Some(to) = p.map(|p| tickets::late::hears(tx, &p)).transpose()?.flatten() {
                let what = "Someone chose a day to look again whether this goal is reached. You are asked then.";
                tell(tx, h, &to, Why::Yours, &notice(h, Kind::Outcome, what))?;
            }
            return Ok(());
        }
        "project.ended" => {
            settled(tx, &e.subject, None, |w| w == LATE || w == LOOK)?;
            "This project ended."
        }
        "project.changed" => {
            let has = |f: &str| e.data["fields"].as_array().is_some_and(|a| a.iter().any(|x| x == f));
            if has("state_by") || has("lead") {
                settled(tx, &e.subject, None, |w| w == LOOK)?;
            }
            if has("target") || has("lead") {
                settled(tx, &e.subject, None, |w| w == LATE)?;
            }
            return target_date(tx, h);
        }
        "project.late" => return late(tx, h),
        "project.in_time" | "project.target_kept" => {
            return settled(tx, &e.subject, None, |w| w == LATE).map(drop);
        }
        _ => return Ok(()),
    };
    news(tx, h, &e.subject, &e.scope, what)
}

/// What a goal that will miss its target waits for: that whoever leads it does something about it.
const LATE: &str = "late";
const UNDONE: &str = "undone";
const LOOK: &str = "look";
/// The day has come to look again whether a goal is reached.
fn look(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(p) = tx.get::<Project>(&text(h, "project"))? else { return Ok(()) };
    let Some(to) = tickets::late::hears(tx, &p)? else { return Ok(()) };
    let what = "The day has come to look again whether this goal is reached.";
    tell(tx, h, &to, Why::Yours, &asks(h, Kind::Outcome, what, LOOK))
}
/// Whoever leads a goal hears once that its target will not hold (PLAN-9).
fn late(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let id = text(h, "project");
    let Some(p) = tx.get::<Project>(&id)?.filter(|p| p.target.as_deref() == h.event.data["target"].as_str()) else {
        return Ok(());
    };
    let Some(to) = tickets::late::hears(tx, &p)? else { return Ok(()) };
    settled(tx, &h.event.subject, None, |w| w == LATE)?;
    let what = "This goal cannot be done by its target any more, even if the coming weeks go well.";
    tell(tx, h, &to, Why::Yours, &asks(h, Kind::Outcome, what, LATE))
}

/// Whoever leads a project hears that someone else moved the date it aims for. A project whose date
/// moves with every delay always looks as if it were in time.
fn target_date(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let key = (h.event.subject.clone(), h.seq);
    let Some(moved) = tx.get::<tickets::slip::TargetMoved>(&key)? else { return Ok(()) };
    let id = h.event.subject.strip_prefix("project:").unwrap_or_default().to_owned();
    let Some(lead) = tx.get::<Project>(&id)?.and_then(|p| p.lead) else { return Ok(()) };
    let what = match &moved.to {
        Some(to) if *to > moved.from => "Someone moved the target date of this project of yours back.",
        Some(_) => "Someone set an earlier target date for this project of yours.",
        None => "Someone took the target date off this project of yours.",
    };
    tell(tx, h, &lead, Why::Yours, &notice(h, Kind::Outcome, what))
}

fn target(h: &Happened) -> String {
    format!("target:{}", text(h, "promise"))
}
/// Tells whoever has the ticket, or those who manage its team while nobody has it (PLAN-12). Everyone
/// else in the team sees it at the top of their list.
fn flagged(tx: &mut Tx, h: &Happened, what: &str) -> Result<(), Fault> {
    let Some(t) = tx.get::<Ticket>(&text(h, "ticket"))? else { return Ok(()) };
    let promise = text(h, "promise");
    // It may have happened since.
    let key = (t.id.clone(), promise);
    if tx.get::<Watch>(&key)?.is_none_or(|w| w.kept.is_some()) {
        return Ok(());
    }
    // The later flag takes the place of the earlier one.
    settled(tx, &h.event.subject, None, |w| w == target(h))?;
    let n = asks(h, Kind::Outcome, what, &target(h));
    match t.assignee {
        Some(to) => tell(tx, h, &to, Why::Yours, &n),
        None => {
            for m in managers(tx, &h.event.scope)? {
                tell(tx, h, &m, Why::Manages, &n)?;
            }
            Ok(())
        }
    }
}
/// What a repeating ticket that no longer comes waits for.
const SCHEDULE: &str = "schedule";
/// Whoever set it up is told, and those who manage the team, who can change it when that person
/// cannot any more. While the one before is only still open, nothing is wrong (PLAN-13).
fn no_ticket_came(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(r) = tx.get::<Recurring>(&text(h, "schedule"))?.filter(|r| r.problem.is_some()) else { return Ok(()) };
    // Each day says the same, which the inbox shows as one notice.
    let what = "This repeating ticket was not created. Something it says has to be changed first.";
    let n = asks(h, Kind::Outcome, what, SCHEDULE);
    tell(tx, h, &r.owner, Why::Yours, &n)?;
    for m in managers(tx, &h.event.scope)?.into_iter().filter(|m| *m != r.owner) {
        tell(tx, h, &m, Why::Manages, &n)?;
    }
    Ok(())
}
/// The pull request of a ticket waited on others for too long: those it waits on are told, and
/// those who manage the ticket's team (TKT-24).
fn review_waits(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(p) = text(h, "pull").parse().ok().map(|id| tx.get::<Pull>(&id)).transpose()?.flatten() else {
        return Ok(());
    };
    let key = (text(h, "ticket"), format!("review {}", p.id));
    if p.state.is_finished() || tx.get::<Watch>(&key)?.is_none_or(|w| w.kept.is_some()) {
        return Ok(());
    }
    let what = "This pull request has waited for your review for longer than the team of its ticket wants.";
    for asked in &p.reviewers {
        let (to, why) = match &asked.who {
            Subject::Member(m) => (vec![m.clone()], Why::Asked),
            Subject::Team(t) => (team(tx, t)?, Why::Team(t.clone())),
        };
        let n = Notice {
            about: p.subject(),
            place: p.scope(),
            what: what.into(),
            kind: Kind::Request,
            waits_for: Some(review(&asked.who)),
        };
        for m in to.into_iter().filter(|m| *m != p.author.member) {
            tell(tx, h, &m, why.clone(), &n)?;
        }
    }
    let what = "The pull request of this ticket has waited on others for longer than the team wants.";
    let n = asks(h, Kind::Outcome, what, "target:review");
    for m in managers(tx, &h.event.scope)? {
        tell(tx, h, &m, Why::Manages, &n)?;
    }
    Ok(())
}

/// What an item about a conversation is called after. A thread is a page only through a message.
fn conversation(id: &str) -> String {
    match id.strip_prefix("thread:") {
        Some(root) => format!("message:{root}"),
        None => id.to_owned(),
    }
}

/// What something that was said waits for.
const READ: &str = "read";

/// What was said to someone, until they read it. Chat has worked out who that is, and until when
/// they want to be left in peace.
fn said(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    match e.kind.as_str() {
        "message.posted" => answered(tx, h),
        "message.mentioned" => {
            let Some(m) = message_by_id(tx, &text(h, "message"))?.filter(|m| m.deleted_by.is_none()) else {
                return Ok(());
            };
            for to in e.data["members"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let key = (to.to_owned(), m.conversation.clone(), m.n);
                // The question of a decision is told as that.
                let Some(a) = tx.get::<Alert>(&key)?.filter(|a| !a.read && a.why != Said::Decision) else {
                    continue;
                };
                let what = match a.why {
                    Said::Direct => "Someone wrote to you.",
                    Said::Mention => "You were mentioned here.",
                    Said::Group => "A team or group you are in was mentioned here.",
                    Said::Answer => "An agent answered you.",
                    _ => "Everyone here was mentioned.",
                };
                let n = Notice {
                    about: conversation(&m.conversation),
                    place: m.place.clone(),
                    what: what.into(),
                    kind: Kind::Mention,
                    waits_for: Some(READ.into()),
                };
                tell_quietly(tx, h, to, Why::Mentioned, &n, a.deliver_at)?;
            }
            Ok(())
        }
        // Until nothing is left there that was said to them.
        "message.deleted" => {
            let Some(m) = message_by_id(tx, &text(h, "message"))? else { return Ok(()) };
            let about = conversation(&m.conversation);
            for i in tx.by::<Item>("about", &(&about,), None, usize::MAX)?.items {
                read(tx, &i.member, &m.conversation)?;
            }
            Ok(())
        }
        "chat.read" => read(tx, &h.actor.member, &text(h, "conversation")),
        _ => Ok(()),
    }
}

fn read(tx: &mut Tx, who: &str, id: &str) -> Result<(), Fault> {
    for a in tx.list::<Alert>(&(who, id), None, usize::MAX)?.items {
        let is_there = message_by_id(tx, &a.message)?.is_some_and(|m| m.deleted_by.is_none());
        if !a.read && a.why != Said::Decision && is_there {
            return Ok(());
        }
    }
    settled(tx, &conversation(id), Some(who), |w| w == READ)
}

/// Whoever answers for someone from now on hears of it.
fn stands_in(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let to = text(h, "to");
    if to.is_empty() {
        return Ok(());
    }
    let what =
        "They let you answer for them for a while. What they are asked, and what their agents need, comes to you.";
    // What happened is the absent person's own, and who they are is everyone's to see.
    let n = Notice { place: Scope::org(), ..notice(h, Kind::Request, what) };
    tell(tx, h, &to, Why::Asked, &n)
}

/// A decision, for those it names, until it is over. Whoever asked hears how it ended.
fn decision(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    if h.event.kind == "decision.stand_in" {
        return stands_in(tx, h);
    }
    let Some(d) = tx.get::<Decision>(&text(h, "decision"))? else { return Ok(()) };
    let at = tx.now();
    if h.event.kind == "decision.asked" {
        if d.clone().at(at).state != Outcome::Open {
            return Ok(());
        }
        let n = asks(h, Kind::Decision, "You were asked to decide this.", "answer");
        for to in &d.ask {
            let to = &::chat::holding::who_has(tx, &d, to)?;
            let quiet = message_by_id(tx, &d.message)?
                .map(|m| tx.get::<Alert>(&(to.clone(), m.conversation, m.n)))
                .transpose()?
                .flatten();
            tell_quietly(tx, h, to, Why::Asked, &n, quiet.map_or(0, |a| a.deliver_at))?;
        }
        return Ok(());
    }
    let (from, to) = (text(h, "from"), text(h, "to"));
    match h.event.kind.as_str() {
        "decision.handed" => {
            if from.is_empty() {
                // It moved on, and whoever had it before no longer has to.
                settled(tx, &h.event.subject, None, |w| w == "answer")?;
            } else {
                settled(tx, &h.event.subject, Some(&from), |w| w == "answer")?;
            }
            if !::chat::holding::waits_for(tx, &d)?.contains(&to) {
                return Ok(());
            }
            let what = if from.is_empty() {
                "Nobody took this question in time, so it is your turn to decide it."
            } else if d.handed.last().is_some_and(|h| h.gone) {
                "Whoever was asked this is no longer here, so it is yours to decide."
            } else {
                "This question was handed to you to decide."
            };
            return tell(tx, h, &to, Why::Asked, &asks(h, Kind::Decision, what, "answer"));
        }
        "decision.taken" => {
            // The others need not think of it any more.
            for m in d.ask.iter().chain(&d.told).filter(|m| d.taken.as_ref().is_some_and(|t| t != *m)) {
                settled(tx, &h.event.subject, Some(m), |w| w == "answer")?;
            }
            return Ok(());
        }
        _ => {}
    }
    over(tx, &h.event.subject)?;
    let what = match h.event.kind.as_str() {
        "decision.answered" if d.instead_of.is_some() && d.hears.as_ref().is_some_and(|m| *m != d.asked_by.member) => {
            "The answer to your question was changed."
        }
        "decision.answered" => "Your question was answered.",
        "decision.expired" => "Nobody answered your question in time.",
        _ => return Ok(()),
    };
    tell(tx, h, d.hears.as_ref().unwrap_or(&d.asked_by.member), Why::Yours, &notice(h, Kind::Outcome, what))
}

/// Whoever asked in public hears what the answer is, and whoever wrote it that it helped. Those who
/// follow the repository hear of new questions.
fn topic(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(q) = tx.get::<Topic>(&text(h, "question"))? else { return Ok(()) };
    match h.event.kind.as_str() {
        "question.asked" => news(tx, h, &q.subject(), &h.event.scope, "Someone asked this about the repository."),
        "question.answered" => {
            // As it is now: the mark may have been taken back, or the message deleted.
            let Some(a) = q.answer.as_ref().filter(|a| a.message == text(h, "message")) else { return Ok(()) };
            let Some(m) = message_by_id(tx, &a.message)?.filter(|m| m.deleted_by.is_none()) else { return Ok(()) };
            tell(tx, h, &q.by.member, Why::Yours, &notice(h, Kind::Outcome, "Your question has an answer."))?;
            if m.by == q.by.member {
                return Ok(());
            }
            tell(tx, h, &m.by, Why::Yours, &notice(h, Kind::Outcome, "What you wrote was marked as the answer."))
        }
        _ => Ok(()),
    }
}

/// Whoever can approve a deployment is asked, and whoever started it hears if it needs them.
fn deployment(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    use DeploymentState as S;
    let e = &h.event;
    let Some(d) = tx.get::<Deployment>(&text(h, "deployment"))? else { return Ok(()) };
    if e.kind != "deployment.moved" {
        return Ok(());
    }
    // As it was then, and only if it still is.
    if e.data["state"] != serde_json::to_value(d.state)? {
        return Ok(());
    }
    if d.state == S::Approval {
        let n = asks(h, Kind::Decision, "This deployment waits for someone to approve it.", "approve");
        let (named, not) = deploy::approvers(tx, &d)?;
        let (all, why) = match named.is_empty() {
            true => (managers(tx, &d.place)?, Why::Manages),
            false => (named.into_iter().collect(), Why::Asked),
        };
        for m in all.iter().filter(|m| Some(*m) != not.as_ref()) {
            tell(tx, h, m, why.clone(), &n)?;
        }
        return Ok(());
    }
    settled(tx, &e.subject, None, |w| w == "approve")?;
    let what = match d.state {
        S::Failed => "The deployment you started failed.",
        S::Paused => "The deployment you started is paused, and goes on only when someone says so.",
        S::RolledBack => "The deployment you started was rolled back.",
        S::Rejected => "The deployment you started was refused.",
        S::Live => return news(tx, h, &e.subject, &e.scope, "This deployment is live."),
        _ => return Ok(()),
    };
    if d.asked_by.member.is_empty() {
        return news(tx, h, &e.subject, &e.scope, what);
    }
    tell(tx, h, &d.asked_by.member, Why::Yours, &notice(h, Kind::Outcome, what))
}

/// Someone who goes on writing is news once in this time.
const WRITING: u64 = 3_600_000;

fn document(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    let Some(d) = tx.get::<Doc>(&text(h, "document"))? else { return Ok(()) };
    let what = match e.kind.as_str() {
        "document.created" => "This document was created.",
        // This comes several times a minute while they write.
        "document.changed" => {
            let version = e.data["version"].as_u64().unwrap_or_default();
            let last = tx.get::<DocEdit>(&(d.id.clone(), version.saturating_sub(1)))?;
            if last.is_some_and(|l| l.by.member == h.actor.member && h.at.saturating_sub(l.at) < WRITING) {
                return Ok(());
            }
            // Agents change many texts, and what a person wrote or stands for looks the same afterwards.
            if tx.get::<Member>(&h.actor.member)?.is_some_and(|m| m.is_agent()) {
                let stands_for = d.checked.as_ref().map(|c| c.by.member.clone());
                if let Some(m) = &stands_for {
                    let what = "An agent changed this document after you said that it is right.";
                    tell(tx, h, m, Why::Yours, &notice(h, Kind::Outcome, what))?;
                }
                let began = &d.created_by.member;
                let by_person = tx.get::<Member>(began)?.is_some_and(|m| m.is_active_person());
                if by_person && stands_for.as_ref() != Some(began) {
                    let what = "An agent changed this document of yours.";
                    tell(tx, h, began, Why::Yours, &notice(h, Kind::Outcome, what))?;
                }
            }
            "Someone wrote in this document."
        }
        "document.commented" => {
            // Whoever took part in the comment is answered, and nobody is told twice.
            let mut to = std::collections::BTreeSet::new();
            if let Some(c) = tx.get::<DocComment>(&text(h, "comment"))?.filter(|c| !c.replies.is_empty()) {
                to.insert(c.by.member);
                to.extend(c.replies.into_iter().map(|r| r.by.member));
            }
            for m in &to {
                tell(tx, h, m, Why::Yours, &notice(h, Kind::Mention, "Someone answered a comment you took part in."))?;
            }
            if !to.contains(&d.created_by.member) {
                let n = notice(h, Kind::Mention, "Someone commented on your document.");
                tell(tx, h, &d.created_by.member, Why::Yours, &n)?;
            }
            "Someone commented on this document."
        }
        "document.archived" if e.data["archived"] == true => "This document was put away.",
        _ => return Ok(()),
    };
    news(tx, h, &e.subject, &e.scope, what)
}

fn pull(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    let Some(p) = h.event.data["pull"].as_u64().map(|id| tx.get::<Pull>(&id)).transpose()?.flatten() else {
        return Ok(());
    };
    let author = p.author.member.clone();
    // Whoever is not asked any more, or has answered, has nothing left to do.
    let asked: Vec<String> = p.reviewers.iter().map(|a| review(&a.who)).collect();
    settled(tx, &e.subject, None, |w| w.starts_with("review:") && !asked.iter().any(|a| a == w))?;
    let what = match e.kind.as_str() {
        "pull.created" if e.data["draft"] == false => "This pull request was opened.",
        "pull.review_asked" => {
            let who: Subject = serde_json::from_value(e.data["who"].clone())?;
            if p.state.is_finished() || !p.reviewers.iter().any(|a| a.who == who) {
                return Ok(());
            }
            let (to, why, what) = match &who {
                Subject::Member(m) => (vec![m.clone()], Why::Asked, "You were asked to review this pull request."),
                Subject::Team(t) => {
                    (team(tx, t.as_str())?, Why::Team(t.clone()), "Your team was asked to review this pull request.")
                }
            };
            let n = asks(h, Kind::Request, taken_back(tx, &p, &who)?.unwrap_or(what), &review(&who));
            let all = taken_back_with(tx, &p, &who)?;
            for m in to.into_iter().filter(|m| *m != author) {
                // One decision is told once, and only of what they can read.
                let mut theirs = Vec::new();
                for q in &all {
                    if tx.level_for(&Actor::member(&m, "system"), &q.scope())? >= Level::Read {
                        theirs.push(q.id);
                    }
                }
                if theirs.len() > 1 {
                    if theirs.first() == Some(&p.id) {
                        let whose = if who == Subject::Member(m.clone()) && made_it(tx, &p, &m)? {
                            "you"
                        } else {
                            "your agent"
                        };
                        let what = several_taken_back(theirs.len(), whose);
                        tell(tx, h, &m, why.clone(), &Notice { what, ..n.clone() })?;
                    }
                    continue;
                }
                tell(tx, h, &m, why.clone(), &n)?;
            }
            return Ok(());
        }
        "pull.reviewed" => {
            for t in tx.teams_of(&h.actor.member)? {
                settled(tx, &e.subject, None, |w| w == review(&Subject::Team(t.clone())))?;
            }
            match text(h, "verdict").as_str() {
                "request_changes" => {
                    let n = asks(h, Kind::Request, "Changes were asked for in this pull request.", "changes");
                    tell(tx, h, &author, Why::Yours, &n)?;
                    agent_waits(tx, h, &p)?;
                    for up in ::pulls::stack::all_above(tx, &p)?.into_iter().filter(|up| up.author.member != author) {
                        let n = notice(h, Kind::Outcome, crate::overlap::BELOW);
                        let n = Notice { about: up.subject(), place: up.scope(), ..n };
                        tell(tx, h, &up.author.member, Why::Yours, &n)?;
                    }
                    "Changes were asked for in this pull request."
                }
                "approve" => "This pull request was approved.",
                _ => "Someone commented on this pull request.",
            }
        }
        // What programs write is folded away, and whoever reads the page finds it there (PR-8).
        "pull.commented" if e.data["by_person"] == true && e.data["with_review"] != true => {
            let what = "Someone commented on this pull request.";
            tell(tx, h, &author, Why::Yours, &notice(h, Kind::Outcome, what))?;
            what
        }
        // It is somebody else's turn, and what failed on the old commits says nothing about the new.
        "pull.updated" => {
            settled(tx, &e.subject, None, |w| w == "changes" || w == "queue" || w.starts_with("run:"))?;
            "This pull request has new commits."
        }
        "pull.needs_work" if e.data["needs_work"] == false => {
            return settled(tx, &e.subject, None, |w| w == "changes");
        }
        "pull.moved" => {
            let to = text(h, "to");
            match (text(h, "from").as_str(), to.as_str()) {
                (_, "closed") => {
                    over(tx, &e.subject)?;
                    "This pull request was closed."
                }
                (_, "queued") => return settled(tx, &e.subject, None, |w| w == "queue"),
                ("queued", _) if p.state != State::Queued && !p.state.is_finished() => {
                    let n = asks(h, Kind::Outcome, "This pull request left the merge queue without merging.", "queue");
                    return tell(tx, h, &author, Why::Yours, &n);
                }
                ("draft", _) => "This pull request is ready for review.",
                ("closed", _) => "This pull request was opened again.",
                _ => return Ok(()),
            }
        }
        "pull.handed_over" | "pull.request_ended" => return handed_over(tx, h, p.id),
        "pull.merged" => {
            over(tx, &e.subject)?;
            let n = notice(h, Kind::Outcome, "This pull request was merged.");
            tell(tx, h, &author, Why::Yours, &n)?;
            "This pull request was merged."
        }
        "pull.reverted" => {
            let n = notice(h, Kind::Outcome, "This pull request was taken back by another one.");
            tell(tx, h, &author, Why::Yours, &n)?;
            "This pull request was taken back by another one."
        }
        _ => return Ok(()),
    };
    news(tx, h, &e.subject, &e.scope, what)
}
fn made_it(v: &View, p: &Pull, who: &str) -> Result<bool, Fault> {
    Ok(p.reverts.map(|r| v.get::<Pull>(&r)).transpose()?.flatten().is_some_and(|o| o.author.member == who))
}
/// What was proposed in the same step, for the same reason, to take back other changes of the same maker, and is asked
/// of the same: one decision for all of them. Itself is among them. Empty for one that was changed since, because that
/// is no longer only what it takes back.
pub fn taken_back_with(v: &View, p: &Pull, asked: &Subject) -> Result<Vec<Pull>, Fault> {
    let maker = |p: &Pull| -> Result<Option<String>, Fault> {
        let original = p.reverts.map(|r| v.get::<Pull>(&r)).transpose()?.flatten();
        Ok(original.map(|o| o.author.member))
    };
    let only = |p: &Pull| p.reverts.is_some() && p.versions == 1 && p.state == State::Open;
    if !only(p) {
        return Ok(vec![]);
    }
    let whose = maker(p)?;
    let mut all = Vec::new();
    for q in v.by::<Pull>("author", &(&p.author.member, false), None, usize::MAX)?.items {
        let same = (q.created_at, &q.description) == (p.created_at, &p.description);
        if only(&q) && same && q.reviewers.iter().any(|a| a.who == *asked) && maker(&q)? == whose {
            all.push(q);
        }
    }
    all.sort_by_key(|q| q.id);
    Ok(all)
}
/// The same for several at once. `whose`: "you" or "your agent".
pub fn several_taken_back(n: usize, whose: &str) -> String {
    format!("Someone wants to take back {n} changes that {whose} made. You were asked to review them.")
}
/// What someone is asked when a change takes back their own work or that of their agent.
pub fn taken_back(v: &View, p: &Pull, asked: &Subject) -> Result<Option<&'static str>, Fault> {
    let Some(original) = p.reverts.map(|r| v.get::<Pull>(&r)).transpose()?.flatten() else { return Ok(None) };
    if *asked == Subject::Member(original.author.member.clone()) {
        return Ok(Some("Someone wants to take back what you made. You were asked to review that."));
    }
    let behind = v.get::<Member>(&original.author.member)?.and_then(|m| m.sponsor);
    Ok((behind.as_ref() == Some(asked))
        .then_some("Someone wants to take back what your agent made. You were asked to review that."))
}
/// An agent was asked to settle something, or that is over.
fn handed_over(tx: &mut Tx, h: &Happened, pull: u64) -> Result<(), Fault> {
    let id = h.event.data["request"].as_u64().unwrap_or_default();
    let Some(asked) = tx.get::<Handoff>(&(pull, id))? else { return Ok(()) };
    let waits = format!("settle:{id}");
    if h.event.kind == "pull.handed_over" {
        if asked.state != Progress::Asked {
            return Ok(());
        }
        // It hears of the review as its author, and begins on it by itself. One elsewhere that is asked again has
        // only this.
        let author = tx.get::<Pull>(&pull)?.is_some_and(|p| p.author.member == asked.to);
        if author && own_review(tx, &asked)? && tx.is_taken::<agents::ops::Agent>(&asked.to)? {
            return Ok(());
        }
        let n = asks(h, Kind::Request, "You were asked to settle something about this pull request.", &waits);
        return tell(tx, h, &asked.to, Why::Asked, &n);
    }
    settled(tx, &h.event.subject, None, |w| w == waits)?;
    // Whoever asked for changes themselves is asked to look again.
    if asked.state == Progress::Answered && !own_review(tx, &asked)? {
        let n = notice(h, Kind::Outcome, "The agent you asked pushed new commits.");
        tell(tx, h, &asked.by.member, Why::Yours, &n)?;
    }
    Ok(())
}

/// An agent that runs here goes on by itself only for those who may change things. Whoever answers for it decides about
/// what someone else asked for.
fn agent_waits(tx: &mut Tx, h: &Happened, p: &Pull) -> Result<(), Fault> {
    let ours = tx.is_taken::<agents::ops::Agent>(&p.author.member)?;
    if !ours || tx.level_for(&h.actor, &p.scope())? >= Level::Write {
        return Ok(());
    }
    let Some(sponsor) = tx.get::<Member>(&p.author.member)?.and_then(|m| m.sponsor) else { return Ok(()) };
    let (to, why) = match sponsor {
        Subject::Member(m) => (vec![m], Why::Yours),
        Subject::Team(t) => (team(tx, &t)?, Why::Team(t)),
    };
    let what = "Someone who cannot change things here asked for changes. Ask your agent if you want them too.";
    let n = asks(h, Kind::Request, what, "changes");
    to.iter().try_for_each(|m| tell(tx, h, m, why.clone(), &n))
}
/// Whether an agent was asked to do what the same member asked for in a review.
fn own_review(v: &View, h: &Handoff) -> Result<bool, Fault> {
    let About::Review(id) = h.about else { return Ok(h.about == About::Corrected) };
    Ok(v.get::<::pulls::model::Review>(&(h.pull, id))?.is_some_and(|r| r.by.member == h.by.member))
}

/// What a request for a review waits for.
fn review(who: &Subject) -> String {
    let (kind, id) = who.parts();
    format!("review:{kind}:{id}")
}

fn automation(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    match e.kind.as_str() {
        "run.finished" => {
            at_limit(tx, h)?;
            circles(tx, h)?;
            ran(tx, h)
        }
        "queue.unreliable_check" => {
            // Whoever answers for the workflow answers for its checks (MQ-5).
            let Some(run) = tx.get::<Run>(&text(h, "run"))? else { return Ok(()) };
            let what = format!("The check {} failed and then passed on the same contents.", text(h, "check"));
            tell_owner(tx, h, &run.workflow, Kind::Outcome, &what, None)
        }
        "test.unreliable" => {
            let what = "A test of this workflow passed and failed on the same contents.";
            tell_owner(tx, h, &text(h, "workflow"), Kind::Outcome, what, None)
        }
        "workflow.waiting" => {
            let what = "This workflow was changed, and a person has to accept that before it counts.";
            let n = asks(h, Kind::Request, what, "accept");
            for m in managers(tx, &e.scope)? {
                tell(tx, h, &m, Why::Manages, &n)?;
            }
            Ok(())
        }
        "workflow.accepted" | "workflow.declined" => settled(tx, &e.subject, None, |w| w == "accept"),
        "workflow.changed_by_agent" => {
            let new = "An agent turned on this workflow, and you answer for it.";
            let what =
                if e.data["new"] == true { new } else { "An agent changed this workflow, and you answer for it." };
            tell(tx, h, &text(h, "owner"), Why::Yours, &notice(h, Kind::Outcome, what))
        }
        "agent.changed_by_agent" => {
            let new = "An agent added this agent, and you answer for it.";
            let what = if e.data["new"] == true { new } else { "An agent changed this agent, and you answer for it." };
            tell_sponsor(tx, h, what)
        }
        "agent.freedom_lost" => {
            tell_sponsor(tx, h, "Your agent may not do some of its work alone any more. Its page says why.")
        }
        "agent.freedom_asked" => {
            tell_sponsor(tx, h, "Your agent changed, so a person has to agree again to what it does alone.")
        }
        "workflow.paused_with_agent" => {
            let what = "This workflow was paused, because an agent that added or changed it is paused or gone.";
            tell_owner(tx, h, &text(h, "workflow"), Kind::Outcome, what, None)
        }
        "workflow.saved" => news(tx, h, &e.subject, &e.scope, "This workflow was changed."),
        "workflow.paused" => news(tx, h, &e.subject, &e.scope, "This workflow was paused."),
        "workflow.removed" => {
            over(tx, &e.subject)?;
            news(tx, h, &e.subject, &e.scope, "This workflow was removed.")
        }
        "workflow.taken_over" => {
            let n = notice(h, Kind::Outcome, "You answer for this workflow now.");
            tell(tx, h, &text(h, "owner"), Why::Yours, &n)
        }
        "flag.raised" => {
            let Some(f) = tx.get::<Flag>(&text(h, "flag"))?.filter(Flag::is_open) else { return Ok(()) };
            let n = asks(h, Kind::Request, "Look at it, and say whether it is harmless or a problem.", "decide");
            for a in &f.agents {
                let Some(sponsor) = tx.get::<Member>(a)?.and_then(|m| m.sponsor) else { continue };
                let (to, why) = match sponsor {
                    // Also whoever answers for them for now.
                    Subject::Member(m) => {
                        (::access::instead::chosen(tx, &m)?.into_iter().chain([m]).collect(), Why::Yours)
                    }
                    Subject::Team(t) => (team(tx, &t)?, Why::Team(t)),
                };
                for m in to {
                    tell(tx, h, &m, why.clone(), &n)?;
                }
            }
            for m in managers(tx, &e.scope)? {
                tell(tx, h, &m, Why::Manages, &n)?;
            }
            Ok(())
        }
        "flag.changed" => settled(tx, &e.subject, None, |w| w == "decide"),
        // All agents of someone come with one line, about whoever had them.
        "agent.sponsor_changed" if !e.data["with_all_of"].is_null() => Ok(()),
        "agent.sponsor_changed" | "agents.handed_over" => {
            let of_someone = e.kind == "agents.handed_over";
            let sponsor: Subject = serde_json::from_value(e.data[if of_someone { "to" } else { "sponsor" }].clone())?;
            let what = match e.data["agents"].as_u64() {
                None => "You answer for this agent now.".to_owned(),
                Some(1) => "You answer for the agent that they had now.".to_owned(),
                Some(n) => format!("You answer for the {n} agents that they had now."),
            };
            let (to, why) = match &sponsor {
                Subject::Member(m) => (vec![m.clone()], Why::Yours),
                Subject::Team(t) => (team(tx, t.as_str())?, Why::Team(t.clone())),
            };
            for m in to {
                tell(tx, h, &m, why.clone(), &notice(h, Kind::Outcome, &what))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
/// Tells whoever answers for the agent that this is about.
fn tell_sponsor(tx: &mut Tx, h: &Happened, what: &str) -> Result<(), Fault> {
    tell_sponsor_of(tx, h, &text(h, "agent"), what)
}
fn tell_sponsor_of(tx: &mut Tx, h: &Happened, agent: &str, what: &str) -> Result<(), Fault> {
    let Some(sponsor) = tx.get::<Member>(&agent.to_owned())?.and_then(|m| m.sponsor) else { return Ok(()) };
    let (to, why) = match sponsor {
        Subject::Member(m) => (vec![m], Why::Yours),
        Subject::Team(t) => (team(tx, &t)?, Why::Team(t)),
    };
    for m in to {
        tell(tx, h, &m, why.clone(), &notice(h, Kind::Outcome, what))?;
    }
    Ok(())
}

/// Tells whoever answers for a workflow, in the item about the workflow.
fn tell_owner(
    tx: &mut Tx,
    h: &Happened,
    workflow: &str,
    kind: Kind,
    what: &str,
    waits_for: Option<&str>,
) -> Result<(), Fault> {
    let Some(w) = tx.get::<Workflow>(&workflow.to_owned())? else { return Ok(()) };
    let n = Notice {
        about: format!("workflow:{}", w.id),
        place: w.place,
        what: what.into(),
        kind,
        waits_for: waits_for.map(Into::into),
    };
    tell(tx, h, &w.owner, Why::Yours, &n)
}

/// A run ended. A failure is told to whoever can do something about it, once for each problem and
/// not for each run (WF-12): the author of the pull request it was about, whoever started it by
/// hand, or whoever answers for the workflow. It is settled when the same thing succeeds.
fn ran(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(run) = tx.get::<Run>(&text(h, "run"))? else { return Ok(()) };
    if run.state == RunState::Cancelled {
        return Ok(());
    }
    let good = run.state == RunState::Succeeded;
    let failing = format!("run:{}", run.workflow);
    let pulls = crate::queue::pulls_of(tx, &run)?;
    for id in &pulls {
        let Some(p) = tx.get::<Pull>(id)? else { continue };
        if good {
            settled(tx, &p.subject(), None, |w| w == failing)?;
        } else if !p.state.is_finished() && crate::queue::is_current(tx, &run, &p)? {
            let what = format!("{} failed on this pull request.", run.name);
            let n = Notice {
                about: p.subject(),
                place: p.scope(),
                what,
                kind: Kind::Outcome,
                waits_for: Some(failing.clone()),
            };
            tell(tx, h, &p.author.member, Why::Yours, &n)?;
        }
    }
    let about = format!("workflow:{}", run.workflow);
    // An agent that works on what it was given has one line for all of it, and not one for each ticket.
    let agent = match run.cause.event["kind"].as_str() {
        Some("ticket.assigned" | "ticket.ready" | "ticket.moved") => {
            tx.get::<Workflow>(&run.workflow)?.and_then(|w| w.of_agent).map(|a| format!("agent:{a}"))
        }
        _ => None,
    };
    if let Some(agent) = agent.as_ref().filter(|_| good) {
        return settled(tx, agent, None, |w| w == failing);
    }
    if good {
        return settled(tx, &about, None, |w| w == failing);
    }
    if pulls.is_empty() {
        match &run.asked_by {
            Some(who) if let Some(about) = agent => {
                let what = "It stopped before a ticket that you gave it was finished.".into();
                let n = Notice { about, place: Scope::org(), what, kind: Kind::Outcome, waits_for: Some(failing) };
                return tell(tx, h, who, Why::Yours, &n);
            }
            Some(who) => {
                let n = notice(h, Kind::Outcome, "The run you started failed.");
                tell(tx, h, who, Why::Yours, &n)?;
            }
            None => {
                tell_owner(tx, h, &run.workflow, Kind::Outcome, "This workflow fails.", Some(&failing))?;
            }
        }
    }
    news(tx, h, &h.event.subject, &h.event.scope, "This run failed.")
}
