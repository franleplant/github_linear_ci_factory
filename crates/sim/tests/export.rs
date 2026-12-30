//! Exports (ADM-8): what goes in, what never does (ACC-13), and that other programs can use it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods, clippy::disallowed_types)]

use admin::export::{self, Contents, Export, State};
use files::store::{Contents as _, Files};
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::world::{self, Pushing};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;
/// The owner, two members, and a guest.
const WHO: [&str; 4] = ["owner", "ada", "ben", "guest"];

struct World {
    engine: Engine,
    files: Files,
    ids: Vec<String>,
}
impl World {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let owner = world::found(&engine, "r").owner;
        let boss = Actor::member(&owner, "api");
        let mut ids = vec![owner];
        for (name, role) in [("ada", "member"), ("ben", "member"), ("guest", "guest")] {
            let input = json!({ "name": name, "kind": "person", "role": role });
            let m = world::insist(&engine, "r", &boss, "access.add_member", input, name, 1).unwrap().output;
            ids.push(m["id"].as_str().unwrap().to_owned());
        }
        World { engine, files, ids }
    }
    fn actor(&self, who: usize) -> Actor {
        Actor { in_person: true, ..Actor::member(&self.ids[who], "web") }
    }
    fn ask(&self, who: usize, op: &str, input: Value, now: u64) -> Result<Value, Fault> {
        world::ask(&self.engine, "r", &self.actor(who), op, input, Some(format!("{now} {op}")), now).map(|r| r.output)
    }
    fn get(&self, who: usize, id: &str, now: u64) -> Result<Export, Fault> {
        let e = world::ask(&self.engine, "r", &self.actor(who), "exports.get", json!({ "export": id }), None, now)?;
        Ok(serde_json::from_value(e.output).unwrap())
    }
    fn work(&self, now: u64) -> bool {
        let rang = ["exports.begin", "exports.forget"].map(|t| self.engine.ring("r", t, now).unwrap());
        rang.contains(&true) || export::work(&self.engine, "r", now).unwrap()
    }
    /// Downloads an export, in pieces of an odd size, and unpacks it with the usual program.
    fn unpack(&self, who: usize, id: &str, now: u64) -> Result<Folder, Fault> {
        let look = |v: &kernel::View| export::download(v, id);
        let (e, archive) = self.engine.look("r", self.actor(who), now, look)?.0;
        assert_eq!(e.size, archive.size());
        let (mut all, mut piece) = (Vec::new(), vec![0; 70_001]);
        while all.len() as u64 != archive.size() {
            let n = archive.read_at(all.len() as u64, &mut piece).unwrap();
            assert!(n > 0);
            all.extend(&piece[..n]);
        }
        let folder = Folder::new();
        std::fs::write(folder.0.join("export.tar"), all).unwrap();
        run(&folder.0, "tar", &["-xf", "export.tar"]);
        std::fs::remove_file(folder.0.join("export.tar")).unwrap();
        run(&folder.0, "sha256sum", &["--quiet", "--strict", "--check", "SHA256SUMS"]);
        Ok(folder)
    }
}

