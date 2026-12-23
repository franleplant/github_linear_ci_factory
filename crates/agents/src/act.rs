//! Does what an agent asks for in Plumbline, with the agent's own access (FAC-3, FAC-14, FAC-26).
//! What it does and the note of what came of it are one commit, so it happens once however often
//! it is tried, and not at all once its run was stopped (G11).

use crate::work::{self, ACT, Wish};
use kernel::op::RefusalCode;
use kernel::{Actor, Engine, Fault, Request, Tx, View};
use rules::agents::may_use;
use serde_json::{Value, json};
use workflows::engine::Doing;

const HOLD: u64 = 30_000;
const WHY: &str = "what the agent asked for is decided by its own access later";

pub fn act(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = engine.take_effect(realm, ACT, "server", HOLD, now)? else { return Ok(false) };
    let w: Wish = serde_json::from_value(wish.payload.clone())?;
    let prepared = engine.look(realm, Actor::nobody("system"), now, |v| v.as_system(WHY, |v| prepare(v, &w)))?.0;
    if let Some((actor, op, input)) = prepared {
        let known = engine.registry().ops.get(op.as_str());
        let changes = known.is_some_and(|o| !o.is_query());
        let request = Request { actor, op: op.clone(), input, key: None, expect: None, preview: false };
        let (before, after, name) = (w.clone(), w.clone(), op);
        let done = engine.run_within(
            realm,
            request,
            now,
            move |tx| allowed(tx, &before, &name, changes),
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

/// The last moment to call it off: the run was stopped, or read something from outside.
fn allowed(tx: &mut Tx, w: &Wish, op: &str, changes: bool) -> Result<(), Fault> {
    let Some((s, _)) = work::undone(tx, w)? else {
        return Err(Fault::conflict("The run was stopped or paused."));
    };
    let doing = Doing::load(tx, &s.run)?;
    let untrusted = doing.run.untrusted || tx.is_untrusted_run(&s.run)?;
    let area = op.split_once('.').map_or(op, |(a, _)| a);
    let listed = doing.d.may.when_untrusted.iter().any(|o| o == op || o.strip_suffix(".*") == Some(area));
    // Whether it was granted is checked by the kernel, from the actor's limits.
    if may_use(true, changes, untrusted, listed) {
        return Ok(());
    }
    Err(Fault::refuse(
        RefusalCode::Forbidden,
        format!(
            "This run has read something from outside that nobody accepted, and its workflow does not list {op} for that case. Say in your report what you would have done."
        ),
    )
    .with(json!({ "when_untrusted": doing.d.may.when_untrusted })))
}
