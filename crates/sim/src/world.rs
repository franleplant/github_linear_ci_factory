//! A small organization to act in.

use access::members::Founder;
use kernel::{Actor, Engine, Fault, Reply, Request};
use serde_json::{Value, json};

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
