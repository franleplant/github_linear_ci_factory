//! An archive in the tar format (POSIX.1-1988 ustar, with pax headers where a name is long or a
//! file is large), which every system can open. It is never kept as a whole. Any part of it can be
//! worked out from the list of its files, so an interrupted download goes on where it stopped.

use super::model::Entry;
use ::files::store::{Contents, Files};
use std::io;
use std::sync::{Arc, Mutex, PoisonError};

const BLOCK: u64 = 512;

fn padded(size: u64) -> u64 {
    size.div_ceil(BLOCK) * BLOCK
}

/// The most a header can say in 11 octal digits.
const LARGEST: u64 = 0o777_7777_7777;

fn header(name: &str, size: u64, at: u64, kind: u8) -> [u8; 512] {
    let mut h = [0; 512];
    let mut set = |from: usize, bytes: &[u8]| {
        for (to, b) in h.iter_mut().skip(from).zip(bytes) {
            *to = *b;
        }
    };
    // What is longer is in the header before it.
    set(0, name.as_bytes().get(..100).unwrap_or(name.as_bytes()));
    set(100, if kind == b'5' { b"0000755\0" } else { b"0000644\0" });
    set(108, b"0000000\0");
    set(116, b"0000000\0");
    set(124, format!("{:011o}\0", if size > LARGEST { 0 } else { size }).as_bytes());
    set(136, format!("{:011o}\0", (at / 1000).min(LARGEST)).as_bytes());
    set(148, b"        ");
    set(156, &[kind]);
    set(257, b"ustar\x0000");
    let sum: u64 = h.iter().map(|b| u64::from(*b)).sum();
    for (to, b) in h.iter_mut().skip(148).zip(format!("{sum:06o}\0 ").bytes()) {
        *to = b;
    }
    h
}
/// `17 path=folder/a\n`, where the number counts the whole line.
fn pax(key: &str, value: &str) -> String {
    let rest = key.len() + value.len() + 3;
    let mut length = rest + 1;
    while length != rest + length.to_string().len() {
        length = rest + length.to_string().len();
    }
    format!("{length} {key}={value}\n")
}
/// All that comes before a file's contents.
fn before(e: &Entry, at: u64) -> Vec<u8> {
    let mut more = String::new();
    if e.path.len() > 100 || !e.path.is_ascii() {
        more += &pax("path", &e.path);
    }
    if e.size > LARGEST {
        more += &pax("size", &e.size.to_string());
    }
    let mut out = Vec::new();
    if !more.is_empty() {
        out.extend(header("pax", more.len() as u64, at, b'x'));
        out.extend(more.bytes());
        out.resize(usize::try_from(padded(out.len() as u64)).unwrap_or(out.len()), 0);
    }
    out.extend(header(&e.path, e.size, at, if e.path.ends_with('/') { b'5' } else { b'0' }));
    out
}

/// How much room a file takes in the archive.
pub fn room(e: &Entry) -> u64 {
    before(e, 0).len() as u64 + padded(e.size)
}
/// Two empty blocks end an archive.
pub const END: u64 = 2 * BLOCK;

type Open = (usize, Arc<dyn Contents>);

pub struct Archive {
    files: Files,
    at: u64,
    /// Where each one starts.
    entries: Vec<(u64, Entry)>,
    size: u64,
    /// The file that was read last.
    open: Mutex<Option<Open>>,
}
impl Archive {
    pub fn new(files: Files, entries: impl IntoIterator<Item = Entry>, at: u64) -> Self {
        let mut size = 0;
        let place = |e: Entry| {
            let start = size;
            size += room(&e);
            (start, e)
        };
        let entries = entries.into_iter().map(place).collect();
        Archive { files, at, entries, size: size + END, open: Mutex::new(None) }
    }
    fn contents(&self, n: usize, e: &Entry) -> io::Result<Arc<dyn Contents>> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, c)) = open.as_ref().filter(|(m, _)| *m == n) {
            return Ok(Arc::clone(c));
        }
        let c = self.files.open(&e.hash).map_err(|_| io::Error::other(format!("{} cannot be read", e.path)))?;
        if c.size() != e.size {
            return Err(io::Error::other(format!("{} has another size", e.path)));
        }
        *open = Some((n, Arc::clone(&c)));
        Ok(c)
    }
}
impl Contents for Archive {
    fn size(&self) -> u64 {
        self.size
    }
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        let copy = |from: &[u8], skip: u64, into: &mut [u8]| {
            let from = usize::try_from(skip).ok().and_then(|s| from.get(s..)).unwrap_or_default();
            into.iter_mut().zip(from).map(|(to, b)| *to = *b).count()
        };
        let zeros = |upto: u64, into: &mut [u8]| {
            let n = usize::try_from(upto).unwrap_or(usize::MAX).min(into.len());
            into.iter_mut().take(n).for_each(|b| *b = 0);
            n
        };
        if at >= self.size || into.is_empty() {
            return Ok(0);
        }
        let n = self.entries.partition_point(|(start, _)| *start <= at);
        let Some((n, (start, e))) = n.checked_sub(1).and_then(|n| self.entries.get(n).map(|e| (n, e))) else {
            return Ok(zeros(self.size - at, into));
        };
        let head = before(e, self.at);
        let within = at - start;
        let length = head.len() as u64;
        if within < length {
            return Ok(copy(&head, within, into));
        }
        let within = within - length;
        if within < e.size {
            let left = usize::try_from(e.size - within).unwrap_or(usize::MAX).min(into.len());
            return self.contents(n, e)?.read_at(within, into.get_mut(..left).unwrap_or_default());
        }
        // Filling up the last block of a file, or the end of the archive.
        let next = self.entries.get(n + 1).map_or(self.size, |(s, _)| *s);
        Ok(zeros(next - at, into))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn whole(a: &Archive, step: usize, from: u64) -> Vec<u8> {
        let mut out = Vec::new();
        let mut buffer = vec![1; step];
        loop {
            match a.read_at(from + out.len() as u64, &mut buffer).unwrap() {
                0 => return out,
                n => out.extend(&buffer[..n]),
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]
        /// Whatever sizes it is read in and wherever reading begins, it is the same archive.
        #[test]
        fn it_is_the_same_wherever_reading_begins(
            files in proptest::collection::vec(("[a-zé/]{1,140}", 0usize..1500), 0..6),
            step in 1usize..3000,
            from in 0.0f64..1.0,
        ) {
            let store = Files::memory();
            let entry = |(path, size): (String, usize)| {
                let kept = store.put(&mut vec![7u8; size].as_slice()).unwrap();
                Entry { path: format!("{path}x"), hash: kept.hash, size: kept.size }
            };
            let entries: Vec<_> = files.into_iter().map(entry).collect();
            let a = Archive::new(store, entries, 1_700_000_000_000);
            let all = whole(&a, 1 << 16, 0);
            prop_assert_eq!(all.len() as u64, a.size());
            let from = (from * all.len() as f64) as u64;
            prop_assert_eq!(&whole(&a, step, from)[..], &all[from as usize..]);
        }
        #[test]
        fn a_line_of_a_header_counts_itself(value in "[a-z]{0,1200}") {
            let line = pax("path", &value);
            let (n, _) = line.split_once(' ').unwrap();
            prop_assert_eq!(n.parse::<usize>().unwrap(), line.len());
        }
    }
}
