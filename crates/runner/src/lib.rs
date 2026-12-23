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
pub mod folder;
pub mod hands;
pub mod image;
pub mod job;
pub mod limits;
pub mod log;
pub mod proxy;
pub mod sandbox;

use std::fmt::Display;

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
