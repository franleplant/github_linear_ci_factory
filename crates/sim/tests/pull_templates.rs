//! What a repository wants to be told in a pull request (CODE-21): asked of everyone, as the branch
//! that the change goes to says it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::sync::Arc;

const PRODUCT: &str = "# The product\n\n## What changes (required)\nIn plain words.\n\n## How to undo it\n";
const TEXTS: &str = "# Only texts\n\n## Who read it (required)\n";
const FILLED: &str = "## What changes\nCakes are sold.";

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
    agent: Actor,
    repo: String,
    tip: Option<Oid>,
}
impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let bot = Member {
            sponsor: Some(Subject::Member(boss.member.clone())),
            ..Member::new("ada".into(), "Ada".into(), MemberKind::Agent, Role::Member)
        };
        engine.system("r", "add", 10, move |tx| tx.put(&bot).map(|()| Value::Null)).unwrap();
        let agent = Actor::member("ada", "mcp");
        let mut o = Org { engine, files, boss, agent, repo: String::new(), tip: None };
        o.repo = o.ok(&o.boss, "code.create", json!({ "name": "shop" }))["id"].as_str().unwrap().to_owned();
        let to = json!({ "place": format!("repo:{}", o.repo), "to": { "member": "ada" }, "level": "write" });
        o.ok(&o.boss, "access.give", to);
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
    fn push(&self, branch: &str, from: Option<Oid>, parents: &[Oid], files: &[(&str, &str)]) -> Oid {
        let p = Pushing { repo: &self.repo, branch, from, parents, files };
        world::push(&self.engine, &self.files, "r", &self.boss, &p, 1_000).unwrap()
    }
    fn main(&mut self, files: &[(&str, &str)]) {
        let parents: Vec<Oid> = self.tip.into_iter().collect();
        self.tip = Some(self.push("main", self.tip, &parents, files));
    }
    /// A branch with one more file, to propose with these words.
    fn change(&self, branch: &str, more: &[(&str, &str)], description: &str) -> Value {
        let mut files = vec![("a", "1"), (branch, "1")];
        files.extend(more);
        self.push(branch, None, &[self.tip.unwrap()], &files);
        json!({ "repo": "shop", "branch": branch, "title": branch, "description": description, "unsure": {} })
    }
    fn missing(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.at(who, op, input).expect_err(op).detail["missing"].clone()
    }
}
fn with(mut input: Value, key: &str, value: Value) -> Value {
    input[key] = value;
    input
}

#[test]
fn everyone_fills_in_what_the_target_branch_asks_for() {
    let mut o = Org::new();
    let (product, texts) = (".forge/pull-requests/product.md", ".forge/pull-requests/texts.md");
    o.main(&[("a", "1")]);
    let before = o.ok(&o.boss, "pulls.create", o.change("before", &[], "Tea."))["pull"]["id"].clone();
    o.main(&[("a", "1"), (product, PRODUCT)]);

    // People and agents are asked for the same, and nobody gets around it by changing the template.
    for (n, who) in [&o.boss, &o.agent].into_iter().enumerate() {
        let new = o.change(&format!("cakes{n}"), &[(product, "# Nothing\n")], "Cakes.");
        assert_eq!(o.missing(who, "pulls.create", new.clone()), json!(["What changes"]));
        let hint = with(new.clone(), "description", json!("## What changes\nIn plain words."));
        assert_eq!(o.missing(who, "pulls.create", hint), json!(["What changes"]));

        // A draft can wait, and is asked when it is ready.
        let draft = o.ok(who, "pulls.create", with(new, "draft", json!(true)))["pull"]["id"].clone();
        assert_eq!(o.missing(who, "pulls.ready", json!({ "pull": draft })), json!(["What changes"]));
        o.ok(who, "pulls.edit", json!({ "pull": draft, "description": FILLED }));
        o.ok(who, "pulls.ready", json!({ "pull": draft }));
        // What was filled in stays filled in.
        let emptied = json!({ "pull": draft, "description": "Never mind." });
        assert_eq!(o.missing(who, "pulls.edit", emptied.clone()), json!(["What changes"]));
        o.ok(who, "pulls.close", json!({ "pull": draft }));
        o.ok(who, "pulls.edit", emptied);
        assert_eq!(o.missing(who, "pulls.reopen", json!({ "pull": draft })), json!(["What changes"]));
    }
    // One that was open before is asked only once someone writes its description again.
    o.ok(&o.boss, "pulls.edit", json!({ "pull": before, "title": "Black tea", "description": "Tea." }));
    assert_eq!(
        o.missing(&o.boss, "pulls.edit", json!({ "pull": before, "description": "Mint." })),
        json!(["What changes"])
    );

    // With several, whoever opens it says which.
    o.main(&[("a", "1"), (product, PRODUCT), (texts, TEXTS)]);
    let new = o.change("menu", &[], "## Who read it\nCleo.");
    let refused = o.at(&o.agent, "pulls.create", new.clone()).unwrap_err();
    assert_eq!(refused.detail["templates"], json!(["product", "texts"]));
    assert!(o.at(&o.agent, "pulls.create", with(new.clone(), "template", json!("nothing"))).is_err());
    assert_eq!(
        o.missing(&o.agent, "pulls.create", with(new.clone(), "template", json!("product"))),
        json!(["What changes"])
    );
    let made = o.ok(&o.agent, "pulls.create", with(new, "template", json!("texts")));
    assert_eq!(made["pull"]["template"], "texts");
}

#[test]
fn the_only_template_of_another_product_is_shown_and_asks_for_nothing() {
    let mut o = Org::new();
    o.main(&[("a", "1"), (".github/pull_request_template.md", "## What\nSay it.\n## Why\n")]);
    let all = o.ok(&o.agent, "pulls.templates", json!({ "repo": "shop" }));
    let parts = all[0]["parts"].as_array().unwrap().iter().map(|p| (p["name"].clone(), p["required"].clone()));
    assert_eq!(parts.collect::<Vec<_>>(), [(json!("What"), json!(false)), (json!("Why"), json!(false))]);
    o.ok(&o.agent, "pulls.create", o.change("cakes", &[], "Cakes."));
}
