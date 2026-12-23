//! Visits to a preview when a machine holds its lines to one server and people come to another.
//! The machine is this test. Real containers are in `crates/runner/tests/steps.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::{MemStore, Store};
use kernel::{Actor, Engine};
use network::lines::{Frame, Way, connect};
use serde_json::{Value, json};
use server::doors::{Doors, before};
use server::front::Front;
use sim::world;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use workflows::vault::Vault;

/// One server of several, with its port.
async fn server(store: &Arc<dyn Store>) -> (Arc<Engine>, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    // To people they are one address.
    let front = Front::new("https://plumb.example", &[[2; 32]]).unwrap();
    let doors = Doors::new(Some("https://{}.seen.example"), Some(format!("http://127.0.0.1:{port}"))).unwrap();
    let engine = app::engine(store.clone(), Files::memory()).with(Vault::new(vec![[1; 32]]).unwrap());
    let engine = Arc::new(engine.with(front).with(doors));
    let app = server::http::router(engine.clone(), None);
    let app = app.layer(axum::middleware::from_fn_with_state(engine.clone(), before));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (engine, port)
}
/// Sends the head of a request, and gives the connection with the head of the answer.
async fn send(port: u16, head: &str) -> (TcpStream, String) {
    let mut c = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    c.write_all(format!("{}\r\n\r\n", head.replace('\n', "\r\n")).as_bytes()).await.unwrap();
    let mut said = Vec::new();
    while !said.ends_with(b"\r\n\r\n") {
        said.push(tokio::time::timeout(Duration::from_secs(20), c.read_u8()).await.expect(head).expect(head));
    }
    (c, String::from_utf8(said).unwrap().to_ascii_lowercase())
}
fn field<'a>(head: &'a str, name: &str) -> &'a str {
    head.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(": ")).unwrap_or_else(|| panic!("no {name} in {head}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_visitor_reaches_a_machine_through_any_server_and_keeps_the_connection() {
    let store: Arc<dyn Store> = Arc::new(MemStore::default());
    let (engine, first) = server(&store).await;
    let boss = Actor::member(&world::found(&engine, "acme").owner, "api");
    let must = |who: &Actor, op: &str, input: Value| {
        world::ask(&engine, "acme", who, op, input, None, server::now())
            .unwrap_or_else(|e| panic!("{op}: {e:?}"))
            .output
    };
    let (_, second) = server(&store).await;
    must(&boss, "access.add_token", json!({ "name": "boss", "hash": sha256_hex(b"boss") }));
    let m = must(&boss, "machines.add", json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") }));
    let m = m["id"].as_str().unwrap().to_owned();
    let text = "name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'serve'\npreview = { port = 3000 }\n";
    let w = must(&boss, "workflows.save", json!({ "place": "team:core", "text": text }))["id"].clone();
    must(&boss, "workflows.turn_on", json!({ "workflow": w }));
    must(&boss, "workflows.start", json!({ "workflow": w }));
    while engine.ring("acme", "workflows.queue", server::now()).unwrap() {}
    let machine = |op: &str, mut input: Value| {
        (input["machine"], input["key"]) = (json!(m), json!("key"));
        must(&Actor::nobody("api"), op, input)
    };
    let work = machine("machines.take", json!({ "token_hash": sha256_hex(b"t") }))["work"].clone();
    let (a, id) = (&work["attempt"], work["door"]["id"].as_str().unwrap().to_owned());

    let way = |key: &str| Way {
        url: format!("http://127.0.0.1:{first}"),
        authorization: format!("Machine {m}:{key}"),
        ..Way::default()
    };
    let path = format!("/machines/acme/line?run={}&at=0&item=0&attempt=1", a["run"].as_str().unwrap());
    assert!(connect(&way("another"), &path).await.is_err());
    // A program that answers by changing to a protocol of its own, in which it says everything twice.
    let (seen, mut asked) = tokio::sync::mpsc::unbounded_channel();
    for _ in 0..4 {
        let (way, path, seen) = (way("key"), path.clone(), seen.clone());
        tokio::spawn(async move {
            loop {
                let mut line = connect(&way, &path).await.unwrap();
                assert_eq!(line.receive.recv().await, Some(Frame::Text("visit".into())));
                let mut c = line.stream();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(c.read_u8().await.unwrap());
                }
                let _ = seen.send(String::from_utf8(head).unwrap().to_ascii_lowercase());
                c.write_all(b"HTTP/1.1 101 Go\r\nConnection: upgrade\r\nUpgrade: twice\r\n\r\n").await.unwrap();
                let mut b = [0; 100];
                while let Ok(n @ 1..) = c.read(&mut b).await {
                    c.write_all(&b[..n].repeat(2)).await.unwrap();
                }
            }
        });
    }
    machine("machines.ready", json!({ "attempt": a }));

    let host = format!("{id}-acme.seen.example");
    for port in [second, first] {
        let enter = format!("GET /enter/acme/{id}?to=/live HTTP/1.1\nHost: plumb.example\nAuthorization: Bearer boss");
        let (_, head) = send(port, &enter).await;
        // Not in lower case, because it holds a pass.
        assert!(field(&head, "location").starts_with(&format!("https://{host}/.plumbline/enter?pass=")));
        let agent: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).build().into();
        let get = |path: &str, host: &str| {
            let r = agent.get(format!("http://127.0.0.1:{port}{path}")).header("host", host);
            r.header("authorization", "Bearer boss").call().unwrap().headers().clone()
        };
        let to = get(&format!("/enter/acme/{id}?to=/live"), "plumb.example");
        let to = to["location"].to_str().unwrap().strip_prefix(&format!("https://{host}")).unwrap().to_owned();
        let got = get(&to, &host);
        let cookie = got["set-cookie"].to_str().unwrap();
        assert!(cookie.contains("; HttpOnly; SameSite=Lax") && cookie.ends_with("; Secure"), "{cookie}");
        let cookie = cookie.split(';').next().unwrap();
        let go =
            format!("GET /live HTTP/1.1\nHost: {host}\nCookie: {cookie}; a=1\nConnection: Upgrade\nUpgrade: twice");
        let (mut c, head) = send(port, &go).await;
        assert!(head.starts_with("http/1.1 101") && field(&head, "upgrade") == "twice", "{head}");
        for said in ["one", "and two"] {
            c.write_all(said.as_bytes()).await.unwrap();
            let mut back = vec![0; said.len() * 2];
            c.read_exact(&mut back).await.unwrap();
            assert_eq!(back, said.repeat(2).as_bytes());
        }
        let asked = asked.recv().await.unwrap();
        assert_eq!((field(&asked, "host"), field(&asked, "cookie")), ("localhost", "a=1"));
        assert_eq!((field(&asked, "x-forwarded-host"), field(&asked, "x-forwarded-proto")), (host.as_str(), "https"));
        // One server asks another for a line only with a pass of its own making.
        let steal = format!(
            "GET /lines/acme/{id} HTTP/1.1\nHost: x\nConnection: Upgrade\nUpgrade: websocket\nSec-WebSocket-Version: 13\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\nAuthorization: Server {}",
            cookie.split_once('=').unwrap().1
        );
        assert!(send(first, &steal).await.1.starts_with("http/1.1 403"));
    }
}
