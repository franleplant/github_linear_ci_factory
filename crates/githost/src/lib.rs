//! Git itself: serving repositories to unmodified Git clients, over any connection (CODE-1).
//!
//! The `git` program does what it is best at, reading and making packs, in a working copy of the
//! repository that each server keeps for itself. The copy only follows: what a repository contains
//! is said by the log and the file store, and the copy can be deleted at any time. So a push is
//! decided by one operation, `code.push`, the same as a move made on screen, and Git's own files
//! never disagree with it.

// This crate runs a program and keeps files. What it decides, it decides through operations.
#![allow(clippy::disallowed_methods)]

mod copy;
mod fetch;
mod git;
pub mod lines;
mod outside;
mod receive;

pub use copy::Repository;
pub use outside::{Sent, Theirs};
pub use receive::LARGEST;

use code::Repo;
use kernel::{Actor, Engine, Fault, Level};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

/// What went wrong while talking to a Git client.
#[derive(Debug)]
pub enum Trouble {
    /// The product said no, or could not answer.
    Fault(Fault),
    /// Another organization has the repository now: the organization, and its name there.
    Moved(String, String),
    /// The connection, the disk, or the `git` program.
    Broken(String),
}
impl From<Fault> for Trouble {
    fn from(f: Fault) -> Self {
        Trouble::Fault(f)
    }
}
impl From<io::Error> for Trouble {
    fn from(e: io::Error) -> Self {
        Trouble::Broken(e.to_string())
    }
}
pub type Result<T, E = Trouble> = std::result::Result<T, E>;

/// Serves the repositories of every organization on one server.
pub struct Host {
    engine: Arc<Engine>,
    /// For working copies and pushes on their way in. Nothing here has to survive.
    folder: PathBuf,
    copies: Mutex<BTreeMap<String, Arc<Mutex<copy::State>>>>,
    next: AtomicU64,
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
    /// Where people open Plumbline, such as `https://plumbline.example.com`.
    address: Option<String>,
}

/// Milliseconds since 1970, from this computer.
fn computers_clock() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl Host {
    pub fn new(engine: Arc<Engine>, folder: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(folder)?;
        // Whatever was on its way in when the server stopped is not coming any more.
        let incoming = folder.join("incoming");
        if incoming.exists() {
            std::fs::remove_dir_all(&incoming)?;
        }
        std::fs::create_dir_all(&incoming)?;
        Ok(Host {
            engine,
            folder: std::path::absolute(folder)?,
            copies: Mutex::default(),
            next: AtomicU64::new(0),
            clock: Box::new(computers_clock),
            address: None,
        })
    }
    /// Takes the time from the same place as the rest of a server, instead of from the computer.
    pub fn with_clock(self, clock: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Host { clock: Box::new(clock), ..self }
    }

    /// Tells whoever pushes a new branch where to open a pull request for it.
    pub fn with_address(self, address: &str) -> Self {
        Host { address: Some(address.to_owned()), ..self }
    }

    /// Finds a repository for someone who wants to fetch from it or push to it, with a working
    /// copy that is up to date.
    pub fn open(&self, realm: &str, name: &str, actor: Actor, push: bool, now: u64) -> Result<Repository<'_>> {
        let name = name.strip_suffix(".git").unwrap_or(name).to_owned();
        let look = |v: &kernel::View| {
            let r: Repo = code::ops::find(v, &name)?;
            v.require(&r.scope(), if push { Level::Write } else { Level::Read })?;
            let moved = code::transfer::moved(v, &r)?;
            Ok((r, moved))
        };
        let ((repo, moved), _) = self.engine.look(realm, actor.clone(), now, look)?;
        if let Some(m) = moved {
            return Err(Trouble::Moved(m.org, m.name));
        }
        self.follow(realm, repo, actor, now)
    }
}
