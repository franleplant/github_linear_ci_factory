//! Repositories from start to end: copies, visibility, names, archive, deletion and return
//! (CODE-2, CODE-7, CODE-16), against a separate and much simpler account of who should see what.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::world::{self, Pushing};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const DAY: u64 = 24 * 3_600_000;
const OPEN: [&str; 3] = ["private", "organization", "public"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Active,
    Archived,
    Deleted { at: u64 },
}
#[derive(Clone, Debug)]
struct Known {
    name: String,
    /// An index in `OPEN`.
    open: usize,
    state: State,
    by: usize,
    of: Option<String>,
}
#[derive(Default)]
struct Model {
    repos: BTreeMap<String, Known>,
    /// Every name in use or used before, in lower case.
    names: BTreeMap<String, String>,
}
/// The owner, two members, a guest, someone outside, and someone not signed in.
const WHO: [&str; 6] = ["owner", "member", "other", "guest", "outsider", ""];
const NOBODY: usize = 5;

impl Model {
    /// What is left after the 30 days.
    fn pass(&mut self, now: u64) {
        let gone: BTreeSet<String> =
            self.repos.iter().filter(|(_, r)| is_over(r, now)).map(|(id, _)| id.clone()).collect();
        self.repos.retain(|id, _| !gone.contains(id));
        self.names.retain(|_, id| !gone.contains(id));
    }
    fn reads(&self, id: &str, who: usize) -> bool {
        let Some(r) = self.repos.get(id) else { return false };
        !matches!(r.state, State::Deleted { .. })
            && (r.open == 2 || r.open == 1 && who < 3 || who == 3 && r.by == 3 || self.manages(id, who))
    }
    fn level(&self, id: &str, who: usize) -> &'static str {
        match () {
            () if self.manages(id, who) => "manage",
            () if self.own_copy(id, who) => "write",
            () => "read",
        }
    }
    /// A guest's, or a public one of someone outside.
    fn own_copy(&self, id: &str, who: usize) -> bool {
        self.repos.get(id).is_some_and(|r| r.by == who && (who == 3 || who == 4 && r.open == 2))
    }
    /// Whoever made it, except that guests and those outside manage nothing. The owner manages everything.
    fn manages(&self, id: &str, who: usize) -> bool {
        self.repos.get(id).is_some_and(|r| who == 0 || r.by == who && who < 3)
    }
}
fn is_over(r: &Known, now: u64) -> bool {
    matches!(r.state, State::Deleted { at } if now >= at + 30 * DAY)
}

struct World {
    engine: Engine,
    ids: Vec<String>,
}
impl World {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = world::found(&engine, "r").owner;
        let boss = Actor::member(&owner, "api");
        let mut ids = vec![owner];
        for (name, role) in [("member", "member"), ("other", "member"), ("guest", "guest"), ("outsider", "member")] {
            let input = json!({ "name": name, "kind": "person", "role": role });
            let m = world::insist(&engine, "r", &boss, "access.add_member", input, name, 1).unwrap().output;
            ids.push(m["id"].as_str().unwrap().to_owned());
        }
        let out = ids[4].clone();
        engine
            .system("r", "test", 1, move |tx| {
                let m = tx.get::<kernel::Member>(&out)?.unwrap();
                tx.put(&kernel::Member { role: kernel::Role::Outsider, ..m })?;
                Ok(Value::Null)
            })
            .unwrap();
        ids.push(String::new());
        World { engine, ids }
    }
    fn ask(&self, who: usize, op: &str, input: Value, now: u64) -> Result<Value, Fault> {
        let key = (who != NOBODY).then(|| format!("{now} {op}"));
        let actor = if who == NOBODY { Actor::nobody("web") } else { Actor::member(&self.ids[who], "web") };
        world::ask(&self.engine, "r", &actor, op, input, key, now).map(|r| r.output)
    }
}

