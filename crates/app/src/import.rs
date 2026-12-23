//! What imported items become in each area.

use crate::objects::Product;
use ::import::item::{Course, Data, Item, Link, Stage, What};
use ::import::write::Into;
use ::import::{Target, Targets};
use kernel::*;
use serde_json::{Value, json};
use tickets::arrive::plans::{self, ArrivingCycle, ArrivingProject};
use tickets::arrive::{self, Arriving, Beginning};
use tickets::model::{Category, Relation, RelationKind, Ticket};
use tickets::ops::{LinkIn, LinkKind, link, unlink};
use tickets::projects::{self, Project, ProjectState};

pub fn targets() -> Targets {
    Targets(Box::new(Areas))
}
struct Areas;

fn stage(s: Stage) -> Category {
    match s {
        Stage::Triage => Category::Triage,
        Stage::Backlog => Category::Backlog,
        Stage::NotStarted => Category::NotStarted,
        Stage::InProgress => Category::InProgress,
        Stage::InReview => Category::InReview,
        Stage::Done => Category::Done,
        Stage::Cancelled => Category::Cancelled,
    }
}
fn course(c: Course) -> ProjectState {
    match c {
        Course::Planned => ProjectState::Planned,
        Course::Active => ProjectState::Active,
        Course::Paused => ProjectState::Paused,
        Course::Done => ProjectState::Done,
        Course::Cancelled => ProjectState::Cancelled,
    }
}
fn kind(l: Link) -> LinkKind {
    match l {
        Link::BlockedBy => LinkKind::BlockedBy,
        Link::ChildOf => LinkKind::ChildOf,
        Link::RelatedTo => LinkKind::RelatedTo,
        Link::FoundWhile => LinkKind::FoundWhile,
        Link::Replaces => LinkKind::Replaces,
        Link::DuplicateOf => LinkKind::DuplicateOf,
    }
}
/// Whoever wrote it. What has no author there is by whoever imports it.
fn writer(tx: &mut Tx, to: &Into, item: &Item) -> Result<String, Fault> {
    match &item.by {
        Some(p) => to.member(tx, p),
        None => Ok(to.import.by.clone()),
    }
}
fn id(subject: &str) -> &str {
    subject.split_once(':').map_or(subject, |(_, id)| id)
}
/// `link:` with the kind and both tickets.
fn ends(subject: &str) -> Result<LinkIn, Fault> {
    let all: Vec<&str> = id(subject).split(' ').collect();
    let [ticket, k, other] = all[..] else { return Err(Fault::Broken(format!("no link: {subject}"))) };
    Ok(LinkIn { ticket: ticket.into(), kind: serde_json::from_value(json!(k))?, other: other.into(), epoch: None })
}
fn is_there(v: &View, l: &LinkIn) -> Result<bool, Fault> {
    let related = |kind: RelationKind| {
        let r = Relation { ticket: l.ticket.clone(), kind, other: l.other.clone(), team: String::new() };
        Ok(v.get::<Relation>(&r.key())?.is_some())
    };
    let ticket = || v.get::<Ticket>(&l.ticket);
    match l.kind {
        LinkKind::BlockedBy => Ok(v.get::<tickets::model::Block>(&(l.ticket.clone(), l.other.clone()))?.is_some()),
        LinkKind::ChildOf => Ok(ticket()?.is_some_and(|t| t.parent.as_ref() == Some(&l.other))),
        LinkKind::DuplicateOf => Ok(ticket()?.is_some_and(|t| t.duplicate_of.as_ref() == Some(&l.other))),
        LinkKind::RelatedTo => related(RelationKind::RelatedTo),
        LinkKind::FoundWhile => related(RelationKind::FoundWhile),
        LinkKind::Replaces => related(RelationKind::Replaces),
        LinkKind::PullRequest | LinkKind::Run | LinkKind::Decision => Ok(false),
    }
}