/// Goes away with what is in it.
struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let at = std::env::temp_dir().join(format!("plumbline-export-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&at).unwrap();
        Folder(at)
    }
    fn lines(&self, kind: &str) -> Vec<Value> {
        let Ok(all) = std::fs::read_dir(self.0.join(kind)) else { return vec![] };
        let mut all: Vec<_> = all.map(|f| f.unwrap().path()).collect();
        all.sort();
        let text = all.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect::<String>();
        text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }
    fn texts(&self, kind: &str) -> BTreeSet<String> {
        self.lines(kind).iter().map(|m| m["text"].as_str().unwrap().to_owned()).collect()
    }
    fn has(&self, path: &str) -> bool {
        self.0.join(path).exists()
    }
    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).unwrap()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn run(at: &Path, program: &str, args: &[&str]) -> String {
    let mut c = Command::new(program);
    c.env("GIT_CONFIG_NOSYSTEM", "1").env("HOME", at).args(args).current_dir(at);
    let o = c.output().unwrap();
    assert!(o.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

/// Each kind of record that the product keeps is either in an export or left out with a reason.
#[test]
fn nothing_is_forgotten() {
    fn tables(at: &Path, found: &mut BTreeSet<String>) {
        for f in std::fs::read_dir(at).unwrap().map(|f| f.unwrap().path()) {
            if f.is_dir() {
                tables(&f, found);
            } else if f.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&f).unwrap();
                let names = text.split("const TABLE: &'static str = \"").skip(1);
                found.extend(names.map(|t| t.split('"').next().unwrap().to_owned()));
                // Those of a macro: `Name "table" (it) Key = …`.
                found.extend(text.lines().filter_map(|l| {
                    let (_, rest) = l.strip_prefix("    ")?.split_once(" \"")?;
                    let (table, rest) = rest.split_once('"')?;
                    let key = rest.starts_with(" (") && rest.contains(") ") && rest.contains(" = ");
                    (key && table.contains('_')).then(|| table.to_owned())
                }));
            }
        }
    }
    let mut there = BTreeSet::new();
    for area in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).unwrap() {
        let area = area.unwrap();
        if area.file_name() != "sim" && area.path().join("src").is_dir() {
            tables(&area.path().join("src"), &mut there);
        }
    }
    let w = World::new();
    let contents = w.engine.service::<Contents>().unwrap();
    let mut said = BTreeSet::new();
    let known = contents.kinds.iter().map(|k| k.table).chain(contents.left_out.iter().map(|(t, _)| *t));
    for table in known {
        assert!(said.insert(table.to_owned()), "{table} is said twice");
    }
    assert_eq!(there.difference(&said).collect::<Vec<_>>(), Vec::<&String>::new(), "say what to do in app::export");
    assert_eq!(said.difference(&there).collect::<Vec<_>>(), Vec::<&String>::new(), "these are no more");
    let folders: BTreeSet<_> = contents.kinds.iter().map(|k| k.name).collect();
    assert_eq!(folders.len(), contents.kinds.len());
}

