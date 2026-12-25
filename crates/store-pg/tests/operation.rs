//! Backing up, restoring and upgrading against a real Postgres (ADM-10).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use kernel::{Actor, Engine, Request};
use serde_json::{Value, json};
use server::backup;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use store_pg::PgStore;
use store_pg::release::{Present, enter};

/// An empty database of its own.
fn database(name: &str) -> String {
    let url = std::env::var("TEST_DATABASE").expect("run this through scripts/with-postgres.sh");
    let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    c.batch_execute(&format!("create database {name}")).unwrap();
    format!("{}/{name}", url.rsplit_once('/').unwrap().0)
}
fn folder(name: &str) -> PathBuf {
    let at = std::env::temp_dir().join(format!("plumbline-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir_all(&at).unwrap();
    at
}

struct Org {
    engine: Engine,
    store: Arc<PgStore>,
    files: Files,
    who: Actor,
}
impl Org {
    fn ask(&self, op: &str, input: Value) -> Value {
        let r = Request { actor: self.who.clone(), op: op.into(), input, key: None, expect: None, preview: false };
        self.engine.run("acme", r, 1000).unwrap().output
    }
    fn at(url: &str, files: &Files) -> Self {
        let store = Arc::new(PgStore::open(url).unwrap());
        let engine = app::engine(store.clone(), files.clone());
        Org { engine, store, files: files.clone(), who: Actor::member("", "api") }
    }
    fn found(url: &str, files: &Files) -> Self {
        let mut o = Self::at(url, files);
        o.who = Actor::member(&sim::world::found(&o.engine, "acme").owner, "api");
        o
    }
    fn file(&self, text: &str) -> String {
        use base64::Engine as _;
        let content = base64::engine::general_purpose::STANDARD.encode(text);
        self.ask("files.put", json!({ "name": "note.txt", "base64": content }))["id"].as_str().unwrap().to_owned()
    }
    fn titles(&self) -> Vec<String> {
        let mut all = Vec::new();
        let mut after = Value::Null;
        loop {
            let page = self.ask("tickets.list", json!({ "team": "core", "limit": 500, "after": after }));
            let items = page["items"].as_array().unwrap();
            all.extend(items.iter().map(|t| t["title"].as_str().unwrap().to_owned()));
            after = page["next"].clone();
            if after.is_null() {
                all.sort();
                return all;
            }
        }
    }
}

#[test]
fn a_backup_made_while_people_work_restores_to_one_whole_moment() {
    let (url, into) = (database("backup_from"), folder("backup"));
    let files = Files::directory(&folder("backup-files")).unwrap();
    let o = Org::found(&url, &files);
    for n in 0..50 {
        o.ask("tickets.create", json!({ "team": "core", "title": format!("before {n:03}") }));
    }
    let note = o.file("kept before");
    let (stop, made) = (AtomicBool::new(false), AtomicUsize::new(0));
    let (at, about, _) = std::thread::scope(|s| {
        for w in 0..4 {
            let (o, stop, made) = (&o, &stop, &made);
            s.spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    let n = made.fetch_add(1, Ordering::SeqCst);
                    o.ask("tickets.create", json!({ "team": "core", "title": format!("during {n:06}") }));
                    o.file(&format!("written by {w}, {n}"));
                }
            });
        }
        std::thread::sleep(Duration::from_millis(300));
        let made = backup::make(&o.store, &o.files, &into, 1_766_000_000_000);
        std::thread::sleep(Duration::from_millis(300));
        stop.store(true, Ordering::SeqCst);
        made.unwrap()
    });
    assert_eq!(backup::all(&into).unwrap(), vec![at.clone()]);

    let restored = Org::at(&database("backup_to"), &Files::directory(&folder("restored-files")).unwrap());
    assert_eq!(backup::restore(&restored.store, &restored.files, &at).unwrap(), about);
    let restored = Org { who: o.who.clone(), ..restored };
    // Exactly what the original had at that position: all of a prefix of its history, and no more.
    let position = about.organizations[0].position;
    let log = |o: &Org| {
        let boss = o.who.clone();
        o.engine.look("acme", boss, 1000, |v| v.log(0, usize::MAX)).unwrap().0
    };
    let (whole, part) = (log(&o), log(&restored));
    assert_eq!(part.len() as u64, position);
    assert!(part.len() < whole.len(), "nothing happened during the backup");
    assert_eq!(part[..], whole[..part.len()]);
    let titles = restored.titles();
    assert_eq!(titles.iter().filter(|t| t.starts_with("before")).count(), 50);
    let during = part.iter().filter(|r| r.op == "tickets.create").count() - 50;
    assert!(during > 0);
    assert_eq!(titles.len(), 50 + during);
    // Every file that the restored records name is there.
    let mut read = 0;
    for r in &part {
        if r.op == "files.put" {
            read += 1;
        }
    }
    let known: Vec<files::File> = restored
        .engine
        .look("acme", restored.who.clone(), 1000, |v| Ok(v.list::<files::File>(&(), None, usize::MAX)?.items))
        .unwrap()
        .0;
    assert_eq!(known.len(), read);
    for f in &known {
        assert_eq!(restored.files.read(&f.hash).unwrap().len() as u64, f.size);
    }
    assert!(known.iter().any(|f| f.id == note));
    // And work goes on there.
    restored.ask("tickets.create", json!({ "team": "core", "title": "after" }));
    restored.store.verify().unwrap();

    // A second backup only adds what is new, and old ones can go.
    let (_, _, copied) = backup::make(&o.store, &o.files, &into, 1_766_000_100_000).unwrap();
    assert!(copied.new > 0 && copied.kept >= known.len() as u64, "{copied:?} after {}", known.len());
    // Of something that is only in the first one, nothing stays when that one goes.
    let gone = known.iter().find(|f| f.id == note).unwrap();
    o.files.remove(&gone.hash).unwrap();
    let (last, _, copied) = backup::make(&o.store, &o.files, &into, 1_766_000_200_000).unwrap();
    assert_eq!((copied.new, copied.bytes), (0, 0), "nothing was written since the second one");
    let kept = Files::directory(&into.join("files")).unwrap();
    assert!(kept.is_sound(&gone.hash).unwrap());
    assert_eq!(backup::thin_out(&into, 1).unwrap(), 2);
    assert!(!at.exists() && kept.open(&gone.hash).is_err());
    let after = Org::at(&database("backup_last"), &Files::directory(&folder("last-files")).unwrap());
    backup::restore(&after.store, &after.files, &last).unwrap();
}

