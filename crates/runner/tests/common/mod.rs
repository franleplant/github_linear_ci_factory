//! A real server that listens, and a runner program that takes work from it.

#![allow(dead_code)]

use agents::talk::Minds;
use files::store::Files;
use githost::Host;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use server::doors::Doors;
use server::front::Front;
use server::mail::Post;
use server::pictures::Camera;
use server::proofs::Keys;
use sim::script::Script;
use sim::world;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use workflows::vault::Vault;

/// What the runner program says that this machine is.
pub const KIND: &str = if cfg!(target_arch = "aarch64") { "linux-arm64" } else { "linux-x86_64" };
pub const KEY: &str = "the-key-of-this-machine";
pub const TOKEN: &str = "npm_0123456789abcdef";

pub struct Site {
    pub engine: Arc<Engine>,
    pub folder: PathBuf,
    pub at: String,
    pub boss: Actor,
    pub model: Arc<Script>,
    pub machine: String,
    pub runner: Mutex<Child>,
    pub runtime: tokio::runtime::Runtime,
}
impl Drop for Site {
    fn drop(&mut self) {
        self.end_runner();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl Site {
    /// `name` is that of the test, which has folders of its own.
    pub fn new(name: &str) -> Self {
        Self::with(name, &[])
    }
    /// The same, with more options for the runner.
    pub fn with(name: &str, more: &[&str]) -> Self {
        // Images are kept between runs of this test. Steps have to be able to pass through every
        // folder above their own, which is not so in everyone's temporary one.
        let kept = Path::new("/var/tmp").join(format!("runner-tests-{name}"));
        let folder = Path::new("/var/tmp").join(format!("runner-site-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let files = Files::directory(&folder.join("files")).unwrap();
        let model = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), files);
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let port = listener.local_addr().unwrap().port();
        let at = format!("127.0.0.1:{port}");
        let front = Front::new(&format!("http://localhost:{port}"), &[[2; 32]]).unwrap();
        let doors = Doors::new(Some(&format!("http://{{}}.localhost:{port}")), None).unwrap();
        let engine = Arc::new(
            engine
                .with(Vault::new(vec![[1; 32]]).unwrap())
                .with(Keys::new(&[[1; 32]], &format!("http://localhost:{port}")).service())
                .with(front)
                .with(doors)
                .with(Minds::new(model.clone())),
        );
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "acme").owner, "api") };
        let host = Host::new(engine.clone(), &folder.join("copies")).unwrap();
        let app = server::http::router(engine.clone(), None).merge(server::git::routes(engine.clone(), Arc::new(host)));
        let app = app.layer(axum::middleware::from_fn_with_state(engine.clone(), server::doors::before));
        runtime.spawn(async { axum::serve(listener, app).await.unwrap() });
        server::upkeep::start(&engine, Post::new(None, None, None).unwrap().into(), Camera::new(Some("off")));
        let machine = json!({ "place": "org", "name": "M", "hash": sha256_hex(KEY.as_bytes()) });
        let machine = world::ask(&engine, "acme", &boss, "machines.add", machine, None, server::now()).unwrap();
        let machine = machine.output["id"].as_str().unwrap().to_owned();
        let runner = Mutex::new(start(&at, &machine, &kept, more));
        let s = Site { engine, folder, at, boss, model, machine, runner, runtime };
        s.must("access.add_token", json!({ "name": "boss", "hash": sha256_hex(b"boss") }));
        s.must("secrets.set", json!({ "place": "org", "name": "TOKEN", "value": TOKEN }));
        s
    }
    pub fn end_runner(&self) {
        let mut r = self.runner.lock().unwrap();
        r.kill().unwrap();
        r.wait().unwrap();
    }
    pub fn ask(&self, op: &str, input: Value) -> Result<Value, Fault> {
        world::ask(&self.engine, "acme", &self.boss, op, input, None, server::now()).map(|r| r.output)
    }
    pub fn must(&self, op: &str, input: Value) -> Value {
        self.ask(op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    pub fn workflow(&self, text: &str) -> Value {
        let w = self.must("workflows.save", json!({ "place": "team:core", "text": text }))["id"].clone();
        self.must("workflows.turn_on", json!({ "workflow": w }));
        w
    }
    pub fn start(&self, workflow: &Value, contents: &Value) -> Value {
        self.must("workflows.start", json!({ "workflow": workflow, "contents": contents }))["id"].clone()
    }
    pub fn until(&self, run: &Value, ready: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(100);
        loop {
            let r = self.must("runs.get", json!({ "run": run }));
            if ready(&r) {
                return r;
            }
            assert!(self.runner.lock().unwrap().try_wait().unwrap().is_none(), "the runner ended");
            assert!(Instant::now() < end, "still {r}\n{}", self.log(run, 0));
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    pub fn ended(&self, run: &Value) -> Value {
        self.until(run, |r| ["succeeded", "failed", "cancelled"].contains(&r["run"]["state"].as_str().unwrap()))
    }
    pub fn run(&self, text: &str) -> (Value, String) {
        let run = self.start(&self.workflow(text), &Value::Null);
        (self.ended(&run), self.log(&run, 0))
    }
    pub fn log(&self, run: &Value, at: u64) -> String {
        let log = self.ask("runs.log", json!({ "run": run, "at": at, "item": 0, "limit": 1000 }));
        let line = |l: &Value| l["text"].as_str().unwrap().to_owned() + "\n";
        log.map_or_else(|e| format!("{e:?}"), |l| l["lines"].as_array().unwrap().iter().map(line).collect())
    }
    /// The last words of a machine come a moment after its agent has ended the step.
    pub fn last_words(&self, run: &Value, at: u64, word: &str) -> String {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let log = self.log(run, at);
            if log.contains(word) || Instant::now() > end {
                return log;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    /// Whether OpenSSL finds that our published key signed this, after `change`.
    pub fn openssl_accepts(&self, envelope: &Value, change: impl Fn(String) -> String) -> bool {
        use base64::Engine as _;
        let decode = |v: &Value| base64::engine::general_purpose::STANDARD.decode(v.as_str().unwrap()).unwrap();
        let key = &self.must("origin.keys", json!({}))["items"][0];
        assert_eq!(key["id"], envelope["signatures"][0]["keyid"]);
        let payload = change(String::from_utf8(decode(&envelope["payload"])).unwrap());
        let kind = envelope["payloadType"].as_str().unwrap();
        let signed = format!("DSSEv1 {} {kind} {} {payload}", kind.len(), payload.len());
        let put = |name: &str, bytes: &[u8]| {
            let at = self.folder.join(name);
            std::fs::write(&at, bytes).unwrap();
            at
        };
        let mut c = Command::new("openssl");
        c.args(["pkeyutl", "-verify", "-rawin", "-pubin", "-inkey"]);
        c.arg(put("key.pem", key["pem"].as_str().unwrap().as_bytes()));
        c.arg("-sigfile").arg(put("sig", &decode(&envelope["signatures"][0]["sig"])));
        c.arg("-in").arg(put("signed", signed.as_bytes())).stdout(Stdio::null()).status().unwrap().success()
    }
    /// Puts files in a repository, and gives the commit as a run is told about it.
    pub fn push(&self, repo: &str, files: &[(&str, &str)]) -> Value {
        self.push_seen_by("private", repo, files)
    }
    pub fn push_seen_by(&self, visibility: &str, repo: &str, files: &[(&str, &str)]) -> Value {
        let at = self.folder.join(repo);
        let git = |args: &[&str]| {
            let mut c = Command::new("git");
            c.env_clear().env("PATH", std::env::var_os("PATH").unwrap()).env("HOME", &self.folder);
            c.args(["-c", "user.name=Ada", "-c", "user.email=ada@example.com"]).args(args).current_dir(&at);
            let o = c.output().unwrap();
            assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8(o.stdout).unwrap().trim().to_owned()
        };
        if !at.exists() {
            self.must("code.create", json!({ "name": repo, "visibility": visibility }));
            std::fs::create_dir_all(&at).unwrap();
            git(&["init", "-q", "-b", "main"]);
            git(&["remote", "add", "origin", &format!("http://me:boss@{}/git/acme/{repo}", self.at)]);
        }
        for (path, text) in files {
            let p = at.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "Change"]);
        git(&["push", "-q", "origin", "main"]);
        let id = self.must("code.repository", json!({ "repo": repo }))["id"].clone();
        json!({ "repo": id, "commit": git(&["rev-parse", "HEAD"]) })
    }
}
/// `RUNNER` can name another one, such as that for Windows with what starts it here.
pub fn start(at: &str, machine: &str, kept: &Path, more: &[&str]) -> Child {
    let other = std::env::var("RUNNER").unwrap_or_default();
    let mut other = other.split_whitespace();
    let mut c = Command::new(other.next().unwrap_or(env!("CARGO_BIN_EXE_runner")));
    c.args(other);
    c.args(["start", "--server", &format!("http://{at}"), "--org", "acme", "--machine", machine, "--at-once", "2"]);
    c.args(more);
    // On a machine whose way out has a certificate of its own, steps have to trust it too.
    if let Ok(ca) = std::env::var("SSL_CERT_FILE") {
        c.args(["--ca", &ca]);
    }
    c.arg("--dir").arg(kept).env("RUNNER_KEY", KEY).env("MACHINE_SECRET", "of-the-machine");
    c.stdout(Stdio::null()).spawn().unwrap()
}
pub fn step(r: &Value, n: usize) -> &Value {
    &r["steps"][n]
}
