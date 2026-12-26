//! Tickets without a connection (TKT-21), with the real program, a real server, and folders.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use common::{Said, Server, run};
use serde_json::{Value, json};
use sim::rng::Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// A folder that is gone when the test is over.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("plumbline-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
    fn run(&self, s: &Server, args: &[&str]) -> Said {
        let mut env = s.env();
        env.insert("PLUMBLINE_FOLDER".into(), self.0.display().to_string());
        run(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>(), "", &env)
    }
    fn ok(&self, s: &Server, args: &[&str]) -> Value {
        let said = self.run(s, &[&["--json"], args].concat());
        assert_eq!(said.code, 0, "{args:?}: {}", said.err);
        serde_json::from_str(&said.out).unwrap()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn started(seed: &str, tickets: usize) -> (Server, Vec<String>, [Folder; 2]) {
    let s = Server::start();
    s.ask("access.create_team", json!({ "name": "Core", "handle": "core" }), false).unwrap();
    let make = |n| s.ask("tickets.create", json!({ "team": "core", "title": format!("T{n}") }), false).unwrap().output;
    let ids = (0..tickets).map(|n| make(n)["id"].as_str().unwrap().to_owned()).collect();
    let folders = ["a", "b"].map(|n| Folder::new(&format!("{seed}-{n}")));
    for f in &folders {
        assert_eq!(f.ok(&s, &["offline", "start", "core"])["tickets"], tickets);
    }
    (s, ids, folders)
}

type Field = (String, &'static str);

/// What the server should say, written from the requirement and not from the code.
#[derive(Default)]
struct Model {
    /// The value, whose edit it was, and when it was taken.
    now: BTreeMap<Field, (String, usize, u64)>,
    clock: u64,
    conflicts: BTreeSet<(Field, String)>,
}
#[derive(Default)]
struct Person {
    /// When their copy was last brought up to date.
    base: u64,
    edits: Vec<(Field, String)>,
    /// How many of them have reached the server, although nobody here knows.
    arrived: usize,
}
impl Model {
    fn arrive(&mut self, who: usize, p: &mut Person) {
        self.clock += 1;
        for (field, value) in &p.edits[p.arrived..] {
            let by_someone_else =
                self.now.get(field).is_some_and(|(v, by, at)| *by != who && *at > p.base && v != value);
            if by_someone_else {
                self.conflicts.insert((field.clone(), value.clone()));
            } else if self.now.get(field).is_none_or(|(v, ..)| v != value) {
                self.now.insert(field.clone(), (value.clone(), who, self.clock));
            }
        }
        p.arrived = p.edits.len();
    }
}

#[test]
fn nothing_typed_offline_is_lost_and_only_true_conflicts_are_shown() {
    // Side by side, because most of the time goes to waiting before trying again.
    let all: Vec<[usize; 3]> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..12).map(|seed| scope.spawn(move || two_people(seed))).collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let [lost, found, quiet] = [0, 1, 2].map(|n| all.iter().map(|r| r[n]).sum::<usize>());
    assert!(lost > 20 && found > 20 && quiet > 50, "{lost} answers lost, {found} conflicts, {quiet} fields");
}

/// How many answers were lost, conflicts found, and fields changed.
fn two_people(seed: u64) -> [usize; 3] {
    let mut lost = 0;
    let (s, ids, folders) = started(&seed.to_string(), 3);
    let mut rng = Rng(seed);
    let (mut model, mut people) = (Model::default(), [Person::default(), Person::default()]);
    for step in 0..60 {
        let who = rng.below(2);
        let (f, p) = (&folders[who], &mut people[who]);
        if step < 58 && !rng.one_in(5) {
            let field: Field = (ids[rng.below(3)].clone(), ["title", "description", "estimate"][rng.below(3)]);
            // Sometimes both write the same.
            let value = if rng.one_in(6) { "7".to_owned() } else { format!("{}", 100 + step) };
            let shown = f.ok(&s, &["--offline", "tickets", "update", &field.0, &format!("--{}", field.1), &value]);
            let shown = &shown["ticket"][field.1];
            assert_eq!(shown.as_str().map_or_else(|| shown.to_string(), Into::into), value);
            p.edits.push((field, value));
            continue;
        }
        // The answer may get lost, and people go on working before they try again.
        if step < 58 && !p.edits.is_empty() && rng.one_in(2) {
            s.lose.store(4, Ordering::SeqCst);
            let said = f.run(&s, &["offline", "sync"]);
            assert_eq!(said.code, 3, "{}", said.err);
            assert_eq!(s.lose.load(Ordering::SeqCst), 0);
            // What was sent before is only repeated.
            if p.arrived == 0 {
                model.arrive(who, p);
                lost += 1;
            }
            continue;
        }
        model.arrive(who, p);
        f.ok(&s, &["offline", "sync"]);
        *p = Person { base: model.clock, ..Person::default() };
        assert_eq!(f.ok(&s, &["offline", "status"])["not_sent"], json!([]));

        let kept = s.ask("tickets.conflicts", json!({ "team": "core" }), false).unwrap().output;
        let kept: BTreeSet<(Field, String)> = kept["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let field = ["title", "description", "estimate"].into_iter().find(|f| c["field"] == *f).unwrap();
                let says = c["theirs"].as_str().map_or_else(|| c["theirs"].to_string(), Into::into);
                ((c["ticket"].as_str().unwrap().to_owned(), field), says)
            })
            .collect();
        assert_eq!(kept, model.conflicts, "seed {seed}, step {step}");
        for ((id, field), (value, ..)) in &model.now {
            let t = s.ask("tickets.get", json!({ "ticket": id }), false).unwrap().output["ticket"][field].clone();
            let says = t.as_str().map_or_else(|| t.to_string(), Into::into);
            assert_eq!(&says, value, "seed {seed}, step {step}: {field} of {id}");
            // The copy that was just brought up to date says the same.
            assert_eq!(f.ok(&s, &["--offline", "tickets", "get", id])["ticket"][field], t);
        }
    }
    [lost, model.conflicts.len(), model.now.len()]
}

