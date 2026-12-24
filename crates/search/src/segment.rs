//! One part of the index, written once.
//!
//! ```text
//! "PLSEG001"
//! files     for each: 20 bytes identifier, 1 byte whether its text is in the index,
//!           path, then what it defines: name and what the caller said about it
//! places    for each file, where it begins
//! lists     for each three letters, the files that have them, as distances: in their text, in a name
//!           they define, or in their path
//! letters   for each three letters, in order: the letters, where its list begins, how many are in it
//! names     for each name defined, in order: a number made from it, and the file
//! end       where each of these begins, and how many there are
//! ```

use crate::plan::{Of, letters_of};
use crate::{Plan, low, three};
use objects::pack::Bytes;
use objects::{Damaged, Oid, Result};
use std::collections::{BTreeMap, BTreeSet};

const MAGIC: &[u8; 8] = b"PLSEG001";
const END: u64 = 8 * 8;

/// Something a file defines, with whatever the caller wants to remember about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub about: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub path: String,
    pub id: Oid,
    /// Its text is in the index. Otherwise it is found by its path only.
    pub text: bool,
    pub names: Vec<Named>,
}

fn number(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}
fn bytes(out: &mut Vec<u8>, b: &[u8]) {
    number(out, b.len() as u64);
    out.extend(b);
}
/// Reads what the functions above wrote.
struct Reader<'a>(&'a [u8]);
fn damaged() -> Damaged {
    Damaged::new("a part of the search index is cut short")
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n).ok_or_else(damaged)?;
        self.0 = b;
        Ok(a)
    }
    fn number(&mut self) -> Result<u64> {
        let mut n = 0;
        for shift in (0..64).step_by(7) {
            let b = self.take(1)?[0];
            n |= u64::from(b & 0x7f) << shift;
            if b < 0x80 {
                return Ok(n);
            }
        }
        Err(damaged())
    }
    fn bytes(&mut self) -> Result<&'a [u8]> {
        let n = usize::try_from(self.number()?).map_err(|_| damaged())?;
        self.take(n)
    }
    fn text(&mut self) -> Result<String> {
        Ok(String::from_utf8_lossy(self.bytes()?).into_owned())
    }
}

/// A number for a name, the same for every way to write it in large and small letters.
fn number_of(name: &str) -> u32 {
    name.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(low(b))).wrapping_mul(0x0100_0193))
}

/// Gathers files for a segment.
#[derive(Default)]
pub struct Builder {
    docs: Vec<Doc>,
    lists: BTreeMap<u32, Vec<u32>>,
    /// Bytes of text so far.
    pub size: usize,
}
impl Builder {
    pub fn count(&self) -> usize {
        self.docs.len()
    }
    /// Adds a file. Without text, only its path can be found.
    pub fn add(&mut self, path: &str, id: Oid, text: Option<&[u8]>, names: Vec<Named>) {
        let n = self.docs.len() as u32;
        let mut all: Vec<u32> = letters_of(Of::Path, path).collect();
        all.extend(names.iter().flat_map(|x| letters_of(Of::Names, &x.name)));
        if let Some(t) = text {
            self.size += t.len();
            all.extend(t.windows(3).filter(|w| w.iter().all(u8::is_ascii)).map(three));
        }
        all.sort_unstable();
        all.dedup();
        for x in all {
            self.lists.entry(x).or_default().push(n);
        }
        self.docs.push(Doc { path: path.into(), id, text: text.is_some(), names });
    }
    pub fn finish(self) -> Vec<u8> {
        let lists = self.lists.into_iter();
        write(&self.docs, lists)
    }
}

