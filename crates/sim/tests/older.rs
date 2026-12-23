//! What an older release stored is still there for a newer one (ADM-10). Whether each record can
//! still be read is checked by whichever test stores one of its type: see crates/kernel/src/stored.rs.

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(folder).unwrap() {
        let f = f.unwrap().path();
        if f.is_dir() {
            sources(&f, out);
        } else {
            out.push(f);
        }
    }
}

/// A table under another name would begin empty, and no other test would see that something is gone.
#[test]
fn every_table_that_a_release_had_is_still_there() {
    let mut had: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    for f in std::fs::read_dir(here.join("stored")).unwrap() {
        for line in std::fs::read_to_string(f.unwrap().path()).unwrap().lines() {
            let s: serde_json::Value = serde_json::from_str(line).unwrap();
            let text = |name: &str| s[name].as_str().unwrap().to_owned();
            had.entry(text("of")).or_default().insert(text("table"));
        }
    }
    let count: usize = had.values().map(BTreeSet::len).sum();
    assert!(count > 150, "only {count} tables are in crates/sim/stored");
    let mut gone = Vec::new();
    for (of, tables) in had {
        let mut files = Vec::new();
        sources(&here.join("..").join(&of).join("src"), &mut files);
        let code: String = files.iter().map(|f| std::fs::read_to_string(f).unwrap_or_default()).collect();
        gone.extend(tables.into_iter().filter(|t| !code.contains(&format!("\"{t}\""))).map(|t| format!("{of}: {t}")));
    }
    assert!(gone.is_empty(), "No type in these crates has these tables, so what is in them is lost: {gone:?}");
}
