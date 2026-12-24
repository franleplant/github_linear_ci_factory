//! Finding out what is there. The worker reads a part, and one commit keeps what it found together
//! with where to go on.

use crate::Targets;
use crate::item::{Attached, Batch, Item, Missed, What};
use crate::model::*;
use crate::services::{Only, Out, Trouble, beads, github, gitlab, jira, linear, slack};
use crate::write::{matched, miss_once};
use files::store::{Files, Reading};
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Seek, SeekFrom};
use workflows::outside::Outside;
use workflows::vault::Vault;

pub const READ: &str = "imports.read";
/// For one part, before another server tries.
const HOLD: u64 = 3 * 60_000;
/// How often a service that does not answer is asked again, which goes on for an hour.
const TRIES: u32 = 16;
/// Before the second time. It doubles, up to five minutes.
const PAUSE: u64 = 10_000;
/// The same when the two are kept in step, where each is a try after `HOLD`.
const HELD: u64 = 20;
/// Empty parts that are read at once.
const TOGETHER: u32 = 10;
/// Items kept together.
const CHUNK: usize = 200;
/// In place of where to go on: everything is read, and has to be put in order.
const ORDER: &str = "in order";
/// Links are in none.
const ORDERED: [u8; 4] = [What::Cycle.phase(), What::Ticket.phase(), What::Pull.phase(), What::Comment.phase()];

#[derive(Serialize, Deserialize)]
struct Asked {
    import: String,
    round: u32,
    /// Which part, from 0.
    part: u32,
    after: Option<String>,
    /// How often the service did not answer about this part.
    #[serde(default)]
    tries: u32,
}
pub fn ask(tx: &mut Tx, i: &Import, part: u32, after: Option<String>) -> Result<(), Fault> {
    let a = Asked { import: i.id.clone(), round: i.round, part, after, tries: 0 };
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
    /// Files that are to come here, with what they belong to.
    files: Vec<(Attached, String)>,
    next: Option<String>,
}

pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(e) = engine.take_effect(realm, READ, "imports", HOLD, now)? else { return Ok(false) };
    let a: Asked = serde_json::from_value(e.payload.clone())?;
    let look = |v: &View| v.as_system("the worker shows it to nobody", |v| v.get::<Import>(&a.import));
    let i = engine.look(realm, Actor::nobody("system"), now, look)?.0;
    let result = match i.filter(|i| i.state == State::Reading && i.round == a.round) {
        None => Value::Null,
        Some(i) if a.after.as_deref() == Some(ORDER) => serde_json::to_value(order(engine, realm, &i, now)?)?,
        Some(i) => match batches(engine, realm, &i, a.after.clone(), now)? {
            Ok(b) => serde_json::to_value(keep(engine, b, now)?)?,
            // The hold on this part runs out, and then it is tried again.
            Err(Trouble::Later(_)) if i.since.is_some() && e.attempts < HELD => return Ok(true),
            Err(Trouble::Later(why)) if i.since.is_some() => json!({ "failed": why }),
            Err(Trouble::Later(why)) if a.tries + 1 < TRIES => json!({ "later": why }),
            Err(Trouble::Later(why)) => {
                json!({ "failed": format!("{why} Plumbline tried for an hour. Repeat the import later.") })
            }
            Err(Trouble::Never(why)) => json!({ "failed": why }),
        },
    };
    engine.finish_effect(realm, &e, result, now).map(|_| true)
}

/// The way to the service of an import.
pub fn out<'a>(engine: &'a Engine, realm: &str, i: &Import, now: u64) -> Result<Out<'a>, Fault> {
    let look = |v: &View| v.as_system("the key is only sent to the service", |v| key(v, i));
    Ok(Out {
        network: &*engine.service::<Outside>()?.0,
        address: i.address.clone().unwrap_or_default(),
        key: engine.look(realm, Actor::nobody("system"), now, look)?.0.unwrap_or_default(),
        user: i.user.clone().unwrap_or_default(),
    })
}
/// What opens the service, for whoever sends it there.
pub fn key(v: &View, i: &Import) -> Result<Option<String>, Fault> {
    let k = v.get::<Key>(&i.id)?;
    k.map(|k| v.service::<Vault>()?.open(&bound(i), &k.sealed)).transpose()
}

