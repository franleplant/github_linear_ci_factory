//! Does what an agent asks for in Plumbline, with the agent's own access (FAC-3, FAC-14, FAC-26).
//! What it does and the note of what came of it are one commit, so it happens once however often
//! it is tried, and not at all once its run was stopped (G11).

use crate::flags;
use crate::work::{self, ACT, Wish};
use kernel::op::{Refusal, RefusalCode};
use kernel::{Actor, Engine, Fault, Request, Tx, View};
use serde_json::Value;

const HOLD: u64 = 30_000;
/// How the answer to a rehearsed change begins.
pub(crate) const REHEARSED: &str = "Rehearsed, so nothing was changed. This would come of it:";
const WHY: &str = "what the agent asked for is decided by its own access later";

pub fn act(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = engine.take_effect(realm, ACT, "server", HOLD, now)? else { return Ok(false) };
    let w: Wish = serde_json::from_value(wish.payload.clone())?;
    let prepared = engine.look(realm, Actor::nobody("system"), now, |v| v.as_system(WHY, |v| prepare(v, &w)))?.0;
    if let Some((actor, op, input, true)) = prepared.clone() {
        // Everything is checked and worked out as always, and then nothing of it is kept.
        let preview = Request { actor, op, input, key: None, expect: None, preview: true };
        match engine.run(realm, preview, now) {
            Ok(r) => tell(engine, realm, &w, format!("{REHEARSED} {}", shown(&r.output)), false, now)?,
            Err(Fault::Refused(r)) => tell(engine, realm, &w, refusal(r), true, now)?,
            Err(e) => return Err(e),
        }
    } else if let Some((actor, op, input, _)) = prepared {
        let name = op.clone();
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
                if matches!(r.code, RefusalCode::Forbidden | RefusalCode::NeedsPerson) {
                    let (w, op) = (w.clone(), name.clone());
                    engine.system(realm, "agents.flag", now, move |tx| {
                        if let Some((s, _)) = work::undone(tx, &w)? {
                            flags::refused(tx, &s, &op)?;
                        }
                        Ok(Value::Null)
                    })?;
                }
                Some(refusal(r))
            }
            // Not known whether it was committed. The wish is taken again, and finds out.
            Err(Fault::Store(e)) => return Err(Fault::Store(e)),
            Err(Fault::Broken(e)) => {
                tell(engine, realm, &w, "Something is wrong inside Plumbline. Try another way.".into(), true, now)?;
                engine.finish_effect(realm, &wish, Value::Null, now)?;
                return Err(Fault::Broken(e));
            }
        };
        if let Some(why) = refused {
            tell(engine, realm, &w, why, true, now)?;
        }
    }
    engine.finish_effect(realm, &wish, Value::Null, now)?;
    Ok(true)
}
fn refusal(r: Refusal) -> String {
    if r.detail.is_null() { r.message } else { format!("{} {}", r.message, r.detail) }
}
fn tell(engine: &Engine, realm: &str, w: &Wish, text: String, failed: bool, now: u64) -> Result<(), Fault> {
    let w = w.clone();
    engine.system(realm, "agents.told", now, move |tx| work::did(tx, &w, &text, failed).map(|()| Value::Null))?;
    Ok(())
}
fn shown(output: &Value) -> String {
    match output {
        Value::String(s) => s.clone(),
        Value::Null => "Done.".into(),
        v => v.to_string(),
    }
}

/// Who does what with which input, and whether it is only rehearsed.
type Prepared = (Actor, String, Value, bool);
fn prepare(v: &View, w: &Wish) -> Result<Option<Prepared>, Fault> {
    let Some((s, what)) = work::undone(v, w)? else { return Ok(None) };
    let Some(actor) = work::actor(v, &s)? else { return Ok(None) };
    let op = what.input["operation"].as_str().unwrap_or_default().to_owned();
    let input = match &what.input["input"] {
        // Some models write the input as text.
        Value::String(t) => serde_json::from_str(t).unwrap_or(Value::Null),
        v => v.clone(),
    };
    let changes = v.registry().ops.get(op.as_str()).is_some_and(|o| !o.is_query());
    Ok(Some((actor, op, input, s.rehearses && changes)))
}

/// The last moment to call it off, because the run was stopped. What the agent may do is checked by
/// the kernel, from the actor.
fn allowed(tx: &mut Tx, w: &Wish) -> Result<(), Fault> {
    match work::undone(tx, w)? {
        Some(_) => Ok(()),
        None => Err(Fault::conflict("The run was stopped or paused.")),
    }
}
