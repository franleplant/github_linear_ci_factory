//! Policy of an organization (ADM-2): it holds everywhere at once, and a place can only tighten it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods, clippy::disallowed_types)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use rules::access::Level;
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::world::{self, Pushing};
use std::cell::Cell;
use std::sync::Arc;

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
    /// Manages repositories that they create, and not the organization.
    ada: Actor,
    /// An agent of Ada's.
    bot: Actor,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let mut o = Org { engine, files, ada: boss.clone(), bot: boss.clone(), boss, now: Cell::new(10) };
        let add = |input| o.ok(&o.boss, "access.add_member", input)["id"].as_str().unwrap().to_owned();
        let ada = add(json!({ "name": "Ada", "kind": "person", "role": "member" }));
        let bot = add(json!({ "name": "Bot", "kind": "agent", "sponsor": { "member": ada } }));
        o.ada = Actor { in_person: true, ..Actor::member(&ada, "web") };
        o.bot = Actor::member(&bot, "mcp");
        o
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        self.now.set(self.now.get() + 1);
        let now = self.now.get();
        world::ask(&self.engine, "r", who, op, input, Some(format!("{now}")), now).map(|r| r.output)
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.ask(who, op, input.clone()).unwrap_or_else(|f| panic!("{op} {input}: {f:?}"))
    }
    /// Why it is refused, in the words that the actor reads.
    fn no(&self, who: &Actor, op: &str, input: Value) -> String {
        match self.ask(who, op, input.clone()) {
            Err(Fault::Refused(r)) => r.message,
            other => panic!("{op} {input}: {other:?}"),
        }
    }
    fn set(&self, who: &Actor, place: &str, allows: Value) {
        self.ok(who, "policy.set", json!({ "place": place, "allows": allows, "reason": "We agreed on it." }));
    }
    fn repo(&self, name: &str, visibility: &str) -> String {
        let r = self.ok(&self.ada, "code.create", json!({ "name": name, "visibility": visibility }));
        let id = r["id"].as_str().unwrap().to_owned();
        let subject = json!({ "member": self.bot.member });
        self.ok(&self.ada, "access.give", json!({ "place": format!("repo:{id}"), "to": subject, "level": "manage" }));
        id
    }
    fn level(&self, who: &Actor, repo: &str) -> Level {
        let scope = kernel::Scope::repo(repo);
        self.engine.look("r", who.clone(), self.now.get(), move |v| v.level(&scope)).unwrap().0
    }
}

/// Whatever the organization and two repositories set, in any order, everyone has exactly what is
/// left of their access, at once.
#[test]
fn what_holds_is_never_more_than_the_organization_or_the_place_allows() {
    let seeds = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    for seed in 0..seeds {
        let (o, mut rng) = (Org::new(), Rng(seed));
        let anyone = Actor::nobody("web");
        let repos = [o.repo("open", "public"), o.repo("inside", "organization")];
        let places = ["org".to_owned(), format!("repo:{}", repos[0]), format!("repo:{}", repos[1])];
        let names = ["none", "read", "write", "manage"];
        let levels = [Level::None, Level::Read, Level::Write, Level::Manage];
        let mut set = [(true, 3); 3];
        for _ in 0..40 {
            let at = rng.below(3);
            let (public, agents) = (rng.below(2) == 1, rng.below(4));
            set[at] = (public, agents);
            let who = if at == 0 { &o.boss } else { &o.ada };
            o.set(who, &places[at], json!({ "public": public, "agents": { "level": names[agents] } }));
            for (i, repo) in repos.iter().enumerate() {
                let open = i == 0 && set[0].0 && set[i + 1].0;
                assert_eq!(o.level(&anyone, repo), if open { Level::Read } else { Level::None }, "{seed} {set:?}");
                assert_eq!(o.level(&o.bot, repo), levels[set[0].1.min(set[i + 1].1)], "{seed} {set:?}");
                assert_eq!(o.level(&o.ada, repo), Level::Manage);
                let shown = o.ok(&o.ada, "code.repository", json!({ "repo": repo }));
                assert_eq!(shown["visibility"] == "public", open, "what is shown is what holds");
            }
        }
    }
}