/// A repository, a ticket, a file and a comment, out again and used by other programs.
#[test]
fn other_programs_can_use_it() {
    let w = World::new();
    let boss = w.actor(0);
    let repo = w.ask(0, "code.create", json!({ "name": "shop", "visibility": "private" }), 10).unwrap();
    let id = repo["id"].as_str().unwrap();
    let mut p = Pushing { repo: id, branch: "main", from: None, parents: &[], files: &[("till.txt", "1\n")] };
    let first = world::push(&w.engine, &w.files, "r", &boss, &p, 20_000).unwrap();
    let parents = [first];
    p = Pushing { from: Some(first), parents: &parents, files: &[("till.txt", "2\n"), ("read.me", "Hello")], ..p };
    let second = world::push(&w.engine, &w.files, "r", &boss, &p, 30_000).unwrap();
    let ticket = json!({ "team": "core", "title": "Count the till", "description": "With \"quotes\"\nand lines." });
    let ticket = w.ask(0, "tickets.create", ticket, 40_000).unwrap();
    let subject = format!("ticket:{}", ticket["id"].as_str().unwrap());
    let long = format!("{}.txt", "ein sehr langer Name für eine Datei ".repeat(4));
    let put = json!({ "name": long, "base64": "aGVsbG8=" });
    let file = w.ask(0, "files.put", put, 50_000).unwrap()["id"].as_str().unwrap().to_owned();
    let comment = json!({ "conversation": subject, "text": "See this.", "files": [file] });
    w.ask(0, "chat.post", comment, 60_000).unwrap();

    // Nobody else can have it, and a program cannot ask for it in someone's name.
    for who in 1..4 {
        assert!(w.ask(who, "exports.start", json!({ "of": "organization" }), 70_000).is_err());
    }
    let program = Actor::member(&w.ids[0], "api");
    let input = json!({ "of": "organization" });
    assert!(world::ask(&w.engine, "r", &program, "exports.start", input, None, 70_000).is_err());

    let e = w.ask(0, "exports.start", json!({ "of": "organization" }), 80_000).unwrap();
    let id = e["id"].as_str().unwrap();
    assert!(w.ask(0, "exports.start", json!({ "of": "organization" }), 80_500).is_err(), "one at a time");
    while w.work(90_000) {}
    let ready = w.get(0, id, 90_000).unwrap();
    assert!(matches!(ready.state, State::Ready { .. }), "{ready:?}");
    assert_eq!(ready.missing, 0);
    assert!(w.unpack(1, id, 90_000).is_err());
    let f = w.unpack(0, id, 90_000).unwrap();

    run(&f.0, "git", &["clone", "-q", "repositories/shop.git", "work"]);
    assert_eq!(run(&f.0.join("work"), "git", &["rev-parse", "HEAD"]).trim(), second.to_string());
    assert_eq!(run(&f.0.join("work"), "git", &["rev-list", "--count", "HEAD"]).trim(), "2");
    run(&f.0.join("repositories/shop.git"), "git", &["fsck", "--strict"]);
    assert_eq!(f.read("work/till.txt"), "2\n");

    let tickets = f.lines("tickets");
    assert_eq!(tickets.len(), 1);
    assert_eq!(tickets[0]["description"], "With \"quotes\"\nand lines.");
    assert_eq!(f.texts("messages"), BTreeSet::from(["See this.".to_owned()]));
    assert_eq!(f.lines("messages")[0]["files"], json!([file]));
    let inside: Vec<_> = std::fs::read_dir(f.0.join("files").join(&file)).unwrap().collect();
    assert_eq!(inside.len(), 1);
    let inside = inside.into_iter().next().unwrap().unwrap();
    assert_eq!(
        (inside.file_name().to_str().unwrap(), &std::fs::read(inside.path()).unwrap()[..]),
        (long.trim(), &b"hello"[..])
    );
    assert!(f.lines("history").iter().any(|h| h["event"] == "ticket.created" && h["member"] == w.ids[0]));

    // Every folder is explained, and every field in it.
    let readme = f.read("README.md");
    for (kind, n) in &ready.records {
        assert_eq!(f.lines(kind).len() as u64, *n, "{kind}");
        if *n > 0 {
            assert!(readme.contains(&format!("- `{kind}`: ")), "{kind}");
            let schema: Value = serde_json::from_str(&f.read(&format!("schemas/{kind}.schema.json"))).unwrap();
            for l in f.lines(kind) {
                for field in l.as_object().unwrap().keys() {
                    assert!(
                        schema["properties"][field].is_object() || schema["properties"][field] == true,
                        "{kind}.{field}"
                    );
                }
            }
        }
    }
    // It is there for a week, and then only that it was made.
    let until = 90_000 + 7 * DAY;
    while w.work(until) {}
    assert_eq!(w.get(0, id, until).unwrap().state, State::Expired);
    assert!(w.unpack(0, id, until).is_err());
}

#[derive(Clone, Default)]
struct Said {
    by: usize,
    /// Who can read it.
    to: BTreeSet<usize>,
}

