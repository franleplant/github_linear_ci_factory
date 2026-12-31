//! Tells tickets about what they can wait on elsewhere (TKT-6), in the commit that changes it.

use agents::work::{Moved, Session};
use chat::model::{
    Decision, DecisionAnswered, DecisionAsked, DecisionExpired, DecisionWithdrawn, MessagePosted, Outcome,
};
use kernel::{Actor, Event, EventType, Fault, Tx};
use std::collections::{BTreeMap, BTreeSet};
use tickets::model::said::MustWait;
use tickets::model::{Outside, OutsideKind, Ticket};
use workflows::model::{
    PauseChanged, Run, RunEnded, RunMoved, RunStands, RunState, StepMoved, StepRun, StepState, StepWorks, Workflow,
};

/// A run began, moved on or ended.
pub fn on_run(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let finished = e.kind == RunEnded::KIND;
    if !finished && e.kind != RunMoved::KIND {
        return Ok(());
    }
    let Some(id) = e.data["run"].as_str() else { return Ok(()) };
    tx.as_system("what waits on a run goes on when it ends, whoever can see it", |tx| {
        let Some(run) = tx.get::<Run>(&id.to_owned())? else { return Ok(()) };
        let outcome = e.data["state"].as_str().filter(|_| finished).map(str::to_owned);
        let new = Outside {
            kind: OutsideKind::Run,
            id: run.id,
            scope: run.place,
            name: run.name,
            finished,
            outcome,
            about: vec![],
            origin: None,
            finished_at: None,
            began_at: None,
            replaced_by: None,
        };
        tickets::outside::changed(tx, new)
    })
}

/// A run waits for someone, or goes on. The tickets that its agent works on stay with it meanwhile.
pub fn on_waiting(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    // The program of an agent can wait on its machine while its run and step are still called running.
    let stands = [RunStands::KIND, StepWorks::KIND];
    if ![RunMoved::KIND, PauseChanged::KIND, RunEnded::KIND, StepMoved::KIND]
        .iter()
        .chain(&stands)
        .any(|k| *k == e.kind)
    {
        return Ok(());
    }
    let Some(id) = e.data["run"].as_str() else { return Ok(()) };
    tx.as_system("an agent keeps its ticket while it waits, whoever can see it", |tx| {
        let Some(run) = tx.get::<Run>(&id.to_owned())? else { return Ok(()) };
        // Those who work in it, and whether each of them waits. Someone with a program of its own has no session.
        let mut all: BTreeMap<String, bool> = BTreeMap::new();
        if let Some(agent) = tx.get::<Workflow>(&run.workflow)?.and_then(|w| w.of_agent) {
            all.insert(agent, matches!(run.state, RunState::Waiting | RunState::Paused) || run.stands.is_some());
        } else if run.has_agent {
            for s in tx.list::<Session>(&(&run.id,), None, usize::MAX)?.items {
                let step = tx.get::<StepRun>(&(s.run.clone(), s.at, s.item))?;
                let stands = step.as_ref().is_some_and(|s| s.stood.is_some());
                let step = step.map(|s| s.state);
                let waits = match run.state {
                    RunState::Paused => true,
                    state if state.is_final() => false,
                    _ => step == Some(StepState::Waiting) || stands,
                };
                // What works in another step meanwhile keeps the ticket by working.
                let works = step == Some(StepState::Running) && !stands && run.state != RunState::Paused;
                let before = all.entry(s.agent).or_insert(false);
                *before = (*before || waits) && !works;
            }
        }
        for (agent, waits) in all {
            tickets::life::run_waits(tx, &run.id, &agent, &run.about, waits)?;
        }
        Ok(())
    })
}

/// An agent went a step further. What it works on stays with it.
pub fn on_work(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != Moved::KIND {
        return Ok(());
    }
    let (id, at, item) = (e.data["run"].as_str().unwrap_or_default(), e.data["at"].as_u64(), e.data["item"].as_u64());
    let key = (id.to_owned(), at.unwrap_or_default(), item.unwrap_or_default());
    tx.as_system("an agent keeps its ticket while it works, whoever can see it", |tx| {
        let Some(s) = tx.get::<Session>(&key)? else { return Ok(()) };
        let Some(run) = tx.get::<Run>(&key.0)?.filter(|r| r.state == RunState::Running) else { return Ok(()) };
        tickets::life::run_works(tx, &run.id, &s.agent, &run.about)
    })
}
/// A run is over, and what its agents took by themselves and left is free again.
pub fn on_over(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != RunEnded::KIND {
        return Ok(());
    }
    let Some(run) = e.data["run"].as_str().map(str::to_owned) else { return Ok(()) };
    tx.as_system("nobody works on it any more, whoever can see it", |tx| {
        let all = tx.list::<Session>(&(&run,), None, usize::MAX)?.items;
        let all: BTreeSet<String> = all.into_iter().filter(|s| !s.rehearses).map(|s| s.agent).collect();
        all.iter().try_for_each(|agent| tickets::life::run_ended(tx, &run, agent))
    })
}

