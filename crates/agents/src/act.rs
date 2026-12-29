//! Does what an agent asks for in Plumbline, with the agent's own access (FAC-3, FAC-14, FAC-26).
//! What it does and the note of what came of it are one commit, so it happens once however often
//! it is tried, and not at all once its run was stopped (G11).

use crate::talk::Use;
use crate::work::{self, ACT, Wish};
use crate::{flags, lacks, people};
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
    let prepared = match engine.look(realm, Actor::nobody("system"), now, |v| v.as_system(WHY, |v| prepare(v, &w)))?.0 {
        Ok(p) => p,
        Err(why) => {
            tell(engine, realm, &w, why, true, now)?;
            None
        }
    };
    let asks = prepared.as_ref().is_some_and(|p| p.asks);
    if let Some(Prepared { actor, op, input, rehearsed: true, .. }) = prepared.clone() {
        // Everything is checked and worked out as always, and then nothing of it is kept.
        let preview = Request { actor, op, input, key: None, expect: None, preview: true };
        match engine.run(realm, preview, now) {
            Ok(r) => tell(engine, realm, &w, format!("{REHEARSED} {}", shown(&r.output)), false, now)?,
            Err(Fault::Refused(r)) => tell(engine, realm, &w, refusal(r), true, now)?,
            Err(e) => return Err(e),
        }
    } else if let Some(Prepared { actor, op, input, told, .. }) = prepared {
        let name = op.clone();
        let request = Request { actor, op, input, key: None, expect: None, preview: false };
        let (before, after, asks) = (w.clone(), w.clone(), asks);
        let done = engine.run_within(
            realm,
            request,
            now,
            move |tx| {
                allowed(tx, &before)?;
                told.as_ref().map_or(Ok(()), |id| approvals::told(tx, id))
            },
            move |tx, output| {
                if asks { people::asked(tx, &after, output) } else { work::did(tx, &after, &shown(output), false) }
            },
        );
        let refused = match done {
            Ok(_) => None,
            Err(Fault::Refused(r)) if waits_for_approval(engine, realm, &w, &r, now)? => None,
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
/// Whether people were asked to approve what was refused. The agent then waits, and does it once they
/// did (FAC-9).
fn waits_for_approval(engine: &Engine, realm: &str, w: &Wish, r: &Refusal, now: u64) -> Result<bool, Fault> {
    let (w, r) = (w.clone(), r.clone());
    let waits =
        engine.system(realm, "agents.waits", now, move |tx| people::waits_for_approval(tx, &w, &r).map(Value::from))?;
    Ok(waits.output == true)
}
fn refusal(r: Refusal) -> String {
    if r.detail["leaks"] == true && r.detail["from"].is_string() {
        return format!("{} To ask a person to approve exactly this, do the same with \"ask\": true.", r.message);
    }
    // What it may not see is refused as if it were not there.
    let lacks = r.code == RefusalCode::NotFound && r.message.contains("access to it")
        || r.code == RefusalCode::Forbidden && !r.detail["needs"].is_null();
    if lacks {
        return format!("{} {}", r.message, lacks::HINT);
    }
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

/// Who does what with which input.
#[derive(Clone)]
struct Prepared {
    actor: Actor,
    op: String,
    input: Value,
    /// Nothing of it is kept.
    rehearsed: bool,
    /// People are asked, and the agent hears the answer.
    asks: bool,
    /// The approval that is used up by it.
    told: Option<String>,
}
/// The operation that an agent asked for, and what it gave it.
pub(crate) fn wanted(what: &Use) -> (String, Value) {
    let input = match &what.input["input"] {
        // Some models write the input as text.
        Value::String(t) => serde_json::from_str(t).unwrap_or(Value::Null),
        v => v.clone(),
    };
    (what.input["operation"].as_str().unwrap_or_default().to_owned(), input)
}
/// What is to be done, or in words why it cannot be.
fn prepare(v: &View, w: &Wish) -> Result<Result<Option<Prepared>, String>, Fault> {
    let Some((s, what)) = work::undone(v, w)? else { return Ok(Ok(None)) };
    let Some(mut actor) = work::actor(v, &s)? else { return Ok(Ok(None)) };
    if what.name == people::TOOL {
        people::may_ask(v, &s, &what, &mut actor)?;
        let input = people::question(v, &s, &what)?;
        return Ok(input.map(|input| {
            Some(Prepared { actor, op: people::ASK.into(), input, rehearsed: false, asks: true, told: None })
        }));
    }
    let (op, input) = wanted(&what);
    // A person approved that exactly this is told where others can read it (FAC-27).
    let told = approvals::may_tell(v, &actor, &op, &input)?;
    actor.approved_by = told.as_ref().map(|(_, by)| by.clone());
    let changes = v.registry().ops.get(op.as_str()).is_some_and(|o| !o.is_query());
    Ok(Ok(Some(Prepared { actor, op, input, rehearsed: s.rehearses && changes, asks: false, told: told.map(|t| t.0) })))
}

/// The last moment to call it off, because the run was stopped. What the agent may do is checked by
/// the kernel, from the actor.
fn allowed(tx: &mut Tx, w: &Wish) -> Result<(), Fault> {
    match work::undone(tx, w)? {
        Some(_) => Ok(()),
        None => Err(Fault::conflict("The run was stopped or paused, so nothing was done.")),
    }
}
