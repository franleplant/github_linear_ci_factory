//! Accepting a change to what automation may do (CODE-18), through the whole server's engine.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use code::packs::Packs;
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Fault};
use objects::{Commit, Entry, Kind, Mode, Object, Oid, Person};
use serde_json::{Value, json};
use sim::world;
use std::sync::Arc;

#[test]
fn a_change_counts_only_once_a_person_who_manages_accepted_exactly_it() {
    let files = Files::memory();
    let s = app::engine(Arc::new(MemStore::default()), files.clone());
    let owner = world::found(&s, "r").owner;
    let person = |id: &str| Actor { in_person: true, ..Actor::member(id, "web") };
    let boss = person(&owner);
    let ask = |who: &Actor, op: &str, input: Value, key: &str| world::insist(&s, "r", who, op, input, key, 1);
    let made = ask(&boss, "code.create", json!({ "name": "app" }), "a").unwrap().output;
    let repo = made["id"].as_str().unwrap().to_owned();
    let m = ask(&boss, "access.add_member", json!({ "name": "Ada", "kind": "person" }), "b").unwrap().output;
    let writer = person(m["id"].as_str().unwrap());
    let give = json!({ "place": format!("repo:{repo}"), "to": { "member": writer.member }, "level": "write" });
    ask(&boss, "access.give", give, "c").unwrap();

    let [one, two] = ["one", "two"].map(|t| Object::new(Kind::Blob, t.as_bytes().to_vec()));
    let (a, b) = (one.id(), two.id());
    let file = |name: &str, id| Entry { mode: Mode::File, name: name.into(), id };
    let tree = Object::from_tree(vec![file("one", a), file("two", b)]);
    let ada = Person { name: "Ada".into(), email: "a@x".into(), at: 1, zone: 0 };
    let commit = Object::from_commit(&Commit {
        tree: tree.id(),
        parents: vec![],
        author: ada.clone(),
        committer: ada,
        signature: None,
        message: "Start".into(),
    });
    let to = commit.id();
    let pack = Packs::new(files).keep(&repo, &[one, two, tree, commit]).unwrap();
    let received = s.act("r", "code.receive", boss.clone(), 1, move |tx| {
        Ok(code::ops::push::received(tx, pack, vec![])?.id.into())
    });
    let push = json!({ "repo": repo, "moves": [{ "name": "refs/heads/main", "to": to }], "received": received.unwrap().output });
    ask(&boss, "code.push", push, "p").unwrap();

    let path = ".forge/workflows/test";
    let accept = |who: &Actor, from: Option<Oid>, to: Option<Oid>, key: &str| {
        ask(who, "code.accept", json!({ "repo": repo, "path": path, "from": from, "to": to }), key)
    };
    let accepted = |from: Option<Oid>, to: Option<Oid>| {
        let repo = repo.clone();
        let found = s.system("r", "test", 1, move |tx| {
            let repo = code::ops::find(tx, &repo)?;
            Ok(json!(code::accept::accepted(tx, &repo, path, from, to)?))
        });
        found.unwrap().output
    };
    let refused = |r: Result<_, Fault>| assert!(matches!(r.map(drop), Err(Fault::Refused(_))));
    refused(accept(&Actor::member(&owner, "agent"), None, Some(a), "d"));
    refused(accept(&writer, None, Some(a), "e"));
    refused(accept(&boss, None, Some(Oid([7; 20])), "f"));
    refused(accept(&boss, Some(a), Some(a), "g"));
    assert_eq!(accepted(None, Some(a)), Value::Null);
    accept(&boss, None, Some(a), "h").unwrap();
    assert_eq!(accepted(None, Some(a))["by"], json!({ "member": owner }));
    // Not another version, not the way back, and not the same end from somewhere else.
    for (from, to) in [(None, Some(b)), (Some(a), None), (Some(b), Some(a)), (Some(a), Some(b))] {
        assert_eq!(accepted(from, to), Value::Null);
    }
}
