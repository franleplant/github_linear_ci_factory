//! Writing a version of the files that differs from another in a few paths.

use crate::{Damaged, Entry, Kind, Mode, Object, Oid, Result, Source};
use std::collections::BTreeMap;

/// What is at a path afterwards. `None` takes it away.
pub type Edits = BTreeMap<String, Option<(Mode, Oid)>>;

/// One of them, with its path in parts.
type Edit<'a> = (Vec<&'a str>, Option<(Mode, Oid)>);

/// The folder `root` with some paths changed, and the new folders it is made of. Folders on the
/// way are made, those left empty go, and a file gives way to a folder of its name.
pub fn tree(s: &impl Source, root: Oid, edits: &Edits) -> Result<(Oid, Vec<Object>)> {
    let mut new = Vec::new();
    let edits: Vec<Edit> = edits.iter().map(|(p, w)| (p.split('/').collect(), *w)).collect();
    if edits.iter().any(|(p, _)| p.iter().any(|n| !is_name(n))) {
        return Err(Damaged::new("a path that no file can have"));
    }
    let top = folder(s, Some(root), &edits, 0, &mut new)?;
    // A repository without files still has a top folder.
    let top = match top {
        Some(id) => id,
        None => {
            let empty = Object::from_tree(vec![]);
            let id = empty.id();
            new.push(empty);
            id
        }
    };
    Ok((top, new))
}

/// A name that a file can have on every system Git runs on.
pub fn is_name(n: &str) -> bool {
    let low = n.to_lowercase();
    !(n.is_empty() || n == "." || n == ".." || n.contains(['/', '\0', '\\']) || low == ".git" || low == "git~1")
}

fn folder(
    s: &impl Source,
    was: Option<Oid>,
    edits: &[Edit],
    depth: usize,
    new: &mut Vec<Object>,
) -> Result<Option<Oid>> {
    let mut entries: BTreeMap<Vec<u8>, (Mode, Oid)> = BTreeMap::new();
    for e in was.map(|w| s.tree(w)).transpose()?.unwrap_or_default() {
        entries.insert(e.name, (e.mode, e.id));
    }
    let mut inside: BTreeMap<&str, Vec<Edit>> = BTreeMap::new();
    let mut here: BTreeMap<&str, Option<(Mode, Oid)>> = BTreeMap::new();
    for (path, what) in edits {
        if path.len() == depth + 1 {
            here.insert(path[depth], *what);
        } else {
            inside.entry(path[depth]).or_default().push((path.clone(), *what));
        }
    }
    // First what goes, so that a file can become a folder in the same change, and the other way.
    for (name, _) in here.iter().filter(|(_, w)| w.is_none()) {
        entries.remove(name.as_bytes());
    }
    for (name, edits) in inside {
        let old = entries.get(name.as_bytes()).filter(|e| e.0 == Mode::Folder).map(|e| e.1);
        // Taking away what is inside something that is no folder changes nothing.
        if old.is_none() && edits.iter().all(|(_, w)| w.is_none()) {
            continue;
        }
        match folder(s, old, &edits, depth + 1, new)? {
            Some(id) => entries.insert(name.as_bytes().to_vec(), (Mode::Folder, id)),
            None => entries.remove(name.as_bytes()),
        };
    }
    for (name, what) in here {
        if let Some(w) = what {
            entries.insert(name.as_bytes().to_vec(), w);
        }
    }
    if entries.is_empty() {
        return Ok(None);
    }
    let o = Object::from_tree(entries.into_iter().map(|(name, (mode, id))| Entry { mode, name, id }).collect());
    let id = o.id();
    if was != Some(id) {
        debug_assert_eq!(o.kind, Kind::Tree);
        new.push(o);
    }
    Ok(Some(id))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::diff;
    use proptest::prelude::*;

    fn blob(n: u8) -> (Mode, Oid) {
        (Mode::File, Object::new(Kind::Blob, vec![n]).id())
    }
    fn paths() -> impl Strategy<Value = String> {
        proptest::collection::vec("[abc]", 1..4).prop_map(|p| p.join("/"))
    }
    /// All files, by path.
    fn files(s: &BTreeMap<Oid, Object>, root: Oid) -> BTreeMap<String, (Mode, Oid)> {
        diff::trees(s, None, Some(root)).unwrap().into_iter().map(|c| (c.path, c.after.unwrap())).collect()
    }

    proptest! {
        /// Compared with editing a plain list of files, over several edits after each other.
        #[test]
        fn an_edited_folder_holds_what_was_asked_for(
            steps in proptest::collection::vec(proptest::collection::btree_map(paths(), proptest::option::of(0u8..4), 0..5), 1..6)
        ) {
            let mut store = BTreeMap::new();
            let empty = Object::from_tree(vec![]);
            let mut root = empty.id();
            store.insert(root, empty);
            let mut model: BTreeMap<String, (Mode, Oid)> = BTreeMap::new();
            for step in steps {
                // One change cannot ask for a file and for something inside it.
                let ask: Edits = step
                    .iter()
                    .filter(|(p, w)| w.is_none() || !step.iter().any(|(q, w)| w.is_some() && q.starts_with(&format!("{p}/"))))
                    .map(|(p, w)| (p.clone(), w.map(blob)))
                    .collect();
                for (p, _) in ask.iter().filter(|(_, w)| w.is_none()) {
                    model.retain(|q, _| q != p && !q.starts_with(&format!("{p}/")));
                }
                for (p, w) in ask.iter().filter_map(|(p, w)| Some((p, (*w)?))) {
                    let above = |q: &String| p.starts_with(&format!("{q}/"));
                    model.retain(|q, _| !above(q) && !q.starts_with(&format!("{p}/")));
                    model.insert(p.clone(), w);
                }
                let (id, new) = tree(&store, root, &ask).unwrap();
                store.extend(new.into_iter().map(|o| (o.id(), o)));
                root = id;
                prop_assert_eq!(files(&store, root), model.clone());
            }
        }
    }

    #[test]
    fn names_that_reach_outside_are_refused() {
        let store = BTreeMap::from([(Object::from_tree(vec![]).id(), Object::from_tree(vec![]))]);
        let root = Object::from_tree(vec![]).id();
        for bad in ["../a", "a/../b", "/a", "a//b", ".git/config", "a/.GIT/x", "a\\b"] {
            assert!(tree(&store, root, &Edits::from([(bad.into(), Some(blob(1)))])).is_err(), "{bad}");
        }
    }
}
