//! Following what happens (MCP-11, QUAL-1): everyone is told everything they can see, once and in
//! order, whichever server they are connected to, and nobody asks the store while nothing happens.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use axum::Router;
use axum::body::{Body, BodyDataStream};
use axum::http::Request;
use common::{How, Side, Way, secret};
use files::store::Files;
use kernel::store::{Decide, Heard, Look, MemStore, Store, StoreError};
use serde_json::{Value, json};
use server::http;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio_stream::StreamExt;
use tower::ServiceExt;

/// Counts how often the store is asked.
struct Counted {
    inner: Arc<MemStore>,
    reads: AtomicUsize,
}
impl Store for Counted {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
        self.inner.transact(realm, decide)
    }
    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.inner.read(realm, look)
    }
    fn realms(&self) -> Result<Vec<String>, StoreError> {
        self.inner.realms()
    }
    fn listen(&self, heard: Heard) {
        self.inner.listen(heard);
    }
}

/// Another server of the same organization.
fn another(s: &Side) -> (Router, Arc<Counted>) {
    let store = Arc::new(Counted { inner: s.store.clone(), reads: AtomicUsize::new(0) });
    let engine = Arc::new(app::engine(store.clone(), Files::memory()));
    (http::router_at(engine, Arc::new(|| 1000), None), store)
}

struct Stream {
    body: BodyDataStream,
    text: String,
}
impl Stream {
    async fn open(router: &Router, who: &str, after: Option<u64>) -> Self {
        let after = after.map_or_else(String::new, |n| format!("?after={n}"));
        let r = Request::get(format!("/api/v1/r/follow{after}"))
            .header("authorization", format!("Bearer {}", secret(who)))
            .body(Body::empty())
            .unwrap();
        let r = router.clone().oneshot(r).await.unwrap();
        assert!(r.status().is_success(), "{}", r.status());
        Stream { body: r.into_body().into_data_stream(), text: String::new() }
    }
    /// The next event, or nothing if there is none for this long or the stream ended.
    async fn next(&mut self, wait: Duration) -> Option<Value> {
        let end = Instant::now() + wait;
        loop {
            if let Some((event, rest)) = self.text.split_once("\n\n") {
                let data =
                    event.lines().find_map(|l| l.strip_prefix("data: ")).map(|d| serde_json::from_str(d).unwrap());
                self.text = rest.to_owned();
                if data.is_some() {
                    return data;
                }
                continue;
            }
            let more = tokio::time::timeout(end.saturating_duration_since(Instant::now()), self.body.next()).await;
            self.text += std::str::from_utf8(&more.ok()??.ok()?).unwrap();
        }
    }
    async fn until(&mut self, title: &str) -> Vec<(u64, String)> {
        let mut seen = Vec::new();
        while let Some(e) = self.next(Duration::from_secs(10)).await {
            let subject = e["event"]["subject"].as_str().unwrap().to_owned();
            seen.push((e["seq"].as_u64().unwrap(), format!("{} {subject}", e["event"]["kind"].as_str().unwrap())));
            if subject == title {
                return seen;
            }
        }
        panic!("{title} never came, after {seen:?}");
    }
}

async fn act(s: &Side, op: &str, input: Value) -> Value {
    s.ask(Way::Api, "owner", op, &input, &How::default()).await.unwrap()
}

