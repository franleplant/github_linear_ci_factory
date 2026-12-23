//! MCP-6: a program finds out by itself how to connect, its person decides, and it stays connected
//! without anyone keeping a secret that lasts.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine as _;
use common::{How, NEW, Side, Way};
use kernel::log::sha256_hex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sim::rng::Rng;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use workflows::outside::{Answer, Ask, Network, Outside, Unanswered};

const AT: &str = "http://plumbline.test";
const BACK: &str = "https://agent.example/back";
const PAGE: &str = "https://agent.example/about.json";
const VERIFIER: &str = "a-verifier-that-is-long-enough-to-be-one-0123456789";

fn challenge(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}
fn asking(program: &str, back: &str) -> Value {
    json!({ "client_id": program, "redirect_uri": back, "code_challenge": challenge(VERIFIER), "code_challenge_method": "S256" })
}

/// The internet, as far as it matters here: pages by address.
struct Pages(BTreeMap<&'static str, String>);
impl Network for Pages {
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered> {
        assert_eq!(ask.method, "GET");
        match self.0.get(ask.url.as_str()) {
            Some(body) => {
                Ok(Answer { status: 200, media: "application/json".into(), body: body.clone(), ..Answer::default() })
            }
            None => Err(Unanswered { may_have_arrived: false, why: "Nobody is there.".into() }),
        }
    }
}
fn about(id: &str) -> String {
    json!({ "client_id": id, "client_name": "Agent", "redirect_uris": [BACK, "http://localhost:3000/cb"] }).to_string()
}

struct Program {
    s: Side,
}
impl Program {
    async fn new() -> Self {
        let pages = Pages(
            [
                (PAGE, about(PAGE)),
                ("https://thief.example/about.json", about(PAGE)),
                ("https://shut.example/about.json", "<html>".into()),
            ]
            .into(),
        );
        Program { s: Side::with(Outside(Arc::new(pages))).await }
    }
    fn later(&self, by: u64) {
        self.s.clock.fetch_add(by, Ordering::SeqCst);
        // What Plumbline does by itself in that time.
        let (now, r) = (self.s.clock.load(Ordering::SeqCst), self.s.engine.registry());
        while r.timers.keys().any(|k| self.s.engine.ring("r", k, now).unwrap())
            || (r.workers["programs"])(&self.s.engine, "r", now).unwrap()
        {}
    }
    async fn get(&self, path: &str) -> (StatusCode, Value) {
        let r = Request::get(path).header("host", "plumbline.test").body(Body::empty()).unwrap();
        self.s.send(r).await
    }
    async fn form(&self, path: &str, fields: &[(&str, &str)]) -> (StatusCode, Value) {
        let body: Vec<String> = fields.iter().map(|(k, v)| format!("{k}={}", v.replace('/', "%2F"))).collect();
        let r = Request::post(path)
            .header("host", "plumbline.test")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(body.join("&")))
            .unwrap();
        self.s.send(r).await
    }
    async fn owner(&self, op: &str, input: Value) -> Result<Value, Value> {
        self.s.ask(Way::Web, "owner", op, &input, &How::default()).await
    }
    /// The person allows it with these limits.
    async fn allow(&self, asking: Value, code: &str, caps: Value) -> Result<Value, Value> {
        let mut input = asking;
        input["code_hash"] = sha256_hex(code.as_bytes()).into();
        input["caps"] = caps;
        self.owner("programs.approve", input).await
    }
    async fn collect(&self, program: &str, code: &str, verifier: &str) -> (StatusCode, Value) {
        let fields = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", program),
            ("redirect_uri", BACK),
            ("code_verifier", verifier),
            ("resource", "http://plumbline.test/mcp/r"),
        ];
        self.form("/oauth/r/token", &fields).await
    }
    async fn renew(&self, program: &str, refresh: &str) -> (StatusCode, Value) {
        self.form(
            "/oauth/r/token",
            &[("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", program)],
        )
        .await
    }
    /// Connects with these limits. Gives the access and the refresh token.
    async fn connect(&self, caps: Value) -> (String, String) {
        self.owner("programs.look_up", json!({ "program": PAGE })).await.unwrap();
        self.later(1);
        let code = format!("code-{}", self.s.clock.fetch_add(1, Ordering::SeqCst));
        self.allow(asking(PAGE, BACK), &code, caps).await.unwrap();
        let (status, t) = self.collect(PAGE, &code, VERIFIER).await;
        assert_eq!(status, StatusCode::OK, "{t}");
        pair(&t)
    }
    /// Uses a tool with a token, over MCP.
    async fn tool(&self, token: &str, name: &str, input: Value) -> (StatusCode, Value) {
        let params = json!({ "name": name, "arguments": input, "_meta": {
            "io.modelcontextprotocol/protocolVersion": NEW, "io.modelcontextprotocol/clientCapabilities": {} } });
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params });
        let r = Request::post("/mcp/r")
            .header("host", "plumbline.test")
            .header("content-type", "application/json")
            .header("mcp-protocol-version", NEW)
            .header("mcp-method", "tools/call")
            .header("mcp-name", name)
            .header("authorization", format!("Bearer {token}"));
        self.s.send(r.body(Body::from(body.to_string())).unwrap()).await
    }
    async fn works(&self, token: &str) -> bool {
        self.tool(token, "access_me", json!({})).await.0 == StatusCode::OK
    }
}
fn pair(t: &Value) -> (String, String) {
    (t["access_token"].as_str().unwrap().into(), t["refresh_token"].as_str().unwrap().into())
}
fn everything() -> Value {
    json!({ "elsewhere": "write", "places": {} })
}

