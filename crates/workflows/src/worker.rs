//! Steps that act in Plumbline (WF-3). The action and the end of the step are one commit, so it happens
//! once however often it is tried, and not at all once its run was stopped (G11, WF-15).

use crate::engine::{ACT, Attempt, Doing, finish_step};
use crate::expr;
use kernel::{Engine, Fault, Request, View};
use serde_json::{Value, json};

/// Long enough for any single command, short enough to go on soon after a server dies.
const HOLD: u64 = 30_000;

pub fn act(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = engine.take_effect(realm, ACT, "server", HOLD, now)? else { return Ok(false) };
    let a: Attempt = serde_json::from_value(wish.payload.clone())?;
    match prepare(engine, realm, &a, now)? {
        None => {}
        Some(Err(why)) => fail(engine, realm, a, why, now)?,
        Some(Ok(request)) => {
            let (before, after) = (a.clone(), a.clone());
            let done = engine.run_within(
                realm,
                request,
                now,
                move |tx| match Doing::load(tx, &before.run)?.live(&before) {
                    Some(_) => Ok(()),
                    None => Err(Fault::conflict("The run was stopped or paused.")),
                },
                move |tx, output| finish_step(tx, &after, true, output.clone(), "").map(|_| ()),
            );
            match done {
                Ok(_) => {}
                Err(Fault::Refused(r)) => fail(engine, realm, a, r.message, now)?,
                // Not known whether it was committed. The wish is taken again, and finds out.
                Err(Fault::Store(e)) => return Err(Fault::Store(e)),
                Err(Fault::Broken(e)) => {
                    fail(engine, realm, a, "Something is wrong inside Plumbline.".into(), now)?;
                    engine.finish_effect(realm, &wish, Value::Null, now)?;
                    return Err(Fault::Broken(e));
                }
            }
        }
    }
    engine.finish_effect(realm, &wish, Value::Null, now)?;
    Ok(true)
}

fn fail(engine: &Engine, realm: &str, a: Attempt, why: String, now: u64) -> Result<(), Fault> {
    engine.system(realm, "workflows.step_failed", now, move |tx| {
        Ok(finish_step(tx, &a, false, json!({ "refused": why }), &why)?.into())
    })?;
    Ok(())
}

/// The request to make, a reason it cannot be made, or nothing if the attempt no longer counts.
fn prepare(engine: &Engine, realm: &str, a: &Attempt, now: u64) -> Result<Option<Result<Request, String>>, Fault> {
    let look = |v: &View| {
        v.as_system("what the run asked for is decided by its own identity later", |v| {
            let doing = Doing::load(v, &a.run)?;
            let Some(i) = doing.live(a) else { return Ok(None) };
            let Some(act) = doing.step(i)?.act.clone() else { return Ok(None) };
            Ok(Some(expr::fill(&act.input, &doing.about(Some(i))).map(|input| Request {
                actor: doing.actor(),
                op: act.op,
                input,
                key: None,
                expect: None,
                preview: false,
            })))
        })
    };
    Ok(engine.look(realm, kernel::Actor::nobody("system"), now, look)?.0)
}
