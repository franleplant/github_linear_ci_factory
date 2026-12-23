//! Where bytes are kept: a directory, or memory in tests and simulation. Everything is named by
//! the SHA-256 of its contents, so nothing is ever overwritten with something else, and keeping
//! the same thing twice keeps it once.

use kernel::Fault;
use kernel::store::StoreError;
use ring::hmac;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// What operations and routes reach through `view.service::<Files>()`.
#[derive(Clone)]
pub struct Files(Arc<dyn Shelf>);

/// Something now in the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub hash: String,
    pub size: u64,
    pub media: String,
}

/// Contents that can be read from any point, for ranges of a video or objects in a pack.
pub trait Contents: Send + Sync {
    fn size(&self) -> u64;
    /// Fills as much of `into` as there is from `at` on, and returns how much that was.
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize>;
}

/// A kind of storage.
pub trait Shelf: Send + Sync {
    /// Keeps everything `from` gives. When this returns, it survives a crash.
    fn put(&self, from: &mut dyn Read) -> io::Result<Kept>;
    fn open(&self, hash: &str) -> io::Result<Option<Arc<dyn Contents>>>;
    /// 32 random bytes, the same for every server that shares this store. Made the first time.
    fn key(&self) -> io::Result<[u8; 32]>;
    /// Only for clearing up, once no record names it.
    fn remove(&self, hash: &str) -> io::Result<()>;
    /// The same, but only if it was last kept before this time, in milliseconds since 1970, so that
    /// nothing goes that someone has just kept again. Says whether it did. Never does in a store
    /// that does not know when.
    fn remove_older(&self, _hash: &str, _than: u64) -> io::Result<bool> {
        Ok(false)
    }
    /// Some of the hashes after this one, in order. None if there are no more.
    fn list(&self, after: &str) -> io::Result<Vec<String>>;
}

fn unavailable(e: &io::Error) -> Fault {
    Fault::Store(StoreError::Unavailable(format!("file store: {e}")))
}

impl Files {
    pub fn new(shelf: impl Shelf + 'static) -> Self {
        Files(Arc::new(shelf))
    }
    pub fn memory() -> Self {
        Files::new(Memory::default())
    }
    pub fn directory(at: &Path) -> io::Result<Self> {
        Ok(Files::new(Directory::open(at)?))
    }
    pub fn put(&self, from: &mut dyn Read) -> Result<Kept, Fault> {
        self.0.put(from).map_err(|e| unavailable(&e))
    }
    /// Contents that a record names. That they are missing is a defect, not a refusal.
    pub fn open(&self, hash: &str) -> Result<Arc<dyn Contents>, Fault> {
        let found = self.0.open(hash).map_err(|e| unavailable(&e))?;
        found.ok_or_else(|| Fault::Broken(format!("the file store has lost {hash}")))
    }
    pub fn read(&self, hash: &str) -> Result<Vec<u8>, Fault> {
        let from = self.open(hash)?;
        let mut all = Vec::new();
        Reading { from, at: 0 }.read_to_end(&mut all).map_err(|e| unavailable(&e))?;
        Ok(all)
    }
    /// A secret of this server for one purpose. Nothing about it can be learned from others, and it
    /// is the same each time, so there is nothing to store with the record that needs it.
    pub fn secret(&self, purpose: &str) -> Result<[u8; 32], Fault> {
        let key = self.0.key().map_err(|e| unavailable(&e))?;
        let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, &key), purpose.as_bytes());
        tag.as_ref().try_into().map_err(|_| Fault::Broken("a tag of another length".into()))
    }
    pub fn remove(&self, hash: &str) -> Result<(), Fault> {
        self.0.remove(hash).map_err(|e| unavailable(&e))
    }
    pub fn remove_older(&self, hash: &str, than: u64) -> Result<bool, Fault> {
        self.0.remove_older(hash, than).map_err(|e| unavailable(&e))
    }
}