/// A ticket that an agent works on waits for something again. Going on would build on what may be wrong.
pub fn on_must_wait(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != MustWait::KIND {
        return Ok(());
    }
    let id = e.data["ticket"].as_str().unwrap_or_default().to_owned();
    tx.as_system("whoever works on it has to know, whoever can see it", |tx| {
        let Some(h) = tx.get::<Ticket>(&id)?.and_then(|t| t.hold) else { return Ok(()) };
        let Some(run) = &h.run else { return Ok(()) };
        // What it waits on may be something that the agent cannot see, so only its own ticket is named.
        let text = format!(
            "{} has to wait again: something that it waits on is not finished, or was opened again. Do not go on \
             building on that. Read tickets.context for this ticket, which says what it comes after and why that \
             is open. Then write in a note what you have so far and what of it may be wrong now, and stop. If this \
             ticket was given to you, you begin on it once more, by yourself, when nothing holds it up.",
            tickets::model::subject(&id)
        );
        agents::own::news(tx, run, &h.holder, &text)
    })
}

/// A decision was asked for, made, or closed without an answer. Only an option that was chosen, or
/// announced for when nobody answers, lets work go on. A withdrawn one, or one that ran out with
/// nothing to fall back on, was never made: what waits on it goes on waiting, and moves to the
/// decision that replaces it (LIFE-6, FAC-8).
pub fn on_decision(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if ![DecisionAsked::KIND, DecisionAnswered::KIND, DecisionExpired::KIND, DecisionWithdrawn::KIND]
        .contains(&e.kind.as_str())
    {
        return Ok(());
    }
    let Some(id) = e.data["decision"].as_str() else { return Ok(()) };
    let why = "what waits on a decision goes on when it is made, whoever can see it";
    let found = tx.as_system(why, |tx| {
        let Some(d) = tx.get::<Decision>(&id.to_owned())?.map(|d| d.at(tx.now())) else { return Ok(None) };
        let kept = tx.get::<Outside>(&(OutsideKind::Decision.name().into(), d.id.clone()))?.and_then(|o| o.origin);
        // The question came in the message that asks it.
        let asked = match kept {
            Some(o) => Some(o),
            None => chat::spot::message_by_id(tx, &d.message)?.map(|m| m.origin),
        };
        Ok(Some((d, asked)))
    })?;
    let Some((d, asked)) = found else { return Ok(()) };
    let chosen = d.chosen.filter(|_| matches!(d.state, Outcome::Answered | Outcome::Expired));
    let label = chosen.and_then(|c| d.options.get(c)).map(|o| o.label.clone());
    let outcome = label.map(|l| if d.comment.is_empty() { l } else { format!("{l}. {}", d.comment) });
    let words = [d.question.as_str(), outcome.as_deref().unwrap_or_default()];
    let origin = Some(tx.origin(&d.place, &words, asked.as_ref())?);
    let new = Outside {
        kind: OutsideKind::Decision,
        id: d.id.clone(),
        scope: d.place,
        name: d.question,
        finished: chosen.is_some(),
        outcome,
        about: d.about,
        origin,
        finished_at: None,
        began_at: None,
        replaced_by: None,
    };
    tx.as_system(why, |tx| {
        tickets::outside::changed(tx, new)?;
        match d.instead_of.filter(|_| e.kind == DecisionAsked::KIND) {
            Some(old) => tickets::outside::replaced(tx, OutsideKind::Decision, &old, &d.id),
            None => Ok(()),
        }
    })
}

/// Someone wrote about a ticket, which answers it if they are of its team (PLAN-12).
pub fn on_message(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != MessagePosted::KIND || e.data["automatic"] == true {
        return Ok(());
    }
    let ticket = e.data["conversation"].as_str().and_then(|c| c.strip_prefix("ticket:")).map(str::to_owned);
    let (Some(id), Some(by)) = (ticket, e.data["by"].as_str()) else { return Ok(()) };
    // A message that was sent at a set time counts for whoever wrote it.
    let by = Actor::member(by, "chat");
    match tx.as_system("the answer counts, whoever may see the ticket", |tx| tx.get::<Ticket>(&id))? {
        // Adding to one's own ticket answers nothing.
        Some(t) if t.created_by.member != by.member => tickets::targets::answered(tx, &t, &by),
        _ => Ok(()),
    }
}
