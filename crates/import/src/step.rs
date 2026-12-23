//! Keeping an import in step with its service while people still work in both (ADM-7).
//!
//! One thing happens after another, again and again: what changed there since the last time is read
//! and written here like any import, and then what changed here is told there. Because of that
//! order, nothing is sent that would replace a change there that was seen, and something made there
//! by us is known before it is read again. A field that changed on both sides is a conflict, and
//! neither side is touched until a person decides.

use crate::Targets;
use crate::item::{Batch, Missed, What};
use crate::model::*;
use crate::read;
use crate::services::Trouble;
use crate::services::send::{self, Order, Telling};
use crate::write::{self, Into, fields};
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub const LOOK: &str = "imports.look";
pub const SWEEP: &str = "imports.sweep";
pub const SEND: &str = "imports.send";
const HOLD: u64 = 3 * 60_000;
const EVERY: u64 = 60_000;
/// After something changed here. A few changes in a row then go together.
const SOON: u64 = 5000;
/// Clocks differ. Seeing a change twice does no harm.
const OVERLAP: u64 = 2 * 60_000;
/// How often something is tried before it is shown that it does not work.
const TRIES: u64 = 3;
const FEW: usize = 100;

#[derive(Serialize, Deserialize)]
struct Turn {
    import: String,
    turn: u64,
}
/// Looks again at `at`, instead of when it would have otherwise.
fn arm(tx: &mut Tx, i: &mut Import, at: u64) -> Result<(), Fault> {
    let Some(s) = &mut i.step else { return Ok(()) };
    s.turn += 1;
    s.next_at = Some(at);
    let t = Turn { import: i.id.clone(), turn: s.turn };
    tx.put(i)?;
    tx.at(LOOK, &place(), serde_json::to_value(t)?, at).map(drop)
}

pub fn begin(tx: &mut Tx, i: &mut Import) -> Result<(), Fault> {
    let s = InStep {
        by: tx.actor().member.clone(),
        at: tx.now(),
        seen: i.read_at,
        looking: 0,
        looked_at: None,
        problem: None,
        turn: 0,
        next_at: None,
        failures: 0,
    };
    i.step = Some(s);
    tx.as_system("the import owns what it brought", |tx| {
        tx.service::<Targets>()?.0.begin(tx, &Into { import: i.clone() })
    })?;
    // What was changed here since the import is told there as well.
    tx.at(SWEEP, &place(), json!({ "import": i.id }), 0)?;
    arm(tx, i, tx.now())
}
pub fn end(tx: &mut Tx, i: &mut Import) -> Result<(), Fault> {
    tx.service::<Targets>()?.0.done(tx, &Into { import: i.clone() })?;
    i.step = None;
    for d in tx.list::<Due>(&(&i.id,), None, usize::MAX)?.items {
        tx.remove(&d)?;
    }
    Ok(())
}

pub fn sweep(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["import"].as_str().unwrap_or_default().to_owned();
    if tx.get::<Import>(&id)?.is_none_or(|i| i.step.is_none()) {
        return Ok(());
    }
    let page = tx.list::<Arrived>(&(&id,), payload["after"].as_str(), FEW)?;
    let target = &tx.service::<Targets>()?.0;
    for a in page.items {
        if target.now(tx, a.what, &a.subject)?.is_some_and(|n| n != a.ours) {
            due(tx, &id, &a.subject)?;
        }
    }
    match page.next {
        Some(after) => tx.at(SWEEP, &place(), json!({ "import": id, "after": after }), 0).map(drop),
        None => Ok(()),
    }
}
pub fn due(tx: &mut Tx, import: &str, subject: &str) -> Result<(), Fault> {
    let old = tx.get::<Due>(&(import.to_owned(), subject.to_owned()))?;
    let n = tx.seq();
    tx.put(&Due {
        import: import.into(),
        subject: subject.into(),
        first: old.map_or(n, |d| d.first),
        wait: 0,
        waited: 0,
        n,
    })
}