/// Random conversations and exports, against a simple account of who can read what.
#[test]
fn nobody_gets_what_they_cannot_read() {
    let seeds = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
    let mut announced = 0;
    for seed in 0..seeds {
        announced += conversations(seed);
    }
    assert!(announced > 0, "no export with private conversations was made");
}
fn conversations(seed: u64) -> usize {
    let mut rng = Rng(seed);
    let w = World::new();
    let everyone = BTreeSet::from([0, 1, 2]);
    let mut places: Vec<(String, BTreeSet<usize>)> = Vec::new();
    let open = w.ask(0, "chat.create_channel", json!({ "name": "all", "private": false }), 10).unwrap();
    for who in [1, 2] {
        w.ask(who, "chat.join_channel", json!({ "channel": open["id"] }), 10 + who as u64).unwrap();
    }
    places.push((format!("channel:{}", open["id"].as_str().unwrap()), everyone));
    let private = w.ask(1, "chat.create_channel", json!({ "name": "two", "private": true }), 13).unwrap();
    let private = private["id"].as_str().unwrap().to_owned();
    let add = json!({ "channel": private, "members": [w.ids[2]] });
    w.ask(1, "chat.add_members", add, 14).unwrap();
    places.push((format!("channel:{private}"), BTreeSet::from([1, 2])));
    for (n, (a, b)) in [(0, 1), (1, 2), (0, 2)].into_iter().enumerate() {
        let d = w.ask(a, "chat.open_direct", json!({ "members": [w.ids[b]] }), 20 + n as u64).unwrap();
        places.push((format!("channel:{}", d["id"].as_str().unwrap()), BTreeSet::from([a, b])));
    }
    let mut said: BTreeMap<String, Said> = BTreeMap::new();
    let mut drafts: BTreeMap<(usize, usize), String> = BTreeMap::new();
    let mut now = HOUR;
    let mut announced = 0;
    for round in 0..3 {
        for n in 0..12 {
            now += 1000;
            let at = rng.below(places.len());
            let (place, to) = places[at].clone();
            let who = *to.iter().nth(rng.below(to.len())).unwrap();
            let text = format!("Words {round} {n}");
            if rng.one_in(4) {
                w.ask(who, "chat.save_draft", json!({ "conversation": place, "text": text }), now).unwrap();
                drafts.insert((who, at), text);
            } else {
                w.ask(who, "chat.post", json!({ "conversation": place, "text": text }), now).unwrap();
                drafts.remove(&(who, at));
                said.insert(text, Said { by: who, to });
            }
        }
        let who = rng.below(WHO.len());
        let (of, private) = match rng.below(4) {
            0 => ("mine", false),
            1 => ("organization", false),
            _ => ("organization", true),
        };
        now += 1000;
        let input = json!({ "of": of, "private": private, "reason": if private { "A legal case" } else { "" } });
        if private {
            assert!(
                w.ask(who, "exports.start", json!({ "of": of, "private": true }), now).is_err(),
                "without a reason"
            );
            now += 1000;
        }
        let asked = w.ask(who, "exports.start", input, now);
        assert_eq!(asked.is_ok(), of == "mine" || who == 0, "{seed}: {asked:?}");
        let Ok(e) = asked else { continue };
        let id = e["id"].as_str().unwrap();
        if private {
            while w.work(now) {}
            for other in 0..WHO.len() {
                let e = w.get(other, id, now).unwrap();
                assert!(matches!(e.state, State::Announced { .. }), "everyone is told first");
                assert_eq!((e.reason.as_str(), &e.by.member), ("A legal case", &w.ids[who]));
            }
            now += DAY;
            announced += 1;
        }
        // Now and then a server stops in the middle of a step.
        for _ in 0..1000 {
            if matches!(w.get(who, id, now).unwrap().state, State::Ready { .. }) {
                break;
            }
            if rng.one_in(9) {
                w.engine.take_effect("r", "exports.make", "gone", 1000, now).unwrap();
                now += 2000;
            } else {
                w.work(now);
            }
        }
        assert!(matches!(w.get(who, id, now).unwrap().state, State::Ready { .. }), "{seed}");
        let f = w.unpack(who, id, now).unwrap();
        let expected = said.iter().filter(|(_, s)| match (of, private) {
            ("mine", _) => s.by == who,
            (_, true) => true,
            _ => s.to.contains(&who),
        });
        assert_eq!(f.texts("messages"), expected.map(|(t, _)| t.clone()).collect(), "{seed}");
        let own = |((d, _), t): (&(usize, usize), &String)| (*d == who).then(|| t.clone());
        assert_eq!(f.texts("drafts"), drafts.iter().filter_map(own).collect(), "{seed}");
        // Nor is anything of it anywhere else.
        if of == "mine" {
            assert!(!f.has("members") || f.lines("members").len() == 1);
        }
        let all = run(&f.0, "sh", &["-c", "grep -rhoE 'Words [0-9]+ [0-9]+' . || true"]);
        let found: BTreeSet<&str> = all.lines().collect();
        for (t, s) in &said {
            assert!(private || s.to.contains(&who) || !found.contains(t.as_str()), "{seed}: {t}");
        }
        for ((d, _), t) in &drafts {
            assert!(*d == who || !found.contains(t.as_str()), "{seed}: a draft of someone else");
        }
    }
    announced
}

