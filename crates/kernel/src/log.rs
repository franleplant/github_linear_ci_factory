//! The unalterable record of every change (G13, ACC-8).

use crate::access::Actor;
use crate::event::Event;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// One committed command. It never holds text people wrote or secret values, only references to
/// them, so that deleting a message or a person's data does not require rewriting history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogRecord {
    pub realm: String,
    /// Position in the realm's log, starting at 1 with no gaps.
    pub seq: u64,
    /// The `hash` of the record before this one, or empty for the first.
    pub previous: String,
    pub at: u64,
    pub actor: Actor,
    pub op: String,
    pub events: Vec<Event>,
    pub hash: String,
}

impl LogRecord {
    /// The same however its events were kept: a store, or a JSON library that keeps the order in
    /// which fields were written, may give them back in another order.
    pub fn compute_hash(&self) -> Result<String, serde_json::Error> {
        let mut unsealed = LogRecord { hash: String::new(), ..self.clone() };
        unsealed.events.iter_mut().for_each(|e| e.data.sort_all_objects());
        Ok(sha256_hex(&serde_json::to_vec(&unsealed)?))
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digit = |n: u8| char::from(if n < 10 { b'0' + n } else { b'a' + n - 10 });
    Sha256::digest(bytes).iter().flat_map(|b| [digit(b >> 4), digit(b & 15)]).collect()
}

/// Whether consecutive records, starting anywhere, are unaltered and follow one another.
pub fn is_intact(records: &[LogRecord]) -> bool {
    records.iter().all(|r| r.compute_hash().ok().as_ref() == Some(&r.hash))
        && records.windows(2).all(|w| w[1].seq == w[0].seq + 1 && w[1].previous == w[0].hash)
}

/// The position of the first record that was altered, removed or put out of order, or `None`.
pub fn first_tampered(records: &[LogRecord]) -> Option<u64> {
    let mut previous = String::new();
    for (i, r) in records.iter().enumerate() {
        let expected = i as u64 + 1;
        if r.seq != expected || r.previous != previous || r.compute_hash().ok().as_ref() != Some(&r.hash) {
            return Some(expected);
        }
        previous.clone_from(&r.hash);
    }
    None
}