/// Something happened here. If an import that is kept in step has to do with it, it is remembered.
pub fn noticed(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let all = tx.by::<Import>("in_step", &(), None, usize::MAX)?.items;
    for mut i in all {
        let to = Into { import: i.clone() };
        let all = tx.service::<Targets>()?.0.concerns(tx, &to, e)?;
        if all.is_empty() {
            continue;
        }
        for subject in &all {
            write::agreed(tx, &to, subject)?;
            due(tx, &i.id, subject)?;
        }
        // While it reads, writes or sends, this one's turn comes by itself.
        let resting =
            i.state == State::Done && i.step.as_ref().and_then(|s| s.next_at).is_some_and(|at| at > tx.now() + SOON);
        // What does not work is not tried more often because of it.
        if resting && i.step.as_ref().is_some_and(|s| s.failures == 0) {
            let at = tx.now() + SOON;
            arm(tx, &mut i, at)?;
        }
    }
    Ok(())
}
/// Reads what is new there.
pub fn look(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let t: Turn = serde_json::from_value(payload.clone())?;
    let Some(mut i) = tx.get::<Import>(&t.import)? else { return Ok(()) };
    if i.step.as_ref().is_none_or(|s| s.turn != t.turn) {
        return Ok(());
    }
    if i.state != State::Done {
        // Someone repeats all of it. That ends with a look as well.
        return Ok(());
    }
    write::clear(tx, &i)?;
    i.round += 1;
    (i.counts, i.total, i.written, i.next) = (Default::default(), 0, 0, (0, 0, 0));
    if let Some(s) = &mut i.step {
        s.looking = tx.now();
        s.next_at = None;
        i.since = Some(s.seen.saturating_sub(OVERLAP));
    }
    (i.state, i.began) = (State::Reading, tx.now());
    tx.put(&i)?;
    read::ask(tx, &i, 0, None)
}
/// All that is new there is here.
pub fn looked(tx: &mut Tx, mut i: Import) -> Result<(), Fault> {
    if let Some(s) = &mut i.step {
        (s.seen, s.looked_at, s.problem, s.failures) = (s.looking, Some(tx.now()), None, 0);
    }
    i.state = State::Done;
    next(tx, i)
}
/// Reading did not work. What was read before stays, and it is tried again, later each time.
pub fn failed(tx: &mut Tx, mut i: Import, why: String) -> Result<(), Fault> {
    write::clear(tx, &i)?;
    i.state = State::Done;
    later(tx, i, why)
}
fn later(tx: &mut Tx, mut i: Import, why: String) -> Result<(), Fault> {
    let failures = i.step.as_ref().map_or(0, |s| s.failures);
    if let Some(s) = &mut i.step {
        (s.problem, s.failures) = (Some(why), s.failures + 1);
    }
    let at = tx.now() + (EVERY << failures.min(6));
    arm(tx, &mut i, at)
}

#[derive(Serialize, Deserialize)]
struct Sending {
    import: String,
    subject: String,
    n: u64,
    round: u32,
    /// Whether what it says there was read just before.
    checked: bool,
    /// It was tried before, and nobody knows whether that worked.
    again: bool,
}
/// Tells the next change there, or waits if there is none.
fn next(tx: &mut Tx, mut i: Import) -> Result<(), Fault> {
    let now = tx.now();
    let all = tx.by::<Due>("next", &(&i.id,), None, usize::MAX)?.items;
    let soonest = all.iter().map(|d| d.wait).min().unwrap_or(u64::MAX);
    let Some(d) = all.into_iter().find(|d| d.wait <= now) else {
        let at = soonest.min(now + EVERY);
        return arm(tx, &mut i, at);
    };
    tx.put(&i)?;
    let s = Sending { import: i.id.clone(), subject: d.subject, n: d.n, round: i.round, checked: false, again: false };
    tx.effect(SEND, &place(), serde_json::to_value(s)?, 0).map(drop)
}

