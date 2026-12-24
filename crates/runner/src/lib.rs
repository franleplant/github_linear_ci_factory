//! Runs the steps of workflows on a machine: takes one from the server, isolates it, and brings back
//! what it wrote. It only makes outgoing connections, so it works behind any firewall (CI-15).
//!
//! Each step gets a folder, a container image, and a network of its own. That network leads nowhere
//! but to [`proxy`], which lets through only the addresses that the workflow names.
//!
//! What this does not protect from: a defect in the kernel, which all steps of a machine share. Give
//! work you do not trust machines of its own.

// A program of its own that waits, so it knows the real time.
#![allow(clippy::disallowed_methods)]

pub mod client;
pub mod door;
pub mod folder;
pub mod hands;
pub mod image;
pub mod job;
pub mod limits;
pub mod local;
pub mod log;
pub mod proofs;
pub mod proxy;
pub mod sandbox;

use client::{Server, call};
use job::Here;
use serde_json::{Value, json};
use std::fmt::Display;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use workflows::engine::Attempt;
use workflows::kinds::Is;
use workflows::runners::{TakeOut, WaitingOut};

/// What went wrong, in words for the person who reads the step.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// The step failed for this reason.
    Failed(String),
    /// It ran to its end, and its command said that it failed.
    Command(String),
    /// The server wants the step stopped, or cannot be reached any more.
    Stopped,
}
pub type Result<T> = std::result::Result<T, Trouble>;

/// Adds what was being done to an error.
pub trait While<T> {
    fn while_(self, doing: impl Display) -> Result<T>;
}
impl<T, E: Display> While<T> for std::result::Result<T, E> {
    fn while_(self, doing: impl Display) -> Result<T> {
        self.map_err(|e| Trouble::Failed(format!("{doing}: {}.", e.to_string().trim_end_matches('.'))))
    }
}
impl From<String> for Trouble {
    fn from(why: String) -> Self {
        Trouble::Failed(why)
    }
}

/// Random text that nobody can guess.
pub fn random() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).while_("Making a random token")?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// What this machine is, as steps ask for it.
pub fn this_machine() -> Result<Is> {
    let file = std::fs::read_to_string("/proc/meminfo").while_("Reading how much memory there is")?;
    let total = file.lines().find_map(|l| l.strip_prefix("MemTotal:")?.trim().strip_suffix(" kB")?.parse::<u64>().ok());
    let total = total.ok_or_else(|| "/proc/meminfo does not say how much memory there is.".to_owned())?;
    let processors = std::thread::available_parallelism().while_("Counting processors")?.get() as u64;
    let processor = if std::env::consts::ARCH == "aarch64" { "arm64" } else { std::env::consts::ARCH };
    Ok(Is { system: std::env::consts::OS.into(), processor: processor.into(), processors, memory: total / 1024 })
}

/// Goes on saying that this machine is there, for as long as `go_on` says.
pub fn report(s: &dyn Server, go_on: &dyn Fn() -> bool) -> Result<()> {
    while go_on() {
        std::thread::sleep(Duration::from_secs(60));
        call::<Value>(s, "machines.report", &json!({}), go_on)?;
    }
    Ok(())
}

/// Does one step after another, for as long as `go_on` says. Threads that share `doing` are one machine.
pub fn turns(
    here: &Here,
    s: &dyn Server,
    doing: &Mutex<Vec<Attempt>>,
    go_on: &dyn Fn() -> bool,
    say: &dyn Fn(&str),
) -> Result<()> {
    let mut tidied = Instant::now();
    while go_on() {
        let waiting: WaitingOut = call(s, "machines.waiting", &json!({}), || true)?;
        if !waiting.work {
            let now = doing.lock().unwrap_or_else(PoisonError::into_inner);
            if now.is_empty() && tidied.elapsed() > Duration::from_secs(3600) {
                here.images.tidy();
                tidied = Instant::now();
            }
            drop(now);
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        let token = random()?;
        let work = {
            // Locked until the answer is here. A step that is held and not listed is given again,
            // in case the answer was lost, and must not go to a neighbour.
            let mut all = doing.lock().unwrap_or_else(PoisonError::into_inner);
            let ask = json!({ "doing": &*all, "token_hash": kernel::log::sha256_hex(token.as_bytes()) });
            let Some(work) = call::<TakeOut>(s, "machines.take", &ask, || true)?.work else { continue };
            all.push(work.attempt.clone());
            work
        };
        say(&format!("Starting {} of {}", work.name, work.workflow));
        job::work(here, s, &work, &token);
        say(&format!("Done with {} of {}", work.name, work.workflow));
        doing.lock().unwrap_or_else(PoisonError::into_inner).retain(|a| *a != work.attempt);
    }
    Ok(())
}
