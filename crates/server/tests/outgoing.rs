//! MCP-16, with a real receiver on the other end of a real connection, and time chosen by the test.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde_json::{Value, json};
use server::outgoing::Sender;
use sim::rng::Rng;
use sim::world;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// One request as it arrived.
#[derive(Clone)]
struct Arrived {
    id: String,
    body: String,
    signed: String,
    at: String,
    answered: u16,
}

type Answer = Arc<Mutex<Box<dyn FnMut(&str) -> u16 + Send>>>;

struct Receiver {
    url: String,
    seen: Arc<Mutex<Vec<Arrived>>>,
    answer: Answer,
    _runtime: tokio::runtime::Runtime,
}
impl Receiver {
    fn start() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let answer: Answer = Arc::new(Mutex::new(Box::new(|_| 204)));
        let (s, a) = (seen.clone(), answer.clone());
        let take = move |h: HeaderMap, body: String| async move {
            let header = |name: &str| h[name].to_str().unwrap().to_owned();
            let id = header("webhook-id");
            let answered = (a.lock().unwrap())(&id);
            s.lock().unwrap().push(Arrived {
                id,
                body,
                signed: header("webhook-signature"),
                at: header("webhook-timestamp"),
                answered,
            });
            (StatusCode::from_u16(answered).unwrap(), [("location", "http://127.0.0.1:1/elsewhere")])
        };
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let url = format!("http://{}/plumbline", listener.local_addr().unwrap());
        let router = Router::new().route("/plumbline", axum::routing::post(take));
        runtime.spawn(async move { axum::serve(listener, router).await.unwrap() });
        Receiver { url, seen, answer, _runtime: runtime }
    }
    fn answers(&self, f: impl FnMut(&str) -> u16 + Send + 'static) {
        *self.answer.lock().unwrap() = Box::new(f);
    }
    fn seen(&self) -> Vec<Arrived> {
        self.seen.lock().unwrap().clone()
    }
}

struct Site {
    engine: Arc<Engine>,
    clock: AtomicU64,
    boss: Actor,
    sender: Sender,
}
impl Site {
    fn new() -> Self {
        let engine = Arc::new(app::engine(Arc::new(MemStore::default()), Files::memory()));
        let boss = Actor::member(&world::found(&engine, "r").owner, "api");
        Site { engine, clock: AtomicU64::new(1_800_000_000_000), boss, sender: Sender::new(true) }
    }
    fn now(&self) -> u64 {
        self.clock.load(Ordering::SeqCst)
    }
    fn wait(&self, ms: u64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        world::ask(&self.engine, "r", who, op, input, None, self.now()).map(|r| r.output)
    }
    fn act(&self, op: &str, input: Value) -> Value {
        self.ask(&self.boss, op, input).unwrap()
    }
    /// Lets every address hear what happened.
    fn hear(&self) {
        while self.engine.registry().workers["follow"](&self.engine, "r", self.now()).unwrap() {}
    }
    /// Does all that is due now, on four threads at once.
    fn settle(&self) {
        self.hear();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| while self.sender.next(&self.engine, "r", &|| self.now()).unwrap() {});
            }
        });
        while self.engine.ring("r", "outgoing.repeat_some", self.now()).unwrap() {}
    }
}

fn is_signed(key: &str, a: &Arrived) -> bool {
    let key = STANDARD.decode(key.strip_prefix("whpk_").unwrap()).unwrap();
    let signature = STANDARD.decode(a.signed.strip_prefix("v1a,").unwrap()).unwrap();
    UnparsedPublicKey::new(&ED25519, key).verify(format!("{}.{}.{}", a.id, a.at, a.body).as_bytes(), &signature).is_ok()
}

