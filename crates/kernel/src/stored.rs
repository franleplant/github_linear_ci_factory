//! Whether this code still reads what older releases stored (ADM-10). Only in tests.
//!
//! `crates/sim/stored` has records as each release kept them, with their keys and indexes. The
//! first time that a test stores a record of some type, all the old ones of that type are read with
//! the type as it is now. So nobody has to list the types, and a type that no test stores is the
//! only one that is not checked.

#![allow(clippy::panic)]

use crate::log::sha256_hex;
use crate::record::{Record, primary, secondary};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::sync::{LazyLock, Mutex, PoisonError};

#[derive(Clone, Serialize, Deserialize)]
struct Stored {
    /// The crate that the type is in, because tests have small types of their own.
    of: String,
    table: String,
    key: String,
    /// Exactly what was written.
    value: String,
    /// The name of each index it is in, and where, in hexadecimal digits.
    indexes: Vec<(String, String)>,
}

/// By crate and table, with the file each is from.
type Old = BTreeMap<(String, String), Vec<(String, Stored)>>;
static OLD: LazyLock<Old> = LazyLock::new(|| {
    let mut all = Old::new();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sim/stored");
    let mut files: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
    files.sort();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let name = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        for line in text.lines() {
            let s: Stored = serde_json::from_str(line).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            all.entry((s.of.clone(), s.table.clone())).or_default().push((name.clone(), s));
        }
    }
    all
});
static DONE: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
static KEPT: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn of<R: Record>() -> &'static str {
    std::any::type_name::<R>().split("::").next().unwrap_or_default()
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn indexes<R: Record>(r: &R) -> Vec<(String, String)> {
    r.indexes().iter().map(|(name, parts)| ((*name).into(), hex(&secondary::<R>(name, parts)))).collect()
}

/// Called for every record that is stored.
pub(crate) fn note<R: Record>(r: &R, value: &[u8]) {
    let first = DONE.lock().unwrap_or_else(PoisonError::into_inner).insert(std::any::type_name::<R>());
    if first && let Some(old) = OLD.get(&(of::<R>().into(), R::TABLE.into())) {
        check::<R>(old).unwrap_or_else(|why| panic!("{why}"));
    }
    if let Ok(folder) = std::env::var("KEEP_STORED") {
        keep(r, value, Path::new(&folder));
    }
}

fn check<R: Record>(old: &[(String, Stored)]) -> Result<(), String> {
    let mut read = Vec::new();
    for (release, s) in old {
        let what = format!("What release {release} stored as `{}`", R::TABLE);
        let r: R = serde_json::from_str(&s.value).map_err(|e| {
            format!(
                "{what} can no longer be read: {e}. Give a new field #[serde(default)], a new name \
                 #[serde(alias)], or read the old form too.\nIt is {}",
                s.value
            )
        })?;
        if hex(&primary::<R>(&r.key())) != s.key {
            return Err(format!("{what} has another key now, so it is not found any more. Keep the key as it was."));
        }
        read.push((what, &s.indexes, indexes(&r)));
    }
    // An index that nothing is in any more was removed, and harms nobody.
    let used: BTreeSet<_> = read.iter().flat_map(|(.., now)| now.iter().map(|(name, _)| name.clone())).collect();
    for (what, before, now) in read {
        // The old entry would stay for good, because nobody knows any more how it was made.
        if let Some((name, _)) = before.iter().find(|i| used.contains(&i.0) && !now.contains(i)) {
            return Err(format!(
                "{what} is at another place in the index `{name}` now. Give the changed index a new name."
            ));
        }
        if let Some((name, _)) = now.iter().find(|i| !before.contains(i))
            && !crate::again::is_put_again(R::TABLE)
        {
            return Err(format!(
                "{what} is not in the index `{name}`, so it is not found there. Add `Registry::put_again` for this \
                 type where its area is registered."
            ));
        }
    }
    Ok(())
}

