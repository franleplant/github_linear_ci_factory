//! Matching what happens to workflows, inside the commit it happens in, so that nothing is missed
//! and nothing is matched twice (G10).

use crate::definition::Definition;
use crate::engine::{self, Doing, Start, start, version};
use crate::expr;
use crate::model::*;
use kernel::{Event, Fault, Level, Tx};
use serde_json::{Value, json};

/// An event as conditions read it.
pub fn seen(tx: &Tx, e: &Event) -> Value {
    json!({
        "kind": e.kind, "subject": e.subject, "place": e.scope, "data": e.data, "at": tx.now(),
        "actor": tx.actor().member, "untrusted": e.untrusted,
    })
}

/// Every event of the product comes through here once. Faults only when storage or Plumbline itself is
/// broken: whatever is wrong with a workflow becomes a recorded reason.
pub fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let listening = tx.by::<Workflow>("listens", &(&e.kind, &e.scope.0), None, usize::MAX)?.items;
    let waiting = tx.by::<StepRun>("awaits", &(&e.kind,), None, usize::MAX)?.items;
    if listening.is_empty() && waiting.is_empty() {
        return Ok(());
    }
    let event = seen(tx, e);
    // The run that made it happen: its own identity, or the run the event is about.
    let cause = tx.actor().run.clone().or_else(|| {
        let about_run = e.kind.starts_with("run.") || e.kind.starts_with("step.") || e.kind.starts_with("check.");
        e.data["run"].as_str().filter(|_| about_run).map(str::to_owned)
    });
    let parent = cause.map(|r| tx.get::<Run>(&r)).transpose()?.flatten();
    for w in listening {
        consider(tx, &w, e, &event, parent.as_ref())?;
    }
    for s in waiting {
        awaited(tx, &s, e, &event)?;
    }
    Ok(())
}

fn consider(tx: &mut Tx, w: &Workflow, e: &Event, event: &Value, parent: Option<&Run>) -> Result<(), Fault> {
    let d = version(tx, &w.id, w.version)?.definition;
    let mut outcome = match why_not(&d, w, e, event) {
        Some(why) => Err((Reason::Condition, why)),
        None => Ok(()),
    };
    if outcome.is_ok() && w.status == Status::Paused {
        outcome = Err((Reason::Paused, "The workflow was paused.".into()));
        tx.put(&Workflow { missed: w.missed + 1, ..w.clone() })?;
    }
    if outcome.is_ok() && !can_see(tx, w, &d, e)? {
        outcome = Err((Reason::Access, format!("Its owner, or the workflow itself, cannot read {}.", e.scope.0)));
    }
    let outcome = match outcome {
        Ok(()) => {
            let cause = Cause {
                by: StartedBy::Event,
                event: event.clone(),
                member: None,
                run: parent.map(|p| p.id.clone()),
                repeats: None,
                replays: None,
            };
            let s = Start { untrusted: e.untrusted, parent: parent.cloned(), ..Start::new(cause) };
            start(tx, w, w.version, s)?.map(|r| r.id)
        }
        Err(why) => Err(why),
    };
    let considered = Considered {
        id: tx.new_id(),
        workflow: w.id.clone(),
        place: w.place.clone(),
        seq: tx.seq(),
        at: tx.now(),
        event: event.clone(),
        outcome: match outcome {
            Ok(run) => Outcome::Started { run },
            Err((reason, why)) => Outcome::Not { reason, why },
        },
        replayed: None,
    };
    tx.put(&considered)
}

/// Whether the workflow, with its owner's present access, can read where the event happened.
fn can_see(tx: &Tx, w: &Workflow, d: &Definition, e: &Event) -> Result<bool, Fault> {
    let me = kernel::Actor { caps: vec![d.caps(&w.place)], ..kernel::Actor::member(&w.owner, "run") };
    Ok(tx.level_for(&me, &e.scope)? >= Level::Read)
}

/// `None` if a trigger and the workflow's own condition hold for the event.
pub fn why_not(d: &Definition, w: &Workflow, e: &Event, event: &Value) -> Option<String> {
    let about = json!({ "event": event });
    let holds = |when: &Option<String>| match when.as_ref().map(|t| expr::parse(t)) {
        None => None,
        Some(Ok(c)) => expr::why_not(&c, &about),
        Some(Err(why)) => Some(why),
    };
    let mut first = None;
    let listens =
        d.on.iter().filter(|t| t.event.as_ref() == Some(&e.kind) && *t.place.as_ref().unwrap_or(&w.place) == e.scope);
    for t in listens {
        match holds(&t.when) {
            None => return holds(&d.when),
            why => first = first.or(why),
        }
    }
    first.or_else(|| Some("It does not listen to this event here.".into()))
}

/// Goes on with a step that waited for this event.
fn awaited(tx: &mut Tx, s: &StepRun, e: &Event, event: &Value) -> Result<(), Fault> {
    let doing = Doing::load(tx, &s.run)?;
    let Some(i) = doing.find(s.at, s.item) else { return Ok(()) };
    if tx.level_for(&doing.actor(), &e.scope)? < Level::Read {
        return Ok(());
    }
    let mut about = doing.about(Some(i));
    about["cause"] = about["event"].take();
    about["event"] = event.clone();
    let when = doing.step(i)?.wait.as_ref().and_then(|w| w.when.clone());
    let holds = when.is_none_or(|t| expr::parse(&t).is_ok_and(|c| expr::holds(&c, &about)));
    if holds { engine::happened(tx, doing, i, event.clone(), e.untrusted) } else { Ok(()) }
}