/// An export ends with the right to make it, and whoever may stop it does.
#[test]
fn it_stops_with_the_right_to_make_it() {
    let w = World::new();
    let role = |role: &str, now| w.ask(0, "access.set_role", json!({ "member": w.ids[1], "role": role }), now).unwrap();
    role("admin", 10);
    let all = json!({ "of": "organization" });
    let e = w.ask(1, "exports.start", all.clone(), 20).unwrap();
    assert!(w.work(30));
    role("member", 40);
    while w.work(50) {}
    assert!(matches!(w.get(1, e["id"].as_str().unwrap(), 60).unwrap().state, State::Failed { .. }));

    role("admin", 70);
    let e = w.ask(1, "exports.start", all.clone(), 80).unwrap();
    let id = e["id"].as_str().unwrap();
    while w.work(90) {}
    w.unpack(1, id, 95).unwrap();
    role("member", 100);
    assert!(w.unpack(1, id, 110).is_err(), "what was made before is not for them any more");
    assert!(w.ask(2, "exports.delete", json!({ "export": id }), 120).is_err());
    w.ask(0, "exports.delete", json!({ "export": id }), 130).unwrap();
    assert!(matches!(w.get(0, id, 140).unwrap().state, State::Stopped { .. }));

    let e = json!({ "of": "organization", "private": true, "reason": "Moving away" });
    // A program with the owner's token is not the owner in person.
    let program = Actor { in_person: false, ..w.actor(0) };
    assert!(world::ask(&w.engine, "r", &program, "exports.start", e.clone(), Some("program".into()), 9).is_err());
    let e = w.ask(0, "exports.start", e, 150).unwrap();
    let id = e["id"].as_str().unwrap();
    w.ask(0, "exports.delete", json!({ "export": id }), 160).unwrap();
    while w.work(2 * DAY) {}
    assert!(matches!(w.get(0, id, 2 * DAY).unwrap().state, State::Stopped { .. }), "it never began");
}

/// ADM-14: reading what a legal hold kept takes the export that everyone is told of, and that one does
/// not tell others about the hold.
#[test]
fn what_a_hold_kept_is_only_in_an_announced_export() {
    let w = World::new();
    let hold = json!({ "on": { "member": w.ids[1] }, "reason": "Case 12" });
    w.ask(0, "holds.begin", hold, 2).unwrap();
    let c = w.ask(1, "chat.create_channel", json!({ "name": "all", "private": false }), 3).unwrap();
    let on = format!("channel:{}", c["id"].as_str().unwrap());
    let m = w.ask(1, "chat.post", json!({ "conversation": on, "text": "Burn the papers" }), 4).unwrap();
    w.ask(1, "chat.delete", json!({ "message": m["message"]["id"] }), 5).unwrap();

    let mut now = 10;
    for private in [false, true] {
        let input =
            json!({ "of": "organization", "private": private, "reason": if private { "A legal case" } else { "" } });
        let id = w.ask(0, "exports.start", input, now).unwrap()["id"].as_str().unwrap().to_owned();
        now += 2 * DAY;
        while w.work(now) {}
        let out = w.unpack(0, &id, now).unwrap();
        assert_eq!(
            (out.lines("legal-holds").len(), out.lines("held-content").len()),
            if private { (1, 1) } else { (0, 0) }
        );
        assert_eq!(
            run(&out.0, "sh", &["-c", "grep -rl 'Burn the papers' . | wc -l"]).trim(),
            if private { "1" } else { "0" }
        );
        let told = w.get(0, &id, now).unwrap().records.get("held-content").copied().unwrap_or(0);
        assert_eq!(told, u64::from(private), "without it being announced, there is nothing of it");
        if private {
            let seen = w.get(2, &id, now).unwrap().records;
            assert!(!seen.is_empty() && !seen.keys().any(|k| k.contains("hold") || k.contains("held")), "{seen:?}");
        }
    }
}

