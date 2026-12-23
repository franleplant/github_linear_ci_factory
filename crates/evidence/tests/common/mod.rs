//! Small repositories, kept in memory.

use objects::{Commit, Entry, Kind, Mode, Object, Oid, Person};
use std::collections::BTreeMap;

pub type Objects = BTreeMap<Oid, Object>;

fn folder(all: &mut Objects, files: &[(&str, &str)]) -> Oid {
    let mut inside: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    let mut entries = Vec::new();
    let mut keep = |o: Object| {
        let id = o.id();
        all.insert(id, o);
        id
    };
    for (path, text) in files {
        match path.split_once('/') {
            Some((at, rest)) => inside.entry(at).or_default().push((rest, text)),
            None => {
                let id = keep(Object::new(Kind::Blob, text.as_bytes().to_vec()));
                entries.push(Entry { mode: Mode::File, name: (*path).into(), id });
            }
        }
    }
    for (name, files) in inside {
        let id = folder(all, &files);
        entries.push(Entry { mode: Mode::Folder, name: name.into(), id });
    }
    let tree = Object::from_tree(entries);
    let id = tree.id();
    all.insert(id, tree);
    id
}
pub fn commit(all: &mut Objects, parents: &[Oid], files: &[(&str, &str)]) -> Oid {
    let tree = folder(all, files);
    let ada = Person { name: "Ada".into(), email: "a@x".into(), at: 1, zone: 0 };
    let c = Object::from_commit(&Commit {
        tree,
        parents: parents.to_vec(),
        author: ada.clone(),
        committer: ada,
        signature: None,
        message: "change".into(),
    });
    let id = c.id();
    all.insert(id, c);
    id
}