#[test]
fn tickets_made_and_linked_offline_arrive_and_a_circle_is_held_back() {
    let (s, ids, [a, b]) = started("links", 2);
    let new = a.ok(
        &s,
        &["--offline", "tickets", "create", "core", "Made on a train", "--blocked-by", &ids[0], "--labels", "x"],
    );
    let id = new["ticket"]["id"].as_str().unwrap().to_owned();
    assert_eq!((&new["ticket"]["waiting"], &new["not_sent"]), (&json!(true), &json!(true)));
    a.ok(&s, &["--offline", "tickets", "update", &id, "--title", "Made on a fast train"]);
    let titles = |f: &Folder, what: &str| {
        let all = f.ok(&s, &["--offline", "tickets", what]);
        all.as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(titles(&a, "list"), ["T0", "T1", "Made on a fast train"]);
    assert_eq!(titles(&a, "ready"), ["T0", "T1"]);
    // Each is right by itself, and together they would go in a circle.
    a.ok(&s, &["--offline", "tickets", "link", &ids[0], "blocked_by", &ids[1]]);
    b.ok(&s, &["--offline", "tickets", "link", &ids[1], "blocked_by", &ids[0]]);
    assert_eq!(a.ok(&s, &["offline", "sync"])["sent"], 3);
    let second = b.ok(&s, &["offline", "sync"]);
    assert_eq!((&second["sent"], &second["conflicts"][0]["field"]), (&json!(0), &json!("link")));

    let made = s.ask("tickets.get", json!({ "ticket": id }), false).unwrap().output;
    assert_eq!(made["ticket"]["title"], "Made on a fast train");
    assert_eq!(made["blocked_by"][0]["id"], json!(ids[0]));
    assert_eq!(titles(&b, "ready"), ["T1"]);
}

#[test]
fn what_is_refused_later_is_kept_and_what_needs_a_connection_says_so() {
    let (s, ids, [a, b]) = started("refused", 1);
    a.ok(&s, &["--offline", "tickets", "update", &ids[0], "--priority", "9"]);
    let out = a.ok(&s, &["offline", "sync"]);
    assert!(out["refused"][0]["says"].as_str().unwrap().contains("9"), "{out}");
    assert_eq!(a.ok(&s, &["offline", "status"])["refused"].as_array().unwrap().len(), 1);
    // It is only gone when someone throws it away.
    assert!(a.run(&s, &["offline", "stop"]).err.contains("does not have"));

    let no = |f: &Folder, args: &[&str]| {
        let said = f.run(&s, args);
        assert_ne!(said.code, 0, "{args:?}");
        said.err
    };
    assert!(no(&a, &["--offline", "tickets", "claim", &ids[0]]).contains("connection"));
    assert!(no(&a, &["--offline", "tickets", "link", &ids[0], "duplicate_of", &ids[0]]).contains("connection"));
    assert!(no(&a, &["--offline", "tickets", "get", "nope"]).contains("no ticket nope"));
    assert!(no(&a, &["--offline", "tickets", "create", "other", "X"]).contains("not of other"));
    b.ok(&s, &["offline", "stop"]);
    assert!(no(&b, &["--offline", "tickets", "list"]).contains("offline start"));
    assert_eq!(std::fs::read_dir(&b.0).unwrap().count(), 0, "nothing is left behind");
}

/// ADM-8, with the real Git.
#[test]
fn a_repository_is_cloned_with_its_tickets() {
    // Git goes by the real clock, and so does the server then.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    let s = Server::start_at(u64::try_from(now).unwrap());
    s.ask("access.create_team", json!({ "name": "Core", "handle": "core" }), false).unwrap();
    let repo = s.ask("code.create", json!({ "name": "web", "visibility": "private" }), false).unwrap().output;
    let file = json!([{ "do": "add", "path": "index.html", "text": "Welcome" }]);
    s.ask("code.edit", json!({ "repo": "web", "message": "Begin", "changes": file }), false).unwrap();
    let ticket = |title: &str, more: Value| {
        let mut input = json!({ "team": "core", "title": title });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        s.ask("tickets.create", input, false).unwrap();
    };
    ticket("About the web", json!({ "repositories": [repo["id"]] }));
    ticket("About something else", json!({}));

    let at = Folder::new("clone");
    let said = at.ok(&s, &["clone", "web", "work"]);
    assert_eq!(said["tickets"], 1, "{said}");
    let work = Folder(at.0.join("work"));
    assert_eq!(std::fs::read_to_string(work.0.join("index.html")).unwrap(), "Welcome");
    let tickets = work.ok(&s, &["--offline", "tickets", "list", "--team", "core"]);
    assert!(tickets.to_string().contains("About the web") && !tickets.to_string().contains("something else"));
    // Git leaves the copy alone, and the token is nowhere in it.
    let git = |args: &[&str]| {
        let o = std::process::Command::new("git").args(args).current_dir(&work.0).output().unwrap();
        String::from_utf8(o.stdout).unwrap()
    };
    assert_eq!(git(&["status", "--porcelain"]), "");
    let config = std::fs::read_to_string(work.0.join(".git/config")).unwrap();
    assert!(!config.contains("Authorization") && !config.contains(common::OWNER));
    // A push from there asks this program how to sign in, and it answers for that server alone.
    assert!(config.contains(&format!("[credential \"{}\"]", s.url)) && config.contains("git-credential"), "{config}");
    let host = s.url.trim_start_matches("http://");
    let asks = |what: &str, protocol: &str, host: &str| {
        let asked = format!("protocol={protocol}\nhost={host}\n\n");
        run(&["git-credential".to_owned(), what.to_owned()], &asked, &s.env()).out
    };
    assert_eq!(asks("get", "http", host), format!("username=token\npassword={}\n", common::OWNER));
    for (what, protocol, host) in
        [("get", "https", host), ("get", "http", "elsewhere.example"), ("store", "http", host)]
    {
        assert_eq!(asks(what, protocol, host), "");
    }
    // A second team with tickets for it has to be told apart.
    s.ask("access.create_team", json!({ "name": "Design", "handle": "design" }), false).unwrap();
    assert!(at.ok(&s, &["clone", "web", "again"])["tickets"] == 1, "only one of them has any");
    let other = json!({ "team": "design", "title": "Colors", "repositories": [repo["id"]] });
    s.ask("tickets.create", other, false).unwrap();
    assert!(at.run(&s, &["clone", "web", "third"]).err.contains("--team"));
    assert_eq!(at.ok(&s, &["clone", "web", "third", "--team", "design"])["tickets"], 1);
    assert_ne!(at.run(&s, &["clone", "nothing-like-it"]).code, 0);
}
