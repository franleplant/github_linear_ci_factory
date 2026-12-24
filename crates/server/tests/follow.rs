//! Following what happens (MCP-11, QUAL-1): everyone is told everything they can see, once and in
//! order, whichever server they are connected to, and nobody asks the store while nothing happens.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use axum::Router;
use axum::body::{Body, BodyDataStream};
use axum::http::Request;
use common::{How, Side, Way, secret};
use files::store::Files;
use kernel::store::{Decide, Heard, Look, MemStore, Store, StoreError, Whether};
use serde_json::{Value, json};
use server::http;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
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
    fn erase(&self, realm: &str, whether: &mut Whether) -> Result<bool, StoreError> {
        self.inner.erase(realm, whether)
    }
    fn realms(&self) -> Result<Vec<String>, StoreError> {
        self.inner.realms()
    }
    fn listen(&self, heard: Heard) {
        self.inner.listen(heard);
    }
}

/// Commits nothing until it is let go.
struct Held {
    inner: Arc<MemStore>,
    held: Arc<Mutex<()>>,
}
impl Store for Held {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
        drop(self.held.lock().unwrap());
        self.inner.transact(realm, decide)
    }
    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError> {
        self.inner.read(realm, look)
    }
    fn erase(&self, realm: &str, whether: &mut Whether) -> Result<bool, StoreError> {
        self.inner.erase(realm, whether)
    }
    fn realms(&self) -> Result<Vec<String>, StoreError> {
        self.inner.realms()
    }
    fn listen(&self, heard: Heard) {
        self.inner.listen(heard);
    }
}