#[tokio::test]
async fn a_program_finds_its_way_from_the_first_refusal_to_working_with_less_access() {
    let p = Program::new().await;
    // It knows only the address of MCP.
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string();
    let r = Request::post("/mcp/r").header("host", "plumbline.test").header("content-type", "application/json");
    let refusal = p.s.router_send(r.body(Body::from(body)).unwrap()).await;
    assert_eq!(refusal.status(), StatusCode::UNAUTHORIZED);
    let how = refusal.headers()[header::WWW_AUTHENTICATE].to_str().unwrap().to_owned();
    let resource = how.split("resource_metadata=\"").nth(1).unwrap().split('"').next().unwrap();
    let (_, resource) = p.get(resource.strip_prefix(AT).unwrap()).await;
    assert_eq!(resource["resource"], format!("{AT}/mcp/r"));
    let issuer = resource["authorization_servers"][0].as_str().unwrap();
    // RFC 8414 puts the well-known part in front of the path.
    let (_, server) =
        p.get(&format!("/.well-known/oauth-authorization-server{}", issuer.strip_prefix(AT).unwrap())).await;
    assert_eq!(server["issuer"], issuer);
    assert_eq!(server["authorization_endpoint"], format!("{issuer}/authorize"));
    assert_eq!(server["token_endpoint"], format!("{issuer}/token"));

    // It sends its person to a page, which asks the server who this is.
    let r = Request::get("/oauth/r/authorize?client_id=x&state=y").header("host", "plumbline.test");
    let r = p.s.router_send(r.body(Body::empty()).unwrap()).await;
    assert_eq!(r.headers()[header::LOCATION], format!("{AT}/r/programs/new?client_id=x&state=y"));
    let ask = asking(PAGE, BACK);
    assert_eq!(p.owner("programs.review", ask.clone()).await.unwrap()["program"], Value::Null);
    p.owner("programs.look_up", json!({ "program": PAGE })).await.unwrap();
    assert_eq!(p.owner("programs.review", ask.clone()).await.unwrap()["looking"], true);
    p.later(1);
    let seen = p.owner("programs.review", ask.clone()).await.unwrap();
    assert_eq!(seen["program"], json!({ "name": "Agent", "website": null, "host": "agent.example" }));
    assert_eq!((&seen["access"], &seen["problem"]), (&json!("write"), &Value::Null));

    // The person gives less than it asks for.
    let less = json!({ "elsewhere": "none", "places": { "team:core": "read" } });
    p.allow(ask, "the code", less.clone()).await.unwrap();
    let (_, t) = p.collect(PAGE, "the code", VERIFIER).await;
    assert_eq!((&t["token_type"], &t["scope"], &t["expires_in"]), (&json!("Bearer"), &json!("read"), &json!(3600)));
    let (access, _) = pair(&t);
    let (_, listed) = p.tool(&access, "tickets_list", json!({ "team": "core" })).await;
    assert_eq!(listed["result"]["isError"], false, "{listed}");
    // Its person can edit this ticket, and it cannot.
    let made = p.owner("tickets.create", json!({ "team": "core", "title": "T" })).await.unwrap();
    let edit = json!({ "ticket": made["id"], "title": "Changed" });
    let (_, no) = p.tool(&access, "tickets_update", edit.clone()).await;
    assert_eq!(no["result"]["isError"], true, "{no}");
    p.owner("tickets.update", edit).await.unwrap();
    let mine = p.owner("programs.list", json!({})).await.unwrap()["items"][0].clone();
    assert_eq!((&mine["name"], &mine["host"], &mine["caps"]), (&json!("Agent"), &json!("agent.example"), &less));
    // It is not one of the tokens that people make by hand, and cannot be half removed as one.
    let tokens = p.owner("access.tokens", json!({})).await.unwrap().to_string();
    assert!(!tokens.contains("Agent"), "{tokens}");
    assert!(p.owner("access.revoke_token", json!({ "client": mine["id"] })).await.is_err());

    p.owner("programs.remove", json!({ "connection": mine["id"] })).await.unwrap();
    assert!(!p.works(&access).await);
}

