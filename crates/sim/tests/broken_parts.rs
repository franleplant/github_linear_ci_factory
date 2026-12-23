//! What goes on while a part of the product is broken (QUAL-4).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::files::store::Files;
use kernel::store::MemStore;
use kernel::tx::Happened;
use kernel::*;
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::sync::Arc;

fn broken(_: &mut Tx, h: &Happened) -> Result<(), Fault> {
    // Both ways in which code can fail.
    assert!(h.seq.is_multiple_of(2), "a defect");
    Err(Fault::Broken("a defect".into()))
}

/// Everything that follows from events in the product fails, whatever that is by now, and so does
/// one more that wants to hear of everything.
#[test]
fn code_is_pushed_and_merged_while_everything_that_follows_is_broken() {
    let mut registry = app::registry().follower("broken", |_, _| Ok(true), broken);
    for f in registry.followers.values_mut() {
        f.hear = broken;
    }
    let files = Files::memory();
    let engine = app::over(registry, Arc::new(MemStore::default()), files.clone());
    let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
    let ask = |who: &Actor, op: &str, input: Value| world::ask(&engine, "r", who, op, input, None, 10);
    let ok = |op: &str, input: Value| ask(&boss, op, input).unwrap().output;
    let hear = || while engine.registry().workers["follow"](&engine, "r", 10).unwrap() {};
    let again = |now| engine.ring("r", "follow.again", now);

    // Something has to be waiting for what follows, or there is nothing to break.
    ok("outgoing.create", json!({ "name": "Ours", "url": "https://example.com/hook" }));

    let repo = ok("code.create", json!({ "name": "app" }))["id"].as_str().unwrap().to_owned();
    let push = |branch, parents: &[_], files_: &[(&str, &str)]| {
        let p = Pushing { repo: &repo, branch, from: None, parents, files: files_ };
        world::push(&engine, &files, "r", &boss, &p, 10).unwrap()
    };
    let main = push("main", &[], &[("a", "1")]);
    hear();
    let head = push("change", &[main], &[("a", "2")]);
    hear();
    let pull = json!({ "repo": repo, "branch": "change", "title": "A change", "description": "Why." });
    let pull = ok("pulls.create", pull)["pull"]["id"].clone();
    hear();
    while engine.ring("r", "pulls.look", 10).unwrap() {}
    let merged = ok("pulls.merge", json!({ "pull": pull, "head": head }));
    assert!(merged["pull"]["landed"].is_object(), "{merged}");
    let ticket = ok("tickets.create", json!({ "team": "core", "title": "Work goes on" }));
    assert!(ticket["id"].is_string(), "{ticket}");
    hear();
    assert!(again(1_000_000).is_err(), "it is tried again");

    // Whoever looks after the organization sees it, and nobody else.
    let held = ok("access.held_up", json!({}));
    let landed = format!("pull:{}", pull.as_u64().unwrap());
    for part in ["broken", "outgoing"] {
        let about = |i: &Value| i["object"] == *landed && i["part"] == part;
        assert!(held["items"].as_array().unwrap().iter().any(about), "{part}: {held}");
    }
    let bo = ok("access.add_member", json!({ "name": "Bo", "kind": "person" }))["id"].clone();
    let refused = ask(&Actor::member(bo.as_str().unwrap(), "web"), "access.held_up", json!({}));
    assert!(matches!(refused, Err(Fault::Refused(_))));
}
