//! What a step writes, on its way to the server: secrets hidden, in whole lines, about once a second.

use crate::client::{Server, call};
use serde_json::json;
use std::io::Read;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use workflows::engine::Attempt;
use workflows::hide::Hider;
use workflows::logs::{MOST, PART, Said};

const OFTEN: Duration = Duration::from_secs(1);
/// Less than the server takes, because hiding and repairing text can make it longer.
const FULL: usize = PART / 4;

pub enum Written {
    /// By the step.
    Bytes(Vec<u8>),
    /// By the runner, as a line of its own.
    Note(String),
    /// By the runner: hide these too, from here on.
    Hide(Vec<String>),
}

/// Reads what programs write until all of them have ended.
pub fn read(mut from: impl Read, to: &Sender<Written>) {
    let mut buffer = vec![0; 32 << 10];
    while let Ok(n @ 1..) = from.read(&mut buffer) {
        if to.send(Written::Bytes(buffer[..n].to_vec())).is_err() {
            return;
        }
    }
}

/// Sends it on until every sender is gone.
pub fn send(from: Receiver<Written>, s: &dyn Server, a: &Attempt, mut hider: Hider, go_on: &dyn Fn() -> bool) {
    let mut ready: Vec<u8> = Vec::new();
    let (mut part, mut sent) = (0, 0);
    let mut last = Instant::now();
    // Notes wait for the end of the line that the step is writing.
    let mut notes = String::new();
    let mut open = true;
    while open {
        match from.recv_timeout(OFTEN) {
            Ok(Written::Bytes(b)) => ready.extend(hider.feed(&b)),
            Ok(Written::Note(n)) => notes += &format!("[{n}]\n"),
            // Rather nothing than a secret.
            Ok(Written::Hide(values)) if hider.add(values.iter().map(String::as_str)).is_err() => sent = MOST + 1,
            Ok(Written::Hide(_)) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                open = false;
                ready.extend(std::mem::replace(&mut hider, Hider::none()).finish());
                if !notes.is_empty() && ready.last().is_some_and(|b| *b != b'\n') {
                    ready.push(b'\n');
                }
            }
        }
        if open && ready.len() < FULL && last.elapsed() < OFTEN {
            continue;
        }
        last = Instant::now();
        loop {
            let whole = match ready[..ready.len().min(FULL)].iter().rposition(|b| *b == b'\n') {
                Some(end) => end + 1,
                None if !open || ready.len() >= FULL => ready.len().min(FULL),
                None => 0,
            };
            let more = ready.len() - whole >= FULL || (!open && whole < ready.len());
            let mut text: String = String::from_utf8_lossy(&ready[..whole]).replace('\0', "\u{fffd}");
            ready.drain(..whole);
            if text.is_empty() || text.ends_with('\n') {
                text += &std::mem::take(&mut notes);
            }
            if !text.is_empty() && sent <= MOST {
                sent += text.len() as u64;
                let input = json!({ "attempt": a, "part": part, "text": text });
                match call::<Said>(s, "machines.say", &input, go_on) {
                    Ok(said) => part = said.parts,
                    // Nothing more can be written. The step itself is told to stop another way.
                    Err(_) => sent = MOST + 1,
                }
            }
            if !more {
                break;
            }
        }
    }
}
