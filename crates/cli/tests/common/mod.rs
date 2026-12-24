//! A real server on a real port, and the program run against it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods, dead_code)]

use agents::talk::Minds;
use axum::response::IntoResponse;
use files::store::Files;
use kernel::log::{LogRecord, sha256_hex};
use kernel::store::{MemStore, Store};
use kernel::{Engine, Reply};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use workflows::outside::{Answer, Ask, Network, Outside, Unanswered};
use workflows::runners::SignedIn;
use workflows::vault::Vault;

pub const OWNER: &str = "the-owners-secret";

pub struct Server {
    pub url: String,
    pub engine: Arc<Engine>,
    pub clock: Arc<AtomicU64>,
    store: Arc<MemStore>,
    /// How many of the next answers get lost on the way back, after the work was done.
    pub lose: Arc<AtomicU64>,
    /// Working copies of repositories, gone with the server.
    folder: PathBuf,
    files: Files,
    _runtime: tokio::runtime::Runtime,
}

/// A network where whatever is sent may have arrived, and nothing comes back.
struct Silent;
impl Network for Silent {
    fn call(&self, _: &Ask) -> Result<Answer, Unanswered> {
        Err(Unanswered { may_have_arrived: true, why: "The connection was lost.".into() })
    }
}

pub struct Said {
    pub code: u8,
    pub out: String,
    pub err: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Server {
    /// An organization called `acme` with an owner, Sam, and nothing else.
    pub fn start() -> Self {
        Self::start_at(1_800_000_000_000)
    }
    /// The same at a chosen time. Git goes by the real one, so an organization that uses it has to.
    pub fn start_at(now: u64) -> Self {
        let (store, files) = (Arc::new(MemStore::default()), Files::memory());
        let vault = Vault::new(vec![[7; 32]]).unwrap();
        let mirroring = code::mirror::Mirroring { seals: Arc::new(server::mirror::Sealed(vault.clone())), local: true };
        // A model that says it is done with whatever it is asked.
        let script = sim::script::Script::default();
        script.answers(|_| vec![("finish", json!({ "outcome": "done", "summary": "I looked at it." }))]);
        let engine = Arc::new(
            app::engine(store.clone(), files.clone())
                .with(vault)
                .with(mirroring)
                .with(Outside(Arc::new(Silent)))
                .with(Minds::new(Arc::new(script))),
        );
        let clock = Arc::new(AtomicU64::new(now));
        let hash = sha256_hex(OWNER.as_bytes());
        let found = move |tx: &mut kernel::Tx| {
            Ok(access::found(tx, "acme", "Sam", access::members::Founder::Token(hash))?.id.into())
        };
        engine.system("acme", "org.found", clock.load(Ordering::SeqCst), found).unwrap();
        sim::accounts::account(&engine, "acme", "Sam", clock.load(Ordering::SeqCst));
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let time = clock.clone();
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("plumbline-server-{}-{n}", std::process::id()));
        let host = githost::Host::new(engine.clone(), &folder).unwrap();
        let router = server::http::router_at(engine.clone(), Arc::new(move || time.load(Ordering::SeqCst)), None)
            .merge(server::git::routes(engine.clone(), Arc::new(host)));
        let lose = Arc::new(AtomicU64::new(0));
        let left = lose.clone();
        let router =
            router.layer(axum::middleware::from_fn(move |r: axum::extract::Request, next: axum::middleware::Next| {
                let left = left.clone();
                async move {
                    let answer = next.run(r).await;
                    if left.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_err() {
                        return answer;
                    }
                    (axum::http::StatusCode::BAD_GATEWAY, "gone").into_response()
                }
            }));
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        runtime.spawn(async move { axum::serve(listener, router).await.unwrap() });
        Server { url, engine, clock, store, lose, folder, files, _runtime: runtime }
    }

    /// Sam agrees on screen to the rule that was proposed last.
    pub fn a_person_agrees(&self) {
        let now = self.clock.load(Ordering::SeqCst);
        let who = self.run(&["access", "me", "--only", "id"]).out.trim().to_owned();
        let sam = kernel::Actor { in_person: true, ..kernel::Actor::member(&who, "web") };
        let ask = |op: &str, input, key: &str| {
            sim::world::insist(&self.engine, "acme", &sam, op, input, key, now).unwrap().output
        };
        let p = ask("rules.list", json!({}), "list")["proposed"][0].clone();
        let input = json!({ "proposal": p["id"], "version": p["version"] });
        ask("rules.agree", input.clone(), &input.to_string());
    }

    /// Does what the server does in the background, with the rest of the internet switched off.
    pub fn nothing_answers(&self) {
        let now = self.clock.load(Ordering::SeqCst);
        while let Some(e) = self.engine.take_effect("acme", outgoing::SEND, "test", 1000, now).unwrap() {
            let attempt =
                json!({ "at": now, "status": null, "problem": "It could not be reached.", "milliseconds": 1 });
            self.engine.finish_effect("acme", &e, attempt, now).unwrap();
        }
        // Work that takes a while is left, so that there is time to look at it.
        let r = self.engine.registry();
        let turn = || {
            let mut kinds = r.timers.keys().filter(|k| k.starts_with("workflows.") || k.starts_with("agents."));
            let rang = kinds.any(|kind| self.engine.ring("acme", kind, now).unwrap());
            rang || r.workers.values().any(|work| work(&self.engine, "acme", now).unwrap())
        };
        while turn() {}
    }