fn write(docs: &[Doc], lists: impl Iterator<Item = (u32, Vec<u32>)>) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    let mut places = Vec::new();
    let mut names: Vec<(u32, u32)> = Vec::new();
    for (n, d) in docs.iter().enumerate() {
        places.push(out.len() as u64);
        out.extend(d.id.0);
        out.push(u8::from(d.text));
        bytes(&mut out, d.path.as_bytes());
        number(&mut out, d.names.len() as u64);
        for x in &d.names {
            bytes(&mut out, x.name.as_bytes());
            bytes(&mut out, &x.about);
            names.push((number_of(&x.name), n as u32));
        }
    }
    places.push(out.len() as u64);
    let at_places = out.len() as u64;
    out.extend(places.iter().flat_map(|p| p.to_le_bytes()));
    let mut letters = Vec::new();
    for (x, list) in lists {
        letters.push((x, out.len() as u64, list.len() as u32));
        let mut last = 0;
        for d in list {
            number(&mut out, u64::from(d - last));
            last = d;
        }
    }
    let at_letters = out.len() as u64;
    for (x, at, n) in &letters {
        out.extend(x.to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend(n.to_le_bytes());
    }
    names.sort_unstable();
    names.dedup();
    let at_names = out.len() as u64;
    for (h, d) in &names {
        out.extend(h.to_le_bytes());
        out.extend(d.to_le_bytes());
    }
    let end = [at_places, docs.len() as u64, at_letters, letters.len() as u64, at_names, names.len() as u64, 0, 0];
    out.extend(end.iter().flat_map(|n| n.to_le_bytes()));
    out
}

/// A segment that is open. It reads only what is asked for.
pub struct Segment<B> {
    from: B,
    places: u64,
    count: u32,
    letters: u64,
    letter_count: u64,
    names: u64,
    name_count: u64,
}
fn le32(b: &[u8]) -> u32 {
    b.iter().take(4).rev().fold(0, |n, b| n << 8 | u32::from(*b))
}
fn le64(b: &[u8]) -> u64 {
    b.iter().take(8).rev().fold(0, |n, b| n << 8 | u64::from(*b))
}
/// The most that is read at once to find something in a sorted list.
const NEAR: u64 = 256;