/// Writes down one of each form, for `scripts/keep_stored.py`.
fn keep<R: Record>(r: &R, value: &[u8], folder: &Path) {
    let v: Value = serde_json::from_slice(value).unwrap_or_default();
    let mut form = format!("{}/{}", of::<R>(), R::TABLE);
    describe(&v, &mut form);
    if !KEPT.lock().unwrap_or_else(PoisonError::into_inner).insert(form) {
        return;
    }
    let value = String::from_utf8_lossy(value).into_owned();
    let s = Stored {
        of: of::<R>().into(),
        table: R::TABLE.into(),
        key: hex(&primary::<R>(&r.key())),
        value,
        indexes: indexes(r),
    };
    let line = serde_json::to_string(&s).unwrap_or_default() + "\n";
    let name = folder.join(sha256_hex(line.as_bytes()));
    let written = std::fs::File::create(&name).and_then(|mut f| f.write_all(line.as_bytes()));
    written.unwrap_or_else(|e| panic!("{}: {e}", name.display()));
}
/// The names of all fields that are there, and words that look like one of a few choices.
fn describe(v: &Value, out: &mut String) {
    match v {
        Value::Object(o) => {
            for (k, v) in o {
                // Such as an identifier or a place, which can be anything.
                let is_name = k.len() < 24 && k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
                out.push_str(if is_name { k } else { "*" });
                describe(v, out);
            }
            out.push('}');
        }
        Value::Array(a) => {
            a.iter().take(2).for_each(|v| describe(v, out));
            out.push(']');
        }
        Value::Null => out.push('0'),
        Value::Bool(_) => out.push('b'),
        Value::Number(_) => out.push('n'),
        Value::String(_) => out.push('s'),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::Scope;
    use crate::record::index;
    use serde::de::DeserializeOwned;

    /// Makes a type that is stored in the table `thing`, as one release or another has it.
    macro_rules! thing {
        ($name:ident { $($(#[$how:meta])* $field:ident: $of:ty),* }, $key:expr, $indexes:expr) => {
            #[derive(Clone, Serialize, Deserialize)]
            struct $name { $($(#[$how])* $field: $of),* }
            impl Record for $name {
                const TABLE: &'static str = stringify!(thing);
                type Key = String;
                fn key(&self) -> String { let f: fn(&Self) -> String = $key; f(self) }
                fn scope(&self) -> Scope { Scope::org() }
                fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
                    let f: fn(&Self) -> Vec<(&'static str, Vec<u8>)> = $indexes;
                    f(self)
                }
            }
        };
    }
    thing!(Old { id: String, size: u64 }, |t| t.id.clone(), |t| vec![index("size", t.size)]);

    fn why<R: Record + DeserializeOwned>() -> String {
        let r = Old { id: "a".into(), size: 7 };
        let s = Stored {
            of: "kernel".into(),
            table: Old::TABLE.into(),
            key: hex(&primary::<Old>(&r.key())),
            value: serde_json::to_string(&r).unwrap(),
            indexes: indexes(&r),
        };
        check::<R>(&[("1.0".into(), s)]).err().unwrap_or_default()
    }

    #[test]
    fn a_change_that_loses_what_was_stored_is_refused_and_a_careful_one_is_not() {
        assert_eq!(why::<Old>(), "");
        thing!(Careful { id: String, #[serde(alias = "size")] length: u64, #[serde(default)] more: Option<String> },
            |t| t.id.clone(), |t| vec![index("size", t.length)]);
        assert_eq!(why::<Careful>(), "");
        thing!(NoIndex { id: String }, |t| t.id.clone(), |_| vec![]);
        assert_eq!(why::<NoIndex>(), "");

        thing!(Needs { id: String, size: u64, more: String }, |t| t.id.clone(), |t| vec![index("size", t.size)]);
        assert!(why::<Needs>().contains("missing field `more`"));
        thing!(Keyed { id: String, size: u64 }, |t| format!("{}{}", t.id, t.size), |t| vec![index("size", t.size)]);
        assert!(why::<Keyed>().contains("another key"));
        thing!(Moved { id: String, size: u64 }, |t| t.id.clone(), |t| vec![index("size", t.size + 1)]);
        assert!(why::<Moved>().contains("another place in the index `size`"));
        thing!(Added { id: String, size: u64 }, |t| t.id.clone(), |t| vec![
            index("size", t.size),
            index("id", t.id.clone())
        ]);
        assert!(why::<Added>().contains("not in the index `id`"));
    }
}