/// Only those who manage a place set its policy, only with a reason, and what they set shows where
/// it came from.
#[test]
fn a_repository_tightens_and_cannot_loosen() {
    let o = Org::new();
    let repo = format!("repo:{}", o.repo("site", "organization"));
    let input = |place: &str, reason: &str| json!({ "place": place, "allows": { "public": false }, "reason": reason });
    o.no(&o.ada, "policy.set", input("org", "I want to"));
    o.no(&o.bot, "policy.set", input(&repo, "I want to"));
    assert!(o.no(&o.boss, "policy.set", input("org", "")).contains("Say why"));
    o.set(&o.boss, "org", json!({ "public": false, "unattended": { "allowed": true, "files": 5 } }));
    o.set(&o.ada, &repo, json!({ "public": true, "unattended": { "allowed": false } }));

    let p = o.ok(&o.ada, "policy.get", json!({ "place": repo }));
    let holds: Vec<(&str, &str)> = p["holds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| (h["says"].as_str().unwrap(), h["from"].as_str().unwrap()))
        .collect();
    assert_eq!(
        holds,
        [
            ("Nothing is public.", "org"),
            ("Without a person, only changes of up to 5 files merge.", "org"),
            ("Nothing merges without a person.", repo.as_str()),
        ]
    );
    let why = o.no(&o.ada, "code.set_visibility", json!({ "repo": "site", "visibility": "public", "confirm": "site" }));
    assert!(why.contains("Policy") && why.contains("Settings"), "{why}");
    o.no(&o.ada, "code.create", json!({ "name": "another", "visibility": "public" }));
    // It is a rule like any other: with its reason, and open to questions and proposals.
    let rules = o.ok(&o.ada, "rules.list", json!({}));
    assert!(rules.to_string().contains("Policy of the organization") && rules.to_string().contains("We agreed on it."));
    let ask = json!({ "op": "policy.set", "input": { "allows": {} }, "reason": "It is in the way" });
    o.ok(&o.bot, "rules.propose", ask);
    assert_eq!(o.ok(&o.ada, "policy.get", json!({}))["own"]["version"], 1, "a proposal binds nobody");
}

/// A rule for every repository holds in those that come later too, and nobody there can end it.
#[test]
fn a_branch_rule_holds_in_every_repository() {
    let o = Org::new();
    let rule = json!({ "pattern": "main", "push": "nobody", "approvals": 1 });
    let every = json!({ "repo": "*", "rule": rule, "reason": "Someone else reads every change." });
    o.no(&o.ada, "code.set_rule", every.clone());
    let set = o.ok(&o.boss, "code.set_rule", every);
    let repo = o.repo("later", "public");
    let loose = json!({ "repo": repo, "rule": { "pattern": "main", "push": "writers", "allow_rewrite": true }, "reason": "Be quick" });
    o.ok(&o.ada, "code.set_rule", loose);
    let push = || {
        let p = Pushing { repo: &repo, branch: "main", from: None, parents: &[], files: &[("a", "1")] };
        world::push(&o.engine, &o.files, "r", &o.ada, &p, o.now.get())
    };
    assert!(push().is_err(), "the looser rule beside it changes nothing");
    let ends = |place: &str| json!({ "repo": place, "id": set["id"], "reason": "It is in the way" });
    o.no(&o.ada, "code.remove_rule", ends(&repo));
    o.no(&o.ada, "code.remove_rule", ends("*"));
    let seen = o.ok(&Actor::nobody("web"), "code.rules", json!({ "repo": repo, "branch": "main" }));
    assert_eq!(seen["rules"].as_array().unwrap().len(), 2, "whoever is held to it can read it");
    o.ok(&o.boss, "code.remove_rule", ends("*"));
    push().unwrap();
}

/// What policy does not let workflows reach is out of reach at once, also for one that is on.
#[test]
fn the_network_ends_where_policy_says() {
    let o = Org::new();
    let hash = kernel::log::sha256_hex(b"key");
    let m = o.ok(&o.boss, "machines.add", json!({ "place": "org", "name": "M", "hash": hash }));
    let text = |name: &str| {
        format!(
            "name = '{name}'\non = [{{ by_hand = true }}]\nmay = {{ reach = ['registry.npmjs.org', 'evil.org'] }}\n[[steps]]\nid = 'a'\nrun = 'any'\n"
        )
    };
    let save = |name: &str, on: bool| json!({ "place": "team:core", "text": text(name), "on": on });
    let w = o.ok(&o.boss, "workflows.save", save("First", true))["id"].clone();
    o.set(&o.boss, "org", json!({ "reach": ["*.NPMJS.org ", "registry.npmjs.org"] }));
    assert_eq!(o.ok(&o.boss, "policy.get", json!({}))["own"]["allows"]["reach"], json!(["*.npmjs.org"]));
    let second = o.ok(&o.boss, "workflows.save", save("Second", false))["id"].clone();
    let why = o.no(&o.boss, "workflows.turn_on", json!({ "workflow": second }));
    assert!(why.contains("evil.org") && !why.contains("npmjs"), "{why}");
    o.ok(&o.boss, "workflows.start", json!({ "workflow": w }));
    for kind in o.engine.registry().timers.keys() {
        while o.engine.ring("r", kind, o.now.get()).unwrap() {}
    }
    for work in o.engine.registry().workers.values() {
        while work(&o.engine, "r", o.now.get()).unwrap() {}
    }
    let take = json!({ "machine": m["id"], "key": "key" });
    let work = o.ok(&Actor::nobody("api"), "machines.take", take)["work"].clone();
    let runs = o.ok(&o.boss, "runs.list", json!({}));
    assert_eq!(work["reach"], json!(["registry.npmjs.org"]), "{work} {runs}");
}