impl<B: Bytes> Segment<B> {
    pub fn open(from: B) -> Result<Self> {
        let size = from.size();
        let mut s = Segment { from, places: 0, count: 0, letters: 0, letter_count: 0, names: 0, name_count: 0 };
        if size < END + 8 || s.read(0, 8)? != MAGIC {
            return Err(Damaged::new("this is not a part of the search index"));
        }
        let end = s.read(size - END, END)?;
        let n: Vec<u64> = end.chunks(8).map(le64).collect();
        let [places, count, letters, letter_count, names, name_count, ..] = n[..] else { return Err(damaged()) };
        let fits =
            |at: u64, n: u64, each: u64| n.checked_mul(each).and_then(|l| l.checked_add(at)).is_some_and(|e| e <= size);
        if !fits(places, count.saturating_add(1), 8) || !fits(letters, letter_count, 16) || !fits(names, name_count, 8)
        {
            return Err(damaged());
        }
        s.count = u32::try_from(count).map_err(|_| damaged())?;
        (s.places, s.letters, s.letter_count, s.names, s.name_count) =
            (places, letters, letter_count, names, name_count);
        Ok(s)
    }
    fn read(&self, at: u64, n: u64) -> Result<Vec<u8>> {
        // Asked first, because room for what a damaged length says could be more than there is.
        if at.checked_add(n).is_none_or(|end| end > self.from.size()) {
            return Err(damaged());
        }
        let mut out = vec![0; usize::try_from(n).map_err(|_| damaged())?];
        let mut done = 0;
        while done < out.len() {
            let got = self
                .from
                .read_at(at + done as u64, &mut out[done..])
                .map_err(|e| Damaged { what: e.to_string(), unreachable: true })?;
            if got == 0 {
                return Err(damaged());
            }
            done += got;
        }
        Ok(out)
    }
    /// How many files it has.
    pub fn count(&self) -> u32 {
        self.count
    }
    pub fn doc(&self, n: u32) -> Result<Doc> {
        let p = self.read(self.places + u64::from(n) * 8, 16)?;
        let (from, to) = (le64(&p), le64(&p[8..]));
        parse(&mut Reader(&self.read(from, to.checked_sub(from).ok_or_else(damaged)?)?))
    }
    /// Some files, by their numbers in order. Those that are close together are read together.
    pub fn some(&self, all: &[u32]) -> Result<Vec<Doc>> {
        const CLOSE: usize = 16;
        let (Some(&first), Some(&last)) = (all.first(), all.last()) else { return Ok(vec![]) };
        let across = (last.checked_sub(first).ok_or_else(damaged)?) as usize + 1;
        if last >= self.count {
            return Err(damaged());
        }
        if across > all.len() * CLOSE {
            return all.iter().map(|n| self.doc(*n)).collect();
        }
        let places = self.read(self.places + u64::from(first) * 8, (across as u64 + 1) * 8)?;
        let begin = le64(&places);
        let end = le64(&places[across * 8..]).min(self.places);
        let data = self.read(begin, end.checked_sub(begin).ok_or_else(damaged)?)?;
        let one = |n: &u32| {
            let from = le64(places.get((n - first) as usize * 8..).ok_or_else(damaged)?).checked_sub(begin);
            let from = from.and_then(|f| usize::try_from(f).ok()).ok_or_else(damaged)?;
            parse(&mut Reader(data.get(from..).ok_or_else(damaged)?))
        };
        // Numbers out of order would have no place in what was read.
        if !all.is_sorted() {
            return Err(damaged());
        }
        all.iter().map(one).collect()
    }
    /// All files, in the order they were added.
    pub fn docs(&self) -> Result<Vec<Doc>> {
        let all = self.read(8, self.places.checked_sub(8).ok_or_else(damaged)?)?;
        let mut r = Reader(&all);
        (0..self.count).map(|_| parse(&mut r)).collect()
    }
    /// The first of `n` entries of `each` bytes at `at` that is not before `key`.
    fn first(&self, at: u64, n: u64, each: u64, key: u32) -> Result<(u64, Vec<u8>)> {
        let (mut low, mut high) = (0, n);
        while high - low > NEAR {
            let middle = low + (high - low) / 2;
            if le32(&self.read(at + middle * each, 4)?) < key { low = middle } else { high = middle }
        }
        let near = self.read(at + low * each, (n - low).min(NEAR + 1) * each)?;
        let skip = near.chunks(each as usize).take_while(|c| le32(c) < key).count() as u64;
        Ok((low + skip, near[(skip * each) as usize..].to_vec()))
    }
    fn list(&self, letters: u32) -> Result<Vec<u32>> {
        let (_, near) = self.first(self.letters, self.letter_count, 16, letters)?;
        let Some(e) = near.get(..16).filter(|e| le32(e) == letters) else { return Ok(vec![]) };
        let (at, n) = (le64(&e[4..]), le32(&e[12..]));
        if n > self.count {
            return Err(damaged());
        }
        // No distance takes more than five bytes.
        let bytes = self.read(at, (u64::from(n) * 5).min(self.letters.saturating_sub(at)))?;
        let mut r = Reader(&bytes);
        let mut last = 0;
        (0..n)
            .map(|_| {
                last = r.number().map(|n| (n as u32).wrapping_add(last))?;
                Ok(last)
            })
            .collect()
    }
    /// The files that can match, in order. All files with text for [`Plan::Any`].
    pub fn matching(&self, p: &Plan) -> Result<Vec<u32>> {
        Ok(match p {
            Plan::Any => (0..self.count).collect(),
            Plan::Three(x) => self.list(*x)?,
            Plan::One(all) => {
                let mut out = BTreeSet::new();
                for p in all {
                    out.extend(self.matching(p)?);
                }
                out.into_iter().collect()
            }
            Plan::All(all) => {
                let mut left: Option<Vec<u32>> = None;
                for p in all {
                    let next = self.matching(p)?;
                    left = Some(match left {
                        None => next,
                        Some(l) => l.into_iter().filter(|d| next.binary_search(d).is_ok()).collect(),
                    });
                    if left.as_ref().is_some_and(Vec::is_empty) {
                        break;
                    }
                }
                left.unwrap_or_default()
            }
        })
    }
    /// Files that define this name, whatever its letters' size. A few others may be among them.
    pub fn defining(&self, name: &str) -> Result<Vec<u32>> {
        let key = number_of(name);
        let (mut at, mut near) = self.first(self.names, self.name_count, 8, key)?;
        let mut out = Vec::new();
        loop {
            for e in near.chunks_exact(8) {
                if le32(e) != key {
                    return Ok(out);
                }
                out.push(le32(&e[4..]));
                at += 1;
            }
            let more = (self.name_count - at).min(NEAR);
            if more == 0 {
                return Ok(out);
            }
            near = self.read(self.names + at * 8, more * 8)?;
        }
    }
}
fn parse(r: &mut Reader) -> Result<Doc> {
    let id = Oid(r.take(20)?.try_into().map_err(|_| damaged())?);
    let text = r.take(1)?[0] == 1;
    let path = r.text()?;
    let n = r.number()?;
    let names = (0..n).map(|_| Ok(Named { name: r.text()?, about: r.bytes()?.to_vec() })).collect::<Result<_>>()?;
    Ok(Doc { path, id, text, names })
}

