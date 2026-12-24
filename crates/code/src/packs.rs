//! Reading a repository's objects out of its packs in the file store.

use crate::model::{Pack, Repo};
use files::store::{Contents, Files};
use kernel::store::StoreError;
use kernel::{Fault, Record, Scope, Tx, View};
use objects::{Damaged, Kind, Object, Oid, Source, pack};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::{Arc, Mutex, PoisonError};

pub fn fault(e: Damaged) -> Fault {
    if e.unreachable { Fault::Store(StoreError::Unavailable(e.what)) } else { Fault::Broken(e.what) }
}

struct Stored(Arc<dyn Contents>);
impl pack::Bytes for Stored {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        self.0.read_at(at, into)
    }
}
type Open = Arc<pack::Pack<Stored>>;

/// Remembers what was used lately. When what is new fills it, what was not used since the last
/// time goes.
struct Lately<K, V> {
    new: BTreeMap<K, V>,
    old: BTreeMap<K, V>,
    filled: usize,
    room: usize,
}
impl<K: Ord + Clone, V: Clone> Lately<K, V> {
    fn new(room: usize) -> Self {
        Lately { new: BTreeMap::new(), old: BTreeMap::new(), filled: 0, room }
    }
    fn get(&mut self, k: &K, size: impl Fn(&V) -> usize) -> Option<V> {
        if let Some(v) = self.new.get(k) {
            return Some(v.clone());
        }
        let v = self.old.remove(k)?;
        self.put(k.clone(), v.clone(), size(&v));
        Some(v)
    }
    fn put(&mut self, k: K, v: V, size: usize) {
        if self.filled + size > self.room {
            self.old = std::mem::take(&mut self.new);
            self.filled = 0;
        }
        self.filled += size;
        self.new.insert(k, v);
    }
}

/// Which pack, and where in it.
type Place = (Arc<str>, u64);

