//! A small organization to act in.

use access::members::Founder;
use kernel::op::ACCOUNTS;
use kernel::{Actor, Engine, Fault, Member, MemberKind, Reply, Request, Role};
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

/// Gives the member of this name an account, as if they had signed up and then founded or joined.
pub fn account(engine: &Engine, realm: &'static str, name: &'static str, now: u64) {
    use access::account::model::{Account, Belongs, Listed};
    let member = engine
        .system(realm, "test.account", now, move |tx| {
            let all = tx.list::<Member>(&(), None, 100)?.items;
            let mut m = all.into_iter().find(|m| m.name == name).ok_or_else(|| Fault::not_found("such member"))?;
            m.account = Some("theirs".into());
            tx.put(&m)?;
            Ok(m.id.into())
        })
        .unwrap()
        .output;
    engine
        .system(ACCOUNTS, "test.account", now, move |tx| {
            let id = "theirs".to_owned();
            tx.put(&Member::new(id.clone(), name.into(), MemberKind::Person, Role::Guest))?;
            tx.put(&Account {
                id: id.clone(),
                emails: vec![format!("{}@example.com", name.to_lowercase())],
                password: None,
                recovery: None,
                recovering: None,
                made_by: None,
                deletion: None,
                created: now,
            })?;
            tx.put(&Listed { org: realm.into(), name: realm.into(), at: 1 })?;
            let member = member.as_str().unwrap_or_default().to_owned();
            tx.put(&Belongs { account: id, org: realm.into(), member, active: true, at: 1 })?;
            Ok(Value::Null)
        })
        .unwrap();
}
