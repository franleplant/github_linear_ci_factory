//! Git's objects, in memory and without side effects: reading and writing them and their packs,
//! walking history, comparing versions, and finding who wrote a line.
//!
//! Everything works on a [`Source`], which answers what an object identifier stands for. The
//! answer can never change, so neither can any answer given here. That is what lets operations
//! browse code while staying repeatable. The `git` program checks this crate in its tests.

pub mod blame;
pub mod diff;
pub mod edit;
pub mod merge;
pub mod names;
pub mod object;
pub mod oid;
pub mod pack;
pub mod paths;
pub mod walk;

pub use object::{Commit, Entry, Kind, Mode, Object, Person, Tag};
pub use oid::Oid;

/// Stored bytes are not what Git's format says they are, or an object that has to exist does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Damaged {
    pub what: String,
    /// They could not be read just now, which says nothing about what they are.
    pub unreachable: bool,
}
impl Damaged {
    pub fn new(what: impl Into<String>) -> Self {
        Damaged { what: what.into(), unreachable: false }
    }
}
pub type Result<T, E = Damaged> = std::result::Result<T, E>;

/// Where objects come from.
pub trait Source {
    fn object(&self, id: Oid) -> Result<Option<Object>>;

    /// What something is and how large, without reading all of it.
    fn header(&self, id: Oid) -> Result<Option<(Kind, u64)>> {
        Ok(self.object(id)?.map(|o| (o.kind, o.data.len() as u64)))
    }
    /// An object that something else refers to, so it has to be there.
    fn need(&self, id: Oid) -> Result<Object> {
        self.object(id)?.ok_or_else(|| Damaged::new(format!("object {id} is missing")))
    }
    fn commit(&self, id: Oid) -> Result<Commit> {
        self.need(id)?.commit()
    }
    fn tree(&self, id: Oid) -> Result<Vec<Entry>> {
        self.need(id)?.tree()
    }
    fn blob(&self, id: Oid) -> Result<Vec<u8>> {
        let o = self.need(id)?;
        if o.kind == Kind::Blob { Ok(o.data) } else { Err(Damaged::new(format!("{id} is not a file"))) }
    }
}
impl<S: Source + ?Sized> Source for &S {
    fn object(&self, id: Oid) -> Result<Option<Object>> {
        (**self).object(id)
    }
    fn header(&self, id: Oid) -> Result<Option<(Kind, u64)>> {
        (**self).header(id)
    }
}
/// For tests, and for looking at objects that are not stored yet.
impl Source for std::collections::BTreeMap<Oid, Object> {
    fn object(&self, id: Oid) -> Result<Option<Object>> {
        Ok(self.get(&id).cloned())
    }
}
