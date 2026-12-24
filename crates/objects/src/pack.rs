//! Git's pack files and their indexes: `gitformat-pack`, version 2 of both, with SHA-1.

use crate::{Damaged, Kind, Object, Oid, Result};
use flate2::Compression;
use flate2::bufread::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufReader, Read, Write};
use std::sync::Arc;

/// Bytes that can be read from any point.
pub trait Bytes: Send + Sync {
    fn size(&self) -> u64;
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize>;
}
impl Bytes for std::fs::File {
    fn size(&self) -> u64 {
        self.metadata().map_or(0, |m| m.len())
    }
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        std::os::unix::fs::FileExt::read_at(self, into, at)
    }
}
impl Bytes for Vec<u8> {
    fn size(&self) -> u64 {
        self.len() as u64
    }
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        let from = usize::try_from(at).unwrap_or(usize::MAX).min(self.len());
        let n = into.len().min(self.len() - from);
        into[..n].copy_from_slice(&self[from..from + n]);
        Ok(n)
    }
}
impl From<io::Error> for Damaged {
    fn from(e: io::Error) -> Self {
        // Unpacking reports nonsense in these ways. Anything else is the storage.
        let nonsense = [io::ErrorKind::InvalidData, io::ErrorKind::InvalidInput, io::ErrorKind::UnexpectedEof];
        Damaged { what: format!("a pack could not be read: {e}"), unreachable: !nonsense.contains(&e.kind()) }
    }
}
fn exactly(b: &dyn Bytes, mut at: u64, mut into: &mut [u8]) -> Result<()> {
    while !into.is_empty() {
        let n = b.read_at(at, into)?;
        if n == 0 {
            return Err(Damaged::new("a pack or its index is cut short"));
        }
        at += n as u64;
        into = &mut into[n..];
    }
    Ok(())
}

/// A pack and its index, ready to be kept.
pub struct Written {
    pub pack: Vec<u8>,
    pub index: Vec<u8>,
    pub objects: u64,
}

/// Packs objects, each one once and whole. For the few that an edit or a merge makes. What `git`
/// packs is smaller.
pub fn write(objects: &[Object]) -> Result<Written> {
    let once: BTreeMap<Oid, &Object> = objects.iter().map(|o| (o.id(), o)).collect();
    let n = u32::try_from(once.len()).map_err(|_| Damaged::new("too many objects for one pack"))?;
    let mut pack = [&b"PACK\0\0\0\x02"[..], &n.to_be_bytes()].concat();
    let mut table = Vec::new();
    for (id, o) in once {
        let at = pack.len();
        let kind = match o.kind {
            Kind::Commit => 1,
            Kind::Tree => 2,
            Kind::Blob => 3,
            Kind::Tag => 4,
        };
        let mut size = o.data.len();
        let mut byte = (kind << 4) | (size & 15) as u8;
        size >>= 4;
        while size > 0 {
            pack.push(byte | 0x80);
            byte = (size & 127) as u8;
            size >>= 7;
        }
        pack.push(byte);
        let mut z = ZlibEncoder::new(pack, Compression::default());
        z.write_all(&o.data)?;
        pack = z.finish()?;
        table.push((id, crc32fast::hash(&pack[at..]), at as u64));
    }
    let sum: [u8; 20] = Sha1::digest(&pack).into();
    pack.extend(sum);
    // Already in the order of the identifiers.
    let mut index = b"\xfftOc\0\0\0\x02".to_vec();
    for first in 0..=255u8 {
        let below = table.partition_point(|(id, ..)| id.0[0] <= first);
        index.extend(u32::try_from(below).unwrap_or(u32::MAX).to_be_bytes());
    }
    table.iter().for_each(|(id, ..)| index.extend(id.0));
    table.iter().for_each(|(_, crc, _)| index.extend(crc.to_be_bytes()));
    let mut large = Vec::new();
    for (.., at) in &table {
        match u32::try_from(*at).ok().filter(|a| a >> 31 == 0) {
            Some(a) => index.extend(a.to_be_bytes()),
            None => {
                index.extend((0x8000_0000 | u32::try_from(large.len()).unwrap_or(0)).to_be_bytes());
                large.push(*at);
            }
        }
    }
    large.iter().for_each(|at| index.extend(at.to_be_bytes()));
    index.extend(sum);
    let all: [u8; 20] = Sha1::digest(&index).into();
    index.extend(all);
    Ok(Written { pack, index, objects: u64::from(n) })
}

/// Reads one object after another out of a pack that is somewhere else.
pub struct Pack<B> {
    pack: B,
    index: B,
    /// How many objects have an identifier whose first byte is at most this.
    below: Vec<u32>,
}

