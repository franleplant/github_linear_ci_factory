//! Published vulnerabilities and licenses, from a stand-in for the places that publish them to
//! what people see (CODE-14).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use axum::extract::{Request, State};
use axum::http::StatusCode;
use code::parts::{self, Compared, Published};
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine};
use network::Reading;
use packages::Ecosystem;
use serde_json::{Value, json};
use server::advisories::{Advisories, Place};
use sim::world;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const HOUR: u64 = 3_600_000;
const OSV: &str = "https://osv.example";
type Pages = Arc<Mutex<(BTreeMap<String, Vec<u8>>, Vec<String>)>>;

/// Everything outside, by its address, and what was asked for.
struct World {
    pages: Pages,
    at: String,
    folder: PathBuf,
    _runtime: tokio::runtime::Runtime,
}
impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
async fn page(State(pages): State<Pages>, r: Request) -> Result<Vec<u8>, StatusCode> {
    let url = r.uri().path().trim_start_matches('/').to_owned();
    let mut p = pages.lock().unwrap();
    p.1.push(url.clone());
    match p.0.get(&url) {
        Some(b) if b == b"broken" => Err(StatusCode::BAD_GATEWAY),
        Some(b) => Ok(b.clone()),
        None => Err(StatusCode::NOT_FOUND),
    }
}
impl World {
    fn new(name: &str) -> Self {
        let pages = Pages::default();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        let app = axum::Router::new().fallback(page).with_state(pages.clone());
        runtime.spawn(async { axum::serve(listener, app).await.unwrap() });
        let folder = std::env::temp_dir().join(format!("advisories-{name}-{}", std::process::id()));
        World { pages, at, folder, _runtime: runtime }
    }
    fn put(&self, url: &str, body: impl Into<Vec<u8>>) {
        self.pages.lock().unwrap().0.insert(url.into(), body.into());
    }
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.pages.lock().unwrap().1)
    }
    fn open(&self) -> Advisories {
        let out = Reading::new(true).through(&self.at);
        Advisories::new(Place::Address(OSV.into()), self.folder.join("kept"), out).unwrap()
    }
}
fn advisory(id: &str, e: &str, package: &str, fixed: &str) -> Value {
    json!({
        "id": id, "summary": format!("{package} goes wrong"), "published": "2026-01-01T00:00:00Z", "aliases": [format!("CVE-{id}")],
        "database_specific": { "severity": "HIGH" },
        "affected": [{ "package": { "ecosystem": e, "name": package }, "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "0" }, { "fixed": fixed }] }] }],
    })
}
fn zip(all: &[Value]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for a in all {
        let options = zip::write::SimpleFileOptions::default();
        z.start_file(format!("{}.json", a["id"].as_str().unwrap()), options).unwrap();
        z.write_all(a.to_string().as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}
fn ids(a: &Advisories, package: &str) -> Vec<String> {
    a.about(Ecosystem::Cargo, package).unwrap().into_iter().map(|a| a.id).collect()
}

#[test]
fn everything_is_fetched_once_and_then_only_what_changed() {
    let w = World::new("fetch");
    let at = |f: &str| format!("{OSV}/crates.io/{f}");
    w.put(&at("modified_id.csv"), "2026-02-01T00:00:00.5Z,A\n2026-01-01T00:00:00Z,B\n");
    w.put(
        &at("all.zip"),
        zip(&[advisory("A", "crates.io", "left", "2.0.0"), advisory("B", "crates.io", "right", "1.0.0")]),
    );
    let a = w.open();
    assert!(!a.fetch(HOUR), "nobody uses any of them yet");
    let cargo = BTreeSet::from([Ecosystem::Cargo]);
    assert_eq!(a.stands(&cargo)[0].at, None);
    assert!(a.fetch(HOUR) && !a.fetch(HOUR));
    assert_eq!((a.stands(&cargo)[0].at, ids(&a, "left"), ids(&a, "none")), (Some(HOUR), vec!["A".to_owned()], vec![]));
    assert_eq!(w.asked(), [at("modified_id.csv"), at("all.zip")]);

    // One is new, one was withdrawn, and one is not there any more.
    let mut gone = advisory("A", "crates.io", "left", "2.0.0");
    gone["withdrawn"] = "2026-02-02T00:00:00Z".into();
    w.put(&at("A.json"), gone.to_string());
    w.put(&at("C.json"), advisory("C", "crates.io", "right", "3.0.0").to_string());
    let list =
        "2026-02-02T00:00:02Z,C\n2026-02-02T00:00:01Z,A\n2026-02-02T00:00:00Z,../../secret\n2026-01-01T00:00:00Z,B\n";
    w.put(&at("modified_id.csv"), list);
    // As after a restart: what was fetched is still there.
    let a = w.open();
    assert_eq!(ids(&a, "left"), ["A"]);
    assert!(!a.fetch(HOUR + 1) && a.fetch(2 * HOUR));
    assert_eq!((ids(&a, "left"), ids(&a, "right")), (vec![], vec!["B".to_owned(), "C".to_owned()]));
    assert_eq!(w.asked(), [at("modified_id.csv"), at("A.json"), at("C.json")]);

    // What is known stays when the source does not answer, and people are told.
    w.put(&at("modified_id.csv"), "broken");
    let before = a.stamp();
    assert!(a.fetch(3 * HOUR) && !a.fetch(3 * HOUR));
    let stand = a.stands(&cargo).remove(0);
    assert_eq!((stand.at, stand.problem.as_deref()), (Some(2 * HOUR), Some("osv.example answered with 502.")));
    assert!(a.stamp() > before && ids(&a, "right").len() == 2);
    assert!(a.fetch(3 * HOUR + 5 * 60_000), "sooner than in an hour");
}

#[test]
fn a_repository_shows_licenses_and_vulnerabilities_until_they_are_fixed() {
    let w = World::new("whole");
    w.put(&format!("{OSV}/crates.io/modified_id.csv"), "2026-02-01T00:00:00Z,A\n");
    w.put(&format!("{OSV}/crates.io/all.zip"), zip(&[advisory("GHSA-a", "crates.io", "left", "2.0.0")]));
    w.put(
        "https://crates.io/api/v1/crates/left/1.0.0",
        json!({ "version": { "license": "MIT OR Apache-2.0" } }).to_string(),
    );
    let a = w.open();
    let engine: Arc<Engine> = app::engine(Arc::new(MemStore::default()), Files::memory()).into();
    let boss = Actor::member(&world::found(&engine, "acme").owner, "api");
    let done = Mutex::new(Compared::default());
    let ask =
        |op: &str, input: Value| world::ask(&engine, "acme", &boss, op, input, None, server::now()).unwrap().output;
    ask("code.create", json!({ "name": "app", "visibility": "private" }));
    let lock = |v: &str| {
        let own = "https://github.com/rust-lang/crates.io-index";
        format!(
            "[[package]]\nname = \"app\"\nversion = \"0.1.0\"\ndependencies = [\"left\"]\n\n[[package]]\nname = \"left\"\nversion = \"{v}\"\nsource = \"registry+{own}\"\n"
        )
    };
    let push = |v: &str, from: Value| {
        let what = if from.is_null() { "add" } else { "write" };
        let change = json!({ "do": what, "path": "Cargo.lock", "text": lock(v) });
        ask("code.edit", json!({ "repo": "app", "from": from, "message": "Use left", "changes": [change] }))["commit"]
            .clone()
    };
    let settle = || {
        for _ in 0..3 {
            while parts::read(&engine, "acme", server::now()).unwrap() {}
            while a.compare(&engine, "acme", &done).unwrap() {}
            a.fetch(server::now());
            while a.ask(&engine, "acme").unwrap() {}
        }
    };
    let first = push("1.0.0", Value::Null);
    let before = ask("code.dependencies", json!({ "repo": "app" }));
    assert_eq!((&before["reading"], &before["total"]), (&json!(true), &json!(0)));
    settle();
    let all = ask("code.dependencies", json!({ "repo": "app" }));
    let left = json!({ "ecosystem": "crates.io", "name": "left", "version": "1.0.0", "direct": true, "license": "MIT OR Apache-2.0", "files": ["Cargo.lock"] });
    assert_eq!((&all["items"], &all["reading"]), (&json!([left]), &json!(false)));
    let v = ask("code.vulnerabilities", json!({ "repo": "app" }));
    let one = &v["items"][0];
    assert_eq!((&one["severity"], &one["uses"][0]["fixed_in"]), (&json!("high"), &json!("2.0.0")));
    assert!(v["stands"][0]["at"].is_u64() && v["checking"] == false, "{v}");
    assert!(!w.asked().iter().any(|u| u.contains("osv") && u.contains("left")), "its name is not told");

    push("2.0.0", first);
    settle();
    let v = ask("code.vulnerabilities", json!({ "repo": "app" }));
    assert!(v["items"][0]["gone_at"].is_u64(), "{v}");
    // It has no page there, so its license stays unknown, and is not asked for again.
    let all = ask("code.dependencies", json!({ "repo": "app", "license": "" }));
    assert_eq!(all["total"], 1);
    w.asked();
    settle();
    assert_eq!(w.asked(), Vec::<String>::new());
}
