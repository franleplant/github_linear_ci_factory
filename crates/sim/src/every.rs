//! Tries every order of events, up to a bound, on the shipped code. The simulation picks histories
//! at random, and TLC goes through all of them on a model. This goes through all of them on the code.
//!
//! Breadth first, so what it finds wrong is shown with the shortest way there.

use kernel::key;
use kernel::store::{Realm, Snapshot};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write;
use std::rc::Rc;
use std::sync::Arc;

/// All records of one kind, as they are stored. A search asks for the same ones again and again, so
/// those of the last few moments are kept as they were read.
pub fn rows(realm: &Arc<Realm>, table: &'static str) -> Rc<Vec<Value>> {
    type Read = (Arc<Realm>, BTreeMap<&'static str, Rc<Vec<Value>>>);
    thread_local!(static READ: RefCell<VecDeque<Read>> = const { RefCell::new(VecDeque::new()) });
    READ.with_borrow_mut(|read| {
        let at = read.iter().position(|(r, _)| Arc::ptr_eq(r, realm)).unwrap_or_else(|| {
            read.truncate(3);
            read.push_front((realm.clone(), BTreeMap::new()));
            0
        });
        let all = || {
            let all = realm.scan(&key::encode(&("r", table)), None, usize::MAX).expect("it is in memory");
            Rc::new(all.iter().map(|(_, v)| serde_json::from_slice(v).expect("a record")).collect())
        };
        read[at].1.entry(table).or_insert_with(all).clone()
    })
}

/// Something that can happen in different orders.
pub trait World: Clone {
    /// What tells one state from another. States with the same key count as one, so whatever can
    /// change what happens next has to be in it.
    fn key(&self) -> String;
    /// Everything that can happen next, by name, and what is then.
    fn next(&self) -> Vec<(String, Self)>;
    /// What must never be so, if it is.
    fn wrong(&self) -> Option<String>;
    /// Nothing is left to do. From everywhere it has to be possible to get to such a state.
    fn at_rest(&self) -> bool;
}

/// What was gone through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub states: usize,
    pub steps: usize,
    /// How many events the longest of the shortest ways has.
    pub deep: usize,
    pub at_rest: usize,
}

struct Known {
    /// From which state it was first reached, and how.
    from: Option<(usize, String)>,
    deep: usize,
    at_rest: bool,
}
fn way(known: &[Known], mut at: usize) -> String {
    let mut events = Vec::new();
    while let Some((before, event)) = &known[at].from {
        events.push(event.as_str());
        at = *before;
    }
    let mut out = String::new();
    for (n, e) in events.iter().rev().enumerate() {
        let _ = write!(out, "\n  {}. {e}", n + 1);
    }
    out
}

/// Goes through every state that can be reached from `start`. Gives up at `most` states, because
/// "nothing wrong so far" is another claim than "nothing wrong".
pub fn every<W: World>(start: W, most: usize) -> Result<Seen, String> {
    let mut number = BTreeMap::from([(start.key(), 0)]);
    let mut known = vec![Known { from: None, deep: 0, at_rest: start.at_rest() }];
    let mut before: Vec<Vec<usize>> = vec![vec![]];
    let mut steps = 0;
    if let Some(wrong) = start.wrong() {
        return Err(format!("{wrong}, at the start"));
    }
    let mut waiting = VecDeque::from([(0, start)]);
    while let Some((at, world)) = waiting.pop_front() {
        for (event, then) in world.next() {
            steps += 1;
            let key = then.key();
            if let Some(n) = number.get(&key) {
                before[*n].push(at);
                continue;
            }
            let n = known.len();
            if n == most {
                return Err(format!("There are more than {most} states."));
            }
            number.insert(key, n);
            known.push(Known { from: Some((at, event)), deep: known[at].deep + 1, at_rest: then.at_rest() });
            before.push(vec![at]);
            if let Some(wrong) = then.wrong() {
                return Err(format!("{wrong}, after:{}", way(&known, n)));
            }
            waiting.push_back((n, then));
        }
    }
    // Backwards from every state at rest: whatever is not met has no way to one.
    let mut ends: Vec<bool> = known.iter().map(|k| k.at_rest).collect();
    let mut from: Vec<usize> = (0..known.len()).filter(|n| ends[*n]).collect();
    while let Some(n) = from.pop() {
        for b in &before[n] {
            if !std::mem::replace(&mut ends[*b], true) {
                from.push(*b);
            }
        }
    }
    if let Some(stuck) = ends.iter().position(|e| !e) {
        return Err(format!("It can never come to rest any more, after:{}", way(&known, stuck)));
    }
    Ok(Seen {
        states: known.len(),
        steps,
        deep: known.iter().map(|k| k.deep).max().unwrap_or(0),
        at_rest: known.iter().filter(|k| k.at_rest).count(),
    })
}
