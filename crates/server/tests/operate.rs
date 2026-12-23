//! The program itself, started, stopped and cut off from its database as an operator would see it
//! (ADM-10, QUAL-4). `scripts/check.sh postgres` runs this, because it needs a real Postgres.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

#[path = "../../store-pg/tests/common/relay.rs"]
mod relay;

use files::store::Files;
use relay::{Fault, Relay};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

fn database(name: &str) -> String {
    let url = std::env::var("TEST_DATABASE").expect("run this through scripts/with-postgres.sh");
    let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    c.batch_execute(&format!("create database {name}")).unwrap();
    format!("{}/{name}", url.rsplit_once('/').unwrap().0)
}
fn free() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// Where one installation keeps things, and what else it is told.
struct Place {
    database: String,
    folder: PathBuf,
    settings: Vec<(&'static str, String)>,
}
impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl Place {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("operate-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Place { database: database(&format!("operate_{name}")), folder, settings: Vec::new() }
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_server"));
        c.args(args).env("DATABASE_URL", &self.database).env("ADVISORIES", "off").current_dir(&self.folder);
        c.envs(self.settings.clone());
        c
    }
    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
    /// An organization, and the token of its owner. People make theirs in a browser.
    fn token(&self) -> String {
        let token = "5e".repeat(32);
        let hash = kernel::log::sha256_hex(token.as_bytes());
        let files = Files::directory(&self.folder.join("plumbline-files")).unwrap();
        let store = store_pg::PgStore::open(&self.database).unwrap();
        let found = move |tx: &mut kernel::Tx| {
            Ok(access::found(tx, "Acme", "Ada", access::members::Founder::Token(hash))?.id.into())
        };
        app::engine(Arc::new(store), files).system("acme", "org.found", server::now(), found).unwrap();
        token
    }
    fn serve(&self) -> Server {
        let port = free();
        let mut child = self.command(&["serve", "--listen", &format!("127.0.0.1:{port}")]);
        let child = child.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let s = Server { child, port };
        s.until("it is ready", |s| s.health().is_some_and(|(status, _)| status == 200));
        s
    }
}
struct Server {
    child: Child,
    port: u16,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Server {
    fn until(&self, what: &str, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(30), "waited too long until {what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    fn connect(&self) -> std::io::Result<TcpStream> {
        TcpStream::connect(("127.0.0.1", self.port))
    }
    fn health(&self) -> Option<(u16, Value)> {
        let mut c = self.connect().ok()?;
        c.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        c.write_all(b"GET /health HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").ok()?;
        answer(c)
    }
    fn ask(&self, token: &str, op: &str, input: &Value) -> Option<(u16, Value)> {
        let body = input.to_string();
        let mut c = self.connect().ok()?;
        write!(
            c,
            "POST /api/v1/acme/{op} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {token}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
        .ok()?;
        answer(c)
    }
    fn must(&self, token: &str, op: &str, input: &Value) -> Value {
        let (status, mut said) = self.ask(token, op, input).unwrap();
        assert_eq!(status, 200, "{op}: {said}");
        said["output"].take()
    }
    fn says(&self, part: &str, state: &str) -> bool {
        self.health().is_some_and(|(_, h)| h["parts"][part]["state"] == state)
    }
    fn tell_to_stop(&self) {
        assert!(Command::new("kill").args(["-TERM", &self.child.id().to_string()]).status().unwrap().success());
    }
}
fn answer(mut c: TcpStream) -> Option<(u16, Value)> {
    let mut text = String::new();
    c.read_to_string(&mut text).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    Some((head.split(' ').nth(1)?.parse().ok()?, serde_json::from_str(body).unwrap_or(Value::Null)))
}

#[test]
#[ignore = "needs Postgres"]
fn a_server_told_to_stop_finishes_what_was_begun_and_lets_listeners_go() {
    let place = Place::new("stop");
    let token = place.token();
    let mut s = place.serve();

    let mut news = s.connect().unwrap();
    write!(news, "GET /api/v1/acme/follow HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {token}\r\n\r\n")
        .unwrap();
    let mut news = BufReader::new(news);
    let mut line = String::new();
    news.read_line(&mut line).unwrap();
    assert!(line.contains("200"), "{line}");
    // Half of a file is here when the server is told to stop.
    let mut upload = s.connect().unwrap();
    write!(
        upload,
        "POST /files/acme?name=half.txt HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {token}\r\ncontent-type: text/plain\r\ncontent-length: 10\r\nconnection: close\r\n\r\nfirst"
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(300));

    let told = Instant::now();
    s.tell_to_stop();
    // Ends the stream, instead of waiting for more news.
    news.get_ref().set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut rest = Vec::new();
    news.read_to_end(&mut rest).unwrap();
    assert!(told.elapsed() < Duration::from_secs(2), "{:?}", told.elapsed());
    s.until("it takes no new connections", |s| s.connect().is_err());
    assert!(s.child.try_wait().unwrap().is_none(), "it left in the middle of a file");
    upload.write_all(b"later").unwrap();
    let (status, file) = answer(upload).unwrap();
    assert_eq!(status, 200, "{file}");
    assert_eq!(file["size"], 10);
    let ended = s.child.wait().unwrap();
    assert!(ended.success() && told.elapsed() < Duration::from_secs(5), "{ended} after {:?}", told.elapsed());

    // And the next server has it.
    let next = place.serve();
    let (status, found) = next.ask(&token, "files.get", &json!({ "file": file["id"] })).unwrap();
    assert_eq!((status, &found["output"]["file"]["size"]), (200, &json!(10)), "{found}");
}

#[test]
#[ignore = "needs Postgres"]
fn health_says_when_the_database_is_gone_and_the_server_comes_back_by_itself() {
    let mut place = Place::new("health");
    let token = place.token();
    let relay = Relay::new(&place.database);
    place.database.clone_from(&relay.url);
    let s = place.serve();
    s.until("every part has said how it goes", |s| {
        s.health().is_some_and(|(_, h)| h["parts"]["timers"]["state"] == "working" && h["parts"]["files"].is_object())
    });
    let (_, h) = s.health().unwrap();
    assert_eq!((&h["ready"], &h["all_working"]), (&json!(true), &json!(true)), "{h}");

    relay.set(Fault::Down);
    s.until("health says so", |s| s.health().unwrap().0 == 503);
    let (_, h) = s.health().unwrap();
    assert_eq!(h["parts"]["database"]["state"], "failing", "{h}");
    assert_eq!(h["parts"]["files"]["state"], "working", "{h}");
    let (status, said) = s.ask(&token, "tickets.create", &json!({ "team": "x", "title": "y" })).unwrap();
    assert_eq!((status, &said["code"]), (503, &json!("unavailable")));

    relay.set(Fault::None);
    s.until("it is well again", |s| s.health().unwrap().0 == 200);
    assert_eq!(s.ask(&token, "access.me", &json!({})).unwrap().0, 200);
}

#[test]
#[ignore = "needs Postgres"]
fn an_installation_is_backed_up_and_restored_with_the_program() {
    let (old, new) = (Place::new("backup"), Place::new("restore"));
    let token = old.token();
    let to = old.folder.join("backups");
    let (to, text) =
        (to.to_str().unwrap(), |o: &Output| String::from_utf8_lossy(&[&*o.stdout, &*o.stderr].concat()).into_owned());
    {
        let _s = old.serve();
        std::thread::sleep(Duration::from_millis(1000));
        for keep in ["2", "2"] {
            let o = old.run(&["backup", "--to", to, "--keep", keep]);
            assert!(o.status.success(), "{}", text(&o));
            // They are named after the second.
            std::thread::sleep(Duration::from_millis(1100));
        }
    }
    let one = std::fs::read_dir(to).unwrap().map(|f| f.unwrap().path()).find(|p| p.join("backup.json").exists());
    let one = one.unwrap();
    let o = new.run(&["restore", "--from", one.to_str().unwrap()]);
    assert!(o.status.success() && text(&o).contains("acme is back"), "{}", text(&o));
    let o = new.run(&["check"]);
    assert!(o.status.success() && text(&o).contains("The history of acme is whole"), "{}", text(&o));
    let again = new.run(&["restore", "--from", one.to_str().unwrap()]);
    assert!(!again.status.success() && text(&again).contains("not empty"));
    let s = new.serve();
    assert_eq!(s.ask(&token, "access.me", &json!({})).unwrap().0, 200);
}

/// A service that takes connections and never says a word, which is worse than one that is gone.
/// Counts who called.
fn silent() -> (u16, Arc<AtomicUsize>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, called) = (l.local_addr().unwrap().port(), Arc::new(AtomicUsize::new(0)));
    let count = Arc::clone(&called);
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        for c in l.incoming() {
            kept.push(c);
            count.fetch_add(1, Ordering::SeqCst);
        }
    });
    (port, called)
}

