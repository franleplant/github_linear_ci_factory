//! What chat is told about the rest of the product. An area whose objects people talk about adds
//! its kind here.

use chat::{Card, CardAction, Objects, Tone};
use kernel::{Command, Fault, Level, Record, Scope, Tx, View};
use serde_json::json;
use tickets::flow::Flow;
use tickets::model::{Category, Ticket};
use tickets::ops::{Create, CreateIn, Fields};

pub struct Product;

/// Identifiers people type, such as `k3f9` in `#k3f9`.
fn is_short_id(s: &str) -> bool {
    (5..=12).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        // `#facade` and `#12345` are more often a color or a number than a ticket.
        && s.bytes().any(|b| b.is_ascii_digit())
        && s.bytes().any(|b| b.is_ascii_lowercase())
}

impl Objects for Product {
    const KINDS: &'static [&'static str] = &["ticket"];

    fn place(v: &View, object: &str) -> Result<Option<Scope>, Fault> {
        match object.split_once(':') {
            Some(("ticket", id)) => Ok(v.get::<Ticket>(&id.to_owned())?.map(|t| t.scope())),
            _ => Ok(None),
        }
    }

    fn card(v: &View, object: &str) -> Result<Option<Card>, Fault> {
        let Some(("ticket", id)) = object.split_once(':') else { return Ok(None) };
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