/// The next part. When only what is new is read, there is nothing in most, so those are read together.
fn batches(
    engine: &Engine,
    realm: &str,
    i: &Import,
    mut after: Option<String>,
    now: u64,
) -> Result<Result<Batch, Trouble>, Fault> {
    let mut left = if i.since.is_some() { TOGETHER } else { 1 };
    loop {
        let b = batch(engine, realm, i, after.as_deref(), now)?;
        left -= 1;
        match b {
            Ok(b)
                if left > 0 && b.next.is_some() && b.items.is_empty() && b.missed.is_empty() && b.people.is_empty() =>
            {
                after = b.next;
            }
            // What was read until here need not be read again.
            Err(Trouble::Later(_)) if left + 1 < TOGETHER && i.since.is_some() => {
                return Ok(Ok(Batch { next: after, ..Batch::default() }));
            }
            b => return Ok(b),
        }
    }
}
/// The outer error is worth another try, the inner one is for whoever started the import.
fn batch(
    engine: &Engine,
    realm: &str,
    i: &Import,
    after: Option<&str>,
    now: u64,
) -> Result<Result<Batch, Trouble>, Fault> {
    let out = || out(engine, realm, i, now);
    let only = Only { since: i.since.map(|at| (at, now.saturating_sub(at))), key: None };
    match i.from {
        Service::GitHub | Service::GitLab => {
            let look = |v: &View| {
                v.as_system("only who is known already", |v| {
                    let all = v.list::<Seen>(&(&i.id,), None, usize::MAX)?.items;
                    Ok(all.into_iter().map(|s| s.person).collect::<BTreeSet<_>>())
                })
            };
            let known = engine.look(realm, Actor::nobody("system"), now, look)?.0;
            Ok(match i.from {
                Service::GitLab => gitlab::read(&out()?, &i.within, &known, after),
                _ => github::read(&out()?, &i.within, &known, only, after),
            })
        }
        Service::Linear => Ok(linear::read(&out()?, &i.within, only, after)),
        Service::Jira => Ok(jira::read(&out()?, &i.within, only, after)),
        Service::Slack | Service::Beads => {
            let hash = i.file.as_ref().ok_or_else(|| Fault::Broken("an import from a file without one".into()))?;
            let files = engine.service::<Files>()?;
            if i.from == Service::Slack {
                let file = Whole(Reading { from: files.open(hash)?, at: 0 });
                return Ok(slack::read(std::io::BufReader::new(file), after).map_err(Trouble::Never));
            }
            let bytes = files.read(hash)?;
            Ok(beads::read(&String::from_utf8_lossy(&bytes), after).map_err(Trouble::Never))
        }
    }
}

/// A file of any size, of which only the parts that are needed are read.
struct Whole(Reading);
impl Read for Whole {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.0.read(into)
    }
}
impl Seek for Whole {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.0.from.size().checked_add_signed(n),
            SeekFrom::Current(n) => self.0.at.checked_add_signed(n),
        };
        self.0.at = at.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.0.at)
    }
}