/// Pushes a branch with one new file from a clone in `at`, and returns its commit.
fn push(at: &Path, branch: &str, file: &str) -> String {
    let git = |args: &[&str]| {
        let mut c = Command::new("git");
        c.args(["-c", "user.name=Ada", "-c", "user.email=ada@example.com", "-c", "commit.gpgsign=false"]);
        let o = c.args(args).current_dir(at).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap().trim().to_owned()
    };
    git(&["switch", "-q", "-C", branch]);
    std::fs::write(at.join(file), file).unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "A change"]);
    git(&["push", "-q", "origin", branch]);
    git(&["rev-parse", "HEAD"])
}

#[test]
#[ignore = "needs Postgres"]
fn work_goes_on_while_mail_and_models_do_not_answer_and_files_cannot_be_kept() {
    let mut place = Place::new("apart");
    let ((mail, mailed), (model, thought)) = (silent(), silent());
    place.settings = vec![
        ("SMTP_URL", format!("smtp://127.0.0.1:{mail}")),
        ("MAIL_FROM", "plumbline@example.com".into()),
        ("REACH_INSIDE", "127.0.0.1".into()),
        ("SECRETS_KEY", "5a".repeat(32)),
    ];
    let token = place.token();
    let s = place.serve();
    let must = |op: &str, input: Value| s.must(&token, op, &input);

    // A letter that nobody takes, and an agent whose model never answers.
    must("access.invite", json!({ "email": "bo@example.com" }));
    let model_ = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
    let at = format!("http://127.0.0.1:{model}/v1");
    must(
        "providers.connect",
        json!({ "kind": "compatible", "address": at, "key": "a-secret-key", "models": [model_] }),
    );
    must("agents.save", json!({ "text": "name = 'Helper'\ninstructions = 'Help.'" }));
    let text = "name = 'Look'\non = [{ by_hand = true }]\n[[steps]]\nid = 'look'\n[steps.agent]\nagent = 'Helper'\ntask = 'Look.'";
    must("access.create_team", json!({ "name": "Core", "handle": "core" }));
    let flow = must("workflows.save", json!({ "place": "team:core", "text": text }));
    must("workflows.turn_on", json!({ "workflow": flow["id"] }));
    must("workflows.start", json!({ "workflow": flow["id"] }));
    s.until("both are waiting for an answer", |_| {
        mailed.load(Ordering::SeqCst) > 0 && thought.load(Ordering::SeqCst) > 0
    });

    let repo = must("code.create", json!({ "name": "app" }))["id"].clone();
    let clone = place.folder.join("clone");
    let origin = format!("http://me:{token}@127.0.0.1:{}/git/acme/app.git", s.port);
    let made = Command::new("git").args(["clone", "-q", &origin]).arg(&clone).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let start = Instant::now();
    push(&clone, "main", "a");
    let head = push(&clone, "change", "b");
    let pull = json!({ "repo": repo, "branch": "change", "title": "A change", "description": "Why." });
    let pull = must("pulls.create", pull)["pull"]["id"].clone();
    s.until("it can merge", |s| s.ask(&token, "pulls.merge", &json!({ "pull": pull, "head": head })).unwrap().0 == 200);
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());

    // Now files cannot be kept either. What needs none goes on, and what does says why it cannot.
    let (files, aside) = (place.folder.join("plumbline-files"), place.folder.join("aside"));
    std::fs::rename(&files, &aside).unwrap();
    std::fs::write(&files, "not a folder").unwrap();
    let ticket = must("tickets.create", json!({ "team": "core", "title": "Work goes on" }))["id"].clone();
    must("tickets.get", json!({ "ticket": ticket }));
    let kept = s.ask(&token, "files.put", &json!({ "name": "a.txt", "base64": "YQ==" }));
    assert_eq!(kept.map(|k| k.0), Some(503));
    s.until("health says so", |s| s.says("files", "failing"));
    assert_eq!(s.health().unwrap().0, 200, "it can still be sent requests");
    std::fs::remove_file(&files).unwrap();
    std::fs::rename(&aside, &files).unwrap();
    push(&clone, "after", "c");
}