#[test]
fn all_that_happens_arrives_signed_however_badly_the_receiver_behaves() {
    for seed in 0..6 {
        let (site, receiver) = (Site::new(), Receiver::start());
        // Nobody has heard of this yet when the address is set up, and it is not for it.
        site.act("tickets.create", json!({ "team": "core", "title": "Earlier" }));
        site.wait(1);
        let to = site.act("outgoing.create", json!({ "name": "Ours", "url": receiver.url, "kinds": ["ticket."] }));
        let start = site.engine.look("r", site.boss.clone(), site.now(), |v| v.position()).unwrap().0;
        let (mut rng, mut hurried) = (Rng(seed), 0);
        // It answers with an error most of the time, and never eight times in a row to one request.
        let mut bad = Rng(seed + 100);
        let mut failed: BTreeMap<String, u32> = BTreeMap::new();
        receiver.answers(move |id| {
            let n = failed.entry(id.to_owned()).or_default();
            if *n < 8 && bad.below(10) < 7 {
                *n += 1;
                [500, 503, 404, 302, 429][bad.below(5)]
            } else {
                200
            }
        });
        for n in 0..15 {
            let t = site.act("tickets.create", json!({ "team": "core", "title": format!("Secret plan {n}") }));
            if rng.one_in(2) {
                site.act("tickets.claim", json!({ "ticket": t["id"] }));
            }
            // Nobody asked for these.
            site.act("access.create_team", json!({ "name": "T", "handle": format!("t{n}") }));
            site.settle();
            // Someone does not want to wait for the next attempt.
            for d in site.act("outgoing.deliveries", json!({ "address": to["id"] }))["items"].as_array().unwrap() {
                if d["state"] == "waiting" && rng.one_in(3) {
                    site.act("outgoing.repeat", json!({ "delivery": d["id"] }));
                    hurried += 1;
                }
            }
            site.wait(rng.below(100_000) as u64);
        }
        assert!(hurried > 0, "seed {seed}: nobody was in a hurry");
        for _ in 0..60 {
            site.settle();
            site.wait(3 * 3_600_000);
        }
        let log = site.engine.look("r", site.boss.clone(), site.now(), |v| v.events(start, 10_000)).unwrap().0.0;
        let mut happened: Vec<(u64, String, String)> = log
            .into_iter()
            .filter(|h| h.event.kind.starts_with("ticket."))
            .map(|h| (h.seq, h.event.kind, h.event.subject))
            .collect();
        let seen = receiver.seen();
        let mut arrived = BTreeMap::new();
        for a in &seen {
            assert!(is_signed(to["public_key"].as_str().unwrap(), a), "seed {seed}");
            assert!(!a.body.contains("Secret plan"), "what people wrote is not sent");
            if a.answered == 200 {
                let b: Value = serde_json::from_str(&a.body).unwrap();
                let what = (
                    b["data"]["seq"].as_u64().unwrap(),
                    b["type"].as_str().unwrap().to_owned(),
                    b["data"]["subject"].as_str().unwrap().to_owned(),
                );
                assert!(arrived.insert(a.id.clone(), what).is_none(), "seed {seed}: sent again after it arrived");
            }
        }
        let mut arrived: Vec<_> = arrived.into_values().collect();
        arrived.sort();
        happened.sort();
        assert_eq!(arrived, happened, "seed {seed}");
        assert!(seen.len() > arrived.len() * 2, "the receiver was not bad enough to show anything");
        // A signature is for this content and this time only.
        let mut other = seen[0].clone();
        other.body.push(' ');
        assert!(!is_signed(to["public_key"].as_str().unwrap(), &other));
    }
}

