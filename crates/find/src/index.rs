//! Where to look. An index only names what may fit. Everything it names is read again through
//! `View`, so it can be old, and it can be lost, and nobody sees what they may not.

use crate::words::Sought;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

/// What is kept about one object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Such as `ticket:k3f9`.
    pub subject: String,
    /// Such as `ticket`.
    pub kind: String,
    /// Whoever can read this place can read the object.
    pub place: String,
    pub title: BTreeSet<String>,
    /// All its words, with those of the title.
    pub words: BTreeSet<String>,
    /// Members who made it or work on it.
    pub who: Vec<String>,
    /// Whether it is still going on. Nothing for what never ends, such as a person.
    pub open: Option<bool>,
    /// When it last changed.
    pub at: u64,
}

/// What to look for. Whatever is empty does not matter.
#[derive(Clone, Debug, Default)]
pub struct Wanted {
    pub sought: Sought,
    pub kinds: Vec<String>,
    /// Only in one of these places.
    pub places: Vec<String>,
    /// In none of these.
    pub not_places: Vec<String>,
    pub who: Option<String>,
    pub open: Option<bool>,
    pub since: Option<u64>,
}

/// Something that fits. They come in this order: how well, then the latest, then by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// 3 if every word is in the title, 2 if each is the beginning of one there, 1 if every word is
    /// somewhere, and 0 if each is the beginning of one.
    pub fit: u8,
    pub at: u64,
    pub subject: String,
    pub place: String,
}
impl Hit {
    fn order(&self) -> (u8, u64, &str) {
        (u8::MAX - self.fit, u64::MAX - self.at, &self.subject)
    }
}

/// Why an index did not answer.
#[derive(Debug)]
pub struct Unavailable(pub String);

/// Kept by the servers together, beside the log.
pub trait Index: Send + Sync {
    /// How far the log of an organization was read into it.
    fn read_to(&self, realm: &str) -> Result<u64, Unavailable>;
    /// Replaces entries and removes others, and moves on, all at once or not at all. Does nothing
    /// and says no if someone else moved on from `from` first.
    fn write(&self, realm: &str, from: u64, to: u64, put: &[Entry], gone: &[String]) -> Result<bool, Unavailable>;
    /// The first `limit` that fit, after one that was already seen.
    fn find(&self, realm: &str, wanted: &Wanted, after: Option<&Hit>, limit: usize) -> Result<Vec<Hit>, Unavailable>;
}

/// What this version keeps in an index. After a change the log is read into it from the start.
pub const VERSION: i32 = 1;

fn all(words: &BTreeSet<String>, sought: &Sought, whole: bool) -> bool {
    sought.words.iter().all(|s| {
        words.contains(s) || !whole && words.range(s.clone()..).next().is_some_and(|w| w.starts_with(s.as_str()))
    })
}
/// How well an entry fits, or nothing if it does not.
pub fn fit(e: &Entry, w: &Wanted) -> Option<u8> {
    let fits = (w.kinds.is_empty() || w.kinds.contains(&e.kind))
        && (w.places.is_empty() || w.places.contains(&e.place))
        && !w.not_places.contains(&e.place)
        && w.who.as_ref().is_none_or(|m| e.who.contains(m))
        && (w.open.is_none() || w.open == e.open)
        && w.since.is_none_or(|t| e.at >= t);
    let how = [(3, &e.title, true), (2, &e.title, false), (1, &e.words, true), (0, &e.words, false)];
    how.into_iter().find(|(_, words, whole)| fits && all(words, &w.sought, *whole)).map(|h| h.0)
}

/// One organization: how far its log was read, and its entries by name.
#[derive(Default)]
struct Read {
    to: u64,
    entries: BTreeMap<String, Entry>,
}
/// Looks at everything. For tests, and to say what the real one has to do.
#[derive(Default)]
pub struct InMemory(Mutex<BTreeMap<String, Read>>);

impl Index for InMemory {
    fn read_to(&self, realm: &str) -> Result<u64, Unavailable> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).get(realm).map_or(0, |r| r.to))
    }
    fn write(&self, realm: &str, from: u64, to: u64, put: &[Entry], gone: &[String]) -> Result<bool, Unavailable> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let read = all.entry(realm.to_owned()).or_default();
        if read.to != from {
            return Ok(false);
        }
        read.to = to;
        for s in gone {
            read.entries.remove(s);
        }
        read.entries.extend(put.iter().map(|e| (e.subject.clone(), e.clone())));
        Ok(true)
    }
    fn find(&self, realm: &str, wanted: &Wanted, after: Option<&Hit>, limit: usize) -> Result<Vec<Hit>, Unavailable> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let entries = all.get(realm).into_iter().flat_map(|r| r.entries.values());
        let hit = |e: &Entry| {
            fit(e, wanted).map(|fit| Hit { fit, at: e.at, subject: e.subject.clone(), place: e.place.clone() })
        };
        let mut hits: Vec<Hit> = entries.filter_map(hit).collect();
        hits.sort_by(|a, b| a.order().cmp(&b.order()));
        hits.retain(|h| after.is_none_or(|a| h.order() > a.order()));
        hits.truncate(limit);
        Ok(hits)
    }
}