#[tokio::test]
async fn what_it_does_is_shown_as_done_by_it_for_its_person_however_often_its_token_changes() {
    let p = Program::new().await;
    let (access, refresh) = p.connect(everything()).await;
    p.tool(&access, "tickets_create", json!({ "team": "core", "title": "T" })).await;
    let (_, next) = p.renew(PAGE, &refresh).await;
    p.tool(&pair(&next).0, "tickets_create", json!({ "team": "core", "title": "U" })).await;
    let mine = p.owner("programs.list", json!({})).await.unwrap()["items"][0].clone();
    let history = p.s.history();
    let made: Vec<_> = history.iter().filter(|r| r.op == "tickets.create").collect();
    assert_eq!(made.len(), 2);
    for r in made {
        assert_eq!(json!([r.actor.client, r.actor.member]), json!([mine["id"], mine["member"]]));
    }
}

#[tokio::test]
async fn a_code_is_good_once_for_the_program_that_asked_and_for_a_short_time() {
    let p = Program::new().await;
    p.connect(everything()).await;
    let refused =
        |r: (StatusCode, Value)| assert_eq!((r.0, &r.1["error"]), (StatusCode::BAD_REQUEST, &json!("invalid_grant")));
    p.allow(asking(PAGE, BACK), "one", everything()).await.unwrap();
    refused(p.collect(PAGE, "a guess", VERIFIER).await);
    // Someone who saw the code has no verifier, and another program is not the one that asked.
    refused(p.collect(PAGE, "one", "a-guess").await);
    refused(p.collect("another", "one", VERIFIER).await);
    let (status, t) = p.collect(PAGE, "one", VERIFIER).await;
    assert_eq!(status, StatusCode::OK);
    // A second time means that two have it, so it ends for both.
    refused(p.collect(PAGE, "one", VERIFIER).await);
    assert!(!p.works(&pair(&t).0).await);
    refused(p.renew(PAGE, &pair(&t).1).await);

    p.allow(asking(PAGE, BACK), "two", everything()).await.unwrap();
    p.later(5 * 60_000);
    refused(p.collect(PAGE, "two", VERIFIER).await);
    // Its code cannot be given out again.
    assert!(p.allow(asking(PAGE, BACK), "one", everything()).await.is_err());
}

