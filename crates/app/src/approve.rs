//! What needs an approval becomes a question to people, in the discussion of the request itself, and
//! their answer goes back (FAC-9). It then shows wherever decisions do: under what needs you, in
//! the inbox, and at what it is about.

use crate::objects::Product;
use approvals::Approval;
use chat::decisions::{self, AskIn};
use chat::model::{Decision, Outcome, PollChoice, Silence};
use chat::objects::Objects;
use kernel::*;

const APPROVE: usize = 0;

pub fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let text = |name: &str| e.data[name].as_str().unwrap_or_default().to_owned();
    match e.kind.as_str() {
        "approval.asked" => ask(tx, &text("approval")),
        "decision.answered" | "decision.expired" | "decision.withdrawn" => answered(tx, &text("decision")),
        "approval.answered" => {
            let id = text("approval");
            // It can have lapsed because of something else. Then nobody has to answer any more.
            if let Some(d) = tx.get::<Approval>(&id)?.and_then(|a| a.decision) {
                decisions::no_longer_needed(tx, &d)?;
            }
            agents::people::approval_ended(tx, &id)
        }
        _ => Ok(()),
    }
}

/// The people who manage the place and every place whose rule asks for it.
fn deciders(tx: &Tx, a: &Approval) -> Result<Vec<String>, Fault> {
    let mut places = vec![a.place.clone()];
    places.extend(a.rules.iter().filter_map(|r| r.split_once(':')).map(|(_, p)| Scope(p.into())));
    let sponsor = tx.get::<Member>(&a.by.member)?.and_then(|m| m.sponsor);
    let mut found = Vec::new();
    for m in tx.list::<Member>(&(), None, usize::MAX)?.items {
        if m.active && m.kind == MemberKind::Person {
            let who = Actor::member(&m.id, "web");
            if a.tells {
                // Whoever answers for the agent, if they can read it, and whoever manages the place.
                let level = tx.level_for(&who, &a.place)?;
                if level >= Level::Manage || (level >= Level::Read && sponsor == Some(Subject::Member(m.id.clone()))) {
                    found.push(m.id);
                }
                continue;
            }
            let mut all = true;
            for p in &places {
                all &= tx.level_for(&who, p)? >= Level::Manage;
            }
            if all {
                found.push(m.id);
            }
        }
    }
    Ok(found)
}

/// What the action is about, so that several requests can be told apart. Only what is in the place that
/// whoever reads the question can read.
fn name_of(v: &View, a: &Approval, about: Option<&String>) -> Result<Option<String>, Fault> {
    let Some(about) = about else { return Ok(None) };
    if Product::place(v, about)?.as_ref() != Some(&a.place) {
        return Ok(None);
    }
    Ok(Product::card(v, about)?.map(|c| chat::text::excerpt(&c.title, 80)))
}

fn ask(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let Some(a) = tx.get::<Approval>(&id.to_owned())? else { return Ok(()) };
    let ask = deciders(tx, &a)?;
    let title = tx.registry().ops.get(a.operation.as_str()).map_or(a.operation.as_str(), |o| o.title);
    let mut about = vec![a.subject()];
    for to in a.would.iter().filter_map(|w| w.to.clone()).filter(|t| chat::text::is_object(t)) {
        if about.len() < 20 && !about.contains(&to) {
            about.push(to);
        }
    }
    let action = match name_of(tx, &a, about.get(1))? {
        Some(name) => format!("{title}: “{name}”?"),
        None => format!("{title}?"),
    };
    let input = AskIn {
        conversation: a.subject(),
        question: if a.tells {
            format!(
                "Let others read exactly this, which may tell them what came from a place they cannot read: {action}"
            )
        } else {
            action
        },
        options: vec![
            PollChoice {
                label: "Approve".into(),
                consequence: if a.tells {
                    "It is done once, exactly as shown, and whoever can read the place it goes to can read it.".into()
                } else {
                    "It is done once, exactly as shown. If something it touches changes first, you are asked again."
                        .into()
                },
                approves: true,
                own_words: false,
                does: None,
            },
            PollChoice {
                label: "Refuse".into(),
                consequence: "Nothing changes, and whoever asked is told.".into(),
                approves: false,
                own_words: false,
                does: None,
            },
        ],
        ask,
        needs_person: true,
        deadline: Some(tx.now() + approvals::WAITS),
        on_silence: Silence::Stop,
        about,
        ..AskIn::default()
    };
    let who = Actor { run: a.by.run.clone(), client: a.by.client.clone(), ..Actor::member(&a.by.member, "run") };
    let d = decisions::ask::<Product>(tx, &who, input, None, &[])?;
    approvals::asked_with(tx, id, &d.id)
}

fn answered(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let Some(d) = tx.get::<Decision>(&id.to_owned())?.map(|d| d.at(tx.now())) else { return Ok(()) };
    let Some(approval) = d.conversation.strip_prefix("approval:") else { return Ok(()) };
    // Whoever can write there can ask other questions there. Only the one asked above counts.
    if tx.get::<Approval>(&approval.to_owned())?.and_then(|a| a.decision).as_deref() != Some(id) {
        return Ok(());
    }
    match (d.state, &d.closed_by, d.chosen) {
        (Outcome::Answered, Some(by), Some(chosen)) => {
            approvals::answered(tx, approval, chosen == APPROVE, &by.member, &d.comment)
        }
        (Outcome::Open, ..) => Ok(()),
        _ => approvals::lapse(tx, approval),
    }
}