impl Target for Areas {
    fn map(&self, tx: &mut Tx, to: &Into, item: &Item) -> Result<Value, Fault> {
        // Tickets of a plan that did not come along are in none.
        let planned = |tx: &Tx, key: &Option<String>| {
            Ok::<_, Fault>(key.as_ref().map(|k| to.subject(tx, k)).transpose()?.flatten().map(|s| id(&s).to_owned()))
        };
        match &item.data {
            Data::Project(p) => {
                let lead = p.lead.as_ref().map(|l| to.matched(tx, l)).transpose()?.flatten();
                let one = |m: &::import::item::Milestone| projects::Milestone {
                    id: plans::milestone(&m.key),
                    name: m.name.clone(),
                    date: m.date.clone(),
                };
                Ok(serde_json::to_value(ArrivingProject {
                    by: writer(tx, to, item)?,
                    name: p.name.clone(),
                    goal: to.text(tx, item, &p.goal)?,
                    state: course(p.course),
                    lead,
                    start: p.start.clone(),
                    target: p.target.clone(),
                    milestones: p.milestones.iter().map(one).collect(),
                })?)
            }
            Data::Cycle(c) => Ok(serde_json::to_value(ArrivingCycle {
                number: c.number,
                first_day: c.start.clone(),
                last_day: c.end.clone(),
            })?),
            Data::Ticket(t) => {
                let t = (**t).clone();
                let assignee = t.assignee.as_ref().map(|p| to.matched(tx, p)).transpose()?.flatten();
                let project = planned(tx, &t.project)?;
                let cycle = planned(tx, &t.cycle)?;
                let criteria = t.criteria.iter().map(|c| to.text(tx, item, c)).collect::<Result<_, _>>()?;
                Ok(serde_json::to_value(Arriving {
                    by: writer(tx, to, item)?,
                    description: to.text(tx, item, &t.description)?,
                    criteria,
                    title: t.title,
                    kind: t.kind,
                    category: stage(t.stage),
                    status: t.status,
                    priority: t.priority,
                    assignee,
                    labels: t.labels,
                    estimate: t.estimate,
                    start: t.start,
                    due: t.due,
                    put_off: t.put_off,
                    milestone: t.milestone.filter(|_| project.is_some()).map(|m| plans::milestone(&m)),
                    project,
                    cycle,
                    reason: t.reason,
                    closed_at: t.closed_at,
                })?)
            }
            Data::Comment { on, under, text } => {
                let on = to.subject(tx, on)?;
                let on = on.ok_or_else(|| Fault::conflict("What it was written on was not imported."))?;
                let under = under.as_ref().map(|u| to.subject(tx, u)).transpose()?.flatten();
                let answered = under.map(|u| chat::spot::message_by_id(tx, id(&u))).transpose()?.flatten();
                // An answer to an answer is in the same thread.
                let conversation = answered.map_or(on, |m| match m.conversation.starts_with("thread:") {
                    true => m.conversation,
                    false => format!("thread:{}", m.id),
                });
                let (text, by) = (to.text(tx, item, text)?, writer(tx, to, item)?);
                Ok(serde_json::to_value(chat::arrive::Arriving { conversation, text, by })?)
            }
            Data::Link { from, to: other, kind: k } => {
                let (Some(from), Some(other)) = (to.subject(tx, from)?, to.subject(tx, other)?) else {
                    return Err(Fault::conflict("One of the two tickets was not imported."));
                };
                let mut kind = kind(*k);
                // Being a duplicate closes a ticket here, and it is still open there.
                if kind == LinkKind::DuplicateOf
                    && tx.get::<Ticket>(&id(&from).to_owned())?.is_some_and(|t| !t.category.is_closed())
                {
                    kind = LinkKind::RelatedTo;
                }
                Ok(json!({ "ticket": id(&from), "kind": kind, "other": id(&other) }))
            }
        }
    }

    fn now(&self, v: &View, what: What, subject: &str) -> Result<Option<Value>, Fault> {
        Ok(match what {
            What::Project => plans::project(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Cycle => plans::cycle(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Ticket => arrive::now(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Comment => chat::arrive::now(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Link => {
                let l = ends(subject)?;
                let v = is_there(v, &l)?;
                v.then(|| json!({ "ticket": l.ticket, "kind": l.kind, "other": l.other }))
            }
        })
    }

    fn save(
        &self,
        tx: &mut Tx,
        to: &Into,
        what: What,
        at: u64,
        old: Option<&str>,
        new: Value,
    ) -> Result<String, Fault> {
        let import = to.import.id.clone();
        match what {
            What::Project => {
                let a: ArrivingProject = serde_json::from_value(new)?;
                let by = to.author(tx, &a.by)?;
                let at = if at == 0 { tx.now() } else { at };
                let b = Beginning { import, team: to.import.team.clone(), by, at };
                Ok(format!("project:{}", plans::save_project(tx, old.map(id), &b, a)?))
            }
            What::Cycle => {
                let a: ArrivingCycle = serde_json::from_value(new)?;
                Ok(format!("cycle:{}", plans::save_cycle(tx, old.map(id), &to.import.team, &a)?))
            }
            What::Comment => {
                let a: chat::arrive::Arriving = serde_json::from_value(new)?;
                let by = to.author(tx, &a.by)?;
                let id = chat::arrive::save::<Product>(tx, old.map(id), &import, by, at, a)?;
                Ok(format!("message:{id}"))
            }
            What::Link => {
                let l: LinkIn = serde_json::from_value(new)?;
                let subject = format!("link:{} {} {}", l.ticket, json!(l.kind).as_str().unwrap_or_default(), l.other);
                if let Some(old) = old.filter(|o| *o != subject) {
                    self.remove(tx, What::Link, old)?;
                }
                if is_there(tx, &l)? {
                    return Ok(subject);
                }
                match l.kind {
                    LinkKind::DuplicateOf => arrive::duplicate(tx, &l.ticket, &l.other)?,
                    _ => {
                        link(tx, l)?;
                    }
                }
                Ok(subject)
            }
            What::Ticket => {
                let a: Arriving = serde_json::from_value(new)?;
                let by = to.author(tx, &a.by)?;
                let b = Beginning { import, team: to.import.team.clone(), by, at };
                Ok(format!("ticket:{}", arrive::save(tx, old.map(id), &b, a)?))
            }
        }
    }

    fn remove(&self, tx: &mut Tx, what: What, subject: &str) -> Result<bool, Fault> {
        if what != What::Link {
            return Ok(false);
        }
        let l = ends(subject)?;
        if !is_there(tx, &l)? {
            return Ok(true);
        }
        if l.kind == LinkKind::DuplicateOf {
            return Ok(false);
        }
        unlink(tx, l)?;
        Ok(true)
    }

    fn content(&self, v: &View, what: What, subject: &str) -> Result<Option<(Scope, Origin)>, Fault> {
        let id = id(subject).to_owned();
        Ok(match what {
            What::Project => v.get::<Project>(&id)?.map(|p| (p.scope(), p.origin)),
            What::Ticket => v.get::<Ticket>(&id)?.map(|t| (t.scope(), t.origin)),
            What::Comment => chat::spot::message_by_id(v, &id)?.map(|m| (m.place, m.origin)),
            What::Cycle | What::Link => None,
        })
    }

    fn account(&self, v: &View, email: &str) -> Result<Option<String>, Fault> {
        Ok(v.get::<::access::account::model::Address>(&email.to_lowercase())?.map(|a| a.account))
    }
}
