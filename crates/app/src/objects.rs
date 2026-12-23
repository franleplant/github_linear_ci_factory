//! What chat is told about the rest of the product. An area whose objects people talk about adds
//! its kind here.

use access::model::MemberAdded;
use chat::{Card, CardAction, Objects, Tone};
use kernel::{Command, Fault, Level, Member, MemberKind, Record, Role, Scope, Tx, View};
use serde_json::json;
use tickets::cycles::Cycle;
use tickets::documents::{self, Doc};
use tickets::flow::Flow;
use tickets::model::{Category, Ticket};
use tickets::ops::{Create, CreateIn, Fields};
use tickets::projects::{Initiative, Project, ProjectState};
use tickets::proposals::{Proposal, ProposalState};
use tickets::templates::Template;

pub struct Product;

/// Identifiers people type, such as `k3f9` in `#k3f9`.
fn is_short_id(s: &str) -> bool {
    (5..=12).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        // `#facade` and `#12345` are more often a color or a number than a ticket.
        && s.bytes().any(|b| b.is_ascii_digit())
        && s.bytes().any(|b| b.is_ascii_lowercase())
}

/// The card of something with a page and a state, and nothing to do to it from elsewhere.
fn plain(object: &str, kind: &str, title: &str, state: &str, tone: Tone, path: &str) -> Card {
    let id = object.split_once(':').map_or(object, |(_, id)| id);
    Card {
        object: object.into(),
        kind: kind.into(),
        title: chat::text::excerpt(title, 140),
        state: state.into(),
        tone,
        path: format!("{path}/{id}"),
        actions: Vec::new(),
    }
}
fn plan_card(v: &View, object: &str, kind: &str, id: &str) -> Result<Option<Card>, Fault> {
    let id = id.to_owned();
    Ok(match kind {
        "proposal" => v.get::<Proposal>(&id)?.map(|p| {
            let (state, tone) = match p.state {
                ProposalState::Asked => ("Asked for", Tone::Waiting),
                ProposalState::Written => ("Ready to read", Tone::Active),
                ProposalState::Created => ("Created", Tone::Done),
                ProposalState::Dropped => ("Dropped", Tone::Off),
            };
            plain(object, "Proposal", &p.goal, state, tone, "/tickets/proposal")
        }),
        "template" => v
            .get::<Template>(&id)?
            .map(|t| plain(object, "Template", &t.name, "Ready to use", Tone::Off, "/tickets/template")),
        "project" => v.get::<Project>(&id)?.map(|p| {
            let (state, tone) = match p.state {
                ProjectState::Planned => ("Planned", Tone::Off),
                ProjectState::Active => ("Active", Tone::Active),
                ProjectState::Paused => ("Paused", Tone::Waiting),
                ProjectState::Done => ("Done", Tone::Done),
                ProjectState::Cancelled => ("Cancelled", Tone::Off),
            };
            plain(object, "Project", &p.name, state, tone, "/plans/p")
        }),
        "initiative" => v.get::<Initiative>(&id)?.map(|i| {
            let (state, tone) = if i.over { ("Done", Tone::Done) } else { ("Open", Tone::Active) };
            plain(object, "Initiative", &i.name, state, tone, "/plans/i")
        }),
        "cycle" => v.get::<Cycle>(&id)?.map(|c| {
            let (state, tone) = if c.ended.is_some() { ("Ended", Tone::Done) } else { ("Open", Tone::Active) };
            plain(object, "Cycle", &format!("Cycle {} of {}", c.number, c.team), state, tone, "/plans/c")
        }),
        "document" => v.get::<Doc>(&id)?.map(|d| {
            let state = if d.archived_at.is_some() { "Put away" } else { "Open to write in" };
            plain(object, "Document", &d.title, state, Tone::Off, "/docs/d")
        }),
        _ => None,
    })
}

