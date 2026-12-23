//! What imported items become in each area.

use crate::objects::Product;
use ::import::item::{Data, Item, Link, Stage, What};
use ::import::write::Into;
use ::import::{Target, Targets};
use kernel::*;
use serde_json::{Value, json};
use tickets::arrive::{self, Arriving, Beginning};
use tickets::model::{Category, Relation, RelationKind, Ticket};
use tickets::ops::{LinkIn, LinkKind, link, unlink};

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
        None => Ok(to.import.by.member.clone()),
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
        match &item.data {
            Data::Ticket(t) => {
                let t = (**t).clone();
                let assignee = t.assignee.as_ref().map(|p| to.matched(tx, p)).transpose()?.flatten();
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
                    project: None,
                    milestone: None,
                    cycle: None,
                    reason: t.reason,
                    closed_at: t.closed_at,
                })?)
            }
            Data::Comment { on, text } => {
                let on = to.subject(tx, on)?;
                let conversation = on.ok_or_else(|| Fault::conflict("What it was written on was not imported."))?;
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
            What::Ticket => arrive::now(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Comment => chat::arrive::now(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Link => {
                let l = ends(subject)?;
                let v = is_there(v, &l)?;
                v.then(|| json!({ "ticket": l.ticket, "kind": l.kind, "other": l.other }))
            }
        })
    }

    fn save(&self, tx: &mut Tx, to: &Into, item: &Item, old: Option<&str>, new: Value) -> Result<String, Fault> {
        let import = to.import.id.clone();
        // A ticket and a comment have been checked to come from outside by whoever calls this.
        match new.get("conversation").is_some() {
            true => {
                let a: chat::arrive::Arriving = serde_json::from_value(new)?;
                let by = to.author(tx, &a.by)?;
                let id = chat::arrive::save::<Product>(tx, old.map(id), &import, by, item.at, a)?;
                Ok(format!("message:{id}"))
            }
            false if new.get("other").is_some() => {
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
            false => {
                let a: Arriving = serde_json::from_value(new)?;
                let by = to.author(tx, &a.by)?;
                let b = Beginning { import, team: to.import.team.clone(), by, at: item.at };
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
            What::Ticket => v.get::<Ticket>(&id)?.map(|t| (t.scope(), t.origin)),
            What::Comment => chat::spot::message_by_id(v, &id)?.map(|m| (m.place, m.origin)),
            What::Link => None,
        })
    }

    fn account(&self, v: &View, email: &str) -> Result<Option<String>, Fault> {
        Ok(v.get::<::access::account::model::Address>(&email.to_lowercase())?.map(|a| a.account))
    }
}
