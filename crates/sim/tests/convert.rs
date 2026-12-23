//! Pipelines of other services in a repository, and the workflows they become (ADM-5).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;

struct Org(Engine, Cell<u64>);
impl Org {
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        self.1.set(self.1.get() + 1000);
        world::ask(&self.0, "r", who, op, input, None, self.1.get()).map(|a| a.output)
    }
}

const GITHUB: &str = "on: [push, pull_request]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: make test\n      - uses: someone/magic@v1\n";
const CIRCLE: &str =
    "version: 2.1\njobs:\n  build: { docker: [{ image: 'rust:1' }], steps: [checkout, { run: make }] }\n";

/// They are read by whoever can read the repository, and what is made of them can be saved as it is.
#[test]
fn pipelines_of_a_repository_become_workflows_that_can_be_saved() {
    let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
    let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "api") };
    let o = Org(engine, Cell::new(1000));
    let repo = o.ask(&boss, "code.create", json!({ "name": "app", "visibility": "private" })).unwrap();
    let convert = |who: &Actor| o.ask(who, "workflows.convert", json!({ "repo": repo["id"] }));
    assert_eq!(convert(&boss).unwrap(), json!({ "commit": null, "files": [] }));

    let add = |path: &str, text: &str| json!({ "do": "add", "path": path, "text": text });
    let changes = json!([
        add(".github/workflows/test.yml", GITHUB),
        add(".github/workflows/broken.yaml", "on: ["),
        add(".github/dependabot.yml", "version: 2"),
        add(".circleci/config.yml", CIRCLE),
        add("Makefile", "test:\n"),
    ]);
    o.ask(&boss, "code.edit", json!({ "repo": "app", "message": "x", "changes": changes })).unwrap();
    let made = convert(&boss).unwrap();
    let files = made["files"].as_array().unwrap();
    let paths: Vec<&str> = files.iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert_eq!(paths, [".circleci/config.yml", ".github/workflows/broken.yaml", ".github/workflows/test.yml"]);
    assert!(files[1]["problem"].is_string() && files[1]["workflows"] == json!([]));
    let left: Vec<&Value> = files[2]["workflows"][0]["notes"].as_array().unwrap().iter().map(|n| &n["part"]).collect();
    assert_eq!(left, ["test: uses: someone/magic"]);
    for w in [&files[0], &files[2]].map(|f| &f["workflows"][0]) {
        let place = format!("repo:{}", repo["id"].as_str().unwrap());
        o.ask(&boss, "workflows.save", json!({ "place": place, "text": w["text"] })).unwrap();
    }

    let m = o.ask(&boss, "access.add_member", json!({ "name": "Ada", "kind": "person" })).unwrap();
    let ada = Actor { in_person: true, ..Actor::member(m["id"].as_str().unwrap(), "web") };
    assert!(convert(&ada).is_err());
}