/// How deep a chain of differences may be. Git itself makes them at most 4,095 deep.
const DEEPEST: usize = 5000;
const TABLE: u64 = 8 + 256 * 4;

enum Stored {
    Whole(Kind),
    FromOffset(u64),
    From(Oid),
}

impl<B: Bytes> Pack<B> {
    pub fn open(pack: B, index: B) -> Result<Self> {
        let mut head = vec![0; TABLE as usize];
        exactly(&index, 0, &mut head)?;
        if !head.starts_with(b"\xfftOc\0\0\0\x02") {
            return Err(Damaged::new("not an index of version 2"));
        }
        let below: Vec<u32> = head[8..].chunks_exact(4).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]])).collect();
        if below.windows(2).any(|w| w[0] > w[1]) {
            return Err(Damaged::new("an index out of order"));
        }
        // Each object takes 28 bytes. Memory is asked for by this count, so it has to be true.
        if index.size() < TABLE + u64::from(below.last().copied().unwrap_or(0)) * 28 {
            return Err(Damaged::new("an index that is cut short"));
        }
        Ok(Pack { pack, index, below })
    }
    pub fn count(&self) -> u32 {
        self.below[255]
    }
    fn ids(&self, from: u32, to: u32) -> Result<Vec<Oid>> {
        let mut b = vec![0; (to - from) as usize * 20];
        exactly(&self.index, TABLE + u64::from(from) * 20, &mut b)?;
        Ok(b.chunks_exact(20).filter_map(Oid::from_slice).collect())
    }
    /// Every identifier, in order.
    pub fn all(&self) -> Result<Vec<Oid>> {
        self.ids(0, self.count())
    }
    /// Those from `from` to `to`, both included, up to `limit`.
    pub fn between(&self, from: Oid, to: Oid, limit: usize) -> Result<Vec<Oid>> {
        let start = self.place(from)?.unwrap_or_else(|n| n);
        let end = start.saturating_add(u32::try_from(limit).unwrap_or(u32::MAX)).min(self.count());
        let mut found = self.ids(start, end)?;
        found.retain(|id| *id <= to);
        Ok(found)
    }
    /// The position of an identifier, or where it would be.
    fn place(&self, id: Oid) -> Result<std::result::Result<u32, u32>> {
        let first = usize::from(id.0[0]);
        let (mut low, mut high) = (if first == 0 { 0 } else { self.below[first - 1] }, self.below[first]);
        // Few enough to read at once.
        while high - low > 200 {
            let middle = low + (high - low) / 2;
            match self.ids(middle, middle + 1)?.first() {
                Some(m) if *m <= id => low = middle,
                _ => high = middle,
            }
        }
        let part = self.ids(low, high)?;
        let add = |n: usize| low + u32::try_from(n).unwrap_or(0);
        Ok(part.binary_search(&id).map(add).map_err(add))
    }
    /// Where in the pack an object is.
    pub fn find(&self, id: Oid) -> Result<Option<u64>> {
        let Ok(n) = self.place(id)? else { return Ok(None) };
        let count = u64::from(self.count());
        let mut b = [0; 4];
        exactly(&self.index, TABLE + count * 24 + u64::from(n) * 4, &mut b)?;
        let at = u32::from_be_bytes(b);
        if at >> 31 == 0 {
            return Ok(Some(u64::from(at)));
        }
        let mut b = [0; 8];
        exactly(&self.index, TABLE + count * 28 + u64::from(at & 0x7fff_ffff) * 8, &mut b)?;
        Ok(Some(u64::from_be_bytes(b)))
    }

    /// Where each object is, in the order they are stored.
    pub fn places(&self) -> Result<Vec<u64>> {
        let count = self.count() as usize;
        let mut b = vec![0; count * 4];
        exactly(&self.index, TABLE + count as u64 * 24, &mut b)?;
        let mut out: Vec<u64> =
            b.chunks_exact(4).map(|c| u64::from(u32::from_be_bytes([c[0], c[1], c[2], c[3]]))).collect();
        for at in out.iter_mut().filter(|at| **at >> 31 != 0) {
            let mut b = [0; 8];
            exactly(&self.index, TABLE + count as u64 * 28 + (*at & 0x7fff_ffff) * 8, &mut b)?;
            *at = u64::from_be_bytes(b);
        }
        out.sort_unstable();
        Ok(out)
    }
    /// For reading many objects, best in the order they are stored.
    pub fn in_turn(&self) -> InTurn<'_, B> {
        InTurn { pack: self, new: BTreeMap::new(), old: BTreeMap::new(), filled: 0 }
    }

    /// Reads the head of what is stored at `at`: what it is, its size, and where its data starts.
    fn head(&self, at: u64) -> Result<(Stored, u64, u64)> {
        let mut b = [0; 48];
        let n = self.pack.read_at(at, &mut b)?;
        let mut rest = b[..n].iter().copied();
        let mut next = || rest.next().ok_or_else(|| Damaged::new("a pack is cut short"));
        let first = next()?;
        let mut size = u64::from(first & 15);
        let (mut shift, mut byte, mut used) = (4, first, 1);
        while byte & 0x80 != 0 {
            byte = next()?;
            used += 1;
            if shift > 57 {
                return Err(Damaged::new("an object of impossible size"));
            }
            size |= u64::from(byte & 127) << shift;
            shift += 7;
        }
        let stored = match (first >> 4) & 7 {
            1 => Stored::Whole(Kind::Commit),
            2 => Stored::Whole(Kind::Tree),
            3 => Stored::Whole(Kind::Blob),
            4 => Stored::Whole(Kind::Tag),
            6 => {
                let mut byte = next()?;
                used += 1;
                let mut back = u64::from(byte & 127);
                while byte & 0x80 != 0 {
                    byte = next()?;
                    used += 1;
                    if back >> 50 != 0 {
                        return Err(Damaged::new("an object built on something outside its pack"));
                    }
                    back = ((back + 1) << 7) | u64::from(byte & 127);
                }
                let base = at.checked_sub(back).filter(|_| back > 0);
                Stored::FromOffset(base.ok_or_else(|| Damaged::new("an object built on something outside its pack"))?)
            }
            7 => {
                let mut id = [0; 20];
                for i in &mut id {
                    *i = next()?;
                }
                used += 20;
                Stored::From(Oid(id))
            }
            _ => return Err(Damaged::new("an unknown kind of object in a pack")),
        };
        Ok((stored, size, at + used))
    }
    fn inflate(&self, at: u64, size: u64) -> Result<Vec<u8>> {
        // What a pack says about a size is not believed before there is as much data.
        let mut out = Vec::with_capacity(usize::try_from(size).unwrap_or(usize::MAX).min(1 << 20));
        self.unpack(at).take(size + 1).read_to_end(&mut out)?;
        if out.len() as u64 == size {
            Ok(out)
        } else {
            Err(Damaged::new("an object of another size than its pack says"))
        }
    }
    fn unpack(&self, at: u64) -> ZlibDecoder<BufReader<At<'_, B>>> {
        ZlibDecoder::new(BufReader::with_capacity(4096, At { bytes: &self.pack, at }))
    }
    fn base(&self, stored: Stored) -> Result<Result<Kind, u64>> {
        Ok(match stored {
            Stored::Whole(k) => Ok(k),
            Stored::FromOffset(at) => Err(at),
            Stored::From(id) => {
                Err(self.find(id)?.ok_or_else(|| Damaged::new("an object built on something outside its pack"))?)
            }
        })
    }

    pub fn read(&self, at: u64) -> Result<Object> {
        let mut changes = Vec::new();
        let mut at = at;
        let (kind, mut data) = loop {
            let (stored, size, start) = self.head(at)?;
            let bytes = self.inflate(start, size)?;
            match self.base(stored)? {
                Ok(kind) => break (kind, bytes),
                Err(base) => {
                    changes.push(bytes);
                    at = base;
                }
            }
            if changes.len() > DEEPEST {
                return Err(Damaged::new("an object built on itself"));
            }
        };
        while let Some(c) = changes.pop() {
            data = apply(&data, &c)?;
        }
        Ok(Object { kind, data })
    }

    /// What is at `at` and its size, without unpacking it.
    pub fn header(&self, at: u64) -> Result<(Kind, u64)> {
        let mut at = at;
        let mut size = None;
        for _ in 0..DEEPEST {
            let (stored, stored_size, start) = self.head(at)?;
            let base = self.base(stored)?;
            if size.is_none() {
                size = Some(match base {
                    Ok(_) => stored_size,
                    Err(_) => {
                        let mut b = Vec::new();
                        self.unpack(start).take(24).read_to_end(&mut b)?;
                        let mut b = b.as_slice();
                        number(&mut b)?;
                        number(&mut b)?
                    }
                });
            }
            match base {
                Ok(kind) => return Ok((kind, size.unwrap_or_default())),
                Err(base) => at = base,
            }
        }
        Err(Damaged::new("an object built on itself"))
    }
}

