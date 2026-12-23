//! Previews of anything a message can link to (CHAT-5). Chat's own objects are here and the rest
//! come from [`Objects`].

use crate::channels::name_for;
use crate::model::*;
use crate::objects::{Card, CardAction, Objects, Tone};
use crate::reading::author;
use crate::spot;
use kernel::*;
use serde_json::json;

pub fn card<O: Objects>(v: &View, object: &str) -> Result<Option<Card>, Fault> {
    let (kind, id) = object.split_once(':').unwrap_or_default();
    match kind {
        "message" => {
            let Some(m) = spot::message_by_id(v, id)? else { return Ok(None) };
            if m.deleted_by.is_some() || !spot::is_kept(v, &m)? {
                return Ok(None);
            }
            Ok(Some(Card {
                object: object.into(),
                kind: "Message".into(),
                title: crate::text::excerpt(&m.text, 140),
                state: author(v, &m.by)?.name,
                tone: Tone::Off,
                path: format!("/chat/m/{id}"),
                actions: vec![],
            }))
        }
        "channel" => {
            let Some(c) = v.get::<Channel>(&id.to_owned())? else { return Ok(None) };
            let state = if c.archived { "Archived" } else { "" };
            Ok(Some(Card {
                object: object.into(),
                kind: "Channel".into(),
                title: name_for(v, &c)?,
                state: state.into(),
                tone: Tone::Off,
                path: format!("/chat/c/{id}"),
                actions: vec![],
            }))
        }
        "decision" => {
            let Some(d) = v.get::<Decision>(&id.to_owned())?.map(|d| d.at(v.now())) else { return Ok(None) };
            let chosen = d.chosen.and_then(|c| d.options.get(c)).map(|o| o.label.clone());
            let (state, tone) = match d.state {
                Outcome::Open => ("Open".to_owned(), Tone::Waiting),
                Outcome::Answered => (chosen.unwrap_or_default(), Tone::Done),
                Outcome::Expired => {
                    (chosen.map_or("Not answered in time".into(), |c| format!("{c}, not answered in time")), Tone::Off)
                }
                Outcome::Withdrawn => ("Withdrawn".into(), Tone::Off),
            };
            let mut actions = Vec::new();
            if crate::decisions::may_answer(v, &d)? {
                for (n, o) in d.options.iter().enumerate() {
                    actions.push(CardAction {
                        op: "decisions.answer".into(),
                        label: o.label.clone(),
                        input: json!({ "decision": id, "option": n }),
                    });
                }
            }
            Ok(Some(Card {
                object: object.into(),
                kind: "Decision".into(),
                title: d.question,
                state,
                tone,
                path: format!("/chat/m/{}", d.message),
                actions,
            }))
        }
        _ => O::card(v, object),
    }
}