/// Packs that are open and objects read from them, shared by everything this server does. Each
/// object is remembered by the pack it is in, so that nobody can be given one from a repository
/// they cannot read.
pub struct Packs {
    files: Files,
    open: Mutex<Lately<String, Open>>,
    read: Mutex<Lately<Place, Arc<Object>>>,
}
fn size_of(o: &Arc<Object>) -> usize {
    o.data.len() + 100
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
/// Larger objects are read again each time.
const REMEMBERED: usize = 1 << 20;

impl Packs {
    pub fn new(files: Files) -> Arc<Self> {
        Arc::new(Packs { files, open: Mutex::new(Lately::new(500)), read: Mutex::new(Lately::new(128 << 20)) })
    }
    fn open(&self, p: &Pack) -> Result<Open, Fault> {
        if let Some(o) = lock(&self.open).get(&p.hash, |_| 1) {
            return Ok(o);
        }
        let read = |hash: &str| Ok::<_, Fault>(Stored(self.files.open(hash)?));
        let o = Arc::new(pack::Pack::open(read(&p.hash)?, read(&p.index)?).map_err(fault)?);
        lock(&self.open).put(p.hash.clone(), o.clone(), 1);
        Ok(o)
    }
    /// Keeps objects in the file store. They are part of a repository once the pack is saved.
    pub fn keep(&self, repo: &str, objects: &[Object]) -> Result<Pack, Fault> {
        let w = pack::write(objects).map_err(fault)?;
        let hash = self.files.put(&mut w.pack.as_slice())?.hash;
        let index = self.files.put(&mut w.index.as_slice())?.hash;
        Ok(Pack { repo: repo.into(), hash, index, size: w.pack.len() as u64, objects: w.objects, looked: 0 })
    }
    /// Gives every object of a pack to `f`, except folders.
    pub fn each(&self, p: &Pack, f: impl FnMut(&Object)) -> Result<(), Fault> {
        let open = self.open(p)?;
        let places = open.places().map_err(fault)?;
        open.in_turn().each(&places, crate::secrets::LARGEST as u64, f).map_err(fault)
    }
}

/// A repository with so many packs that reading from it takes longer than it should.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct ToTidy {
    repo: String,
}
impl Record for ToTidy {
    const TABLE: &'static str = "code_to_tidy";
    type Key = String;
    fn key(&self) -> String {
        self.repo.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
/// Every push brings a pack, and each is looked in for each object. With this many, some are put
/// together.
const MANY: usize = 32;
/// Call it after a pack was saved.
pub(crate) fn watch(tx: &mut Tx, repo: &Repo) -> Result<(), Fault> {
    let new = ToTidy { repo: repo.id.clone() };
    tx.as_system("how the code is kept is not theirs to decide", |tx| {
        let many = tx.list::<Pack>(&(&repo.id,), None, MANY)?.items.len() == MANY;
        if many { tx.put(&new) } else { Ok(()) }
    })
}
/// Where a repository's packs and their indexes are in the file store, both as Git keeps them.
pub fn kept(v: &View, repo: &str) -> Result<Vec<(String, String)>, Fault> {
    let all = v.list::<Pack>(&(repo,), None, usize::MAX)?.items;
    Ok(all.into_iter().map(|p| (p.hash, p.index)).collect())
}
/// Which packs of which repository to put together next.
pub fn untidy(v: &View) -> Result<Option<(Repo, Vec<Pack>)>, Fault> {
    v.as_system("how the code is kept says nothing about what is in it", |v| {
        let Some(next) = v.list::<ToTidy>(&(), None, 1)?.items.pop() else { return Ok(None) };
        let Some(repo) = v.get::<Repo>(&next.repo)? else { return Ok(None) };
        Ok(Some((repo, together(v.list::<Pack>(&(&next.repo,), None, usize::MAX)?.items))))
    })
}
/// The small ones, so that each of those left has at least twice as many objects as all after it.
/// So there are few, and an object is packed again only a few times however often someone pushes.
fn together(mut all: Vec<Pack>) -> Vec<Pack> {
    all.sort_by_key(|p| std::cmp::Reverse(p.objects));
    let mut rest: u64 = all.iter().map(|p| p.objects).sum();
    let keep = all.iter().take_while(|p| {
        rest -= p.objects;
        p.objects >= 2 * rest
    });
    let small = all.split_off(keep.count());
    if small.len() > 1 { small } else { vec![] }
}
/// Puts one pack in the place of several that have the same objects between them.
pub fn tidied(tx: &mut Tx, repo: &str, old: &[Pack], new: Option<Pack>) -> Result<(), Fault> {
    if let Some(t) = tx.get::<ToTidy>(&repo.to_owned())? {
        tx.remove(&t)?;
    }
    let Some(new) = new else { return Ok(()) };
    let now: BTreeSet<String> =
        tx.list::<Pack>(&(repo,), None, usize::MAX)?.items.into_iter().map(|p| p.hash).collect();
    // Another server did it first, or the repository is gone.
    if old.is_empty() || !old.iter().all(|p| now.contains(&p.hash)) {
        return Ok(());
    }
    // Looked through for credentials only as far as each of them was.
    let mut looked = u64::MAX;
    for p in old {
        let Some(p) = tx.get::<Pack>(&p.key())? else { continue };
        looked = looked.min(p.looked);
        tx.remove(&p)?;
    }
    tx.put(&Pack { looked, ..new })
}
/// Removes the mark of a repository that is gone.
pub(crate) fn forget(tx: &mut Tx, repo: &str, _: usize) -> Result<usize, Fault> {
    let Some(t) = tx.get::<ToTidy>(&repo.to_owned())? else { return Ok(0) };
    tx.remove(&t)?;
    Ok(1)
}

/// A repository's code as it is at one position of the log. Give it to the functions of the
/// `objects` crate.
pub struct Reader {
    packs: Arc<Packs>,
    open: Vec<(Arc<str>, Open)>,
}
impl Reader {
    pub fn open(v: &View, repo: &str) -> Result<Self, Fault> {
        let packs = Arc::clone(v.service::<Arc<Packs>>()?);
        let mut open: Vec<(u64, Arc<str>, Open)> = Vec::new();
        for p in v.list::<Pack>(&(repo,), None, usize::MAX)?.items {
            open.push((p.objects, Arc::from(p.hash.as_str()), packs.open(&p)?));
        }
        // Most of the code is in the largest pack, so that is the first place to look.
        open.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        Ok(Reader { packs, open: open.into_iter().map(|(_, h, o)| (h, o)).collect() })
    }
    /// The objects whose identifiers start with some digits, up to `limit`.
    pub fn starting(&self, digits: &str, limit: usize) -> Result<Vec<Oid>, Fault> {
        let fill = |c: &str| format!("{digits}{}", c.repeat(40_usize.saturating_sub(digits.len()))).parse::<Oid>();
        let (Ok(from), Ok(to)) = (fill("0"), fill("f")) else { return Ok(Vec::new()) };
        let mut found = Vec::new();
        for (_, p) in &self.open {
            found.extend(p.between(from, to, limit).map_err(fault)?);
        }
        found.sort();
        found.dedup();
        found.truncate(limit);
        Ok(found)
    }
    pub fn kind(&self, id: Oid) -> Result<Option<Kind>, Fault> {
        Ok(self.header(id).map_err(fault)?.map(|h| h.0))
    }
}
impl Source for Reader {
    fn object(&self, id: Oid) -> objects::Result<Option<Object>> {
        for (hash, p) in &self.open {
            let Some(at) = p.find(id)? else { continue };
            let key = (Arc::clone(hash), at);
            if let Some(o) = lock(&self.packs.read).get(&key, size_of) {
                return Ok(Some((*o).clone()));
            }
            let o = p.read(at)?;
            if o.data.len() <= REMEMBERED {
                let o = Arc::new(o.clone());
                let size = size_of(&o);
                lock(&self.packs.read).put(key, o, size);
            }
            return Ok(Some(o));
        }
        Ok(None)
    }
    fn header(&self, id: Oid) -> objects::Result<Option<(Kind, u64)>> {
        for (_, p) in &self.open {
            if let Some(at) = p.find(id)? {
                return p.header(at).map(Some);
            }
        }
        Ok(None)
    }
}