    /// Attaches a machine, for [`Server::carry_out`].
    pub fn attach(&self) -> SignedIn {
        let input = json!({ "place": "org", "name": "Machine", "hash": sha256_hex(b"machine") });
        let machine = self.ask("machines.add", input, false).unwrap().output["id"].as_str().unwrap().to_owned();
        SignedIn { machine, key: "machine".into() }
    }
    /// Does what the runner program does with each step that waits, with this in place of running
    /// its command: the JUnit file it leaves behind. The step fails if a test in it does.
    pub fn carry_out(&self, machine: &SignedIn, mut leaves: impl FnMut() -> String) {
        loop {
            let as_machine = |op: &str, mut input: Value| {
                input["machine"] = machine.machine.clone().into();
                input["key"] = machine.key.clone().into();
                self.ask(op, input, false).unwrap().output
            };
            let took = as_machine("machines.take", json!({}))["work"].clone();
            if took.is_null() {
                return;
            }
            let xml = leaves();
            let kept = self.files.put(&mut xml.as_bytes()).unwrap();
            let (m, a) = (machine.clone(), serde_json::from_value(took["attempt"].clone()).unwrap());
            let nobody = kernel::Actor::nobody("api");
            let now = self.clock.load(Ordering::SeqCst);
            let keep = move |tx: &mut kernel::Tx| workflows::kept::keep(tx, &m, &a, "report.xml", 0, &kept);
            self.engine.act("acme", "machines.send", nobody, now, keep).unwrap();
            let ok = !xml.contains("<failure");
            let note = if ok { "" } else { "The command ended with code 1." };
            as_machine(
                "machines.finish",
                json!({ "attempt": took["attempt"], "ok": ok, "note": note, "by_command": !ok }),
            );
            self.nothing_answers();
        }
    }

    pub fn env(&self) -> BTreeMap<String, String> {
        [("PLUMBLINE_URL", self.url.as_str()), ("PLUMBLINE_ORG", "acme"), ("PLUMBLINE_TOKEN", OWNER)]
            .map(|(k, v)| (k.into(), v.into()))
            .into()
    }
    pub fn run(&self, args: &[&str]) -> Said {
        run(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>(), "", &self.env())
    }

    pub fn history(&self) -> Vec<LogRecord> {
        let mut out = Vec::new();
        self.store
            .read("acme", &mut |s| {
                out = s.log(0, usize::MAX)?;
                Ok(())
            })
            .unwrap();
        for r in &mut out {
            r.actor.route.clear();
            r.hash.clear();
            r.previous.clear();
        }
        out
    }
    /// What someone does on a page, signed in themselves.
    pub fn in_person(&self, op: &str, input: Value) -> Result<Reply, kernel::Fault> {
        let now = self.clock.load(Ordering::SeqCst);
        let owner = self.engine.sign_in("acme", OWNER, "api", now)?.member;
        let actor = kernel::Actor { in_person: true, ..kernel::Actor::member(&owner, "web") };
        let r = kernel::Request { actor, op: op.into(), input, key: None, expect: None, preview: false };
        self.engine.run("acme", r, now)
    }
    /// The same request without going through the program.
    pub fn ask(&self, op: &str, input: Value, preview: bool) -> Result<Reply, kernel::Fault> {
        let now = self.clock.load(Ordering::SeqCst);
        let actor = self.engine.sign_in("acme", OWNER, "api", now)?;
        let (realm, actor) = server::who::place(&self.engine, "acme", actor, op, now)?;
        let r = kernel::Request { actor, op: op.into(), input, key: None, expect: None, preview };
        self.engine.run(&realm, r, now)
    }
}

/// Runs it in this process, or as the program that `PROGRAM` names, with spaces between its words.
/// That is how these tests try the program for Windows, see `scripts/other_systems.sh`.
pub fn run(args: &[String], input: &str, env: &BTreeMap<String, String>) -> Said {
    if let Ok(program) = std::env::var("PROGRAM") {
        return run_as(&program, args, input, env);
    }
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = cli::run(
        args,
        &mut cli::Io { input: &mut input.as_bytes(), out: &mut out, err: &mut err, env: &|k| env.get(k).cloned() },
    );
    Said { code, out: String::from_utf8(out).unwrap(), err: String::from_utf8(err).unwrap() }
}
fn run_as(program: &str, args: &[String], input: &str, env: &BTreeMap<String, String>) -> Said {
    use std::process::{Command, Stdio};
    let mut words = program.split(' ');
    let mut c = Command::new(words.next().unwrap());
    c.args(words).args(args).envs(env);
    let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (mut to, input) = (p.stdin.take().unwrap(), input.to_owned());
    // It may end before it has read everything.
    let writing = std::thread::spawn(move || _ = std::io::Write::write_all(&mut to, input.as_bytes()));
    let said = p.wait_with_output().unwrap();
    writing.join().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    Said { code: u8::try_from(said.status.code().unwrap()).unwrap(), out: text(said.stdout), err: text(said.stderr) }
}