/// Tickets of a team that Ada can see are linked to tickets of a team that she cannot see.
#[test]
fn what_they_cannot_see_is_not_named() {
    let w = World::new();
    let secret = json!({ "handle": "secret", "name": "Secret", "visibility": "private" });
    w.ask(0, "access.create_team", secret, 10).unwrap();
    let mut now = 100;
    let mut make = |who: usize, team: &str, title: &str| {
        now += 1;
        let t = w.ask(who, "tickets.create", json!({ "team": team, "title": title }), now).unwrap();
        t["id"].as_str().unwrap().to_owned()
    };
    let (seen, other) = (make(1, "core", "Paint the door"), make(1, "core", "Buy paint"));
    let copy = make(1, "core", "Paint the door again");
    let hidden = ["Plan", "Budget", "Reason", "Old plan"].map(|t| make(0, "secret", t));
    let link = |ticket: &str, how: &str, to: &str, now: u64| {
        let input = json!({ "ticket": ticket, "kind": how, "other": to });
        w.ask(0, "tickets.link", input, now).unwrap();
    };
    link(&seen, "child_of", &hidden[0], 201);
    link(&seen, "blocked_by", &hidden[1], 202);
    link(&seen, "related_to", &hidden[2], 203);
    link(&seen, "blocked_by", &other, 204);
    link(&copy, "duplicate_of", &hidden[3], 205);
    // She could see this one, and followed it, until it was moved.
    let moved = make(1, "core", "Later secret");
    w.ask(0, "chat.post", json!({ "conversation": format!("ticket:{moved}"), "text": "Look at this" }), 300).unwrap();
    w.ask(0, "tickets.move", json!({ "ticket": moved, "team": "secret" }), 400).unwrap();
    assert!(w.ask(1, "tickets.get", json!({ "ticket": moved }), 401).is_err());

    // And she was told of something in the other team while she was in it.
    let left = make(0, "secret", "Only for a while");
    w.ask(0, "access.add_to_team", json!({ "team": "secret", "member": w.ids[1] }), 500).unwrap();
    w.ask(0, "tickets.update", json!({ "ticket": left, "assignee": w.ids[1] }), 501).unwrap();
    while world::follow(&w.engine, "r", 501).unwrap() {}
    let told = |now: u64| w.ask(1, "inbox.list", json!({}), now).unwrap().to_string().contains(&left);
    assert!(told(502));
    w.ask(0, "access.remove_from_team", json!({ "team": "secret", "member": w.ids[1] }), 503).unwrap();
    assert!(!told(504));

    let export = |who: usize, of: &str, private: bool, mut now: u64| {
        let input = json!({ "of": of, "private": private, "reason": if private { "A legal case" } else { "" } });
        let id = w.ask(who, "exports.start", input, now).unwrap()["id"].as_str().unwrap().to_owned();
        now += if private { DAY } else { 0 };
        while w.work(now) {}
        w.unpack(who, &id, now).unwrap()
    };
    let found = |f: &Folder, id: &str| run(&f.0, "sh", &["-c", &format!("grep -rF '{id}' . || true")]);
    let mine = export(1, "mine", false, HOUR);
    let own = mine.lines("tickets");
    assert_eq!(own.len(), 3, "{own:?}");
    for id in hidden.iter().chain([&moved, &left]) {
        assert_eq!(found(&mine, id), "");
    }
    assert!(!mine.lines("inbox").is_empty());
    let secret = |i: &Value| i["lines"].as_array().unwrap().iter().any(|l| l["place"] != "team:core");
    assert!(!mine.lines("inbox").iter().any(secret), "{:?}", mine.lines("inbox"));
    // It says that there is something, as the ticket itself does, and what she can see is there.
    let ticket = |id: &str| own.iter().find(|t| t["id"] == id).unwrap().clone();
    assert_eq!(ticket(&seen)["parent"], "hidden");
    assert_eq!(ticket(&copy)["duplicate_of"], "hidden");
    assert!(!found(&mine, &other).is_empty() && mine.read("README.md").contains("`hidden`"));

    // The owner sees every team, so nothing is taken out for them.
    for (private, at) in [(false, 2 * HOUR), (true, 3 * HOUR)] {
        let all = export(0, "organization", private, at);
        assert!(hidden.iter().chain([&moved, &left]).all(|id| !found(&all, id).is_empty()));
        let of = |l: &Value| l["blocked"] == seen.as_str() && l["blocker"] == hidden[1].as_str();
        assert!(all.lines("ticket-dependencies").iter().any(of));
        assert_eq!(all.lines("ticket-dependencies").len(), 2);
    }
}