#[test]
fn an_address_gets_only_what_its_owner_can_see() {
    let (site, receiver) = (Site::new(), Receiver::start());
    let add = |name: &str, role: &str| {
        let m = site.act("access.add_member", json!({ "name": name, "kind": "person", "role": role }));
        Actor::member(m["id"].as_str().unwrap(), "api")
    };
    let (kim, lee) = (add("Kim", "member"), add("Lee", "member"));
    // Kim manages one team, and cannot see the other.
    site.act("access.create_team", json!({ "name": "Kim's", "handle": "kims", "visibility": "private" }));
    site.act("access.give", json!({ "place": "team:kims", "to": { "member": kim.member }, "level": "manage" }));
    site.act("access.create_team", json!({ "name": "Hidden", "handle": "hidden", "visibility": "private" }));
    let to = json!({ "name": "Kim's", "url": receiver.url, "place": "team:kims" });
    let refused = |r: Result<Value, Fault>| matches!(r, Err(Fault::Refused(_)));
    assert!(refused(site.ask(&kim, "outgoing.create", json!({ "name": "All", "url": receiver.url }))));
    assert!(refused(site.ask(&lee, "outgoing.create", to.clone())));
    let to = site.ask(&kim, "outgoing.create", to).unwrap();
    assert!(refused(site.ask(&lee, "outgoing.address", json!({ "address": to["id"] }))));
    let ticket = |team: &str| json!({ "team": team, "title": "T" });
    site.ask(&kim, "tickets.create", ticket("kims")).unwrap();
    site.act("tickets.create", ticket("hidden"));
    site.act("tickets.create", ticket("core"));
    site.settle();
    let places = |r: &Receiver| -> Vec<String> {
        let of = |a: Arrived| serde_json::from_str::<Value>(&a.body).unwrap()["data"]["place"].as_str().unwrap().into();
        r.seen().into_iter().map(of).collect()
    };
    assert!(!places(&receiver).is_empty() && places(&receiver).iter().all(|p| p == "team:kims"));

    // What is still on its way when access ends is not sent.
    receiver.answers(|_| 500);
    site.ask(&kim, "tickets.create", ticket("kims")).unwrap();
    site.settle();
    let before = receiver.seen().len();
    site.act("access.remove_member", json!({ "member": kim.member }));
    site.wait(3_600_000);
    site.settle();
    assert_eq!(receiver.seen().len(), before);
}

#[test]
fn what_failed_is_kept_and_can_be_sent_again() {
    let (site, receiver) = (Site::new(), Receiver::start());
    let to = site.act("outgoing.create", json!({ "name": "Ours", "url": receiver.url, "kinds": ["ticket.created"] }));
    let me = json!({ "address": to["id"] });
    receiver.answers(|_| 500);
    for n in 0..45 {
        site.act("tickets.create", json!({ "team": "core", "title": format!("{n}") }));
    }
    for _ in 0..80 {
        site.settle();
        site.wait(3_600_000);
    }
    // After three days it stops, and says why.
    let now = site.act("outgoing.address", me.clone());
    assert_eq!(now["active"], false);
    assert!(now["problem"].as_str().unwrap().contains("Nothing arrived"));
    let failed = |site: &Site| {
        let i = json!({ "address": to["id"], "failed": true });
        site.act("outgoing.deliveries", i)["items"].as_array().unwrap().clone()
    };
    assert_eq!(failed(&site).len(), 45);
    let one = failed(&site)[0].clone();
    assert_eq!(one["attempts"].as_array().unwrap().len(), 10);
    assert_eq!(one["attempts"][0]["status"], 500);

    // It is back. One is sent again by hand, and it is the same request.
    receiver.answers(|_| 200);
    site.act("outgoing.edit", json!({ "address": to["id"], "active": true }));
    site.act("outgoing.repeat", json!({ "delivery": one["id"] }));
    site.settle();
    let last = receiver.seen().last().unwrap().clone();
    assert_eq!((json!(last.id), json!(last.body)), (one["id"].clone(), one["body"].clone()));
    assert_eq!(site.act("outgoing.delivery", json!({ "delivery": one["id"] }))["state"], "delivered");

    // The rest as lengthy work: it answers at once, says how far it is, and can be stopped.
    let work = site.act("outgoing.repeat_failed", me.clone());
    let follow = json!({ "work": work["id"] });
    assert_eq!((&work["state"], &work["done"], &work["of"]), (&json!("going"), &json!(0), &json!(44)));
    site.settle();
    assert_eq!(site.act("work.get", follow.clone())["done"], 20);
    site.act("work.cancel", follow.clone());
    site.wait(10_000);
    site.settle();
    assert_eq!(site.act("work.get", follow)["state"], "cancelled");
    assert_eq!(failed(&site).len(), 24);
    let work = site.act("outgoing.repeat_failed", me);
    for _ in 0..5 {
        site.settle();
        site.wait(1000);
    }
    let work = site.act("work.get", json!({ "work": work["id"] }));
    assert_eq!((&work["state"], &work["done"]), (&json!("finished"), &json!(24)));
    assert_eq!(failed(&site).len(), 0);
    let ids: BTreeSet<String> = receiver.seen().into_iter().filter(|a| a.answered == 200).map(|a| a.id).collect();
    assert_eq!(ids.len(), 45);
}