#[tokio::test]
async fn a_request_that_the_program_could_not_have_made_is_not_shown_as_one_to_allow() {
    let p = Program::new().await;
    p.connect(everything()).await;
    let problem = |a: Value| {
        let p = &p;
        async move {
            let r = p.owner("programs.review", a.clone()).await.unwrap();
            assert!(p.allow(a, "code", everything()).await.is_err());
            r["problem"].as_str().unwrap_or_else(|| panic!("{r}")).to_owned()
        }
    };
    assert!(problem(asking(PAGE, "https://thief.example/")).await.contains("not the program's own"));
    assert!(problem(asking("made-up", BACK)).await.contains("does not know"));
    let mut plain = asking(PAGE, BACK);
    plain["code_challenge_method"] = "plain".into();
    assert!(problem(plain).await.contains("safe way"));
    // On a person's machine the port is whatever was free.
    let r = p.owner("programs.review", asking(PAGE, "http://localhost:50123/cb")).await.unwrap();
    assert_eq!(r["problem"], Value::Null);
    // A page that speaks for another program, one that is none, and one that is not there.
    for page in ["https://thief.example/about.json", "https://shut.example/about.json", "https://gone.example/a"] {
        p.owner("programs.look_up", json!({ "program": page })).await.unwrap();
        p.later(1);
        assert!(problem(asking(page, BACK)).await.starts_with("The page about this program"));
    }
}

#[tokio::test]
async fn an_organization_decides_which_programs_can_be_connected() {
    let p = Program::new().await;
    let (access, refresh) = p.connect(everything()).await;
    let set = |hosts: Value, local: bool| p.owner("programs.set_rules", json!({ "hosts": hosts, "local": local }));
    assert_eq!(set(json!(["agent.example"]), false).await.unwrap()["disconnected"], 0);
    assert!(p.works(&access).await);
    assert_eq!(set(json!(["other.example"]), true).await.unwrap()["disconnected"], 1);
    assert!(!p.works(&access).await);
    assert_eq!(p.renew(PAGE, &refresh).await.0, StatusCode::BAD_REQUEST);
    let r = p.owner("programs.review", asking(PAGE, BACK)).await.unwrap();
    assert!(r["problem"].as_str().unwrap().contains("does not allow"), "{r}");
    // One that registers is as good as where it sends people.
    let body = json!({ "client_name": "Agent", "redirect_uris": ["http://127.0.0.1/cb", BACK] });
    let r = Request::post("/oauth/r/register").header("content-type", "application/json");
    let (status, made) = p.s.send(r.body(Body::from(body.to_string())).unwrap()).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = made["client_id"].as_str().unwrap();
    let ask = |back: &str| p.owner("programs.review", asking(id, back));
    assert_eq!(ask("http://127.0.0.1:9/cb").await.unwrap()["problem"], Value::Null);
    assert!(ask(BACK).await.unwrap()["problem"].is_string());
    let member = p.s.ask(Way::Web, "guest", "programs.set_rules", &json!({ "local": true }), &How::default()).await;
    assert!(member.is_err(), "a guest decided for everyone");
    assert_eq!(p.owner("programs.rules", json!({})).await.unwrap()["hosts"], json!(["other.example"]));
}

