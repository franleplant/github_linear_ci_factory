//! What a repository is made of and which of it is vulnerable (CODE-14), through random changes of
//! files, versions and what is published, against a separate and much simpler account.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use code::parts::{self, Compared, Licenses, Published, Stand};
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use packages::Ecosystem;
use packages::advisory::{Advisory, Range, Severity};
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::world;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

const PACKAGES: [&str; 5] = ["ash", "birch", "cedar", "elm", "fir"];
const FILES: [&str; 3] = ["Cargo.lock", "tools/Cargo.lock", "vendor/x/Cargo.lock"];

/// One problem in versions `from..fixed` of a package, perhaps published twice.
#[derive(Clone, Debug)]
struct Problem {
    package: usize,
    from: u64,
    fixed: u64,
    twice: bool,
}
#[derive(Default)]
struct Shop {
    stamp: u64,
    known: bool,
    all: BTreeMap<u64, Problem>,
}
struct Desk(Mutex<Shop>);
impl Published for Desk {
    fn stamp(&self) -> u64 {
        self.0.lock().unwrap().stamp
    }
    fn stands(&self, of: &BTreeSet<Ecosystem>) -> Vec<Stand> {
        let s = self.0.lock().unwrap();
        of.iter().map(|&ecosystem| Stand { ecosystem, at: s.known.then_some(s.stamp), problem: None }).collect()
    }
    fn about(&self, _: Ecosystem, package: &str) -> Result<Vec<Advisory>, Fault> {
        let s = self.0.lock().unwrap();
        let mut out = Vec::new();
        for (n, p) in s.all.iter().filter(|(_, p)| s.known && PACKAGES[p.package] == package) {
            let one = |id: String, aliases: Vec<String>| Advisory {
                id,
                aliases,
                package: package.into(),
                summary: String::new(),
                severity: Severity::High,
                ranges: vec![Range {
                    from: format!("{}.0.0", p.from),
                    fixed: Some(format!("{}.0.0", p.fixed)),
                    last: None,
                }],
                versions: vec![],
                published: String::new(),
            };
            out.push(one(format!("RUSTSEC-{n}"), vec![format!("CVE-{n}")]));
            if p.twice {
                out.push(one(format!("GHSA-{n}"), vec![format!("CVE-{n}")]));
            }
        }
        Ok(out)
    }
}

/// What each file says, by name of the package and version.
type Tree = BTreeMap<usize, BTreeSet<(usize, u64)>>;
struct World {
    engine: Engine,
    boss: Actor,
    desk: Desk,
    compared: RefCell<Compared>,
}
impl World {
    fn ask(&self, op: &str, input: Value, now: u64) -> Result<Value, Fault> {
        world::ask(&self.engine, "r", &self.boss, op, input, None, now).map(|r| r.output)
    }
    fn licenses(&self, now: u64, rng: &mut Rng) {
        while let Some(e) = self.engine.take_effect("r", parts::LICENSES, "test", 10, now).unwrap() {
            let mut out = Licenses::default();
            let look = |v: &kernel::View| parts::unlicensed(v, &e.payload);
            for key in self.engine.look("r", Actor::nobody("system"), now, look).unwrap().0 {
                if rng.one_in(10) {
                    out.failed.insert(key.0);
                    break;
                }
                let license = (key.1 != "fir").then(|| format!("{}-{}", key.1, key.2));
                out.found.push((key, license));
            }
            self.engine.finish_effect("r", &e, serde_json::to_value(out).unwrap(), now).unwrap();
        }
    }
    fn compare(&self, now: u64) {
        while parts::check(&self.engine, "r", now, &self.desk, &mut self.compared.borrow_mut()).unwrap() {}
    }
    /// Lets everything that follows from a change happen.
    fn settle(&self, now: u64, rng: &mut Rng) {
        while parts::read(&self.engine, "r", now).unwrap() {}
        self.compare(now);
        self.licenses(now, rng);
        self.compare(now);
    }
}
fn text(packages: &BTreeSet<(usize, u64)>) -> String {
    let index = "registry+https://github.com/rust-lang/crates.io-index";
    let one = |(p, v): &(usize, u64)| {
        format!("[[package]]\nname = \"{}\"\nversion = \"{v}.0.0\"\nsource = \"{index}\"\n", PACKAGES[*p])
    };
    let none = if packages.is_empty() { "package = []\n" } else { "" };
    format!("version = 4\n{none}") + &packages.iter().map(one).collect::<String>()
}

