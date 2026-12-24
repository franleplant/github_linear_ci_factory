//! How work with an agent moves between someone's machine and here (FAC-38). See `moves::Ways`.

use ::moves::{Holding, Move, MovedBy, MovedPlan, MovedWords, MovedWork, Ways};
use agents::own::{self, Task};
use agents::talk::Block;
use agents::transcript::leaving;
use agents::work::{Part, agent};
use code::model::{HEADS, Ref};
use kernel::*;
use serde_json::json;
use tickets::life;
use tickets::model::Ticket;
use workflows::engine::{self, Start};
use workflows::model::{Cause, StartedBy};

pub fn ways() -> Ways {
    Ways { agent: known, branch, holding, pass, start, work, stop }
}

fn known(v: &View, name: &str) -> Result<Option<(String, String)>, Fault> {
    Ok(agent(v, name)?.filter(|(m, _)| m.active).map(|(m, _)| (m.id, m.name)))
}
fn branch(v: &View, repo: &str, branch: &str) -> Result<Option<(String, String)>, Fault> {
    let repo = code::ops::find(v, repo)?;
    let at = v.get::<Ref>(&(repo.id.clone(), format!("{HEADS}{branch}")))?;
    Ok(at.map(|r| (repo.id, r.target().to_string())))
}
fn holding(v: &View, ticket: &str) -> Result<Option<Holding>, Fault> {
    let t = v.get::<Ticket>(&ticket.to_owned())?.map(|t| t.at(v.now()));
    Ok(t.map(|t| Holding { ready: t.is_ready(v.now()), holder: t.hold.map(|h| h.holder) }))
}
fn pass(tx: &mut Tx, ticket: &str, to: &str) -> Result<(), Fault> {
    let t = life::mine(tx, ticket)?;
    if tx.level_for(&Actor::member(to, "system"), &t.scope())? < Level::Write {
        return Err(Fault::conflict(
            "Whoever is to go on with this cannot change tickets in this team, so they cannot hold its ticket.",
        ));
    }
    life::hand_on(tx, t, to.to_owned()).map(drop)
}

/// The person read all of it and let it in, so it is no less to be trusted than what they write themselves.
/// It still is only information, and is told as what it is.
fn start(tx: &mut Tx, m: &Move) -> Result<Result<String, String>, Fault> {
    let subject = m.work.ticket.as_ref().map_or_else(String::new, |t| format!("ticket:{t}"));
    let event = json!({ "kind": "assigned", "subject": subject, "place": m.place, "data": {}, "at": tx.now(), "actor": m.member });
    let author = Some(Author { member: m.member.clone(), client: None, run: None });
    let cause = Cause { by: StartedBy::Event, event, author, run: None, repeats: None, replays: None };
    let mut text =
        "Go on with work that was begun on someone's own machine. What was said there follows as information. \
                    Plumbline did not record it, so check what matters before you rely on it."
            .to_owned();
    if !m.work.next.trim().is_empty() {
        text += &format!("\n\nWhat to do next: {}", m.work.next.trim());
    }
    if let Some(t) = &m.work.ticket {
        text += &format!("\n\nIt is for ticket {t}, which you hold now.");
    }
    for c in &m.work.changes {
        text += &format!(
            "\n\nThe changes so far are on the branch {} of the repository {}, at {}.",
            c.branch, c.repo, c.commit
        );
    }
    let mut information = Vec::new();
    if !m.work.plan.is_empty() {
        let step = |p: &MovedPlan| format!("- [{}] {}\n", if p.done { "x" } else { " " }, p.text);
        information.push(format!("The plan, as it was there:\n{}", m.work.plan.iter().map(step).collect::<String>()));
    }
    information.extend(parts(&m.work.told()).into_iter().map(|p| format!("What was said there:\n{p}")));
    let start = Start { asked_by: Some(m.member.clone()), ..Start::new(cause) };
    let task = Task { agent: m.agent.clone(), place: m.place.clone(), text, information, start };
    Ok(own::start(tx, task)?.map(|r| r.id))
}
/// In pieces that each can be told at once.
fn parts(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.split_inclusive('\n') {
        for piece in line.chars().collect::<Vec<_>>().chunks(40_000) {
            let piece: String = piece.iter().collect();
            match out.last_mut() {
                Some(last) if last.len() + piece.len() <= 40_000 => last.push_str(&piece),
                _ => out.push(piece),
            }
        }
    }
    out
}

fn work(v: &View, run: &str) -> Result<Option<(String, MovedWork)>, Fault> {
    let Some(l) = leaving(v, run)? else { return Ok(None) };
    let mut conversation = Vec::new();
    for e in l.entries {
        let mut say = |by, text: String| conversation.push(MovedWords { by, text });
        match e.part {
            Part::Began { task, .. } => say(MovedBy::Person, task),
            Part::Told { text, .. } => say(MovedBy::Person, text),
            Part::Said { blocks, .. } => {
                for b in blocks {
                    match b {
                        Block::Text(t) => say(MovedBy::Agent, t),
                        Block::Use(u) => say(MovedBy::Agent, format!("{} {}", u.name, u.input)),
                        Block::Thought(_) => {}
                    }
                }
            }
            Part::Results(all) => all.into_iter().for_each(|d| say(MovedBy::Tool, d.text)),
            Part::Note(_) | Part::Ended(_) => {}
        }
    }
    let plan = l.plan.into_iter().map(|m| MovedPlan { text: m.text, done: m.done }).collect();
    let about = l.run.cause.event["subject"].as_str().and_then(|s| s.strip_prefix("ticket:"));
    // Only a ticket that the agent works on. It may be about one that others do.
    let ticket = match about {
        Some(t) => holding(v, t)?.filter(|h| h.holder.as_ref() == Some(&l.agent)).map(|_| t.to_owned()),
        None => None,
    };
    Ok(Some((l.agent, MovedWork { next: String::new(), conversation, plan, changes: vec![], ticket })))
}
fn stop(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    // Reading its work was allowed only to those who may stop it.
    let stopped = tx.as_system("whoever may steer it may take it with them", |tx| {
        engine::stop(tx, run, "Someone took this work with them.")
    })?;
    if stopped { Ok(()) } else { Err(Fault::conflict("This run has ended or is already stopping.")) }
}
