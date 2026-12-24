//! Files that belong to what is imported. They are brought here one after another once someone
//! begins, before anything is written, so that nothing arrives without its files.

use crate::item::Missed;
use crate::model::*;
use crate::read::out;
use crate::services::{Out, Trouble};
use crate::write;
use files::store::Files;
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Read;
use workflows::outside::Ask;

pub const FETCH: &str = "imports.fetch";
/// Longer than the largest file takes.
const HOLD: u64 = 30 * 60_000;
const TRIES: u32 = 5;
/// Before the second try. It doubles each time.
const PAUSE: u64 = 30_000;
/// What a release or a message may hold here.
pub const LARGEST: u64 = 2 << 30;

#[derive(Serialize, Deserialize)]
struct Wanted {
    import: String,
    round: u32,
    url: String,
    /// How often it did not work so far.
    #[serde(default)]
    tries: u32,
}
/// Asks for the next file, or says that all are here.
pub fn next(tx: &mut Tx, i: &Import) -> Result<bool, Fault> {
    let Some(f) = tx.by::<Carried>("wanted", &(&i.id,), None, 1)?.items.into_iter().next() else { return Ok(false) };
    let w = Wanted { import: i.id.clone(), round: i.round, url: f.url, tries: 0 };
    tx.effect(FETCH, &place(), serde_json::to_value(w)?, 0)?;
    Ok(true)
}

pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(e) = engine.take_effect(realm, FETCH, "imports", HOLD, now)? else { return Ok(false) };
    let w: Wanted = serde_json::from_value(e.payload.clone())?;
    let look = |v: &View| v.as_system("the worker shows it to nobody", |v| v.get::<Import>(&w.import));
    let i = engine.look(realm, Actor::nobody("system"), now, look)?.0;
    let result = match i.filter(|i| i.state == State::Writing && i.round == w.round) {
        None => Value::Null,
        Some(i) => {
            let look = |v: &View| {
                v.as_system("the worker shows it to nobody", |v| v.get::<Carried>(&(w.import.clone(), w.url.clone())))
            };
            let c = engine.look(realm, Actor::nobody("system"), now, look)?.0;
            let (from, size) = c.map_or((None, None), |c| (c.from, c.size));
            let from = from.unwrap_or_else(|| w.url.clone());
            match bring(&out(engine, realm, &i, now)?, &from, size, engine.service::<Files>()?)? {
                Ok(k) => json!({ "hash": k.hash, "size": k.size, "media": k.media }),
                Err(Trouble::Later(_)) if w.tries + 1 < TRIES => json!({ "later": true }),
                Err(Trouble::Later(why) | Trouble::Never(why)) => json!({ "failed": why }),
            }
        }
    };
    engine.finish_effect(realm, &e, result, now).map(|_| true)
}

/// The key only goes to the service itself, and not to where that keeps its files.
fn bring(o: &Out, url: &str, size: Option<u64>, files: &Files) -> Result<Result<files::store::Kept, Trouble>, Fault> {
    let mut url = url.to_owned();
    for _ in 0..4 {
        let mut headers = BTreeMap::from([
            ("Accept".to_owned(), "application/octet-stream".to_owned()),
            ("User-Agent".to_owned(), "Plumbline".to_owned()),
        ]);
        if let Some(k) = o.for_files(&url) {
            headers.insert("Authorization".into(), k);
        }
        let ask = Ask { method: "GET".into(), url: url.clone(), headers, body: None };
        let found = match o.network.fetch(&ask) {
            Ok(f) => f,
            Err(e) => return Ok(Err(Trouble::Later(e.why))),
        };
        match (found.status, found.location) {
            (200, _) => {
                let kept = match files.put(&mut found.body.take(LARGEST + 1)) {
                    Ok(k) => k,
                    // The line can go dead in the middle.
                    Err(Fault::Store(_)) => return Ok(Err(Trouble::Later("It did not arrive in full.".into()))),
                    Err(e) => return Err(e),
                };
                let large = "It is larger than 2 GB, which is the most that a file can have here.";
                // A service can answer with a page to sign in on, as if that were the file.
                let other = "Something else came in its place. The service may not give it any more.";
                return Ok(match size {
                    _ if kept.size > LARGEST => Err(Trouble::Never(large.into())),
                    Some(n) if n != kept.size => Err(Trouble::Never(other.into())),
                    _ => Ok(kept),
                });
            }
            (301 | 302 | 303 | 307 | 308, Some(to)) if to.starts_with("https://") => url = to,
            (429 | 500..=599, _) => return Ok(Err(Trouble::Later("The service could not give it.".into()))),
            (s, _) => {
                return Ok(Err(Trouble::Never(format!("The service did not give it, and answered with status {s}."))));
            }
        }
    }
    Ok(Err(Trouble::Never("It leads from one address to the next without end.".into())))
}

pub fn on_fetched(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let w: Wanted = serde_json::from_value(payload.clone())?;
    let Some(mut i) = tx.get::<Import>(&w.import)? else { return Ok(()) };
    if i.state != State::Writing || i.round != w.round || result.is_null() {
        return Ok(());
    }
    if result["later"] == true {
        let at = tx.now() + (PAUSE << w.tries);
        let w = Wanted { tries: w.tries + 1, ..w };
        return tx.effect(FETCH, &place(), serde_json::to_value(w)?, at).map(drop);
    }
    if let Some(mut f) = tx.get::<Carried>(&(w.import, w.url))? {
        (f.wanted, f.from) = (false, None);
        match result["failed"].as_str() {
            Some(why) => {
                let m = Missed { key: f.of.clone(), part: Some(f.name.clone()), why: why.into(), instead: None };
                miss(tx, &mut i, m)?;
                tx.put(&i)?;
            }
            None => {
                let text = |k: &str| result[k].as_str().unwrap_or_default().to_owned();
                f.kept = Some((text("hash"), result["size"].as_u64().unwrap_or(0), text("media")));
            }
        }
        tx.put(&f)?;
    }
    if next(tx, &i)? { Ok(()) } else { write::ask(tx, &i) }
}