/// What the log says a member can see, asked in the ordinary way.
fn expected(s: &Side, member: &str, after: u64) -> Vec<(u64, String)> {
    let actor = kernel::Actor::member(member, "api");
    let ((seen, _), _) = s.engine.look("r", actor, 1000, |v| v.events(after, 100_000)).unwrap();
    seen.into_iter().map(|h| (h.seq, format!("{} {}", h.event.kind, h.event.subject))).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_is_told_everything_they_can_see_once_and_in_order() {
    let s = Arc::new(Side::new().await);
    let (other, _) = another(&s);
    let start = s.engine.look("r", kernel::Actor::nobody("test"), 1000, |v| v.position()).unwrap().0;
    let members = act(&s, "access.members", json!({})).await["items"].as_array().unwrap().clone();
    let id = |name: &str| {
        let m = members.iter().find(|m| m["name"].as_str().unwrap().eq_ignore_ascii_case(name)).unwrap();
        m["id"].as_str().unwrap().to_owned()
    };

    // Some are there from the start and some join while much is happening, on either server.
    let mut following = Vec::new();
    let writers: Vec<_> = (0..4)
        .map(|w| {
            let s = s.clone();
            tokio::spawn(async move {
                for n in 0..100 {
                    act(&s, "tickets.create", json!({ "team": "core", "title": format!("{w} {n}") })).await;
                }
            })
        })
        .collect();
    for n in 0..24 {
        let (router, who) = ([&s.router, &other][n % 2], ["owner", "guest", "agent"][n % 3]);
        following.push((who, Stream::open(router, who, Some(start)).await));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    for w in writers {
        w.await.unwrap();
    }
    // Something the guest sees as well, to know that nothing else is on its way.
    act(&s, "access.give", json!({ "place": "team:core", "to": { "member": id("guest") }, "level": "read" })).await;
    let last = act(&s, "tickets.create", json!({ "team": "core", "title": "last" })).await;
    let last = format!("ticket:{}", last["id"].as_str().unwrap());

    let mut told = [0, 0];
    for (who, stream) in &mut following {
        let seen = stream.until(&last).await;
        if *who == "guest" {
            // Access counts as it is when someone is told, so old tickets are there only for whoever
            // was told late. Never twice, never out of order.
            assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0), "{seen:?}");
            told[1] += 1;
        } else {
            let mut all = expected(&s, &id(who), start);
            all.truncate(seen.len());
            assert_eq!(seen, all, "{who}");
            assert!(seen.len() >= 400);
            told[0] += 1;
        }
    }
    assert_eq!(told, [16, 8]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_someone_cannot_see_is_not_told_and_a_revoked_token_ends_it() {
    let s = Side::new().await;
    let (other, _) = another(&s);
    for router in [&s.router, &other] {
        let (mut guest, mut agent) =
            (Stream::open(router, "guest", None).await, Stream::open(router, "agent", None).await);
        act(&s, "tickets.create", json!({ "team": "core", "title": "Secret" })).await;
        assert_eq!(agent.next(Duration::from_secs(5)).await.unwrap()["event"]["kind"], "ticket.created");
        assert_eq!(guest.next(Duration::from_millis(500)).await, None);
    }
    let mut agent = Stream::open(&other, "agent", None).await;
    // Gone without a word in the log, which is noticed as soon as anything about access happens.
    s.engine
        .system("r", "test.revoke", 1000, |tx| {
            let hash = kernel::log::sha256_hex(secret("agent").as_bytes());
            let t = tx.get::<kernel::Token>(&hash)?.unwrap();
            tx.remove(&t)?;
            Ok(Value::Null)
        })
        .unwrap();
    act(&s, "access.create_team", json!({ "name": "New", "handle": "new" })).await;
    let start = Instant::now();
    while tokio::time::timeout(Duration::from_secs(10), agent.body.next()).await.expect("it went on").is_some() {}
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn while_nothing_happens_nobody_asks() {
    let s = Side::new().await;
    let (other, store) = another(&s);
    let mut following = Vec::new();
    for _ in 0..300 {
        following.push(Stream::open(&other, "owner", None).await);
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    let before = store.reads.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_secs(6)).await;
    let quiet = store.reads.load(Ordering::SeqCst) - before;
    assert!(quiet <= 3, "{quiet} reads in 6 quiet seconds");

    // And then one read tells all of them.
    let before = store.reads.load(Ordering::SeqCst);
    let start = Instant::now();
    act(&s, "tickets.create", json!({ "team": "core", "title": "Now" })).await;
    for f in &mut following {
        assert_eq!(f.next(Duration::from_secs(5)).await.unwrap()["event"]["kind"], "ticket.created");
    }
    let took = start.elapsed();
    let reads = store.reads.load(Ordering::SeqCst) - before;
    println!("300 followers told within {} ms, with {reads} reads", took.as_millis());
    assert!(reads <= 3, "{reads} reads for one event");
}