#[tokio::test]
async fn addresses_that_need_no_sign_in_make_nothing_out_of_nothing() {
    let p = Program::new().await;
    let before = p.s.engine.realms().unwrap();
    // Neither is an organization. The second is where accounts are kept.
    for org in ["nowhere", kernel::op::ACCOUNTS] {
        let r = Request::post(format!("/oauth/{org}/register")).header("content-type", "application/json");
        let body = json!({ "client_name": "A", "redirect_uris": [BACK] }).to_string();
        let (status, _) = p.s.send(r.body(Body::from(body)).unwrap()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{org}");
    }
    assert_eq!(p.s.engine.realms().unwrap(), before);
    for wrong in [json!({}), json!({ "client_name": "A", "redirect_uris": ["javascript://x"] })] {
        let r = Request::post("/oauth/r/register").header("content-type", "application/json");
        let (status, e) = p.s.send(r.body(Body::from(wrong.to_string())).unwrap()).await;
        assert_eq!((status, &e["error"]), (StatusCode::BAD_REQUEST, &json!("invalid_client_metadata")));
    }
    // The same answer whether there was anything to give up.
    assert_eq!(p.form("/oauth/r/revoke", &[("token", "none")]).await.0, StatusCode::OK);
    let (access, refresh) = p.connect(everything()).await;
    assert_eq!(p.form("/oauth/r/revoke", &[("token", &refresh)]).await.0, StatusCode::OK);
    assert!(!p.works(&access).await);
}

/// The owner of a connection and someone who copies its refresh token at any moment, in random
/// order, with answers that get lost. Whenever both have used what they hold, it ends, and no
/// secret is ever written down.
#[tokio::test(flavor = "multi_thread")]
async fn a_copied_refresh_token_is_found_out_and_a_lost_answer_is_not_mistaken_for_one() {
    let mut ended = 0;
    let mut lost = 0;
    for seed in 0..60 {
        let mut rng = Rng(seed);
        let p = Program::new().await;
        let (_, mut mine) = p.connect(everything()).await;
        let mut copy: Option<String> = None;
        let mut secrets = vec![mine.clone()];
        let mut copy_used = false;
        for step in 0..12 {
            p.later([1000, 70_000, 4_000_000][rng.below(3)]);
            if copy.is_none() && rng.one_in(6) {
                copy = Some(mine.clone());
                continue;
            }
            if let Some(held) = copy.clone().filter(|_| rng.one_in(2)) {
                let (status, t) = p.renew(PAGE, &held).await;
                if status == StatusCode::OK {
                    copy = Some(pair(&t).1);
                    copy_used = true;
                    continue;
                }
            }
            let (status, mut t) = p.renew(PAGE, &mine).await;
            // The answer is lost, and it asks again within the minute.
            if status == StatusCode::OK && rng.one_in(3) {
                lost += 1;
                p.later(1000);
                let again = p.renew(PAGE, &mine).await;
                assert_eq!(again.0, StatusCode::OK, "seed {seed}, step {step}: {}", again.1);
                t = again.1;
            }
            if status == StatusCode::OK {
                mine = pair(&t).1;
                secrets.push(mine.clone());
                assert!(p.works(&pair(&t).0).await);
            } else {
                assert!(copy.is_some(), "seed {seed}, step {step}: ended although nobody copied anything: {t}");
                let held = copy.clone().unwrap();
                assert_eq!(
                    p.renew(PAGE, &held).await.0,
                    StatusCode::BAD_REQUEST,
                    "seed {seed}: it goes on for the thief"
                );
                ended += 1;
                break;
            }
        }
        // Two that both went on from the same token cannot both still work.
        if copy_used {
            p.later(70_000);
            let one = p.renew(PAGE, &mine).await.0 == StatusCode::OK;
            let other = p.renew(PAGE, &copy.unwrap()).await.0 == StatusCode::OK;
            assert!(!(one && other), "seed {seed}: both still work");
        }
        let log = serde_json::to_string(&p.s.history()).unwrap();
        assert!(secrets.iter().all(|s| !log.contains(s.as_str())), "seed {seed}: a secret was written down");
    }
    println!("{ended} connections ended because of a copy, {lost} answers lost");
    assert!(ended > 10 && lost > 50);
}