/// QUAL-1: however many changes wait for their turn, by the API or by MCP, whoever reads is answered.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reading_does_not_wait_for_the_changes_of_others() {
    let s = Side::new().await;
    let held = Arc::new(Mutex::new(()));
    let store = Arc::new(Held { inner: s.store.clone(), held: held.clone() });
    let router = http::router_at(Arc::new(app::engine(store, Files::memory())), Arc::new(|| 1000), None);
    let ask = |path: &str, body: Value| {
        let r = Request::post(path)
            .header("authorization", format!("Bearer {}", secret("owner")))
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .body(Body::from(body.to_string()))
            .unwrap();
        router.clone().oneshot(r)
    };
    let (going, wait) = std::sync::mpsc::channel::<()>();
    let holds = std::thread::spawn(move || {
        let _held = held.lock().unwrap();
        let _ = wait.recv();
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    let mut changes = tokio::task::JoinSet::new();
    for n in 0..800 {
        let ticket = json!({ "team": "core", "title": format!("Number {n}") });
        let call = json!({ "jsonrpc": "2.0", "id": n, "method": "tools/call",
            "params": { "name": "tickets_create", "arguments": ticket } });
        changes.spawn(if n % 2 == 0 { ask("/api/v1/r/tickets.create", ticket) } else { ask("/mcp/r", call) });
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    for _ in 0..3 {
        let list = ask("/api/v1/r/tickets.list", json!({ "team": "core" }));
        let answer = tokio::time::timeout(Duration::from_secs(5), list).await;
        assert!(answer.is_ok_and(|a| a.unwrap().status().is_success()), "reading waits");
    }
    assert_eq!(changes.len(), 800, "nothing was held up, so this shows nothing");
    going.send(()).unwrap();
    holds.join().unwrap();
    while let Some(done) = changes.join_next().await {
        assert!(done.unwrap().unwrap().status().is_success());
    }
    let count = |v: &kernel::View| v.as_system("a test", |v| v.list::<tickets::model::Ticket>(&(), None, usize::MAX));
    let all = s.engine.look("r", kernel::Actor::nobody("test"), 1000, count).unwrap().0.items;
    assert_eq!(all.iter().filter(|t| t.title.starts_with("Number ")).count(), 800);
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
        Self::open_at(router, who, &after.map_or_else(String::new, |n| format!("?after={n}"))).await
    }
    async fn open_at(router: &Router, who: &str, query: &str) -> Self {
        let r = Request::get(format!("/api/v1/r/follow{query}"))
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

/// Firefox takes a connection for open only once something came through it.
#[tokio::test(flavor = "multi_thread")]
async fn a_new_connection_says_something_at_once() {
    let s = Side::new().await;
    for query in ["", "?page=mine"] {
        let mut stream = Stream::open_at(&s.router, "owner", query).await;
        let first = tokio::time::timeout(Duration::from_secs(5), stream.body.next()).await;
        let first = first.expect("at once, and not with the first sign of life").unwrap().unwrap();
        // A remark, which no program takes for an event.
        assert!(first.starts_with(b":"), "{first:?}");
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

/// An open page: the answers it has, and what it is given while it is open.
struct Page {
    router: Router,
    who: &'static str,
    name: String,
    stream: Stream,
    asked: Vec<(&'static str, Value)>,
    /// The version and the answer, or nothing while access is missing.
    has: Vec<Option<(u64, Value)>>,
    given: usize,
}
impl Page {
    async fn open(router: &Router, who: &'static str, name: String, asked: Vec<(&'static str, Value)>) -> Self {
        let stream = Stream::open_at(router, who, &format!("?page={name}")).await;
        let mut p = Page { router: router.clone(), who, name, stream, has: vec![None; asked.len()], asked, given: 0 };
        for n in 0..p.asked.len() {
            p.read(n).await;
        }
        p
    }
    async fn read(&mut self, n: usize) {
        let v = self.ask(n, self.who).await;
        self.has[n] = v.map(|v| (v["current"].as_u64().expect("it is kept current"), v["output"].clone()));
    }
    async fn ask(&self, n: usize, who: &str) -> Option<Value> {
        let shows: Vec<String> = (0..self.asked.len()).map(|n| n.to_string()).collect();
        let r = Request::post(format!("/api/v1/r/{}", self.asked[n].0))
            .header("authorization", format!("Bearer {}", secret(who)))
            .header("content-type", "application/json")
            .header("page", &self.name)
            .header("question", n)
            .header("turn", 1)
            .header("shows", shows.join(","))
            .body(Body::from(self.asked[n].1.to_string()))
            .unwrap();
        let r = self.router.clone().oneshot(r).await.unwrap();
        let ok = r.status().is_success();
        let bytes = axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap();
        ok.then(|| serde_json::from_slice(&bytes).unwrap())
    }
    /// Does something on this page, and gives the answer of the server.
    async fn does(&self, who: &str, op: &str, input: Value) -> Value {
        let r = Request::post(format!("/api/v1/r/{op}"))
            .header("authorization", format!("Bearer {}", secret(who)))
            .header("content-type", "application/json")
            .header("page", &self.name)
            .body(Body::from(input.to_string()))
            .unwrap();
        let r = self.router.clone().oneshot(r).await.unwrap();
        assert!(r.status().is_success(), "{op}: {}", r.status());
        serde_json::from_slice(&axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap()).unwrap()
    }
    /// Takes in what comes, until nothing has come for `quiet`.
    async fn take(&mut self, quiet: Duration) {
        while let Some(e) = self.stream.next(quiet).await {
            let Some(n) = e["number"].as_u64() else { continue };
            self.given += 1;
            let n = usize::try_from(n).unwrap();
            match e["current"].as_u64() {
                Some(v) if self.has[n].as_ref().is_none_or(|h| h.0 <= v) => {
                    self.has[n] = Some((v, e["output"].clone()));
                }
                Some(_) => {}
                None => self.read(n).await,
            }
        }
    }
}
async fn person(s: &Side, name: &str) -> String {
    let members = act(s, "access.members", json!({})).await["items"].as_array().unwrap().clone();
    let m = members.iter().find(|m| m["name"].as_str().unwrap().eq_ignore_ascii_case(name)).unwrap();
    m["id"].as_str().unwrap().to_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn open_pages_end_up_with_what_a_fresh_read_gives() {
    let s = Arc::new(Side::new().await);
    let (other, _) = another(&s);
    let mut tickets = Vec::new();
    for n in 0..6 {
        let t = act(&s, "tickets.create", json!({ "team": "core", "title": format!("First {n}") })).await;
        tickets.push(t["id"].as_str().unwrap().to_owned());
    }
    let guest = person(&s, "guest").await;
    act(&s, "access.give", json!({ "place": "team:core", "to": { "member": guest }, "level": "read" })).await;
    let mut pages = Vec::new();
    for n in 0..18 {
        let questions = vec![
            ("tickets.list", json!({ "team": "core" })),
            ("tickets.get", json!({ "ticket": tickets[n % 6] })),
            ("access.members", json!({})),
            ("access.teams", json!({})),
        ];
        let who = ["owner", "guest", "agent"][n % 3];
        pages.push(Page::open([&s.router, &other][n % 2], who, format!("page-{n}"), questions).await);
    }
    let writers = (0..3).map(|w| {
        let (s, tickets) = (s.clone(), tickets.clone());
        tokio::spawn(async move {
            for n in 0..40 {
                let ticket = &tickets[(n + w) % tickets.len()];
                act(&s, "tickets.update", json!({ "ticket": ticket, "title": format!("{w} {n}") })).await;
                act(&s, "tickets.create", json!({ "team": "core", "title": format!("New {w} {n}") })).await;
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
    });
    let writers: Vec<_> = writers.collect();
    for p in &mut pages {
        p.take(Duration::from_millis(50)).await;
    }
    for w in writers {
        w.await.unwrap();
    }
    // The guest loses access while their pages are open.
    act(&s, "access.give", json!({ "place": "team:core", "to": { "member": guest }, "level": "none" })).await;
    act(&s, "access.create_team", json!({ "name": "Last", "handle": "last" })).await;
    for p in &mut pages {
        p.take(Duration::from_secs(1)).await;
        for (n, (op, input)) in p.asked.iter().enumerate() {
            let now = s.ask(Way::Api, p.who, op, input, &How::default()).await.ok();
            assert_eq!(p.has[n].as_ref().map(|h| &h.1), now.as_ref(), "{op} on the page of {}", p.who);
        }
        assert!(p.given > 0);
    }
    let lost = pages.iter().filter(|p| p.has[1].is_none()).count();
    assert_eq!(lost, 6, "the pages of the guest show no ticket any more");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_change_costs_work_only_for_pages_that_show_it() {
    let s = Side::new().await;
    let (other, store) = another(&s);
    let mut pages = Vec::new();
    for n in 0..200 {
        let t = act(&s, "tickets.create", json!({ "team": "core", "title": format!("Ticket {n}") })).await;
        let asked = vec![("tickets.get", json!({ "ticket": t["id"] }))];
        pages.push(Page::open(&other, "owner", format!("page-{n}"), asked).await);
    }
    for p in &mut pages {
        p.take(Duration::from_millis(1)).await;
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (before, given) = (store.reads.load(Ordering::SeqCst), pages[7].given);
    let start = Instant::now();
    act(&s, "tickets.update", json!({ "ticket": pages[7].asked[0].1["ticket"], "title": "Changed" })).await;
    while pages[7].has[0].as_ref().unwrap().1["ticket"]["title"] != "Changed" {
        pages[7].take(Duration::from_millis(20)).await;
        assert!(start.elapsed() < Duration::from_secs(5));
    }
    let took = start.elapsed();
    let reads = store.reads.load(Ordering::SeqCst) - before;
    println!("one of 200 pages had the change after {} ms, with {reads} reads", took.as_millis());
    assert!(reads <= 8, "{reads} reads for a change that one page shows");
    assert_eq!(pages[7].given, given + 1);
    // Someone else cannot ask in the name of a page.
    assert!(pages[3].ask(0, "owner").await.unwrap()["current"].is_u64());
    assert!(pages[3].ask(0, "agent").await.unwrap()["current"].is_null());
}

/// Whoever does something sees it at once, however fast they go on, and is told when the page shows
/// all of it. Until then the page must not save anything as if it had seen it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_someone_does_on_a_page_comes_to_it_before_all_else() {
    const TIMES: u64 = 20;
    let s = Side::new().await;
    let ticket = act(&s, "tickets.create", json!({ "team": "core", "title": "0" })).await["id"].clone();
    let asked = vec![("tickets.get", json!({ "ticket": ticket })), ("tickets.list", json!({ "team": "core" }))];
    let mut page = Page::open(&s.router, "owner", "page".into(), asked).await;
    page.take(Duration::from_millis(500)).await;
    let start = Instant::now();
    for n in 1..=TIMES {
        let r = page.does("owner", "tickets.update", json!({ "ticket": ticket, "title": n.to_string() })).await;
        assert_eq!(r["sends"], true);
        let did = r["seq"].as_u64().unwrap();
        let mut heard = 0;
        loop {
            let e = page.stream.next(Duration::from_secs(5)).await.expect("it is told that it shows all of it");
            if let Some(seq) = e.as_u64() {
                heard = seq;
            } else if let Some(number) = e["number"].as_u64() {
                page.has[usize::try_from(number).unwrap()] =
                    Some((e["current"].as_u64().unwrap(), e["output"].clone()));
            } else if e["numbers"].is_array() && e["seq"].as_u64().unwrap() >= did {
                assert_eq!(e["numbers"], json!([0, 1]));
                break;
            }
        }
        assert_eq!(heard, did, "it heard of it before");
        assert_eq!(page.has[0].as_ref().unwrap().1["ticket"]["title"], n.to_string());
        assert_eq!(page.has[1].as_ref().unwrap().1["items"][0]["title"], n.to_string());
    }
    let took = start.elapsed();
    println!("{TIMES} actions one after the other were each shown after {} ms", took.as_millis() / u128::from(TIMES));
    // What others do comes to a page after a pause of 300 ms since the last time.
    assert!(took < Duration::from_millis(150) * u32::try_from(TIMES).unwrap(), "{took:?}");

    // One who does it in the name of someone else's page, or of none, has to ask.
    assert!(
        page.does("agent", "tickets.create", json!({ "team": "core", "title": "Theirs" })).await["sends"].is_null()
    );
    page.name = "gone".into();
    assert!(page.does("owner", "tickets.create", json!({ "team": "core", "title": "Mine" })).await["sends"].is_null());
}

/// The name of a page opens nothing: a token of the same member that may do less is answered as such.
#[tokio::test]
async fn a_limited_token_gets_nothing_through_the_page_of_its_member() {
    let s = Side::new().await;
    let page = Page::open(&s.router, "agent", "page".into(), vec![("tickets.list", json!({ "team": "core" }))]).await;
    let agent = person(&s, "agent").await;
    s.engine
        .system("r", "test.token", 1000, move |tx| {
            let hash = kernel::log::sha256_hex(secret("agent").as_bytes());
            let whole = tx.get::<kernel::Token>(&hash)?.unwrap();
            let nowhere = kernel::Caps::only(kernel::Level::None);
            let hash = kernel::log::sha256_hex(secret("limited").as_bytes());
            assert_eq!(whole.member, agent);
            tx.put(&kernel::Token { hash, caps: vec![nowhere], ..whole })?;
            Ok(Value::Null)
        })
        .unwrap();
    act(&s, "tickets.create", json!({ "team": "core", "title": "Hidden from the token" })).await;
    let whole = page.ask(0, "agent").await.unwrap();
    assert!(whole["current"].is_u64() && whole.to_string().contains("Hidden from the token"));
    let limited = page.ask(0, "limited").await;
    assert!(!limited.unwrap_or_default().to_string().contains("Hidden from the token"));
}

/// A page only uses it as a sign to look again, so a thousand open pages must not each be sent
/// everything. A sign for something they cannot see would tell them that it is there.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_page_is_told_only_the_newest_it_can_see() {
    let s = Side::new().await;
    let guest = person(&s, "guest").await;
    act(&s, "access.create_team", json!({ "name": "Open", "handle": "open" })).await;
    act(&s, "access.give", json!({ "place": "team:open", "to": { "member": guest }, "level": "read" })).await;
    let mut page = Stream::open_at(&s.router, "guest", "?page=a-page").await;
    let mut program = Stream::open(&s.router, "guest", None).await;
    let mut all = Vec::new();
    for n in 0..60 {
        let team = if n % 2 == 0 { "open" } else { "core" };
        act(&s, "tickets.create", json!({ "team": team, "title": format!("Ticket {n}") })).await;
    }
    while let Some(e) = program.next(Duration::from_secs(1)).await {
        all.push(e["seq"].as_u64().unwrap());
    }
    let mut told = Vec::new();
    while let Some(e) = page.next(Duration::from_millis(500)).await {
        told.push(e["seq"].as_u64().unwrap());
    }
    assert!(all.len() >= 30);
    assert_eq!(told.last(), all.last());
    assert!(told.iter().all(|n| all.contains(n)) && told.len() * 2 < all.len(), "{told:?} of {all:?}");
    // Nothing of what the guest cannot see, not even that there was something.
    act(&s, "tickets.create", json!({ "team": "core", "title": "Hidden" })).await;
    assert_eq!(page.next(Duration::from_millis(500)).await, None);
}
