//! Finding out what is there. The worker reads a part, and one commit keeps what it found together
//! with where to go on.

use crate::Targets;
use crate::item::{Batch, Item, Missed, What};
use crate::model::*;
use crate::write::matched;
use files::store::Files;
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const READ: &str = "imports.read";
/// For one part, before another server tries.
const HOLD: u64 = 5 * 60_000;
/// Items kept together.
const CHUNK: usize = 200;

#[derive(Serialize, Deserialize)]
struct Asked {
    import: String,
    round: u32,
    /// Which part, from 0.
    part: u32,
    after: Option<String>,
}
pub fn ask(tx: &mut Tx, i: &Import, part: u32, after: Option<String>) -> Result<(), Fault> {
    let a = Asked { import: i.id.clone(), round: i.round, part, after };
    tx.effect(READ, &place(), serde_json::to_value(a)?, 0).map(drop)
}

#[derive(Serialize, Deserialize)]
struct Found {
    /// The phase, the hash of its items, and how many.
    chunks: Vec<(u8, String, u32)>,
    counts: BTreeMap<What, u64>,
    keys: Vec<String>,
    /// Each with their account here, if their address belongs to one.
    people: Vec<(crate::item::Person, Option<String>)>,
    missed: Vec<Missed>,
    next: Option<String>,
}

pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(e) = engine.take_effect(realm, READ, "imports", HOLD, now)? else { return Ok(false) };
    let a: Asked = serde_json::from_value(e.payload.clone())?;
    let look = |v: &View| v.as_system("the worker shows it to nobody", |v| v.get::<Import>(&a.import));
    let i = engine.look(realm, Actor::nobody("system"), now, look)?.0;
    let result = match i.filter(|i| i.state == State::Reading && i.round == a.round) {
        None => Value::Null,
        Some(i) => match batch(engine, &i, a.after.as_deref())? {
            Ok(b) => serde_json::to_value(keep(engine, b, now)?)?,
            Err(why) => json!({ "failed": why }),
        },
    };
    engine.finish_effect(realm, &e, result, now).map(|_| true)
}

/// The outer error is worth another try, the inner one is for whoever started the import.
fn batch(engine: &Engine, i: &Import, after: Option<&str>) -> Result<Result<Batch, String>, Fault> {
    match i.from {
        Service::Beads => {
            let hash = i.file.as_ref().ok_or_else(|| Fault::Broken("an import from a file without one".into()))?;
            let bytes = engine.service::<Files>()?.read(hash)?;
            Ok(crate::beads::read(&String::from_utf8_lossy(&bytes), after))
        }
    }
}

fn keep(engine: &Engine, b: Batch, now: u64) -> Result<Found, Fault> {
    let files = engine.service::<Files>()?;
    let mut counts = BTreeMap::new();
    let mut phases: BTreeMap<u8, Vec<Item>> = BTreeMap::new();
    let mut keys = Vec::new();
    for item in b.items {
        *counts.entry(item.what()).or_default() += 1;
        if item.what() == What::Ticket {
            keys.push(item.key.clone());
        }
        phases.entry(item.what().phase()).or_default().push(item);
    }
    let mut chunks = Vec::new();
    for (phase, items) in phases {
        for some in items.chunks(CHUNK) {
            let kept = files.put(&mut serde_json::to_vec(some)?.as_slice())?;
            chunks.push((phase, kept.hash, some.len() as u32));
        }
    }
    let target = &engine.service::<Targets>()?.0;
    let look = |v: &View| {
        v.as_system("only whether an address belongs to a member is kept", |v| {
            let account = |p: &crate::item::Person| match &p.email {
                Some(e) => target.account(v, e),
                None => Ok(None),
            };
            b.people.iter().map(|p| Ok((p.clone(), account(p)?))).collect::<Result<Vec<_>, Fault>>()
        })
    };
    let people = engine.look(op::ACCOUNTS, Actor::nobody("system"), now, look)?.0;
    Ok(Found { chunks, counts, keys, people, missed: b.missed, next: b.next })
}

pub fn on_read(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let a: Asked = serde_json::from_value(payload.clone())?;
    let Some(mut i) = tx.get::<Import>(&a.import)? else { return Ok(()) };
    if i.state != State::Reading || i.round != a.round || result.is_null() {
        return Ok(());
    }
    if let Some(why) = result["failed"].as_str() {
        i.problem = Some(why.into());
        return enter(tx, &mut i, State::Failed);
    }
    let f: Found = serde_json::from_value(result.clone())?;
    for (n, (phase, hash, items)) in f.chunks.into_iter().enumerate() {
        // A part has far fewer chunks than this.
        let n = a.part * 10_000 + n as u32;
        tx.put(&Chunk { import: i.id.clone(), phase, n, hash, items })?;
    }
    for (what, n) in f.counts {
        i.count(what).found += n;
        i.total += n;
    }
    for (p, account) in f.people {
        matched(tx, &p, account.as_deref())?;
        tx.put(&Seen { import: i.id.clone(), person: p.key })?;
    }
    for m in f.missed {
        miss(tx, &mut i, m)?;
    }
    for key in f.keys {
        let all = tx.by::<Arrived>("key", &(&key,), None, 20)?.items;
        if let Some(other) = all.into_iter().find(|x| x.import != i.id) {
            let count = i.elsewhere.as_ref().map_or(0, |e| e.count) + 1;
            i.elsewhere = Some(Elsewhere { import: other.import, count });
        }
    }
    if f.next.is_some() {
        tx.put(&i)?;
        return ask(tx, &i, a.part + 1, f.next);
    }
    if i.total == 0 && i.round == 1 {
        i.problem = Some("There is nothing in it that can be imported.".into());
        return enter(tx, &mut i, State::Failed);
    }
    enter(tx, &mut i, State::Ready)
}
