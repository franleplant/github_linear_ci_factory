//! Asks models (FAC-2, FAC-3). The request is a wish in the outbox, so it is made again if the
//! server that made it dies, and its answer is taken once.

use crate::ops::Agent;
use crate::providers::{self, Provider};
use crate::talk::{Ask, Failure, Minds, PATIENCE, Trouble};
use crate::work::{self, Session, THINK, Wish};
use kernel::{Actor, Engine, Fault, View};
use serde_json::Value;

const HOLD: u64 = PATIENCE + 60_000;
const WHY: &str = "what an agent reads was read with its own access before";

pub fn think(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = engine.take_effect(realm, THINK, "server", HOLD, now)? else { return Ok(false) };
    let w: Wish = serde_json::from_value(wish.payload.clone())?;
    let look = |v: &View| {
        v.as_system(WHY, |v| {
            let Some(s) = work::awaiting(v, &w)? else { return Ok(None) };
            if !work::is_live(v, &s)? { Ok(Some(None)) } else { compose(v, &s, &w).map(|a| Some(Some(a))) }
        })
    };
    // Someone took this before and never said what came of it, so it may have to be paid for.
    let lost = wish.attempts > 1;
    match engine.look(realm, Actor::nobody("system"), now, look)?.0 {
        None => {}
        Some(None) if !lost => {
            let w = w.clone();
            engine.system(realm, "agents.unsent", now, move |tx| work::unsent(tx, &w).map(|()| Value::Null))?;
        }
        Some(asked) => {
            let result = match asked {
                _ if lost => Err(Failure {
                    trouble: Trouble::Busy,
                    why: "The server that asked it stopped.".into(),
                    may_cost: true,
                }),
                None => return Err(Fault::Broken("agents: nothing to ask".into())),
                Some(ask) => {
                    let minds = engine.look(realm, Actor::nobody("system"), now, |v| v.service::<Minds>().cloned())?.0;
                    minds.0.answer(&ask)
                }
            };
            let w = w.clone();
            engine.system(realm, "agents.answered", now, move |tx| {
                work::answered(tx, &w, result).map(|()| Value::Null)
            })?;
        }
    }
    engine.finish_effect(realm, &wish, Value::Null, now)?;
    Ok(true)
}

fn compose(v: &View, s: &Session, w: &Wish) -> Result<Ask, Fault> {
    let gone = || Fault::Broken("agents: what a request needs is gone".into());
    let (system, turns) = work::turns(v, s)?;
    let effort = v.get::<Agent>(&s.agent)?.ok_or_else(gone)?.definition.effort;
    // Disconnected a moment ago. Without a key the provider refuses, and the agent finds another.
    let to = match v.get::<Provider>(&s.provider)? {
        Some(p) => providers::connection(v, &p)?,
        None => {
            crate::talk::Connection { kind: crate::talk::Kind::Compatible, address: String::new(), key: String::new() }
        }
    };
    Ok(Ask {
        to,
        model: s.model.name.clone(),
        effort,
        system,
        sees: s.model.sees,
        tools: work::tools(&s.hands, s.helped, s.memory),
        turns,
        most: w.most,
    })
}
