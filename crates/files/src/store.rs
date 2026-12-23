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

fn is_hash(h: &str) -> bool {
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
            let mut measure = Measure::new();
            let mut buffer = vec![0; 1 << 16];
            loop {
                let n = match from.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                };
                measure.see(&buffer[..n]);
                file.write_all(&buffer[..n])?;
            }
            file.sync_all()?;
            let kept = measure.done();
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