/// How many bytes to remember of what was read lately.
const LATELY: usize = 64 << 20;
type Kept = BTreeMap<u64, Arc<Object>>;
/// Reads many objects, and remembers those that others are likely to be built on.
pub struct InTurn<'a, B> {
    pack: &'a Pack<B>,
    new: Kept,
    old: Kept,
    filled: usize,
}
impl<B: Bytes> InTurn<'_, B> {
    fn keep(&mut self, at: u64, o: &Arc<Object>) {
        self.filled += o.data.len() + 100;
        if self.filled > LATELY {
            self.old = std::mem::take(&mut self.new);
            self.filled = o.data.len() + 100;
        }
        self.new.insert(at, o.clone());
    }
    /// The same as [`Pack::read`] gives.
    pub fn read(&mut self, at: u64) -> Result<Arc<Object>> {
        let mut changes = Vec::new();
        let mut next = at;
        let mut o = loop {
            if let Some(o) = self.new.get(&next).or_else(|| self.old.get(&next)) {
                break o.clone();
            }
            let (stored, size, start) = self.pack.head(next)?;
            let data = self.pack.inflate(start, size)?;
            match self.pack.base(stored)? {
                Ok(kind) => {
                    let o = Arc::new(Object { kind, data });
                    self.keep(next, &o);
                    break o;
                }
                Err(base) => {
                    changes.push((next, data));
                    next = base;
                }
            }
            if changes.len() > DEEPEST {
                return Err(Damaged::new("an object built on itself"));
            }
        };
        while let Some((at, c)) = changes.pop() {
            o = Arc::new(Object { kind: o.kind, data: apply(&o.data, &c)? });
            self.keep(at, &o);
        }
        Ok(o)
    }
    /// Everything at these places except folders and what is larger than `most`.
    pub fn each(&mut self, places: &[u64], most: u64, mut f: impl FnMut(&Object)) -> Result<()> {
        for at in places {
            let (stored, size, _) = self.pack.head(*at)?;
            let wanted = match stored {
                Stored::Whole(kind) => kind != Kind::Tree && size <= most,
                _ => {
                    let (kind, size) = self.pack.header(*at)?;
                    kind != Kind::Tree && size <= most
                }
            };
            if wanted {
                f(self.read(*at)?.as_ref());
            }
        }
        Ok(())
    }
}

