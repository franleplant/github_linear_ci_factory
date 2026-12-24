//! A repository created from another one (CODE-21): what comes along, what stays behind, and that nobody
//! gets more this way than by hand.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::sync::Arc;
use workflows::vault::Vault;

const PLAIN: &str = "name = 'Look'\non = [{ event = 'branch.moved' }]\n[[steps]]\nid = 'a'\nrun = 'true'\n";
/// In a file that is gone, and in the message of the commit that had it.
const OLD: &str = "zanzibar";

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
    agent: Actor,
    cleo: Actor,
    shop: String,
}
impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone()).with(Vault::new(vec![[7; 32]]).unwrap());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let sponsor = Some(Subject::Member(boss.member.clone()));
        let bot = Member { sponsor, ..Member::new("ada".into(), "Ada".into(), MemberKind::Agent, Role::Member) };
        let cleo = Member::new("cleo".into(), "Cleo".into(), MemberKind::Person, Role::Member);
        engine
            .system("r", "add", 10, move |tx| tx.put(&bot).and_then(|()| tx.put(&cleo)).map(|()| Value::Null))
            .unwrap();
        let cleo = Actor { in_person: true, ..Actor::member("cleo", "web") };
        let mut o = Org { engine, files, boss, agent: Actor::member("ada", "mcp"), cleo, shop: String::new() };
        o.shop = o.create(&o.boss, json!({ "name": "shop" })).unwrap();
        o
    }
    fn at(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        match world::ask(&self.engine, "r", who, op, input, None, 1_000) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn create(&self, who: &Actor, input: Value) -> Result<String, Refusal> {
        self.at(who, "code.create", input).map(|r| r["id"].as_str().unwrap().to_owned())
    }
    fn push(&self, who: &Actor, from: Option<Oid>, files: &[(&str, &str)]) -> Oid {
        let parents: Vec<Oid> = from.into_iter().collect();
        let p = Pushing { repo: &self.shop, branch: "main", from, parents: &parents, files };
        let to = world::push(&self.engine, &self.files, "r", who, &p, 1_000).unwrap();
        self.settle();
        to
    }
    fn settle(&self) {
        while self.engine.registry().timers.keys().any(|kind| self.engine.ring("r", kind, 1_000).unwrap())
            || self.engine.registry().workers.values().any(|work| work(&self.engine, "r", 1_000).unwrap())
        {}
    }
    /// What a repository would give, without its name and its commit.
    fn gives(&self, repo: &str) -> Value {
        let mut all = self.ok(&self.boss, "code.template", json!({ "repo": repo }));
        all["repo"].take();
        all["commit"].take();
        let name = if repo == self.shop { "shop" } else { "stall" };
        for r in all["rules"].as_array_mut().unwrap() {
            r["title"] = r["title"].as_str().unwrap().replace(name, "it").into();
        }
        let mut sorted = |key: &str| all[key].as_array_mut().unwrap().sort_by_key(ToString::to_string);
        sorted("rules");
        sorted("workflows");
        all
    }
    fn workflows(&self, repo: &str) -> Vec<(String, String)> {
        let all = self.ok(&self.boss, "workflows.list", json!({ "place": format!("repo:{repo}") }));
        let text = |v: &Value| v.as_str().unwrap().to_owned();
        let mut all: Vec<_> =
            all["items"].as_array().unwrap().iter().map(|w| (text(&w["name"]), text(&w["status"]))).collect();
        all.sort();
        all
    }
}

/// A repository with some of everything that comes along.
fn furnished() -> (Org, Oid) {
    let o = Org::new();
    let first = o.push(&o.boss, None, &[("README.md", "1"), (OLD, OLD)]);
    let wide =
        format!("name = 'Tidy'\nmay = {{ write = ['repo:{}'] }}\n{}", o.shop, &PLAIN[PLAIN.find("on =").unwrap()..]);
    let files = [
        ("README.md", "2"),
        ("src/a", "a"),
        (".forge/owners", "* @cleo\n"),
        (".forge/workflows/look.toml", PLAIN),
        (".forge/workflows/tidy.toml", &wide),
    ];
    o.push(&o.boss, Some(first), &files);
    let place = format!("repo:{}", o.shop);
    let why = "We agreed on it.";
    let kept =
        PLAIN.replace("Look", "Kept").replace("'branch.moved' }", &format!("'branch.moved', place = '{place}' }}"));
    for (op, input) in [
        (
            "code.set_rule",
            json!({ "repo": o.shop, "rule": { "pattern": "main", "push": "nobody", "approvals": 1 }, "reason": why }),
        ),
        ("code.set_rule", json!({ "repo": o.shop, "rule": { "pattern": "release/*", "linear": true }, "reason": why })),
        ("queue.set", json!({ "repo": o.shop, "retries": 4, "failures": 0, "reason": why })),
        (
            "evidence.set_policy",
            json!({ "repo": o.shop, "settings": { "matches_accepted": true, "keep_days": 40 }, "reason": why }),
        ),
        (
            "pulls.set_unattended",
            json!({ "repo": o.shop, "policy": { "pattern": "main", "mode": "on", "paths": ["docs/**"] }, "reason": why }),
        ),
        ("policy.set", json!({ "place": place, "allows": { "evidence": { "keep_days": 30 } }, "reason": why })),
        ("approvals.set_policy", json!({ "place": place, "operations": ["code.delete"], "reason": why })),
        (
            "spotchecks.set_policy",
            json!({ "place": place, "shares": { "low": 5, "medium": 10, "high": 50 }, "reason": why }),
        ),
        ("workflows.save", json!({ "place": place, "text": kept, "on": true })),
        (
            "tickets.set_labels",
            json!({ "repo": o.shop, "labels": [{ "name": "Slow Page", "about": "Takes over a second." }] }),
        ),
    ] {
        o.ok(&o.boss, op, input);
    }
    (o, first)
}

