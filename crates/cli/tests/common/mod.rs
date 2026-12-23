//! A real server on a real port, and the program run against it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods, dead_code)]

use axum::response::IntoResponse;
use files::store::Files;
use kernel::log::{LogRecord, sha256_hex};
use kernel::store::{MemStore, Store};
use kernel::{Engine, Reply};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use workflows::outside::{Answer, Ask, Network, Outside, Unanswered};
use workflows::vault::Vault;

pub const OWNER: &str = "the-owners-secret";

pub struct Server {
    pub url: String,
    pub engine: Arc<Engine>,
    pub clock: Arc<AtomicU64>,
    store: Arc<MemStore>,
    /// How many of the next answers get lost on the way back, after the work was done.
    pub lose: Arc<AtomicU64>,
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

impl Server {
    /// An organization called `acme` with an owner, Sam, and nothing else.
    pub fn start() -> Self {
        let store = Arc::new(MemStore::default());
        let engine = Arc::new(
            app::engine(store.clone(), Files::memory())
                .with(Vault::new(vec![[7; 32]]).unwrap())
                .with(Outside(Arc::new(Silent))),
        );
        let clock = Arc::new(AtomicU64::new(1_800_000_000_000));
        let hash = sha256_hex(OWNER.as_bytes());
        let found = move |tx: &mut kernel::Tx| {
            Ok(access::found(tx, "acme", "Sam", access::members::Founder::Token(hash))?.id.into())
        };
        engine.system("acme", "org.found", clock.load(Ordering::SeqCst), found).unwrap();
        sim::accounts::account(&engine, "acme", "Sam", clock.load(Ordering::SeqCst));
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let time = clock.clone();
        let router = server::http::router_at(engine.clone(), Arc::new(move || time.load(Ordering::SeqCst)), None);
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
        Server { url, engine, clock, store, lose, _runtime: runtime }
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
            let mut kinds = r.timers.keys().filter(|k| k.starts_with("workflows."));
            let rang = kinds.any(|kind| self.engine.ring("acme", kind, now).unwrap());
            rang || r.workers.values().any(|work| work(&self.engine, "acme", now).unwrap())
        };
        while turn() {}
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
    /// The same request without going through the program.
    pub fn ask(&self, op: &str, input: Value, preview: bool) -> Result<Reply, kernel::Fault> {
        let now = self.clock.load(Ordering::SeqCst);
        let actor = self.engine.sign_in("acme", OWNER, "api", now)?;
        let (realm, actor) = server::who::place(&self.engine, "acme", actor, op, now)?;
        let r = kernel::Request { actor, op: op.into(), input, key: None, expect: None, preview };
        self.engine.run(&realm, r, now)
    }
}

pub fn run(args: &[String], input: &str, env: &BTreeMap<String, String>) -> Said {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = cli::run(
        args,
        &mut cli::Io { input: &mut input.as_bytes(), out: &mut out, err: &mut err, env: &|k| env.get(k).cloned() },
    );
    Said { code, out: String::from_utf8(out).unwrap(), err: String::from_utf8(err).unwrap() }
}