fn run(seed: u64, seen: &mut BTreeMap<&'static str, usize>) {
    let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
    let boss = Actor::member(&world::found(&engine, "r").owner, "api");
    let w = World { engine, boss, desk: Desk(Mutex::new(Shop::default())), compared: RefCell::default() };
    w.ask("code.create", json!({ "name": "app", "visibility": "private" }), 2).unwrap();
    let (mut rng, mut now, mut tree, mut tip) = (Rng(seed), 1000, Tree::new(), Value::Null);
    // Which problems were dismissed, and which were ever found here.
    let (mut dismissed, mut ever) = (BTreeSet::<u64>::new(), BTreeSet::<u64>::new());
    let mut count = |what| *seen.entry(what).or_default() += 1;
    for n in 0..40 {
        now += 24 * 3_600_000;
        match rng.below(5) {
            0 | 1 => {
                let file = rng.below(FILES.len());
                let new: BTreeSet<_> =
                    (0..rng.below(4)).map(|_| (rng.below(PACKAGES.len()), rng.below(6) as u64)).collect();
                let what = match tree.get(&file) {
                    Some(old) if *old == new => continue,
                    Some(_) if rng.one_in(4) => "delete",
                    Some(_) => "write",
                    None => "add",
                };
                let mut change = json!({ "do": what, "path": FILES[file] });
                if what == "delete" {
                    tree.remove(&file);
                    count("file deleted");
                } else {
                    change["text"] = text(&new).into();
                    tree.insert(file, new);
                }
                let input = json!({ "repo": "app", "from": tip, "message": "x", "changes": [change] });
                tip = w.ask("code.edit", input, now).unwrap()["commit"].clone();
            }
            2 | 3 => {
                let mut s = w.desk.0.lock().unwrap();
                s.stamp += 1;
                s.known |= rng.one_in(3);
                let from = rng.below(5) as u64;
                let fixed = from + 1 + rng.below(3) as u64;
                let p = Problem { package: rng.below(PACKAGES.len()), from, fixed, twice: rng.one_in(2) };
                if rng.one_in(4) {
                    // Withdrawn, or corrected.
                    if let Some(k) = s.all.keys().next().copied() {
                        s.all.remove(&k);
                    }
                }
                s.all.insert(n, p);
            }
            _ => {
                let all = w.ask("code.vulnerabilities", json!({ "repo": "app" }), now).unwrap();
                let open = |x: &&Value| x["gone_at"].is_null() && x["dismissed"].is_null();
                if let Some(x) = all["items"].as_array().unwrap().iter().find(open) {
                    let input = json!({ "repo": "app", "vulnerability": x["id"], "reason": "Never called." });
                    w.ask("code.dismiss_vulnerability", input, now).unwrap();
                    dismissed.insert(number(x));
                    count("dismissed");
                }
            }
        }
        w.settle(now, &mut rng);

        // By hand: every problem that a version in a file has. What others brought along is left out.
        let s = w.desk.0.lock().unwrap();
        let mut expected: BTreeMap<u64, BTreeMap<u64, BTreeSet<&str>>> = BTreeMap::new();
        for (f, packages) in tree.iter().filter(|(f, _)| **f != 2) {
            for (p, v) in packages {
                for n in s
                    .all
                    .iter()
                    .filter(|(_, x)| s.known && x.package == *p && (x.from..x.fixed).contains(v))
                    .map(|(n, _)| n)
                {
                    expected.entry(*n).or_default().entry(*v).or_default().insert(FILES[*f]);
                }
            }
        }
        drop(s);
        ever.extend(expected.keys());
        let all = w.ask("code.vulnerabilities", json!({ "repo": "app" }), now).unwrap();
        assert_eq!(all["checking"], false);
        let mut found: BTreeMap<u64, BTreeMap<u64, BTreeSet<&str>>> = BTreeMap::new();
        for x in all["items"].as_array().unwrap() {
            let n = number(x);
            assert!(ever.contains(&n), "seed {seed}: {x}");
            assert_eq!(!x["dismissed"].is_null(), dismissed.contains(&n), "seed {seed}: {x}");
            if !x["gone_at"].is_null() {
                assert!(!expected.contains_key(&n), "seed {seed}: {x}");
                count("gone");
                continue;
            }
            for u in x["uses"].as_array().unwrap() {
                let v = major(&u["version"]);
                let files = u["files"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
                let fixed = w.desk.0.lock().unwrap().all[&n].fixed;
                assert_eq!(major(&u["fixed_in"]), fixed);
                assert!(found.entry(n).or_default().insert(v, files).is_none(), "seed {seed}: said twice: {x}");
                count("found");
            }
        }
        assert_eq!(found, expected, "seed {seed}, step {n}");

        let all = w.ask("code.dependencies", json!({ "repo": "app" }), now).unwrap();
        let used: BTreeSet<(usize, u64)> =
            tree.iter().filter(|(f, _)| **f != 2).flat_map(|(_, p)| p).copied().collect();
        let listed = all["items"].as_array().unwrap().iter().map(|d| {
            let name = d["name"].as_str().unwrap();
            if let Some(l) = d["license"].as_str() {
                assert_eq!(l, format!("{name}-{}", d["version"].as_str().unwrap()));
                count("licensed");
            }
            (PACKAGES.iter().position(|p| *p == name).unwrap(), major(&d["version"]))
        });
        assert_eq!(listed.collect::<BTreeSet<_>>(), used, "seed {seed}, step {n}");
    }
    // In the end every license that can be known is, however often it could not be asked for.
    for _ in 0..200 {
        now += 12 * 3_600_000;
        w.licenses(now, &mut Rng(1));
    }
    let all = w.ask("code.dependencies", json!({ "repo": "app", "license": "" }), now).unwrap();
    assert!(all["items"].as_array().unwrap().iter().all(|d| d["name"] == "fir"), "seed {seed}: {all}");
}
fn major(v: &Value) -> u64 {
    v.as_str().unwrap().split('.').next().unwrap().parse().unwrap()
}
/// All names of a problem end with its number.
fn number(x: &Value) -> u64 {
    x["names"][0].as_str().unwrap().rsplit('-').next().unwrap().parse().unwrap()
}

#[test]
fn what_is_vulnerable_is_what_the_simple_account_says() {
    let seeds = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    let mut seen = BTreeMap::new();
    for seed in 0..seeds {
        run(seed, &mut seen);
    }
    // Otherwise the run says little.
    for what in ["file deleted", "dismissed", "gone", "found", "licensed"] {
        assert!(seen.get(what).is_some_and(|n| *n > 5), "{what}: {seen:?}");
    }
}