enum Ordered {
    Nothing,
    Wait,
    Order(What, Map<String, Value>, Box<Order>),
}
/// What there is to tell about something, and what it says here now.
fn order(v: &View, i: &Import, subject: &str) -> Result<Ordered, Fault> {
    let to = Into { import: i.clone() };
    let target = &v.service::<Targets>()?.0;
    let token = format!("plumbline {}/{subject}", i.id);
    let old = to.there(v, subject)?;
    let what = match (&old, subject.split(':').next().unwrap_or_default()) {
        (Some(a), _) => a.what,
        (None, "ticket") => What::Ticket,
        (None, "message") => What::Comment,
        (None, "review") => What::Review,
        (None, "pull") => What::Pull,
        _ => return Ok(Ordered::Nothing),
    };
    // What was deleted here stays there.
    let Some(now) = target.now(v, what, subject)? else { return Ok(Ordered::Nothing) };
    let mut sent = fields(now)?;
    if let Some(a) = &old {
        let conflicts = v.list::<Conflict>(&(&i.id, &a.key), None, usize::MAX)?.items;
        sent.retain(|f, now| a.ours[f.as_str()] != *now && !conflicts.iter().any(|c| c.field == *f));
    }
    let change = match target.change(v, &to, what, subject, &mut sent, old.is_none())? {
        Telling::Tell(c) if !c.is_nothing() => c,
        Telling::Wait => return Ok(Ordered::Wait),
        _ => return Ok(Ordered::Nothing),
    };
    let within = i.within.first().cloned().unwrap_or_default();
    let order = Order { key: old.map(|a| a.key), within, token, again: false, change };
    Ok(Ordered::Order(what, sent, Box::new(order)))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    /// As it is there, before anything is told.
    Found {
        key: String,
        there: Batch,
    },
    Sent(Sent),
    Failed(String),
    Wait,
    /// Trying again can help.
    Later(String),
}
#[derive(Serialize, Deserialize)]
struct Sent {
    what: What,
    key: String,
    /// What it said here.
    ours: Map<String, Value>,
    /// How it is there now.
    there: Batch,
}
pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(e) = engine.take_effect(realm, SEND, "imports", HOLD, now)? else { return Ok(false) };
    let s: Sending = serde_json::from_value(e.payload.clone())?;
    let look = |v: &View| {
        v.as_system("what an administrator keeps in step is told to that service", |v| {
            let Some(i) = v.get::<Import>(&s.import)?.filter(|i| i.step.is_some() && i.round == s.round) else {
                return Ok(None);
            };
            Ok(Some((order(v, &i, &s.subject)?, i)))
        })
    };
    let result = match engine.look(realm, Actor::nobody("system"), now, look)?.0 {
        None | Some((Ordered::Nothing, _)) => Value::Null,
        Some((Ordered::Wait, _)) => serde_json::to_value(Outcome::Wait)?,
        Some((Ordered::Order(what, ours, mut order), i)) => {
            order.again = s.again || e.attempts > 1;
            let o = read::out(engine, realm, &i, now)?;
            let on = order.on().map(ToOwned::to_owned);
            let one = |key: &str| send::one(i.from, &o, what, key, on.as_deref());
            let done = match &order.key {
                Some(key) if !s.checked => one(key).map(|there| Outcome::Found { key: key.clone(), there }),
                _ => send::send(i.from, &o, &order)
                    .and_then(|key| Ok(Outcome::Sent(Sent { what, there: one(&key)?, key, ours }))),
            };
            match done {
                Ok(done) => serde_json::to_value(done)?,
                // Then it is taken up again when the hold runs out, and looks for what it made.
                Err(Trouble::Later(_)) if e.attempts < TRIES => return Ok(true),
                Err(Trouble::Later(why)) => serde_json::to_value(Outcome::Later(why))?,
                Err(Trouble::Never(why)) => serde_json::to_value(Outcome::Failed(why))?,
            }
        }
    };
    engine.finish_effect(realm, &e, result, now).map(|_| true)
}
pub fn on_sent(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let s: Sending = serde_json::from_value(payload.clone())?;
    let Some(mut i) = tx.get::<Import>(&s.import)?.filter(|i| i.step.is_some() && i.round == s.round) else {
        return Ok(());
    };
    let outcome: Option<Outcome> = serde_json::from_value(result.clone())?;
    if let Some(Outcome::Found { key, there }) = outcome {
        let Some(item) = there.items.iter().find(|x| x.key == key) else {
            let why = "It is no longer there, so what changed here was not told.";
            return left(tx, i, s, why.into());
        };
        // What changed there in the meantime comes first, and what changed on both sides waits.
        tx.as_system("an administrator keeps it in step", |tx| {
            for p in &there.people {
                write::matched(tx, p, None)?;
            }
            tx.from_outside(|tx| write::one(tx, &Into { import: i.clone() }, item))
        })?;
        let again = Sending { checked: true, ..s };
        return tx.effect(SEND, &place(), serde_json::to_value(again)?, 0).map(drop);
    }
    if let Some(Outcome::Later(why)) = outcome {
        // Nothing else goes on until this is clear. It may have been made there though nobody heard
        // of it, and would then come here as something new.
        let Some(step) = &mut i.step else { return Ok(()) };
        let at = tx.now() + (EVERY << step.failures.min(6));
        (step.problem, step.failures) = (Some(why), step.failures + 1);
        tx.put(&i)?;
        let next = Sending { again: true, ..s };
        return tx.effect(SEND, &place(), serde_json::to_value(next)?, at).map(drop);
    }
    if let Some(step) = &mut i.step {
        (step.problem, step.failures) = (None, 0);
    }
    if let Some(Outcome::Failed(why)) = outcome {
        return left(tx, i, s, why);
    }
    if let Some(Outcome::Wait) = outcome {
        if let Some(d) = tx.get::<Due>(&(s.import, s.subject))? {
            tx.put(&Due { wait: tx.now() + (SOON << d.waited.min(6)), waited: d.waited + 1, ..d })?;
        }
        return next(tx, i);
    }
    settled(tx, &s)?;
    if let Some(Outcome::Sent(sent)) = outcome {
        tx.as_system("what came of a change is remembered", |tx| {
            write::sent(tx, &i, &s.subject, sent.what, sent.key, sent.ours, sent.there)
        })?;
    }
    next(tx, i)
}
/// It was told, unless it changed again since.
fn settled(tx: &mut Tx, s: &Sending) -> Result<(), Fault> {
    let d = tx.get::<Due>(&(s.import.clone(), s.subject.clone()))?;
    d.filter(|d| d.n == s.n).map_or(Ok(()), |d| tx.remove(&d))
}
fn left(tx: &mut Tx, mut i: Import, s: Sending, why: String) -> Result<(), Fault> {
    settled(tx, &s)?;
    let key = Into { import: i.clone() }.there(tx, &s.subject)?.map_or(s.subject, |a| a.label);
    let part = Some("a change made here".into());
    let instead = Some("It stays different there until someone changes it again on either side.".into());
    write::miss_once(tx, &mut i, Missed { key, part, why, instead })?;
    next(tx, i)
}