/// Does something at random in both, and says whether it was done.
fn step(w: &World, m: &mut Model, rng: &mut Rng, now: u64, fresh: usize) -> (&'static str, bool) {
    let who = rng.below(WHO.len());
    let ids: Vec<String> = m.repos.keys().cloned().collect();
    let kind = if ids.is_empty() { 0 } else { rng.below(12) };
    let id = ids.get(rng.below(ids.len())).cloned().unwrap_or_default();
    let open = rng.below(3);
    let name = if rng.one_in(4) {
        let all: Vec<&String> = m.names.keys().collect();
        all.get(rng.below(all.len())).map_or("First".into(), |n| (*n).clone())
    } else {
        format!("Repo{fresh}")
    };
    let is_free = |m: &Model, own: &str| m.names.get(&name.to_lowercase()).is_none_or(|n| n == own);
    let old = m.repos.get(&id).cloned();
    let changes = m.reads(&id, who) && m.manages(&id, who);
    let is_active = old.as_ref().is_some_and(|r| r.state == State::Active);
    let is_as_open = |m: &Model, to: usize| {
        let of = old.as_ref().and_then(|r| r.of.clone());
        of.is_none_or(|of| match m.repos.get(&of) {
            Some(r) if !matches!(r.state, State::Deleted { .. }) => r.open >= to || m.manages(&of, who),
            _ => true,
        })
    };
    let confirm = old.as_ref().map_or(String::new(), |r| r.name.clone());
    let (op, input, expected): (&'static str, Value, bool) = match kind {
        0 | 1 => ("code.create", json!({ "name": name, "visibility": OPEN[open] }), who < 3 && is_free(m, "")),
        2 | 3 => {
            let parent = old.as_ref().map_or(0, |r| r.open);
            let first = !m.repos.values().any(|r| r.of.as_ref() == Some(&id) && r.by == who);
            let fits = open <= parent && (who < 3 || first && (who == 3 || open == 2));
            let ok = who != NOBODY && m.reads(&id, who) && fits && is_free(m, "");
            ("code.fork", json!({ "repo": id, "name": name, "visibility": OPEN[open] }), ok)
        }
        4 | 5 => {
            let is_open = old.as_ref().is_some_and(|r| open <= r.open);
            let ok = changes && is_active && (is_open || is_as_open(m, open));
            ("code.set_visibility", json!({ "repo": id, "visibility": OPEN[open], "confirm": confirm }), ok)
        }
        6 => ("code.edit_repository", json!({ "repo": id, "name": name }), changes && is_active && is_free(m, &id)),
        7 => ("code.archive", json!({ "repo": id }), changes),
        8 => ("code.unarchive", json!({ "repo": id }), changes),
        9 => {
            let own = m.own_copy(&id, who);
            ("code.delete", json!({ "repo": id, "confirm": confirm }), m.reads(&id, who) && (changes || own))
        }
        _ => {
            let is_deleted = old.as_ref().is_some_and(|r| matches!(r.state, State::Deleted { .. }));
            ("code.restore", json!({ "repo": id }), is_deleted && m.manages(&id, who))
        }
    };
    let said = w.ask(who, op, input.clone(), now);
    assert!(!matches!(said, Err(Fault::Store(_) | Fault::Broken(_))), "{op} {input} {said:?}");
    assert_eq!(said.is_ok(), expected, "{} does {op} with {input} to {old:?}: {said:?}", WHO[who]);
    let Ok(out) = said else { return (op, false) };
    match kind {
        0..=3 => {
            let new = out["id"].as_str().unwrap().to_owned();
            let level = if who > 2 { "write" } else { "manage" };
            assert_eq!(out["access"], level, "{} after {op}", WHO[who]);
            let of = (kind > 1).then(|| id.clone());
            m.names.insert(name.to_lowercase(), new.clone());
            m.repos.insert(new, Known { name, open, state: State::Active, by: who, of });
        }
        _ => {
            let r = m.repos.get_mut(&id).unwrap();
            match kind {
                4 | 5 => r.open = open,
                6 => {
                    m.names.insert(name.to_lowercase(), id.clone());
                    r.name = name;
                }
                7 => r.state = State::Archived,
                8 => r.state = State::Active,
                9 => r.state = State::Deleted { at: now },
                _ => r.state = State::Active,
            }
        }
    }
    (op, true)
}

