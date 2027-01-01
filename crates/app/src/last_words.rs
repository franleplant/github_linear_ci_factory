//! What an agent said at the end of its work on a ticket, and what it made for it, so that whoever sees the
//! ticket as done knows what stands behind that. See `tickets::word`.

use crate::fleet::said;
use ::evidence::model::Batch;
use agents::work::{How, Outcome, Session};
use chat::text::excerpt;
use kernel::*;
use std::collections::BTreeSet;
use tickets::documents::Doc;
use tickets::look_again::Went;
use tickets::model::{Note, Relation, Ticket, subject};
use tickets::word::Last;
use workflows::model::{Run, RunEnded, StepMoved, StepRun};

/// How many of each kind are looked through for what a run made.
const LOOK: usize = 200;
/// So much of each thing that it left is shown.
const WORDS: usize = 600;
/// So much of its last words is shown. The rest is on the page of what it did.
const SAID: usize = 2000;
fn whole(text: &str) -> String {
    if text.chars().count() <= SAID {
        return text.to_owned();
    }
    text.chars().take(SAID - 1).collect::<String>().trim_end().to_owned() + "…"
}

pub fn of(v: &View, t: &Ticket, by: &Author) -> Result<Last, Fault> {
    // Someone with a program of its own works in no run, and what it made cannot be told from the rest.
    let changed = crate::built_on::changed(v, t)?;
    let Some(run) = &by.run else { return Ok(Last { assumed: guesses(v, t, by)?, changed, ..Last::default() }) };
    let mut last = Last { made: made(v, t, run)?, changed, ..Last::default() };
    last.evidence = !v.by::<Batch>("run", &(run,), None, 1)?.items.is_empty();
    if !v.may_know_run(run)? {
        return Ok(last);
    }
    let Some(o) = report(v, run, Some(&by.member))? else { return Ok(last) };
    last.said = whole(o.summary.trim());
    let short = |all: &[String]| -> Vec<String> {
        all.iter().map(|n| excerpt(n.trim(), WORDS)).filter(|n| !n.is_empty()).collect()
    };
    (last.not_done, last.assumed) = (short(&o.not_done), short(&o.assumed));
    Ok(last)
}
/// What it says in its notes that nobody had told it, since the ticket was last opened.
fn guesses(v: &View, t: &Ticket, by: &Author) -> Result<Vec<String>, Fault> {
    let mut notes = v.list::<Note>(&(&t.id,), None, LOOK)?.items;
    notes.retain(|n| n.author.member == by.member && n.author.run.is_none() && n.seq > t.reopened);
    let mut all: Vec<String> = Vec::new();
    for a in notes.into_iter().rev().flat_map(|n| n.assumed) {
        let a = excerpt(a.trim(), WORDS);
        if !all.contains(&a) {
            all.push(a);
        }
    }
    Ok(all)
}
/// What is left all the same: the next step in its note, and the parts of its plan that it left open.
pub fn left(v: &View, t: &Ticket, by: &Author) -> Result<Vec<String>, Fault> {
    let mut all: Vec<String> = tickets::word::rest(v, t, &by.member)?.into_iter().collect();
    if let Some(run) = by.run.as_ref()
        && v.may_know_run(run)?
    {
        let its = v.as_system("only for those who may know the run", |v| v.list::<Session>(&(run,), None, LOOK))?;
        let plans = its.items.into_iter().filter(|s| s.agent == by.member).flat_map(|s| s.plan);
        all.extend(plans.filter(|m| !m.done).map(|m| m.text));
    }
    Ok(all.iter().map(|x| excerpt(x.trim(), WORDS)).collect())
}
/// How it went when an agent looked again whether a goal is reached, and what it found. See `tickets::look_again`.
pub fn found(v: &View, run: &str, agent: Option<&String>) -> Result<(Went, Option<String>), Fault> {
    let over = v.as_system("only whether it is over", |v| {
        Ok(v.get::<Run>(&run.to_owned())?.is_none_or(|r| r.state.is_final()))
    })?;
    if !over {
        return Ok((Went::Looking, None));
    }
    if !v.may_know_run(run)? {
        return Ok((Went::Hidden, None));
    }
    let said = report(v, &run.to_owned(), agent)?.map(|o| whole(o.summary.trim())).filter(|s| !s.is_empty());
    Ok(if said.is_some() { (Went::Found, said) } else { (Went::Nothing, None) })
}
/// How an agent says that its work in a run went, the last one that did. Ask first whether they may know the run.
pub fn report(v: &View, run: &String, by: Option<&String>) -> Result<Option<Outcome>, Fault> {
    let sessions = v.as_system("only for those who may know the run, as asked before", |v| {
        let mut all = v.list::<Session>(&(run,), None, LOOK)?.items;
        all.retain(|s| by.is_none_or(|b| s.agent == *b) && s.ended_at.is_some());
        all.iter().map(|s| said(v, s)).collect::<Result<Vec<_>, _>>()
    })?;
    let last = sessions.into_iter().flatten().next_back();
    if last.is_some() && v.is_untrusted_run(run)? {
        v.note_untrusted();
    }
    Ok(last)
}
/// Documents that it wrote and tickets that it created in this run, as far as whoever asks can see them.
fn made(v: &View, t: &Ticket, run: &str) -> Result<Vec<String>, Fault> {
    let its = |a: &Author| a.run.as_deref() == Some(run);
    let mut all = BTreeSet::new();
    let places = std::iter::once(t.scope()).chain(t.project.as_ref().map(|p| tickets::projects::place(p)));
    for place in places {
        let docs = v.by::<Doc>("place", &(&place.0, false), None, LOOK)?.items;
        all.extend(docs.iter().filter(|d| its(&d.created_by) || its(&d.changed_by)).map(Doc::subject));
    }
    let mut others: Vec<String> =
        v.list::<Relation>(&(&t.id,), None, LOOK)?.items.into_iter().map(|r| r.other).collect();
    others.extend(v.by::<Relation>("other", &(&t.id,), None, LOOK)?.items.into_iter().map(|r| r.ticket));
    others.extend(v.by::<Ticket>("parent", &(&t.id,), None, LOOK)?.items.into_iter().map(|c| c.id));
    for id in others {
        if v.get::<Ticket>(&id)?.is_some_and(|o| its(&o.created_by)) {
            all.insert(subject(&id));
        }
    }
    Ok(all.into_iter().collect())
}

/// An agent stopped. If it said that it did not do everything, the tickets that it finished say so too.
pub fn on_end(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if ![RunEnded::KIND, StepMoved::KIND].contains(&e.kind.as_str()) {
        return Ok(());
    }
    let Some(id) = e.data["run"].as_str() else { return Ok(()) };
    tx.as_system("what an agent says at the end counts, whoever can see its tickets", |tx| {
        if !tx.get::<Run>(&id.to_owned())?.is_some_and(|r| r.has_agent && !r.rehearsal) {
            return Ok(());
        }
        for s in tx.list::<Session>(&(id,), None, usize::MAX)?.items {
            let over = tx.get::<StepRun>(&(s.run.clone(), s.at, s.item))?.is_some_and(|x| x.state.is_over());
            if !over {
                continue;
            }
            // Parts of its plan that it left open say the same.
            let open = s.plan.iter().any(|m| !m.done);
            let rest = said(tx, &s)?.is_some_and(|o| o.outcome != How::Done || !o.not_done.is_empty());
            tickets::word::ended(tx, id, &s.agent, open || rest)?;
        }
        Ok(())
    })
}
