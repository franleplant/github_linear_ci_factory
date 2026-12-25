//! A small organization to act in.

use access::members::Founder;
use code::packs::Packs;
use files::store::Files;
use kernel::{Actor, Engine, Fault, Reply, Request};
use objects::{Commit, Mode, Object, Oid, Person};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct World {
    pub owner: String,
    pub team: String,
}

pub fn ask(
    engine: &Engine,
    realm: &str,
    actor: &Actor,
    op: &str,
    input: Value,
    key: Option<String>,
    now: u64,
) -> Result<Reply, Fault> {
    let r = Request { actor: actor.clone(), op: op.into(), input, key, expect: None, preview: false };
    engine.run(realm, r, now)
}

/// Repeats a request with one key until the store answers, as every real client does.
pub fn insist(
    engine: &Engine,
    realm: &str,
    actor: &Actor,
    op: &str,
    input: Value,
    key: &str,
    now: u64,
) -> Result<Reply, Fault> {
    loop {
        match ask(engine, realm, actor, op, input.clone(), Some(key.into()), now) {
            Err(Fault::Store(_)) => {}
            answer => return answer,
        }
    }
}

pub fn found(engine: &Engine, realm: &str) -> World {
    let owner = loop {
        // A lost reply can hide that it worked, so look before trying again.
        let first = engine.system(realm, "org.found", 1, |tx| {
            Ok(match tx.list::<kernel::Member>(&(), None, 1)?.items.first() {
                Some(m) => m.id.clone().into(),
                None => access::found(tx, "Org", "Owner", Founder::Token("0".repeat(64)))?.id.into(),
            })
        });
        if let Ok(Reply { output: Value::String(id), .. }) = first {
            break id;
        }
    };
    let actor = Actor::member(&owner, "api");
    insist(engine, realm, &actor, "access.create_team", json!({ "name": "Core", "handle": "core" }), "team", 1)
        .unwrap();
    World { owner, team: "core".into() }
}

/// Commits files as someone and moves a branch there, as `git push` does. Gives the new commit.
pub struct Pushing<'a> {
    pub repo: &'a str,
    pub branch: &'a str,
    /// Where the branch is now.
    pub from: Option<Oid>,
    pub parents: &'a [Oid],
    /// Everything in the new version: names, without folders, and what is in them.
    pub files: &'a [(&'a str, &'a str)],
}
pub fn push(e: &Engine, kept: &Files, realm: &str, who: &Actor, p: &Pushing, now: u64) -> Result<Oid, Fault> {
    let blobs: Vec<Object> =
        p.files.iter().map(|f| Object::new(objects::Kind::Blob, f.1.as_bytes().to_vec())).collect();
    let edits = p.files.iter().zip(&blobs).map(|(f, o)| (f.0.to_owned(), Some((Mode::File, o.id())))).collect();
    let none = Object::from_tree(vec![]);
    let empty = BTreeMap::from([(none.id(), none.clone())]);
    let (tree, trees) = objects::edit::tree(&empty, none.id(), &edits).map_err(code::packs::fault)?;
    let me = Person { name: "Someone".into(), email: "a@x".into(), at: now as i64, zone: 0 };
    let commit = Object::from_commit(&Commit {
        tree,
        parents: p.parents.to_vec(),
        author: me.clone(),
        committer: me,
        signature: None,
        message: format!("Change at {now}"),
    });
    let id = commit.id();
    let pack = Packs::new(kept.clone()).keep(p.repo, &[blobs, trees, vec![commit]].concat())?;
    let receive = move |tx: &mut kernel::Tx| Ok(code::ops::push::received(tx, pack, vec![])?.id.into());
    let received = e.act(realm, "code.receive", who.clone(), now, receive)?.output;
    let moves = json!([{ "name": format!("refs/heads/{}", p.branch), "from": p.from, "to": id }]);
    ask(e, realm, who, "code.push", json!({ "repo": p.repo, "moves": moves, "received": received }), None, now)?;
    Ok(id)
}

/// What followers failed at. They try again later, so a test that never looks at this does not notice.
pub fn behind(engine: &Engine, realm: &str, now: u64) -> Vec<String> {
    let all = engine
        .look(realm, Actor::nobody("test"), now, |v| v.as_system("a test", |v| kernel::follow::behind(v, 100)))
        .unwrap()
        .0;
    all.into_iter().map(|b| format!("{} at {} {}", b.follower, b.happened.event.kind, b.happened.event.data)).collect()
}
/// One step of everything that follows the log, such as inboxes. Says whether there was anything.
pub fn follow(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    (engine.registry().workers["follow"])(engine, realm, now)
}
/// Asks the TLA+ models whether all that happened is allowed. Gives what came of it, and panics with the
/// steps that are not.
pub fn conforms(engine: &Engine, realm: &str, now: u64) -> [conformance::Reached; 3] {
    // What happened just now is left for later otherwise.
    loop {
        match (engine.registry().workers[conformance::NAME])(engine, realm, now + 60_000) {
            Ok(false) => break,
            Ok(true) | Err(Fault::Store(_)) => {}
            Err(e) => panic!("{e:?}"),
        }
    }
    let see = |v: &kernel::View| {
        v.as_system("a test", |v| {
            let all = conformance::Which::ALL.map(|w| conformance::reached(v, w));
            let [tickets, queues, runs] = all;
            let reached = [tickets?, queues?, runs?];
            Ok((reached, v.list::<conformance::Found>(&(), None, 20)?.items))
        })
    };
    let ((reached, found), _) = loop {
        match engine.look(realm, Actor::nobody("test"), now, see) {
            Err(Fault::Store(_)) => {}
            seen => break seen.unwrap(),
        }
    };
    let told = || {
        let (all, _) = engine
            .look(realm, Actor::nobody("test"), now, |v| v.as_system("a test", |v| Ok(v.events(0, usize::MAX)?.0)))
            .unwrap();
        let about = |h: &&kernel::tx::Happened| found.iter().any(|f| f.subject == h.event.subject);
        all.iter().filter(about).map(|h| format!("\n{} {} {}", h.seq, h.event.kind, h.event.data)).collect::<String>()
    };
    assert!(found.is_empty(), "a model does not allow {found:#?}{}", told());
    reached
}
/// The same, for the end of a test, as it drops what it worked with. A test that failed already says why.
pub fn conforms_after_all(engine: &Engine, realm: &str) {
    if !std::thread::panicking() {
        // Long after everything in it.
        for r in conforms(engine, realm, 1 << 42) {
            assert_eq!((r.unknown, r.too_large), (0, 0), "{}: some steps could not be judged", r.model);
        }
    }
}