impl Objects for Product {
    const KINDS: &'static [&'static str] =
        &["ticket", "proposal", "template", "project", "initiative", "cycle", "document"];

    fn place(v: &View, object: &str) -> Result<Option<Scope>, Fault> {
        match object.split_once(':') {
            Some(("ticket", id)) => Ok(v.get::<Ticket>(&id.to_owned())?.map(|t| t.scope())),
            Some(("proposal", id)) => Ok(v.get::<Proposal>(&id.to_owned())?.map(|p| p.scope())),
            Some(("template", id)) => Ok(v.get::<Template>(&id.to_owned())?.map(|t| t.scope())),
            Some(("project", id)) => Ok(v.get::<Project>(&id.to_owned())?.map(|p| p.scope())),
            Some(("initiative", id)) => Ok(v.get::<Initiative>(&id.to_owned())?.map(|i| i.scope())),
            Some(("cycle", id)) => Ok(v.get::<Cycle>(&id.to_owned())?.map(|c| c.scope())),
            Some(("document", id)) => Ok(v.get::<Doc>(&id.to_owned())?.map(|d| d.scope())),
            _ => Ok(None),
        }
    }

    fn card(v: &View, object: &str) -> Result<Option<Card>, Fault> {
        let id = match object.split_once(':') {
            Some(("ticket", id)) => id,
            Some((kind, id)) => return plan_card(v, object, kind, id),
            None => return Ok(None),
        };
        let Some(t) = v.get::<Ticket>(&id.to_owned())?.map(|t| t.at(v.now())) else { return Ok(None) };
        let tone = match t.category {
            Category::InProgress | Category::InReview => Tone::Active,
            Category::Done => Tone::Done,
            _ => Tone::Off,
        };
        // The team's own name for it.
        let state = Flow::of(v, &t.team)?.status(&t.status).map_or(t.status.clone(), |s| s.name.clone());
        let mut actions = Vec::new();
        if t.is_ready(v.now()) && v.level(&t.scope())? >= Level::Write {
            actions.push(CardAction {
                op: "tickets.claim".into(),
                label: "Claim".into(),
                input: json!({ "ticket": t.id }),
            });
        }
        Ok(Some(Card {
            object: t.subject(),
            kind: "Ticket".into(),
            title: t.title,
            state,
            tone,
            path: format!("/tickets/t/{}", t.id),
            actions,
        }))
    }

    fn welcome(tx: &mut Tx, account: &str, name: &str) -> Result<Member, Fault> {
        let before = tx.by::<Member>("account", &(account,), None, 1)?.items.into_iter().next();
        let m = match before {
            Some(m) if m.active && m.role != Role::Outsider => return Ok(m),
            Some(m) => Member { role: Role::Guest, active: true, name: name.into(), ..m },
            None => {
                let m = Member::new(tx.new_id(), name.into(), MemberKind::Person, Role::Guest);
                Member { account: Some(account.into()), ..m }
            }
        };
        tx.put(&m)?;
        tx.emit(&Scope::org(), &format!("member:{}", m.id), &MemberAdded { member: m.id.clone() })?;
        Ok(m)
    }

    fn part(tx: &mut Tx, guest: Member) -> Result<(), Fault> {
        access::members::remove(tx, guest).map(|_| ())
    }

    fn written(word: &str) -> Option<String> {
        if let Some(id) = word.strip_prefix('#').filter(|id| is_short_id(id)) {
            return Some(format!("ticket:{id}"));
        }
        // An address, with or without the host: /acme/at/ticket:k3f9, or the page of a ticket.
        let path = word.split(['?', '#']).next().unwrap_or_default();
        if let Some((_, name)) = path.split_once("/at/") {
            let known = name.split_once(':').is_some_and(|(kind, _)| Self::KINDS.contains(&kind));
            return (known && chat::text::is_object(name)).then(|| name.to_owned());
        }
        let (_, id) = path.split_once("/tickets/t/")?;
        is_short_id(id).then(|| format!("ticket:{id}"))
    }

    fn make_ticket(tx: &mut Tx, team: &str, title: &str, description: &str) -> Result<String, Fault> {
        let input = CreateIn {
            team: team.into(),
            title: title.into(),
            set: Fields { description: Some(description.into()), ..Fields::default() },
            backlog: false,
            blocked_by: vec![],
            parent: None,
            found_while: None,
            unrelated: false,
            temporary_hours: None,
        };
        Ok(Create::run(tx, input)?.subject())
    }

    fn make_document(tx: &mut Tx, team: &str, title: &str, text: &str) -> Result<String, Fault> {
        let input =
            documents::CreateIn { title: title.into(), team: Some(team.into()), project: None, text: text.into() };
        Ok(documents::Create::run(tx, input)?.subject())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_and_short_names_are_recognised() {
        for word in ["#k3f9x", "/acme/at/ticket:k3f9x", "https://plumb.example/tickets/t/k3f9x?tab=log"] {
            assert_eq!(Product::written(word), Some("ticket:k3f9x".into()), "{word}");
        }
        for word in ["#general", "#12345", "/acme/at/other:k3f9x", "/tickets/t/", "k3f9x"] {
            assert_eq!(Product::written(word), None, "{word}");
        }
    }
}