#[test]
fn a_receiver_that_is_gone_is_left_alone_at_once() {
    let (site, receiver) = (Site::new(), Receiver::start());
    let to = site.act("outgoing.create", json!({ "name": "Ours", "url": receiver.url, "kinds": ["ticket."] }));
    receiver.answers(|_| 410);
    site.act("tickets.create", json!({ "team": "core", "title": "T" }));
    site.settle();
    assert_eq!(site.act("outgoing.address", json!({ "address": to["id"] }))["active"], false);
}

#[test]
fn a_server_that_dies_while_sending_leaves_it_to_another() {
    let (site, receiver) = (Site::new(), Receiver::start());
    site.act("outgoing.create", json!({ "name": "Ours", "url": receiver.url, "kinds": ["ticket."] }));
    site.act("tickets.create", json!({ "team": "core", "title": "T" }));
    site.hear();
    let taken = site.engine.take_effect("r", "outgoing.send", "gone", 60_000, site.now()).unwrap();
    assert!(taken.is_some());
    site.settle();
    assert_eq!(receiver.seen().len(), 0);
    site.wait(60_001);
    site.settle();
    assert_eq!(receiver.seen().len(), 1);
}

#[test]
fn a_server_sends_nothing_to_its_own_network() {
    let (mut site, receiver) = (Site::new(), Receiver::start());
    site.sender = Sender::new(false);
    let port = receiver.url.rsplit(':').next().unwrap().to_owned();
    for host in ["127.0.0.1", "localhost", "[::1]", "[::ffff:127.0.0.1]", "2130706433", "0x7f.1"] {
        for scheme in ["http", "https"] {
            let to = site.act("outgoing.create", json!({ "name": "In", "url": format!("{scheme}://{host}:{port}") }));
            let d = site.act("outgoing.try", json!({ "address": to["id"] }));
            site.settle();
            let d = site.act("outgoing.delivery", json!({ "delivery": d["id"] }));
            assert_eq!(d["state"], "failed", "{host}");
            let problem = d["attempts"][0]["problem"].as_str().unwrap();
            assert!(
                problem.contains("private network") || problem.contains("https://") || problem.contains("no server"),
                "{host}: {problem}"
            );
            site.act("outgoing.remove", json!({ "address": to["id"] }));
        }
    }
    assert_eq!(receiver.seen().len(), 0);
}

/// The code in the guide, run as a receiver would.
#[test]
fn the_guide_shows_how_to_check_a_signature() {
    let code = docs::PAGES.iter().find(|(p, _)| *p == "guide/outgoing").unwrap().1;
    let code = code.split_once("```js\n").unwrap().1.split_once("```").unwrap().0;
    let (site, receiver) = (Site::new(), Receiver::start());
    let to = site.act("outgoing.create", json!({ "name": "Ours", "url": receiver.url }));
    site.act("outgoing.try", json!({ "address": to["id"] }));
    site.settle();
    let a = receiver.seen()[0].clone();
    let headers = json!({ "webhook-id": a.id, "webhook-timestamp": a.at, "webhook-signature": a.signed });
    let run = format!(
        "{code}\nDate.now = () => {};\nconst [k, h, b] = [{}, {headers}, {}];\n\
         console.log(isFromPlumbline(k, h, b), isFromPlumbline(k, h, b + ' '));\n\
         Date.now = () => {};\nconsole.log(isFromPlumbline(k, h, b));",
        site.now(),
        to["public_key"],
        json!(a.body),
        site.now() + 400_000
    );
    let said = std::process::Command::new("node").args(["--input-type=module", "-e", &run]).output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&said.stdout),
        "true false\nfalse\n",
        "{}",
        String::from_utf8_lossy(&said.stderr)
    );
}