fn keep(engine: &Engine, b: Batch, now: u64) -> Result<Found, Fault> {
    let files = engine.service::<Files>()?;
    let mut counts = BTreeMap::new();
    let mut phases: BTreeMap<u8, Vec<Item>> = BTreeMap::new();
    let mut keys = Vec::new();
    let mut carried = Vec::new();
    for item in b.items {
        *counts.entry(item.what()).or_default() += 1;
        carried.extend(item.files().iter().map(|f| (f.clone(), item.label())));
        if item.what() == What::Ticket {
            keys.push(item.key.clone());
        }
        phases.entry(item.what().phase()).or_default().push(item);
    }
    let mut chunks = Vec::new();
    for (phase, items) in phases {
        chunks.extend(put(files, phase, &items)?);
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
    Ok(Found { chunks, counts, keys, people, missed: b.missed, files: carried, next: b.next })
}

fn put(files: &Files, phase: u8, items: &[Item]) -> Result<Vec<(u8, String, u32)>, Fault> {
    let one = |some: &[Item]| {
        let kept = files.put(&mut serde_json::to_vec(some)?.as_slice())?;
        Ok((phase, kept.hash, some.len() as u32))
    };
    items.chunks(CHUNK).map(one).collect()
}
/// Services give what is there in an order of their own. Conversations have to begin at the start,
/// and an answer comes after what it answers.
fn order(engine: &Engine, realm: &str, i: &Import, now: u64) -> Result<Found, Fault> {
    let files = engine.service::<Files>()?;
    let mut chunks = Vec::new();
    for phase in ORDERED {
        let look = |v: &View| {
            v.as_system("the worker shows it to nobody", |v| {
                Ok(v.list::<Chunk>(&(&i.id, u64::from(phase)), None, usize::MAX)?.items)
            })
        };
        let mut all: Vec<Item> = Vec::new();
        for c in engine.look(realm, Actor::nobody("system"), now, look)?.0 {
            all.extend(serde_json::from_slice::<Vec<Item>>(&files.read(&c.hash)?)?);
        }
        all.sort_by(|a, b| (a.at, &a.key).cmp(&(b.at, &b.key)));
        chunks.extend(put(files, phase, &all)?);
    }
    Ok(Found {
        chunks,
        counts: BTreeMap::new(),
        keys: vec![],
        people: vec![],
        missed: vec![],
        files: vec![],
        next: None,
    })
}

/// The address of a file without what a service adds to it, such as a key.
pub fn place_of(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

pub fn on_read(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let a: Asked = serde_json::from_value(payload.clone())?;
    let Some(mut i) = tx.get::<Import>(&a.import)? else { return Ok(()) };
    if i.state != State::Reading || i.round != a.round || result.is_null() {
        return Ok(());
    }
    // Someone may be watching, and only they know whether waiting helps.
    if let Some(why) = result["later"].as_str() {
        i.problem = Some(format!("{why} Plumbline goes on trying for an hour. If that cannot help, stop it."));
        tx.put(&i)?;
        let at = tx.now() + (PAUSE << a.tries).min(HOLD * 5 / 3);
        let a = Asked { tries: a.tries + 1, ..a };
        return tx.effect(READ, &place(), serde_json::to_value(a)?, at).map(drop);
    }
    if let Some(why) = result["failed"].as_str() {
        if i.since.is_some() {
            return crate::step::failed(tx, i, why.into());
        }
        i.problem = Some(why.into());
        return enter(tx, &mut i, State::Failed);
    }
    i.problem = None;
    let f: Found = serde_json::from_value(result.clone())?;
    let ordered = a.after.as_deref() == Some(ORDER);
    if ordered {
        for phase in ORDERED {
            for c in tx.list::<Chunk>(&(&i.id, u64::from(phase)), None, usize::MAX)?.items {
                tx.remove(&c)?;
            }
        }
    }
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
        // What was looked at again is in the report already.
        if i.since.is_some() { miss_once(tx, &mut i, m)? } else { miss(tx, &mut i, m)? }
    }
    for (file, of) in f.files {
        // What comes after the address itself can change, and can be a key.
        let url = place_of(&file.url).to_owned();
        let from = Some(file.url);
        let c =
            Carried { import: i.id.clone(), url, from, name: file.name, size: file.size, of, wanted: true, kept: None };
        if tx.get::<Carried>(&c.key())?.is_none_or(|c| c.kept.is_none()) {
            tx.put(&c)?;
        }
    }
    for key in f.keys {
        let all = tx.by::<Arrived>("key", &(&key,), None, 20)?.items;
        if let Some(other) = all.into_iter().find(|x| x.import != i.id) {
            let count = i.elsewhere.as_ref().map_or(0, |e| e.count) + 1;
            i.elsewhere = Some(Elsewhere { import: other.import, count });
        }
    }
    if i.since.is_some() && i.total == 0 && f.next.is_none() {
        return crate::step::looked(tx, i);
    }
    if !ordered {
        tx.put(&i)?;
        return ask(tx, &i, a.part + 1, f.next.or(Some(ORDER.into())));
    }
    if i.since.is_some() {
        // An administrator said once that whatever changes there is to come here.
        i.state = State::Writing;
        tx.put(&i)?;
        return crate::write::ask(tx, &i);
    }
    if i.total == 0 && i.round == 1 {
        i.problem = Some("There is nothing in it that can be imported.".into());
        return enter(tx, &mut i, State::Failed);
    }
    enter(tx, &mut i, State::Ready)
}