#[test]
fn a_damaged_backup_and_a_used_database_are_refused() {
    let into = folder("damage");
    let o = Org::found(&database("damage_from"), &Files::directory(&folder("damage-files")).unwrap());
    let note = "worth keeping".repeat(100);
    o.file(&note);
    let make = |n: u64| backup::make(&o.store, &o.files, &into, 1_766_000_000_000 + n * 1000).unwrap().0;
    let to = database("damage_to");
    let try_it = |at: &std::path::Path| {
        let files = Files::directory(&folder("damage-to-files")).unwrap();
        backup::restore(&PgStore::open(&to).unwrap(), &files, at).map(|_| ()).unwrap_err()
    };
    assert!(backup::restore(&o.store, &o.files, &make(0)).unwrap_err().contains("not empty"));

    let unfinished = make(1);
    std::fs::remove_file(unfinished.join("backup.json")).unwrap();
    assert!(try_it(&unfinished).contains("not a finished backup"));

    let altered = make(2);
    let part = altered.join("log.gz");
    let mut bytes = std::fs::read(&part).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&part, bytes).unwrap();
    assert!(try_it(&altered).contains("log.gz is damaged"));

    let sound = make(3);
    let hash = kernel::log::sha256_hex(note.as_bytes());
    let file = into.join("files").join(&hash[..2]).join(&hash[2..]);
    std::fs::write(&file, "something else").unwrap();
    assert!(try_it(&sound).contains("is damaged"));
    std::fs::remove_file(&file).unwrap();
    assert!(try_it(&sound).contains("is missing"));
    // None of these attempts left anything behind.
    std::fs::write(&file, &note).unwrap();
    backup::restore(&PgStore::open(&to).unwrap(), &Files::memory(), &sound).unwrap();
}

#[test]
fn servers_of_different_releases_never_work_at_once() {
    let url = database("releases");
    PgStore::open(&url).unwrap();
    let start = |release| enter(&url, release, |_| {}, |_| {});
    let old: Vec<Present> = (0..2).map(|_| start([0, 9, 0]).unwrap()).collect();

    // A newer one waits for as long as any of the old ones is there.
    let (told, started) = (Mutex::new(Vec::new()), Mutex::new(None));
    std::thread::scope(|s| {
        s.spawn(|| {
            let new = enter(&url, [0, 10, 0], |n| told.lock().unwrap().push(n), |_| {}).unwrap();
            *started.lock().unwrap() = Some((Instant::now(), new));
        });
        let mut left = Instant::now();
        for (n, one) in old.into_iter().enumerate() {
            std::thread::sleep(Duration::from_millis(1500));
            assert!(started.lock().unwrap().is_none(), "it started with {} old servers left", 2 - n);
            left = Instant::now();
            drop(one);
        }
        while started.lock().unwrap().is_none() {
            assert!(left.elapsed() < Duration::from_secs(5), "it still waits");
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    assert_eq!(*told.lock().unwrap(), [2, 1]);
    // Others of the same release join at once, and an old one is told what to do.
    start([0, 10, 0]).unwrap();
    let refused = format!("{:?}", start([0, 9, 0]).err().unwrap());
    assert!(refused.contains("release 0.10.0") && refused.contains("restore a backup"), "{refused}");
}

#[test]
fn only_what_no_record_of_any_organization_names_is_cleared_up() {
    let files = Files::directory(&folder("clear-files")).unwrap();
    let o = Org::found(&database("clear"), &files);
    // More than one page of what is read at once.
    (0..1200).for_each(|n| drop(o.file(&format!("note {n}"))));
    let elsewhere = files.put(&mut b"only another organization has this".as_slice()).unwrap();
    let named = elsewhere.clone();
    let add = move |tx: &mut kernel::Tx| Ok(files::add(tx, "a.txt", &named)?.id.into());
    o.engine.system("other", "test.add", 1000, add).unwrap();
    let nobodys = files.put(&mut b"nobody has this".as_slice()).unwrap();

    assert_eq!(Vec::from_iter(server::clear::unused(&o.engine, &files).unwrap()), std::slice::from_ref(&nobodys.hash));
    let later = server::now() + 60_000;
    // What someone begins to use between the two looks stays.
    let (e, late) = (&o.engine, nobodys.clone());
    let use_it = || drop(e.system("other", "test.add", 1000, move |tx| Ok(files::add(tx, "b.txt", &late)?.id.into())));
    assert_eq!(server::clear::clear(&o.engine, &files, later, use_it).unwrap(), 0);
    let stray = files.put(&mut b"nobody has this either".as_slice()).unwrap();
    assert_eq!(server::clear::clear(&o.engine, &files, later, || {}).unwrap(), 1);
    assert!(files.open(&stray.hash).is_err());
    assert!(files.read(&nobodys.hash).is_ok() && files.read(&elsewhere.hash).is_ok());
}
