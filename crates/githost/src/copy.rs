//! The working copy of a repository: an ordinary bare Git repository that follows the log.

use crate::git::{git, output};
use crate::{Host, Result, Trouble};
use code::Repo;
use code::model::{Pack, Ref};
use files::store::Files;
use kernel::{Actor, Fault, View};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a copy has, as far as this server knows. Nothing, when it has just started.
#[derive(Default)]
pub struct State {
    packs: BTreeSet<String>,
    refs: String,
    head: String,
}

/// A repository someone has opened.
pub struct Repository<'a> {
    pub(crate) host: &'a Host,
    pub(crate) realm: String,
    pub(crate) actor: Actor,
    pub repo: Repo,
    /// Every branch and tag, as of when it was opened.
    pub refs: Vec<Ref>,
    pub(crate) at: PathBuf,
}

impl Host {
    /// Brings the working copy up to date with the log.
    pub(crate) fn follow(&self, realm: &str, repo: Repo, actor: Actor, now: u64) -> Result<Repository<'_>> {
        let at = self.folder.join("copies").join(realm).join(format!("{}.git", repo.id));
        let state = Arc::clone(lock(&self.copies).entry(format!("{realm}/{}", repo.id)).or_default());
        // One at a time for each repository. What is read inside is never older than what the
        // last one wrote.
        let mut state = lock(&state);
        let id = repo.id.clone();
        let look = move |v: &View| {
            v.as_system("whoever asked for this may read the repository, and the copy is for everyone", |v| {
                let packs = v.list::<Pack>(&(&id,), None, usize::MAX)?.items;
                let refs = v.list::<Ref>(&(&id,), None, usize::MAX)?.items;
                let repo = v.get::<Repo>(&id)?.ok_or_else(|| Fault::not_found("such repository"))?;
                Ok((repo, packs, refs, v.service::<Files>()?.clone()))
            })
        };
        let ((repo, packs, refs, files), _) = self.engine.look(realm, actor.clone(), now, look)?;
        if !at.join("objects/pack").exists() {
            *state = State::default();
            fs::create_dir_all(at.join("objects/pack"))?;
            fs::create_dir_all(at.join("refs"))?;
            // Everything in a repository can be read by whoever can read any of it, so any commit
            // can be asked for by its identifier, and parts can be left out.
            replace(
                &at.join("config"),
                "[core]\n\trepositoryformatversion = 0\n\tbare = true\n[uploadpack]\n\tallowFilter = true\n\tallowAnySHA1InWant = true\n",
            )?;
        }
        for p in &packs {
            if !state.packs.contains(&p.hash) {
                bring(&files, p, &at.join("objects/pack"))?;
                state.packs.insert(p.hash.clone());
            }
        }
        let mut text = "# pack-refs with: sorted \n".to_owned();
        for r in &refs {
            let _ = writeln!(text, "{} {}", r.target(), r.name());
        }
        // One file has all of them, so whoever reads it sees one moment of the log.
        if state.refs != text || !at.join("packed-refs").exists() {
            replace(&at.join("packed-refs"), &text)?;
            state.refs = text;
        }
        let head = format!("ref: refs/heads/{}\n", repo.default_branch);
        if state.head != head || !at.join("HEAD").exists() {
            replace(&at.join("HEAD"), &head)?;
            state.head = head;
        }
        Ok(Repository { host: self, realm: realm.into(), actor, repo, refs, at })
    }
}

/// Puts a file where another may be, so that nobody ever sees half of it.
fn replace(at: &Path, text: &str) -> std::io::Result<()> {
    let new = at.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(new, at)
}

/// Copies a pack from the file store. The index comes last, because Git looks for that.
fn bring(files: &Files, p: &Pack, folder: &Path) -> Result<()> {
    let name = |end: &str| folder.join(format!("pack-{}.{end}", p.hash));
    if name("idx").exists() {
        return Ok(());
    }
    for (hash, end) in [(&p.hash, "pack"), (&p.index, "idx")] {
        let mut from = files::store::Reading { from: files.open(hash)?, at: 0 };
        let new = name("new");
        let mut to = fs::File::create(&new)?;
        std::io::copy(&mut from, &mut to)?;
        to.flush()?;
        fs::rename(&new, name(end))?;
    }
    Ok(())
}

impl Repository<'_> {
    /// Runs `git` in the working copy.
    pub fn git(&self, args: &[&str]) -> Result<Vec<u8>> {
        output(git(&self.at).args(args))
    }
    pub(crate) fn now(&self) -> u64 {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        since.map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    }
    pub(crate) fn run(&self, op: &str, input: serde_json::Value) -> Result<kernel::Reply> {
        let r = kernel::Request {
            actor: self.actor.clone(),
            op: op.into(),
            input,
            key: None,
            expect: None,
            preview: false,
        };
        self.host.engine.run(&self.realm, r, self.now()).map_err(Trouble::Fault)
    }
}
