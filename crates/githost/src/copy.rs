//! The working copy of a repository: an ordinary bare Git repository that follows the log.

use crate::git::{git, output};
use crate::receive::Packed;
use crate::{Host, Result, Trouble};
use code::Repo;
use code::gate::Guard;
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
    /// Names, or the beginnings of them, that this actor is not offered.
    pub(crate) hidden: Vec<String>,
    pub(crate) at: PathBuf,
}

impl Host {
    fn state(&self, realm: &str, repo: &str) -> Arc<Mutex<State>> {
        Arc::clone(lock(&self.copies).entry(format!("{realm}/{repo}")).or_default())
    }
    /// Brings the working copy up to date with the log.
    pub(crate) fn follow(&self, realm: &str, repo: Repo, actor: Actor, now: u64) -> Result<Repository<'_>> {
        let at = self.folder.join("copies").join(realm).join(format!("{}.git", repo.id));
        let state = self.state(realm, &repo.id);
        // One at a time for each repository. What is read inside is never older than what the
        // last one wrote.
        let mut state = lock(&state);
        let id = repo.id.clone();
        let look = move |v: &View| {
            let clean = (v.service::<Guard>()?.stays_clean)(v)?;
            v.as_system("whoever asked for this may read the repository, and the copy is for everyone", |v| {
                let packs = v.list::<Pack>(&(&id,), None, usize::MAX)?.items;
                let refs = v.list::<Ref>(&(&id,), None, usize::MAX)?.items;
                let repo = v.get::<Repo>(&id)?.ok_or_else(|| Fault::not_found("such repository"))?;
                let mut hidden = Vec::new();
                if clean {
                    // Those of pull requests are many, and any of them can be from outside.
                    hidden.push("refs/pull".to_owned());
                    for r in &refs {
                        if !v.is_trusted(&repo.scope(), r.origin())? {
                            hidden.push(r.name().to_owned());
                        }
                    }
                }
                Ok((repo, packs, refs, hidden, v.service::<Files>()?.clone()))
            })
        };
        let ((repo, packs, refs, hidden, files), _) = self.engine.look(realm, actor.clone(), now, look)?;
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
        // Those that were put together with others are in a newer one, which is here by now. Git looks
        // for new packs by itself when one it was reading is gone.
        let known: BTreeSet<&String> = packs.iter().map(|p| &p.hash).collect();
        state.packs.retain(|hash| known.contains(hash) || !drop_pack(hash, &at.join("objects/pack")));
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
        Ok(Repository { host: self, realm: realm.into(), actor, repo, refs, hidden, at })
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

/// Deletes a pack from the working copy, the index first. Says whether it is gone.
fn drop_pack(hash: &str, folder: &Path) -> bool {
    ["idx", "pack"].iter().all(|end| fs::remove_file(folder.join(format!("pack-{hash}.{end}"))).is_ok())
}

impl Host {
    /// Puts small packs of one repository together, if any has too many. Says whether there may be
    /// more to do.
    pub fn tidy(&self, realm: &str, now: u64) -> std::result::Result<bool, Fault> {
        let me = || Actor::nobody("system");
        let Some((repo, old)) = self.engine.look(realm, me(), now, code::packs::untidy)?.0 else { return Ok(false) };
        let id = repo.id.clone();
        let new = if old.is_empty() {
            None
        } else {
            let joined = || {
                let r = self.follow(realm, repo, me(), now)?;
                let apart = r.apart()?;
                r.keep(&r.join(&apart, &old)?, 0)
            };
            match joined() {
                Ok(p) => Some(p),
                Err(Trouble::Fault(f)) => return Err(f),
                // Everything stays as it is, and the next push asks for it again.
                Err(Trouble::Moved(..)) => None,
                Err(Trouble::Broken(why)) => {
                    eprintln!("tidying {realm}/{id}: {why}");
                    None
                }
            }
        };
        let done = move |tx: &mut kernel::Tx| {
            code::packs::tidied(tx, &id, &old, new)?;
            Ok(serde_json::Value::Null)
        };
        self.engine.system(realm, "code.tidy", now, done)?;
        Ok(true)
    }
}

impl Repository<'_> {
    /// Gives the working copy a pack that was just pushed, so that it need not come back from the file
    /// store. Everything in the copy can be fetched, so only what the push brought into the
    /// repository goes there. If this does not work, the pack comes from the store like any other.
    pub(crate) fn hand_over(&self, packed: &Packed, pack: &Pack) {
        let state = self.host.state(&self.realm, &self.repo.id);
        let mut state = lock(&state);
        // It can have been put together with others in the meantime.
        let key = (pack.repo.clone(), pack.hash.clone());
        let look = move |v: &View| {
            v.as_system("the copy is for everyone who may read the repository", |v| Ok(v.get::<Pack>(&key)?.is_some()))
        };
        let there = self.host.engine.look(&self.realm, Actor::nobody("system"), self.now(), look);
        if !there.is_ok_and(|(there, _)| there) || state.packs.contains(&pack.hash) {
            return;
        }
        let to = |end: &str| self.at.join("objects/pack").join(format!("pack-{}.{end}", pack.hash));
        // The index comes last, because Git looks for that.
        if ["pack", "idx"].iter().all(|end| fs::rename(packed.file(end), to(end)).is_ok()) {
            state.packs.insert(pack.hash.clone());
        }
    }
    /// Runs `git` in the working copy.
    pub fn git(&self, args: &[&str]) -> Result<Vec<u8>> {
        output(git(&self.at).args(args))
    }
    pub(crate) fn now(&self) -> u64 {
        (self.host.clock)()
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