/// What copying did, one [`Files::copy`] after another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Copied {
    pub new: u64,
    pub bytes: u64,
    /// They were there already.
    pub kept: u64,
}
impl Files {
    /// Calls `each` with the hash of everything kept here, in order.
    pub fn each(&self, mut each: impl FnMut(&str) -> Result<(), Fault>) -> Result<(), Fault> {
        let mut after = String::new();
        loop {
            let hashes = self.0.list(&after).map_err(|e| unavailable(&e))?;
            let Some(last) = hashes.last() else { return Ok(()) };
            after.clone_from(last);
            hashes.iter().try_for_each(|h| each(h))?;
        }
    }
    /// Copies one file unless `to` has it, checking that it is what its name says, and counts it
    /// in `done`. False if it is not here.
    pub fn copy(&self, hash: &str, to: &Files, done: &mut Copied) -> Result<bool, Fault> {
        if to.0.open(hash).map_err(|e| unavailable(&e))?.is_some() {
            done.kept += 1;
            return Ok(true);
        }
        let Some(from) = self.0.open(hash).map_err(|e| unavailable(&e))? else { return Ok(false) };
        let kept = to.put(&mut Reading { from, at: 0 })?;
        if kept.hash != hash {
            to.remove(&kept.hash)?;
            return Err(Fault::Broken(format!("the file {hash} is damaged where it is kept")));
        }
        done.new += 1;
        done.bytes += kept.size;
        Ok(true)
    }
    /// Whether what is kept under this hash is still what its name says.
    pub fn is_sound(&self, hash: &str) -> Result<bool, Fault> {
        let mut from = Reading { from: self.open(hash)?, at: 0 };
        let kept = measure(&mut from, &mut io::sink()).map_err(|e| unavailable(&e))?;
        Ok(kept.hash == hash)
    }
}

/// Reads contents from a point to the end.
pub struct Reading {
    pub from: Arc<dyn Contents>,
    pub at: u64,
}
impl Read for Reading {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let n = self.from.read_at(self.at, into)?;
        self.at += n as u64;
        Ok(n)
    }
}

/// Works out the hash, size and type of what passes through.
struct Measure {
    hash: Sha256,
    size: u64,
    start: Vec<u8>,
}
impl Measure {
    fn new() -> Self {
        Measure { hash: Sha256::new(), size: 0, start: Vec::new() }
    }
    fn see(&mut self, bytes: &[u8]) {
        self.hash.update(bytes);
        self.size += bytes.len() as u64;
        let room = crate::media::LOOK.saturating_sub(self.start.len()).min(bytes.len());
        self.start.extend(&bytes[..room]);
    }
    fn done(self) -> Kept {
        let hash = self.hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Kept { hash, size: self.size, media: crate::media::of(&self.start).into() }
    }
}

