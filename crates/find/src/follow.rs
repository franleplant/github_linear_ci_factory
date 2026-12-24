//! Keeping the index up to date with the log.

use crate::index::{Entry, Unavailable};
use crate::words::words;
use crate::{Indexed, Sources, Thing};
use kernel::engine::Engine;
use kernel::op::ACCOUNTS;
use kernel::store::StoreError;
use kernel::*;
use std::collections::BTreeSet;

/// How many commands are read at once.
const AT_ONCE: usize = 100;
/// The most of a text that is read, in bytes.
const LONGEST: usize = 1 << 20;

pub(crate) fn fault(Unavailable(why): Unavailable) -> Fault {
    Fault::Store(StoreError::Unavailable(why))
}

pub(crate) fn entry(subject: &str, t: &Thing) -> Entry {
    let mut end = t.text.len().min(LONGEST);
    while !t.text.is_char_boundary(end) {
        end -= 1;
    }
    let title = words(&t.title);
    let mut all = words(&t.text[..end]);
    all.extend(title.iter().cloned());
    let kind = subject.split(':').next().unwrap_or_default().to_owned();
    let (place, who) = (t.place.0.clone(), t.who.clone());
    Entry { subject: subject.into(), kind, place, title, words: all, who, open: t.is_open(), at: t.at }
}

/// Reads what happened since the last time into the index. Any number of servers can do this at
/// once: the one that is slower finds that the index moved on, and its work is dropped.
pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    if realm == ACCOUNTS {
        return Ok(false);
    }
    let index = engine.service::<Indexed>()?;
    let from = index.0.read_to(realm).map_err(fault)?;
    let ((to, put, gone), _) = engine.look(realm, Actor::nobody("system"), now, |v| {
        v.as_system("an index only says where to look, and what it names is read as whoever asks", |v| {
            let sources = v.service::<Sources>()?;
            let (all, to) = v.events(from, AT_ONCE)?;
            let touched: BTreeSet<String> = all.iter().flat_map(|h| (sources.touched)(h)).collect();
            let (mut put, mut gone) = (Vec::new(), Vec::new());
            for subject in touched {
                match (sources.thing)(v, &subject)? {
                    Some(t) => put.push(entry(&subject, &t)),
                    None => gone.push(subject),
                }
            }
            Ok((to, put, gone))
        })
    })?;
    if to == from {
        return Ok(false);
    }
    index.0.write(realm, from, to, &put, &gone).map_err(fault)?;
    Ok(true)
}