#[test]
fn everything_that_was_shown_comes_along_and_no_history() {
    let (o, first) = furnished();
    let shown = o.gives(&o.shop);
    assert_eq!((shown["files"].clone(), shown["labels"].clone()), (json!(5), json!(["slow-page"])));
    assert_eq!(shown["rules"].as_array().unwrap().len(), 8, "{:#}", shown["rules"]);
    let stall = o.create(&o.boss, json!({ "name": "stall", "template": "shop" })).unwrap();
    o.settle();
    // What it would give in turn is what it was given.
    assert_eq!(o.gives(&stall), shown);

    // One commit, with the same files and none of what was there before.
    let commits = o.ok(&o.boss, "code.commits", json!({ "repo": "stall" }));
    assert_eq!(commits["items"].as_array().or(commits["commits"].as_array()).unwrap().len(), 1, "{commits:#}");
    let id = stall.clone();
    o.engine
        .system("r", "look", 1_000, move |tx| {
            let new = code::ops::find(tx, &id)?.reader(tx)?;
            assert_eq!(new.kind(first)?, None, "the old commit is there");
            let old = objects::Object::new(objects::Kind::Blob, OLD.as_bytes().to_vec()).id();
            assert_eq!(new.kind(old)?, None, "an old file is there");
            Ok(Value::Null)
        })
        .unwrap();

    // CODE-18: what does no more than look runs, what can change things waits for a person who accepts
    // exactly that, and what is kept outside of the code is off.
    let of = |name: &str, status: &str| (name.to_owned(), status.to_owned());
    assert_eq!(o.workflows(&stall), [of("Kept", "draft"), of("Look", "on"), of("tidy", "draft")]);
    // The rules hold from now on, set by whoever created it.
    let rules = o.ok(&o.boss, "code.rules", json!({ "repo": "stall" }));
    assert!(rules["rules"].as_array().unwrap().iter().all(|r| r["set_by"]["member"] == json!(o.boss.member)));
}

#[test]
fn nobody_gets_more_with_a_template_than_by_hand() {
    let (o, _) = furnished();
    // Only a person sets rules, so an agent has to leave them out, and nothing is made before that.
    let give = json!({ "place": format!("repo:{}", o.shop), "to": { "member": "ada" }, "level": "read" });
    o.ok(&o.boss, "access.give", give);
    let refused = o.create(&o.agent, json!({ "name": "stall", "template": "shop" })).unwrap_err();
    assert!(refused.message.contains("without_rules"), "{}", refused.message);
    let stall = o.create(&o.agent, json!({ "name": "stall", "template": "shop", "without_rules": true })).unwrap();
    o.settle();
    assert_eq!(o.gives(&stall)["rules"], json!([]));
    assert_eq!(o.workflows(&stall)[2], ("tidy".into(), "draft".into()), "an agent cannot widen a workflow");

    // Files that few can read do not reach more people, except through someone who manages them.
    let private = json!({ "repo": "shop", "visibility": "private", "confirm": "shop" });
    o.ok(&o.boss, "code.set_visibility", private);
    let open = json!({ "name": "open", "template": "shop" });
    assert_eq!(o.create(&o.cleo, open.clone()).unwrap_err().code, op::RefusalCode::NotFound);
    let give = json!({ "place": format!("repo:{}", o.shop), "to": { "member": "cleo" }, "level": "write" });
    o.ok(&o.boss, "access.give", give);
    assert_eq!(o.create(&o.cleo, open.clone()).unwrap_err().code, op::RefusalCode::Forbidden);
    o.create(&o.cleo, json!({ "name": "closed", "template": "shop", "visibility": "private" })).unwrap();
    o.create(&o.boss, open).unwrap();

    // An empty repository gives nothing.
    o.create(&o.boss, json!({ "name": "empty" })).unwrap();
    assert!(o.create(&o.boss, json!({ "name": "none", "template": "empty" })).is_err());
}