struct At<'a, B> {
    bytes: &'a B,
    at: u64,
}
impl<B: Bytes> Read for At<'_, B> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let n = self.bytes.read_at(self.at, into)?;
        self.at += n as u64;
        Ok(n)
    }
}

fn number(b: &mut &[u8]) -> Result<u64> {
    let (mut n, mut shift) = (0, 0);
    loop {
        let (first, rest) = b.split_first().ok_or_else(|| Damaged::new("a difference is cut short"))?;
        *b = rest;
        if shift > 57 {
            return Err(Damaged::new("an object of impossible size"));
        }
        n |= u64::from(first & 127) << shift;
        shift += 7;
        if first & 0x80 == 0 {
            return Ok(n);
        }
    }
}

/// Rebuilds an object from the one it was stored as a difference to.
fn apply(base: &[u8], mut change: &[u8]) -> Result<Vec<u8>> {
    let bad = || Damaged::new("a difference that does not fit what it is based on");
    if number(&mut change)? != base.len() as u64 {
        return Err(bad());
    }
    let size = usize::try_from(number(&mut change)?).map_err(|_| bad())?;
    let mut out = Vec::with_capacity(size.min(1 << 24));
    while let Some((op, rest)) = change.split_first() {
        change = rest;
        let mut byte = |wanted: bool| -> Result<usize> {
            if !wanted {
                return Ok(0);
            }
            let (b, rest) = change.split_first().ok_or_else(bad)?;
            change = rest;
            Ok(usize::from(*b))
        };
        if op & 0x80 != 0 {
            let (mut from, mut n) = (0, 0);
            for i in 0..4 {
                from |= byte(op >> i & 1 != 0)? << (8 * i);
            }
            for i in 0..3 {
                n |= byte(op >> (4 + i) & 1 != 0)? << (8 * i);
            }
            let n = if n == 0 { 0x10000 } else { n };
            out.extend(base.get(from..from + n).ok_or_else(bad)?);
        } else {
            let n = usize::from(*op);
            if n == 0 || change.len() < n {
                return Err(bad());
            }
            out.extend(&change[..n]);
            change = &change[n..];
        }
        if out.len() > size {
            return Err(bad());
        }
    }
    if out.len() == size { Ok(out) } else { Err(bad()) }
}

/// The identifiers of everything these objects refer to.
pub fn refers_to(o: &Object) -> Result<BTreeSet<Oid>> {
    Ok(match o.kind {
        Kind::Blob => BTreeSet::new(),
        Kind::Tag => [o.tag()?.target].into(),
        Kind::Commit => {
            let c = o.commit()?;
            c.parents.into_iter().chain([c.tree]).collect()
        }
        Kind::Tree => o.tree()?.into_iter().filter(|e| e.mode != crate::Mode::Submodule).map(|e| e.id).collect(),
    })
}
