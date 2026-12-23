//! What needs someone in each area. An area where something can wait for a person adds it here. See
//! `inbox::home`.

use ::inbox::home::{AgentWork, Desk, Need, NeedKind};
use ::pulls::model::Review;
use ::pulls::{Pull, State};
use kernel::access::TeamMember;
use kernel::*;
use std::collections::BTreeSet;
use tickets::dates;
use tickets::model::{Block, Category, Ticket};

/// How many of each kind are looked at.
const MOST: usize = 200;

pub fn desk() -> Desk {
    Desk { needs, kinds: &["ticket", "pull"], doing }
}

fn needs(v: &View, teams: &[String]) -> Result<Vec<Need>, Fault> {
    let me = v.actor().member.clone();
    let mut all = reviews(v, &me, teams)?;
    for p in v.by::<Pull>("author", &(&me, false), None, MOST)?.items {
        if p.needs_work && matches!(p.state, State::Open | State::Draft) {
            all.push(own(v, &me, p)?);
        }
    }
    for t in v.by::<Ticket>("assignee", &(&me, false), None, MOST)?.items {
        all.extend(ticket(v, &me, t)?);
    }
    Ok(all)
}

/// Open tickets among these.
fn open(v: &View, ids: impl IntoIterator<Item = String>) -> Result<Vec<Ticket>, Fault> {
    let mut all = Vec::new();
    for id in ids {
        all.extend(v.get::<Ticket>(&id)?.filter(|t| !t.category.is_closed()));
    }
    Ok(all)
}

/// Reviews that were asked of them, or of a team they are in, and that they have not given since.
fn reviews(v: &View, me: &str, teams: &[String]) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    let mut seen = BTreeSet::new();
    for (kind, id) in [("member", me)].into_iter().chain(teams.iter().map(|t| ("team", t.as_str()))) {
        for p in v.by::<Pull>("reviewer", &(kind, id), None, MOST)?.items {
            let asked = p.reviewers.iter().find(|a| a.who.parts() == (kind, id)).map_or(0, |a| a.at);
            if p.state != State::Open || p.is_author(me) || !seen.insert(p.id) {
                continue;
            }
            // By them, or by anyone in the team that was asked.
            let mut is_given = false;
            for r in v.list::<Review>(&(p.id,), None, usize::MAX)?.items.into_iter().filter(|r| r.at >= asked) {
                is_given |= r.by.member == me
                    || kind == "team" && v.get::<TeamMember>(&(id.to_owned(), r.by.member))?.is_some();
            }
            if is_given {
                continue;
            }
            let what = match kind {
                "member" => "You were asked to review this pull request.",
                _ => "Your team was asked to review this pull request.",
            };
            let work = open(v, p.closes.clone())?.len() as u64;
            all.push(Need {
                about: p.subject(),
                place: p.scope(),
                kind: NeedKind::Review,
                what: what.into(),
                holds_up: vec![p.author.member],
                work,
                urgent: false,
                due: None,
                since: asked,
                title: Some(p.title),
            });
        }
    }
    Ok(all)
}

fn own(v: &View, me: &str, p: Pull) -> Result<Need, Fault> {
    let what = match p.left_queue {
        Some(_) => "This pull request left the merge queue without merging.",
        None => "This pull request cannot merge until you do something.",
    };
    Ok(Need {
        about: p.subject(),
        place: p.scope(),
        kind: NeedKind::Change,
        what: what.into(),
        work: open(v, p.closes)?.len() as u64,
        holds_up: p.asked_by.into_iter().filter(|m| m != me).collect(),
        urgent: false,
        due: None,
        since: p.updated_at,
        title: Some(p.title),
    })
}

/// Nothing if they can do nothing about it now.
fn ticket(v: &View, me: &str, t: Ticket) -> Result<Option<Need>, Fault> {
    let is_mine = t.hold.as_ref().is_some_and(|h| h.holder == me && h.until.is_none_or(|u| u > v.now()));
    let what = match t.category {
        Category::InProgress if is_mine => "You are working on this ticket.",
        Category::NotStarted if t.is_ready(v.now()) => "This ticket is assigned to you, and nothing holds it up.",
        _ => return Ok(None),
    };
    let after = v.by::<Block>("blocker", &(&t.id,), None, MOST)?.items;
    let after = open(v, after.into_iter().map(|b| b.blocked))?;
    let waiting: BTreeSet<String> = after.iter().filter_map(|t| t.assignee.clone()).filter(|m| m != me).collect();
    let is_due = match &t.due {
        Some(day) => dates::parse(day)? <= dates::of(v.now()),
        None => false,
    };
    Ok(Some(Need {
        about: format!("ticket:{}", t.id),
        place: t.scope(),
        kind: NeedKind::Ticket,
        what: what.into(),
        holds_up: waiting.into_iter().collect(),
        work: after.len() as u64,
        urgent: t.priority == 0 || is_due,
        since: t.updated_at,
        due: t.due,
        title: Some(t.title),
    }))
}

fn doing(v: &View, agent: &str) -> Result<Vec<AgentWork>, Fault> {
    let mut all = Vec::new();
    for t in v.by::<Ticket>("holder", &(agent,), None, MOST)?.items {
        let runs = t.hold.as_ref().is_some_and(|h| h.until.is_none_or(|u| u > v.now()));
        let what = if runs { "It is working on this ticket." } else { "It stopped, and others can take this ticket." };
        let since = t.updated_at;
        all.push(AgentWork {
            about: format!("ticket:{}", t.id),
            title: Some(t.title),
            what: what.into(),
            stuck: !runs,
            since,
        });
    }
    for p in v.by::<Pull>("author", &(agent, false), None, MOST)?.items {
        let (what, stuck) = match p.state {
            State::Draft => ("Its pull request is a draft.", false),
            State::Queued => ("Its pull request is in the merge queue.", false),
            _ if p.needs_work => ("Its pull request needs changes before it can merge.", true),
            _ if !p.reviewers.is_empty() => ("Its pull request waits for a review.", false),
            _ => ("Its pull request is open.", false),
        };
        all.push(AgentWork { about: p.subject(), what: what.into(), stuck, since: p.updated_at, title: Some(p.title) });
    }
    all.sort_by_key(|w| (!w.stuck, w.since));
    Ok(all)
}