pub fn is_hash(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Files under a directory, which can be shared between servers.
struct Directory {
    at: PathBuf,
    next: AtomicU64,
}
impl Directory {
    fn open(at: &Path) -> io::Result<Self> {
        fs::create_dir_all(at.join("new"))?;
        Ok(Directory { at: at.to_owned(), next: AtomicU64::new(0) })
    }
    fn path(&self, hash: &str) -> PathBuf {
        self.at.join(&hash[..2]).join(&hash[2..])
    }
}
/// Copies everything, and says what it was.
pub fn measure(from: &mut dyn Read, to: &mut dyn Write) -> io::Result<Kept> {
    let mut measure = Measure::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let n = match from.read(&mut buffer) {
            Ok(0) => return Ok(measure.done()),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        measure.see(&buffer[..n]);
        to.write_all(&buffer[..n])?;
    }
}
impl Shelf for Directory {
    fn put(&self, from: &mut dyn Read) -> io::Result<Kept> {
        // Several servers may share the directory, so a name is tried until it is new.
        let (path, mut file) = loop {
            let n = self.next.fetch_add(1, Ordering::Relaxed);
            let path = self.at.join("new").join(format!("{}-{n}", std::process::id()));
            match fs::File::create_new(&path) {
                Ok(f) => break (path, f),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        };
        let mut fill = || {
            let kept = measure(from, &mut file)?;
            file.sync_all()?;
            let to = self.path(&kept.hash);
            let folder = to.parent().unwrap_or(&self.at);
            fs::create_dir_all(folder)?;
            fs::rename(&path, &to)?;
            fs::File::open(folder)?.sync_all()?;
            fs::File::open(&self.at)?.sync_all()?;
            Ok(kept)
        };
        fill().inspect_err(|_| {
            let _ = fs::remove_file(&path);
        })
    }
    fn open(&self, hash: &str) -> io::Result<Option<Arc<dyn Contents>>> {
        if !is_hash(hash) {
            return Ok(None);
        }
        match fs::File::open(self.path(hash)) {
            Ok(f) => Ok(Some(Arc::new(OnDisk { size: f.metadata()?.len(), file: f }))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn key(&self) -> io::Result<[u8; 32]> {
        let path = self.at.join("server-key");
        for _ in 0..2 {
            match fs::read(&path) {
                Ok(k) => return k.try_into().map_err(|_| io::Error::other("server-key is not 32 bytes long")),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            // Written aside and then linked, so that of several servers starting at once one wins,
            // and none reads half a key.
            let mut key = [0; 32];
            getrandom::fill(&mut key).map_err(|e| io::Error::other(e.to_string()))?;
            let aside = self.at.join("new").join(format!("key-{}", std::process::id()));
            let _ = fs::remove_file(&aside);
            let mut how = fs::OpenOptions::new();
            how.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
            let mut file = how.open(&aside)?;
            file.write_all(&key)?;
            file.sync_all()?;
            let linked = fs::hard_link(&aside, &path);
            fs::remove_file(&aside)?;
            match linked {
                Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
                _ => fs::File::open(&self.at)?.sync_all()?,
            }
        }
        Err(io::Error::other("server-key keeps going away"))
    }
    fn remove(&self, hash: &str) -> io::Result<()> {
        if !is_hash(hash) {
            return Ok(());
        }
        match fs::remove_file(self.path(hash)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
    fn remove_older(&self, hash: &str, than: u64) -> io::Result<bool> {
        let is_old = |f: &Path| -> io::Result<bool> {
            let age = fs::metadata(f)?.modified()?.duration_since(std::time::UNIX_EPOCH);
            Ok(age.is_ok_and(|d| d.as_millis() < u128::from(than)))
        };
        let gone = |e: io::Error| if e.kind() == io::ErrorKind::NotFound { Ok(false) } else { Err(e) };
        if !is_hash(hash) {
            return Ok(false);
        }
        let path = self.path(hash);
        if !is_old(&path).or_else(gone)? {
            return Ok(false);
        }
        // Someone may keep it again right now. So it is put aside first, and whatever was put
        // aside is looked at once more.
        let aside = self.at.join("new").join(format!("old-{}-{hash}", std::process::id()));
        if let Err(e) = fs::rename(&path, &aside) {
            return gone(e);
        }
        if is_old(&aside)? {
            fs::remove_file(&aside)?;
            return Ok(true);
        }
        fs::rename(&aside, &path)?;
        Ok(false)
    }
    fn list(&self, after: &str) -> io::Result<Vec<String>> {
        // One folder at a time, beginning with the one that `after` is in.
        for first in (0..=255u8).map(|b| format!("{b:02x}")).filter(|f| after.is_empty() || f.as_str() >= &after[..2]) {
            let mut found = Vec::new();
            match fs::read_dir(self.at.join(&first)) {
                Ok(all) => {
                    for f in all {
                        let hash = format!("{first}{}", f?.file_name().to_string_lossy());
                        if is_hash(&hash) && hash.as_str() > after {
                            found.push(hash);
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            if !found.is_empty() {
                found.sort();
                return Ok(found);
            }
        }
        Ok(vec![])
    }
}
struct OnDisk {
    file: fs::File,
    size: u64,
}
impl Contents for OnDisk {
    fn size(&self) -> u64 {
        self.size
    }
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        // Servers run on Unix. This is for the command line program's tests, which run a server.
        #[cfg(unix)]
        return std::os::unix::fs::FileExt::read_at(&self.file, into, at);
        #[cfg(windows)]
        return std::os::windows::fs::FileExt::seek_read(&self.file, into, at);
    }
}

/// Files in memory, for tests and simulation.
#[derive(Default)]
struct Memory(Mutex<BTreeMap<String, Arc<Vec<u8>>>>);
struct InMemory(Arc<Vec<u8>>);
impl Shelf for Memory {
    fn put(&self, from: &mut dyn Read) -> io::Result<Kept> {
        let mut all = Vec::new();
        from.read_to_end(&mut all)?;
        let mut measure = Measure::new();
        measure.see(&all);
        let kept = measure.done();
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(kept.hash.clone(), Arc::new(all));
        Ok(kept)
    }
    fn open(&self, hash: &str) -> io::Result<Option<Arc<dyn Contents>>> {
        let found = self.0.lock().unwrap_or_else(PoisonError::into_inner).get(hash).cloned();
        Ok(found.map(|f| Arc::new(InMemory(f)) as Arc<dyn Contents>))
    }
    /// Tests have to come out the same each time.
    fn key(&self) -> io::Result<[u8; 32]> {
        Ok([7; 32])
    }
    fn remove(&self, hash: &str) -> io::Result<()> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(hash);
        Ok(())
    }
    fn list(&self, after: &str) -> io::Result<Vec<String>> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let after = (std::ops::Bound::Excluded(after), std::ops::Bound::Unbounded);
        Ok(all.range::<str, _>(after).take(1000).map(|(hash, _)| hash.clone()).collect())
    }
}
impl Contents for InMemory {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        let from = usize::try_from(at).unwrap_or(usize::MAX).min(self.0.len());
        let n = into.len().min(self.0.len() - from);
        into[..n].copy_from_slice(&self.0[from..from + n]);
        Ok(n)
    }
}
