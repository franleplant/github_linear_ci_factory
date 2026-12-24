use crate::access::Scope;
use crate::key::{self, KeyPart};
use crate::trust::Origin;
use rules::access::Level;
use serde::{Serialize, de::DeserializeOwned};

/// Something stored. Its place decides who can see it, and its indexes are kept in step by the
/// kernel, so an area cannot save one without the other.
pub trait Record: Serialize + DeserializeOwned + Clone + Send + Sync + 'static {
    const TABLE: &'static str;
    /// The level needed on the record's place to save or remove it.
    const WRITE: Level = Level::Write;
    /// It only says who is who and who has access. Members see that anyway, beside everything, so a
    /// run that reads it may still write where others read (FAC-27).
    const IS_DIRECTORY: bool = false;
    type Key: KeyPart;

    fn key(&self) -> Self::Key;
    fn scope(&self) -> Scope;
    /// Named orders in which the record can also be found. See [`index`].
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        Vec::new()
    }
    /// Where the content it holds came from. List every [`Origin`] the record has, so that runs
    /// that read it are marked (ACC-14).
    fn origins(&self) -> Vec<&Origin> {
        Vec::new()
    }
    /// If someone who manages the place hid it: who wrote it, and what is left of it for those who
    /// may not read it. The kernel shows them that instead, in every list and page (ADM-13).
    fn veiled(&self) -> Option<(String, Self)> {
        None
    }
}

/// One entry for [`Record::indexes`].
pub fn index(name: &'static str, parts: impl KeyPart) -> (&'static str, Vec<u8>) {
    (name, key::encode(&parts))
}

pub(crate) fn primary<R: Record>(k: &impl KeyPart) -> Vec<u8> {
    key::encode(&("r", R::TABLE, k))
}
pub(crate) fn primary_prefix<R: Record>(p: &impl KeyPart) -> Vec<u8> {
    key::encode(&("r", R::TABLE, p))
}
/// Whether a stored key, or a beginning of keys, is of records whose own key begins with one of these
/// identifiers.
pub(crate) fn is_about(key: &[u8], one: impl Fn(&[u8]) -> bool) -> bool {
    // Each part ends with these two, which are nowhere else in it.
    let mut ends = key.windows(2).enumerate().filter(|(_, w)| *w == [0, 1]).map(|(at, _)| at + 2);
    let (Some(kind), Some(table)) = (ends.next(), ends.next()) else { return false };
    key[..kind] == key::encode("r") && ends.next().is_some_and(|end| one(&key[table..end]))
}
pub(crate) fn secondary<R: Record>(name: &str, parts: &[u8]) -> Vec<u8> {
    let mut out = key::encode(&("i", R::TABLE, name));
    out.extend(parts);
    out
}
