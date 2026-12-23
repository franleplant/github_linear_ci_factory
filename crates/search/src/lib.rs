//! Finds text in many files without reading them all (CODE-5).
//!
//! A [`Segment`] lists, for every three letters in a row, the files that have them. A search for
//! `retry` reads only files that have `ret`, `etr` and `try`, and then looks in those. So the
//! index never decides what matches, only what need not be read. Segments are written once and
//! never changed, so they are named by their hash like everything else in the file store.

mod plan;
mod segment;
mod words;

pub use plan::Plan;
pub use segment::{Builder, Doc, Named, Segment, merge};
pub use words::{Line, Query, Wanted};

/// Larger files are found by their path only.
pub const LARGEST: usize = 1 << 20;

/// Whether a file is text that people read. Git decides in the same way.
pub fn is_text(data: &[u8]) -> bool {
    data.len() <= LARGEST && !data[..data.len().min(8000)].contains(&0)
}

/// Small letters, so that a search finds both. Only for the letters of ASCII, one byte each: others
/// are left out of the index where that makes a difference.
pub(crate) fn low(b: u8) -> u8 {
    b.to_ascii_lowercase()
}
pub(crate) fn three(w: &[u8]) -> u32 {
    w.iter().fold(0, |n, b| n << 8 | u32::from(low(*b)))
}