/// One segment with what is in several, except files that `keep` says no to: it is given which
/// segment and which file. The files need not be read again.
pub fn merge<B: Bytes>(all: &[&Segment<B>], keep: impl Fn(usize, &Doc) -> bool) -> Result<Vec<u8>> {
    let mut docs = Vec::new();
    let mut open = Vec::new();
    for (i, s) in all.iter().enumerate() {
        let mut moved = Vec::new();
        for d in s.docs()? {
            let stays = keep(i, &d);
            moved.push(stays.then_some(docs.len() as u32));
            if stays {
                docs.push(d);
            }
        }
        let table = s.read(s.letters, s.letter_count * 16)?;
        let blob = s.read(s.places, s.letters.checked_sub(s.places).ok_or_else(damaged)?)?;
        open.push(Lists { begin: s.places, table, blob, moved, at: 0 });
    }
    // One list after another, because all of them together take a lot of memory.
    let mut wrong = None;
    let lists = std::iter::from_fn(|| {
        let x = open.iter().filter_map(Lists::letters).min()?;
        let mut list = Vec::new();
        for l in open.iter_mut().filter(|l| l.letters() == Some(x)) {
            if let Err(e) = l.next(&mut list) {
                wrong = Some(e);
                return None;
            }
        }
        Some((x, list))
    });
    let out = write(&docs, lists.filter(|l| !l.1.is_empty()));
    wrong.map_or(Ok(out), Err)
}
/// The lists of a segment that is put together with others.
struct Lists {
    begin: u64,
    table: Vec<u8>,
    blob: Vec<u8>,
    /// The new number of each file that stays.
    moved: Vec<Option<u32>>,
    at: usize,
}
impl Lists {
    fn letters(&self) -> Option<u32> {
        self.table.get(self.at..self.at + 16).map(le32)
    }
    /// Adds the files of the next list, by their new numbers.
    fn next(&mut self, to: &mut Vec<u32>) -> Result<()> {
        let e = self.table.get(self.at..self.at + 16).ok_or_else(damaged)?;
        self.at += 16;
        let (at, n) = (le64(&e[4..]), le32(&e[12..]));
        let from = at.checked_sub(self.begin).and_then(|a| usize::try_from(a).ok()).ok_or_else(damaged)?;
        let mut r = Reader(self.blob.get(from..).ok_or_else(damaged)?);
        let mut last = 0;
        for _ in 0..n {
            last = r.number().map(|n| (n as u32).wrapping_add(last))?;
            to.extend(self.moved.get(last as usize).copied().flatten());
        }
        Ok(())
    }
}
