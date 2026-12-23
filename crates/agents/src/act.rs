//! Does what an agent asks for in Plumbline, with the agent's own access (FAC-3, FAC-14, FAC-26).
//! What it does and the note of what came of it are one commit, so it happens once however often
//! it is tried, and not at all once its run was stopped (G11).

use crate::work::{self, ACT, Wish};
use kernel::{Actor, Engine, Fault, Request, Tx, View};
use serde_json::Value;

const HOLD: u64 = 30_000;
const WHY: &str = "what the agent asked for is decided by its own access later";

pub fn act(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = engine.take_effect(realm, ACT, "server", HOLD, now)? else { return Ok(false) };
    let w: Wish = serde_json::from_value(wish.payload.clone())?;
    let prepared = engine.look(realm, Actor::nobody("system"), now, |v| v.as_system(WHY, |v| prepare(v, &w)))?.0;
    if let Some((actor, op, input)) = prepared {
        let request = Request { actor, op, input, key: None, expect: None, preview: false };
        let (before, after) = (w.clone(), w.clone());
        let done = engine.run_within(
            realm,
            request,
            now,
            move |tx| allowed(tx, &before),
            move |tx, output| work::did(tx, &after, &shown(output), false),
        );
        let refused = match done {
            Ok(_) => None,
            Err(Fault::Refused(r)) => {
                Some(if r.detail.is_null() { r.message } else { format!("{} {}", r.message, r.detail) })
            }
            // Not known whether it was committed. The wish is taken again, and finds out.
            Err(Fault::Store(e)) => return Err(Fault::Store(e)),
            Err(Fault::Broken(e)) => {
                tell(engine, realm, &w, "Something is wrong inside Plumbline. Try another way.".into(), now)?;
                engine.finish_effect(realm, &wish, Value::Null, now)?;
                return Err(Fault::Broken(e));
            }
        };
        if let Some(why) = refused {
            tell(engine, realm, &w, why, now)?;
        }
    }
    engine.finish_effect(realm, &wish, Value::Null, now)?;
    Ok(true)
}
fn tell(engine: &Engine, realm: &str, w: &Wish, why: String, now: u64) -> Result<(), Fault> {
    let w = w.clone();
    engine.system(realm, "agents.refused", now, move |tx| work::did(tx, &w, &why, true).map(|()| Value::Null))?;
    Ok(())
}
fn shown(output: &Value) -> String {
    match output {
        Value::String(s) => s.clone(),
        Value::Null => "Done.".into(),
        v => v.to_string(),
    }
}

fn prepare(v: &View, w: &Wish) -> Result<Option<(Actor, String, Value)>, Fault> {
    let Some((s, what)) = work::undone(v, w)? else { return Ok(None) };
    let Some(actor) = work::actor(v, &s)? else { return Ok(None) };
    let op = what.input["operation"].as_str().unwrap_or_default().to_owned();
    let input = match &what.input["input"] {
        // Some models write the input as text.
        Value::String(t) => serde_json::from_str(t).unwrap_or(Value::Null),
        v => v.clone(),
    };
    Ok(Some((actor, op, input)))
}

/// The last moment to call it off, because the run was stopped. What the agent may do is checked by
/// the kernel, from the actor.
fn allowed(tx: &mut Tx, w: &Wish) -> Result<(), Fault> {
    match work::undone(tx, w)? {
        Some(_) => Ok(()),
        None => Err(Fault::conflict("The run was stopped or paused.")),
    }
}