/// Everyone sees exactly what the model says, by every name a repository ever had.
fn compare(w: &World, m: &Model, now: u64) {
    for (who, called) in WHO.iter().enumerate() {
        for (name, id) in &m.names {
            let seen = w.ask(who, "code.repository", json!({ "repo": name }), now);
            assert_eq!(seen.is_ok(), m.reads(id, who), "{} looks at {name}: {seen:?}", called);
            let Ok(seen) = seen else { continue };
            let r = &m.repos[id];
            assert_eq!((&seen["id"], &seen["name"]), (&json!(id), &json!(r.name)));
            assert_eq!(seen["visibility"], OPEN[r.open]);
            assert_eq!(seen["access"], m.level(id, who));
            let original = r.of.as_ref().filter(|of| m.reads(of, who)).map(|of| &m.repos[of].name);
            assert_eq!(seen["forked_from"], json!(original));
        }
        let all = w.ask(who, "code.repositories", json!({}), now).unwrap();
        let listed: BTreeSet<&str> =
            all["items"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
        let expected: BTreeSet<&str> = m.repos.keys().filter(|id| m.reads(id, who)).map(String::as_str).collect();
        assert_eq!(listed, expected, "{} lists", called);
        let kept = w.ask(who, "code.deleted", json!({}), now).unwrap();
        let kept: BTreeSet<&str> = kept.as_array().unwrap().iter().map(|d| d["repo"].as_str().unwrap()).collect();
        let is_deleted = |id: &String| matches!(m.repos[id].state, State::Deleted { .. });
        let expected = m.repos.keys().filter(|id| is_deleted(id) && m.manages(id, who)).map(String::as_str).collect();
        assert_eq!(kept, expected, "{} can restore", called);
    }
}

#[test]
fn repositories_are_seen_named_and_ended_as_the_simple_account_says() {
    let seeds = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
    let mut done: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
    for seed in 0..seeds {
        let (w, mut m, mut rng, mut now) = (World::new(), Model::default(), Rng(seed), 1000);
        for n in 0..60 {
            now += if rng.one_in(12) { 11 * DAY } else { 1000 };
            while w.engine.ring("r", "code.purge", now).unwrap() {}
            m.pass(now);
            let (op, ok) = step(&w, &mut m, &mut rng, now, n);
            done.entry(op).or_default()[usize::from(ok)] += 1;
            compare(&w, &m, now);
        }
    }
    // Otherwise the run says little.
    for (op, [refused, done]) in &done {
        assert!(*refused > 0 && *done > 0, "{op}: refused {refused}, done {done}");
    }
    assert_eq!(done.len(), 8, "{done:?}");
}

/// ACC-5 and ACC-11. What was done in a repository through a program or in a run says so.
#[test]
fn what_a_program_or_a_run_does_in_a_repository_says_so() {
    let files = Files::memory();
    let s = app::engine(Arc::new(MemStore::default()), files.clone());
    let boss = Actor::member(&world::found(&s, "r").owner, "api");
    let ways = [
        boss.clone(),
        Actor { client: Some("script".into()), ..boss.clone() },
        Actor { client: Some("runner".into()), run: Some("r7".into()), ..boss },
    ];
    for (n, who) in ways.iter().enumerate() {
        let ask = |op: &str, input: Value| {
            let r = world::ask(&s, "r", who, op, input, None, 5);
            r.unwrap_or_else(|e| panic!("{op}: {e:?}")).output
        };
        let is = |v: &Value| assert_eq!(*v, serde_json::to_value(who.author()).unwrap());
        let name = format!("app{n}");
        let repo = ask("code.create", json!({ "name": name }))["id"].as_str().unwrap().to_owned();
        let push = Pushing { repo: &repo, branch: "main", from: None, parents: &[], files: &[("a", "1")] };
        world::push(&s, &files, "r", who, &push, 5).unwrap();
        is(&ask("code.branches", json!({ "repo": repo }))["items"][0]["moved_by"]);
        let allow = json!({ "repo": repo, "secret": "0123456789abcdef", "reason": "An example" });
        ask("code.allow_secret", allow);
        is(&ask("code.secrets", json!({ "repo": repo }))["items"][0]["allowed"]["by"]);
        ask("code.delete", json!({ "repo": repo, "confirm": name }));
        let gone = ask("code.deleted", json!({}));
        is(&gone.as_array().unwrap().iter().find(|d| d["name"] == name).unwrap()["by"]);
    }
}

/// CODE-13. A project that comes from elsewhere can bring many at once, such as the keys of its tests.
/// One code allows exactly those, and nothing that comes with them later.
#[test]
fn credentials_that_came_together_are_allowed_together() {
    let files = Files::memory();
    let s = app::engine(Arc::new(MemStore::default()), files.clone());
    let boss = Actor::member(&world::found(&s, "r").owner, "api");
    let ask = |who: &Actor, op: &str, input: Value| match world::ask(&s, "r", who, op, input, None, 5) {
        Ok(r) => Ok(r.output),
        Err(Fault::Refused(r)) => Err(r),
        Err(e) => panic!("{op}: {e:?}"),
    };
    let repo = ask(&boss, "code.create", json!({ "name": "old" })).unwrap()["id"].as_str().unwrap().to_owned();
    let main = Pushing { repo: &repo, branch: "main", from: None, parents: &[], files: &[("a", "1")] };
    let mut at = world::push(&s, &files, "r", &boss, &main, 5).unwrap();
    // In two parts, so that this file has none.
    let key = |n: usize| format!("KEY={}Q7WXN2PLR5TVZK{}M\n", "AKIA", ["2", "3", "4", "5"][n % 4]);
    let mut save = |many: usize| {
        let write = |n: usize| json!({ "do": "add", "path": format!("tests/{n}/env"), "text": key(n) });
        let changes: Vec<Value> = (0..many).map(write).collect();
        let edit = json!({ "repo": repo, "branch": "main", "from": at, "message": "Bring it", "changes": changes });
        let r = ask(&boss, "code.edit", edit)?;
        at = r["commit"].as_str().unwrap().parse().unwrap();
        Ok::<(), kernel::op::Refusal>(())
    };
    let refused = save(3).unwrap_err();
    let one = refused.detail["secrets"][0]["secret"].as_str().unwrap().to_owned();
    let all = refused.detail["all"].as_str().unwrap().to_owned();
    assert_eq!((&refused.detail["how_many"], refused.detail["secrets"][2]["path"].is_string()), (&json!(3), true));
    assert!(refused.message.ends_with(&format!("The code {all} allows all 3 of them at once.")), "{}", refused.message);
    let allow = |code: &str| json!({ "repo": repo, "secret": code, "reason": "Only for tests" });

    // One more than was allowed is not what was allowed.
    ask(&boss, "code.allow_secret", allow(&all)).unwrap();
    let four = save(4).unwrap_err();
    assert_eq!(four.detail["how_many"], 4);
    save(3).unwrap();
    let listed = ask(&boss, "code.secrets", json!({ "repo": repo })).unwrap()["items"].clone();
    let listed = listed.as_array().unwrap();
    assert_eq!(listed.len(), 3, "each by itself, and no longer all of them as one: {listed:?}");
    for c in listed {
        assert_eq!((&c["allowed"]["reason"], c["from"]["path"].is_string()), (&json!("Only for tests"), true), "{c}");
    }
    assert!(listed.iter().any(|c| c["id"] == one.as_str()));
}
