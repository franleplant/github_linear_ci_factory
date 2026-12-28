//! Signing up, signing in and moving between organizations, over the real routes, with cookies,
//! mail and identity providers as they are outside.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use axum::body::{Body, to_bytes};
use axum::extract::{Form, State};
use axum::http::{HeaderMap, Request, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use files::store::Files;
use identity::webauthn::Expected;
use identity::webauthn::pretend::Authenticator;
use identity::{base64, base64url, from_base64url, sha256, totp};
use kernel::Engine;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use serde_json::{Value, json};
use server::front::Front;
use server::mail::{self, Post};
use server::now;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const ORIGIN: &str = "http://localhost:8080";

struct Site {
    engine: Arc<Engine>,
    folder: PathBuf,
}
impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl Site {
    fn new(name: &str) -> Arc<Self> {
        let folder = std::env::temp_dir().join(format!("accounts-{name}-{}", std::process::id()));
        let files = Files::directory(&folder.join("files")).unwrap();
        let front = Front::new(ORIGIN, &[[7; 32]]).unwrap();
        let engine = Arc::new(app::engine(Arc::new(MemStore::default()), files).with(front));
        Arc::new(Site { engine, folder })
    }
    /// Does what the server does in the background, until there is nothing left.
    fn settle(&self) {
        let post = Post::new(None, None, Some(self.folder.join("mail").to_str().unwrap())).unwrap();
        // What was asked for a moment from now is due then.
        for later in [0, 1500, 3000] {
            loop {
                let mut did = false;
                for realm in self.engine.realms().unwrap() {
                    did |= mail::work(&self.engine, &realm, &post).unwrap();
                    did |= self.engine.registry().workers["accounts"](&self.engine, &realm, now() + later).unwrap();
                }
                if !did {
                    break;
                }
            }
        }
    }
    /// The newest mail to an address: its subject and text.
    fn mail(&self, to: &str) -> (String, String) {
        self.settle();
        let all = std::fs::read_dir(self.folder.join("mail")).unwrap().map(|f| f.unwrap());
        let mut all: Vec<_> = all
            .map(|f| {
                let v: Value = serde_json::from_slice(&std::fs::read(f.path()).unwrap()).unwrap();
                (f.file_name(), v)
            })
            .filter(|(_, v)| v["to"] == to)
            .collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        let v = &all.last().unwrap_or_else(|| panic!("no mail to {to}")).1;
        (v["subject"].as_str().unwrap().into(), v["body"].as_str().unwrap().into())
    }
}

/// A browser: its cookies, and the passkeys of the machine it is on.
struct Browser {
    site: Arc<Site>,
    cookies: BTreeMap<String, String>,
    passkey: Option<Authenticator>,
    /// The key that repeating a request goes by.
    key: Option<&'static str>,
    /// An access token, if this is a program and not a browser.
    token: Option<String>,
}
type Answer = (StatusCode, HeaderMap, String);
impl Browser {
    fn new(site: &Arc<Site>) -> Self {
        Browser { site: site.clone(), cookies: BTreeMap::new(), passkey: None, key: None, token: None }
    }
    /// A program with an access token, which has no cookies.
    fn program(site: &Arc<Site>, secret: &str) -> Self {
        Browser { token: Some(secret.into()), ..Browser::new(site) }
    }
    async fn send(&mut self, method: &str, path: &str, kind: &str, body: String) -> Answer {
        let cookies: Vec<String> = self.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let mut r = Request::builder().method(method).uri(path).header("cookie", cookies.join("; "));
        r = r.header("origin", ORIGIN).header("content-type", kind).header("user-agent", "Test browser");
        if let Some(key) = self.key {
            r = r.header("idempotency-key", key);
        }
        if let Some(token) = &self.token {
            r = r.header("authorization", format!("Bearer {token}"));
        }
        let r = server::http::router(self.site.engine.clone(), None).oneshot(r.body(Body::from(body)).unwrap());
        let r = r.await.unwrap();
        for c in r.headers().get_all("set-cookie") {
            let c = c.to_str().unwrap();
            assert!(c.contains("; HttpOnly; ") && c.contains("SameSite="), "{c}");
            let (name, value) = c.split(';').next().unwrap().split_once('=').unwrap();
            self.cookies.insert(name.into(), value.into());
        }
        self.cookies.retain(|_, v| !v.is_empty());
        let (status, headers) = (r.status(), r.headers().clone());
        (status, headers, String::from_utf8(to_bytes(r.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap())
    }
    async fn post(&mut self, path: &str, body: Value) -> (StatusCode, Value) {
        let (status, _, body) = self.send("POST", path, "application/json", body.to_string()).await;
        (status, serde_json::from_str(&body).unwrap_or(Value::Null))
    }
    async fn ok(&mut self, path: &str, body: Value) -> Value {
        let (status, v) = self.post(path, body).await;
        assert!(status.is_success(), "{path}: {status} {v}");
        v
    }
    /// The refusal, which has to be one.
    async fn no(&mut self, path: &str, body: Value) -> (StatusCode, String) {
        let (status, v) = self.post(path, body).await;
        assert!(status.is_client_error(), "{path}: {status} {v}");
        (status, v["message"].as_str().unwrap_or_default().into())
    }
    async fn op(&mut self, org: &str, op: &str, input: Value) -> Value {
        self.ok(&format!("/api/v1/{org}/{op}"), input).await["output"].take()
    }

    async fn show_address(&mut self, email: &str) -> Value {
        self.ok("/auth/email", json!({ "email": email })).await;
        let (subject, _) = self.site.mail(email);
        let code = subject.split(' ').next().unwrap().to_owned();
        self.ok("/auth/email/check", json!({ "code": code })).await
    }
    async fn add_passkey(&mut self, name: &str) -> (StatusCode, Value) {
        let asked = self.ok("/auth/passkey", json!({ "new": true })).await;
        let challenge = from_base64url(asked["challenge"].as_str().unwrap()).unwrap();
        let a = Authenticator::new(asked["user"].as_str().unwrap().as_bytes()).unwrap();
        let (client, object) = a.create(Expected { challenge: &challenge, origin: ORIGIN, site: "localhost" });
        self.passkey = Some(a);
        let made = json!({ "name": name, "client": base64url(&client), "attestation": base64url(&object) });
        self.post("/auth/passkey/add", made).await
    }
    async fn use_passkey(&mut self) -> (StatusCode, Value) {
        let asked = self.ok("/auth/passkey", json!({})).await;
        let challenge = from_base64url(asked["challenge"].as_str().unwrap()).unwrap();
        let a = self.passkey.as_mut().unwrap();
        let (c, d, s) = a.get(Expected { challenge: &challenge, origin: ORIGIN, site: "localhost" });
        let id = base64url(&a.id);
        let got =
            json!({ "id": id, "client": base64url(&c), "authenticator": base64url(&d), "signature": base64url(&s) });
        self.post("/auth/passkey/check", got).await
    }
    async fn is_new(&mut self) -> bool {
        self.ok("/auth/start", json!({})).await["new"].as_bool().unwrap()
    }
    async fn sign_up(site: &Arc<Site>, name: &str, email: &str) -> (Self, String) {
        let mut b = Browser::new(site);
        assert_eq!(b.show_address(email).await["account"], false);
        let (status, v) = b.add_passkey(name).await;
        assert_eq!(status, StatusCode::OK, "{v}");
        (b, v["recovery_code"].as_str().unwrap().into())
    }
    async fn create(&mut self, org: &str) {
        self.op("-", "account.create_organization", json!({ "name": org.to_uppercase(), "handle": org })).await;
        self.site.settle();
    }
    async fn organizations(&mut self) -> Vec<String> {
        let v = self.op("-", "account.organizations", json!({})).await;
        v["organizations"].as_array().unwrap().iter().map(|o| o["org"].as_str().unwrap().into()).collect()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_comes_first_to_a_new_plumbline_owns_what_they_create_and_nobody_is_told_so_again() {
    let site = Site::new("first");
    let mut stranger = Browser::new(&site);
    assert!(stranger.is_new().await);
    // Asking for a code is not yet having an account.
    stranger.ok("/auth/email", json!({ "email": "stranger@example.com" })).await;
    assert!(stranger.is_new().await);
    let (mut ana, _) = Browser::sign_up(&site, "Ana", "ana@example.com").await;
    assert!(!stranger.is_new().await);
    ana.create("red").await;
    assert_eq!(ana.op("red", "access.me", json!({})).await["role"], "owner");
    assert!(!stranger.is_new().await);
    // Being second gives nothing in what the first one owns.
    let (mut ben, _) = Browser::sign_up(&site, "Ben", "ben@example.com").await;
    assert_eq!(ben.no("/api/v1/red/access.me", json!({})).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_sign_in_opens_all_organizations_of_a_person_and_no_others() {
    let site = Site::new("orgs");
    let (mut ana, _) = Browser::sign_up(&site, "Ana", "ana@example.com").await;
    let (mut ben, _) = Browser::sign_up(&site, "Ben", "ben@example.com").await;
    ana.create("red").await;
    ana.create("green").await;
    ben.create("blue").await;
    assert_eq!(ana.organizations().await, ["green", "red"]);
    assert_eq!(ben.organizations().await, ["blue"]);

    // Without signing in again, and as a member of each.
    for org in ["red", "green"] {
        assert_eq!(ana.op(org, "access.me", json!({})).await["role"], "owner");
        assert_eq!(ben.no(&format!("/api/v1/{org}/access.me"), json!({})).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(ben.op(org, "access.members", json!({})).await["items"], json!([]));
    }
    // The same handle again, and what no organization can be called.
    ben.op("-", "account.create_organization", json!({ "name": "Mine", "handle": "red" })).await;
    site.settle();
    let waiting = ben.op("-", "account.organizations", json!({})).await["waiting"].take();
    assert!(waiting[0]["refused"].as_str().unwrap().contains("taken"), "{waiting}");
    for handle in ["accounts", "auth", "Red", ""] {
        ben.no("/api/v1/-/account.create_organization", json!({ "name": "X", "handle": handle })).await;
    }
    // The log of accounts is not an organization.
    let (status, _) = ana.no("/api/v1/accounts/access.members", json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    ana.no("/api/v1/red/account.nothing", json!({})).await;

    // An invitation by email, through its link, opens for its address only.
    ana.op("red", "access.invite", json!({ "email": "ben@example.com" })).await;
    let (subject, body) = site.mail("ben@example.com");
    assert_eq!(subject, "Ana invited you to RED");
    let id = body.split("/join/red/").nth(1).unwrap().split_whitespace().next().unwrap();
    // The address is after the #, for the page alone.
    let (id, to) = id.split_once('#').unwrap();
    assert_eq!(to, "to=ben%40example.com");
    let (mut eve, _) = Browser::sign_up(&site, "Eve", "eve@example.com").await;
    for (b, joins) in [(&mut eve, false), (&mut ben, true)] {
        b.op("-", "account.join", json!({ "org": "red", "invitation": id })).await;
        site.settle();
        assert_eq!(b.organizations().await.contains(&"red".to_owned()), joins);
    }
    assert_eq!(ben.op("red", "access.me", json!({})).await["name"], "Ben");

    // Someone from outside takes part in what is public under their own name, and is no member.
    ana.op("green", "access.create_team", json!({ "name": "Open", "handle": "open", "visibility": "public" })).await;
    let member = |v: Value| v["items"].as_array().unwrap().iter().filter(|m| m["name"] == "Eve").count();
    ana.op("green", "access.members", json!({})).await;
    eve.post("/api/v1/green/access.set_profile", json!({ "about": "hi" })).await;
    assert_eq!(member(ana.op("green", "access.members", json!({})).await), 0);
    assert!(!eve.organizations().await.contains(&"green".to_owned()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_needs_its_code_and_guessing_stops() {
    let site = Site::new("password");
    let mut ana = Browser::new(&site);
    ana.show_address("ana@example.com").await;
    let app = ana.ok("/auth/password/new", json!({})).await["secret"].as_str().unwrap().to_owned();
    let secret = unbase32(&app);
    let code = |ahead: u64| totp::at(&secret, now() + ahead * 30_000);
    let set = |password: &str, code: &str| json!({ "name": "Ana", "password": password, "code": code });
    for bad in ["short", "aaaaaaaaaaaaaa", "ana@example.com"] {
        ana.no("/auth/password/set", set(bad, &code(0))).await;
    }
    ana.no("/auth/password/set", set("correct horse battery", "000000")).await;
    // Kept, because asking for the code again later can give the next one.
    let used = code(0);
    ana.ok("/auth/password/set", set("correct horse battery", &used)).await;
    assert_eq!(ana.op("-", "account.me", json!({})).await["password"], true);

    let mut other = Browser::new(&site);
    let with = |email: &str, password: &str| json!({ "email": email, "password": password });
    let wrong = other.no("/auth/password", with("ana@example.com", "correct horse batterz")).await;
    let nobody = other.no("/auth/password", with("nobody@example.com", "correct horse battery")).await;
    assert_eq!(wrong, nobody, "guessing does not say who has an account");
    // The code alone, before the password, is worth nothing.
    other.no("/auth/password/code", json!({ "code": code(1) })).await;
    other.ok("/auth/password", with("Ana@Example.com", "correct horse battery")).await;
    other.no("/api/v1/-/account.me", json!({})).await;
    let again = other.no("/auth/password/code", json!({ "code": used })).await.1;
    assert!(again.contains("not the code"), "used before");
    other.ok("/auth/password/code", json!({ "code": code(1) })).await;
    assert_eq!(other.op("-", "account.devices", json!({})).await.as_array().unwrap().len(), 2);

    let mut eve = Browser::new(&site);
    let mut last = String::new();
    for _ in 0..9 {
        last = eve.no("/auth/password", with("ana@example.com", "guess guess guess")).await.1;
    }
    assert!(last.contains("tried too often"), "{last}");
    // Not even with the right one now.
    let now_right = eve.no("/auth/password", with("ana@example.com", "correct horse battery")).await.1;
    assert!(now_right.contains("tried too often"));
}
fn unbase32(s: &str) -> Vec<u8> {
    let bits: String = s.bytes().map(|b| format!("{:05b}", if b >= b'A' { b - b'A' } else { b - b'2' + 26 })).collect();
    (0..bits.len() / 8).map(|i| u8::from_str_radix(&bits[i * 8..i * 8 + 8], 2).unwrap()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn devices_are_signed_out_at_once_and_a_token_is_never_the_person() {
    let site = Site::new("devices");
    let (mut laptop, code) = Browser::sign_up(&site, "Ana", "ana@example.com").await;
    laptop.create("red").await;
    let mut phone = Browser::new(&site);
    phone.passkey = laptop.passkey.take();
    assert_eq!(phone.use_passkey().await.0, StatusCode::OK);
    let devices = phone.op("-", "account.devices", json!({})).await;
    assert_eq!((devices[0]["this"].clone(), devices[1]["this"].clone()), (json!(true), json!(false)));
    assert_eq!(devices[1]["name"], "Test browser");
    let stolen = laptop.cookies.clone();
    phone.op("-", "account.sign_out", json!({ "device": devices[1]["device"] })).await;
    assert_eq!(laptop.no("/api/v1/red/access.me", json!({})).await.0, StatusCode::UNAUTHORIZED);
    laptop.cookies = stolen;
    assert_eq!(laptop.no("/api/v1/-/account.me", json!({})).await.0, StatusCode::UNAUTHORIZED);

    // A program with everything a token can have sees the account, and cannot confirm as a person.
    let secret = "s".repeat(40);
    let hash = sha256_hex(secret.as_bytes());
    phone.op("red", "access.add_token", json!({ "name": "Tool", "hash": hash })).await;
    let mut tool = Browser::program(&site, &secret);
    assert_eq!(tool.op("red", "account.me", json!({})).await["name"], "Ana");
    for (op, input) in [
        ("account.delete", json!({})),
        ("account.set_recovery_code", json!({ "hash": hash })),
        ("access.set_provisioning", json!({ "hash": hash })),
    ] {
        let (status, why) = tool.no(&format!("/api/v1/red/{op}"), input).await;
        assert_eq!((status, why.contains("person has to confirm")), (StatusCode::FORBIDDEN, true), "{op}: {why}");
    }
    // Nor can it add a way in.
    let (status, _) = tool.add_passkey("Tool").await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Everything lost but the mail and the code that was written down.
    let mut new = Browser::new(&site);
    assert_eq!(new.show_address("ana@example.com").await["account"], true);
    new.no("/auth/recover", json!({ "code": "AAAAA-AAAAA-AAAAA-AAAAA" })).await;
    let waits = new.ok("/auth/recover", json!({})).await;
    assert_eq!(waits["ready"], false);
    assert!(site.mail("ana@example.com").0.contains("asked to get your Plumbline account back"));
    assert_eq!(new.ok("/auth/recover", json!({ "code": code.to_lowercase().replace('-', " ") })).await["ready"], true);
    let (_, v) = new.add_passkey("").await;
    assert_ne!(v["recovery_code"], json!(code));
    assert_eq!(phone.no("/api/v1/-/account.me", json!({})).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(phone.use_passkey().await.0, StatusCode::UNAUTHORIZED);

    // The organization keeps an owner, also if there is nobody else in it yet.
    new.op("-", "account.delete", json!({})).await;
    site.settle();
    assert_eq!(new.op("-", "account.me", json!({})).await["deletion"]["needs_owner"], json!(["red"]));
    new.op("red", "access.add_member", json!({ "name": "Bea", "kind": "person", "role": "owner" })).await;
    // Deleting it leaves the organization's records without the name.
    new.op("-", "account.delete", json!({})).await;
    site.settle();
    assert_eq!(new.no("/api/v1/-/account.me", json!({})).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(tool.no("/api/v1/red/access.me", json!({})).await.0, StatusCode::UNAUTHORIZED);
    assert!(site.mail("ana@example.com").0.contains("deleted"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_confirms_what_a_program_asked_for_and_the_program_learns_it() {
    let site = Site::new("confirms");
    let (mut ana, _) = Browser::sign_up(&site, "Ana", "ana@example.com").await;
    ana.create("red").await;
    let secret = "s".repeat(40);
    ana.op("red", "access.add_token", json!({ "name": "Tool", "hash": sha256_hex(secret.as_bytes()) })).await;
    let mut tool = Browser::program(&site, &secret);
    tool.key = Some("asked-once");
    let hash = sha256_hex(b"another code");
    let provider = json!({ "oidc": { "issuer": "http://localhost:1", "client": "plumbline" } });
    for (op, input, place, to) in [
        // In the organization, and in the person's own account.
        ("access.set_single_sign_on", json!({ "provider": provider }), "red", "red"),
        ("account.set_recovery_code", json!({ "hash": hash }), "account", "-"),
    ] {
        let path = format!("/api/v1/red/{op}");
        let (status, refusal) = tool.post(&path, input.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{op}: {refusal}");
        let link = refusal["link"].as_str().unwrap();
        let (page, asked) = link.split_once('#').unwrap();
        assert!(page.ends_with(&format!("/{place}/confirm/{op}")), "{link}");
        let asked: Value = serde_json::from_slice(&from_base64url(asked).unwrap()).unwrap();
        assert_eq!(asked, json!({ "input": input, "key": "asked-once" }));

        // The page does what the link says, as the person. Asking again gives what came of it.
        ana.key = Some("asked-once");
        let answer = ana.ok(&format!("/api/v1/{to}/{op}"), asked["input"].clone()).await;
        let learned = tool.ok(&path, input.clone()).await;
        assert_eq!((&learned["output"], &learned["repeated"]), (&answer["output"], &json!(true)), "{op}");
        // Only for exactly what was confirmed.
        tool.key = Some("not-confirmed");
        assert_eq!(tool.post(&path, input).await.1["code"], "needs_person", "{op}");
        tool.key = Some("asked-once");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn another_site_cannot_use_the_cookies() {
    let site = Site::new("origin");
    let (ana, _) = Browser::sign_up(&site, "Ana", "ana@example.com").await;
    let cookie = format!("account={}", ana.cookies["account"]);
    let r = Request::post("/auth/passkey").header("origin", "https://evil.example").header("cookie", cookie);
    let r = r.header("content-type", "application/json").body(Body::from("{}")).unwrap();
    let r = server::http::router(site.engine.clone(), None).oneshot(r).await.unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
}

/// An OpenID Connect provider with its own web server, and a SAML provider, for one person.
struct Provider {
    url: String,
    key: EcdsaKeyPair,
    certificate: String,
    who: Mutex<Value>,
    /// Codes given out, with what was asked.
    codes: Mutex<BTreeMap<String, Value>>,
}
impl Provider {
    async fn start() -> Arc<Self> {
        let listener = tokio::net::TcpListener::bind("localhost:0").await.unwrap();
        let (how, random) = (&ECDSA_P256_SHA256_FIXED_SIGNING, SystemRandom::new());
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(how, &random).unwrap();
        let key = EcdsaKeyPair::from_pkcs8(how, pkcs8.as_ref(), &random).unwrap();
        let theirs = rcgen::KeyPair::try_from(pkcs8.as_ref()).unwrap();
        let certificate = rcgen::CertificateParams::new(vec!["id".into()]).unwrap().self_signed(&theirs).unwrap().pem();
        let p = Arc::new(Provider {
            url: format!("http://localhost:{}", listener.local_addr().unwrap().port()),
            key,
            certificate,
            who: Mutex::new(Value::Null),
            codes: Mutex::default(),
        });
        let app = Router::new()
            .route("/.well-known/openid-configuration", get(|State(p): State<Arc<Provider>>| async move {
                let at = |x: &str| format!("{}/{x}", p.url);
                Json(json!({ "issuer": p.url, "authorization_endpoint": at("ask"), "token_endpoint": at("token"), "jwks_uri": at("keys") }))
            }))
            .route("/keys", get(|State(p): State<Arc<Provider>>| async move {
                let k = p.key.public_key().as_ref();
                Json(json!({ "keys": [{ "kty": "EC", "crv": "P-256", "x": base64url(&k[1..33]), "y": base64url(&k[33..]) }] }))
            }))
            .route("/token", post(token))
            .with_state(p.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        p
    }
    fn sign(&self, text: &str) -> Vec<u8> {
        self.key.sign(&SystemRandom::new(), text.as_bytes()).unwrap().as_ref().to_vec()
    }
    fn is(&self, subject: &str, email: &str) {
        let at = now() / 1000;
        *self.who.lock().unwrap() =
            json!({ "sub": subject, "name": "Ana Provided", "email": email, "email_verified": true, "auth_time": at });
    }
    /// What it does when the browser arrives: signs the person in at once and sends them back.
    fn ask(&self, address: &str) -> String {
        let asked = query(address);
        assert_eq!((asked["client_id"].as_str(), asked["code_challenge_method"].as_str()), ("us", "S256"));
        let code = format!("code{}", self.codes.lock().unwrap().len());
        self.codes.lock().unwrap().insert(code.clone(), json!(asked));
        format!("code={code}&state={}", asked["state"])
    }
}
async fn token(
    State(p): State<Arc<Provider>>,
    h: HeaderMap,
    Form(f): Form<BTreeMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    let no = StatusCode::BAD_REQUEST;
    let asked = p.codes.lock().unwrap().remove(&f["code"]).ok_or(no)?;
    let proves = base64url(&sha256(f["code_verifier"].as_bytes())) == asked["code_challenge"];
    let secret = h.get("authorization").is_some_and(|a| *a == *format!("Basic {}", base64(b"us:hush")));
    if !proves || !secret || f["redirect_uri"] != asked["redirect_uri"].as_str().unwrap() {
        return Err(no);
    }
    let mut claims = p.who.lock().unwrap().clone();
    let more = json!({ "iss": p.url, "aud": "us", "exp": now() / 1000 + 60, "nonce": asked["nonce"] });
    claims.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let signed = format!("{}.{}", base64url(br#"{"alg":"ES256"}"#), base64url(claims.to_string().as_bytes()));
    Ok(Json(json!({ "id_token": format!("{signed}.{}", base64url(&p.sign(&signed))) })))
}
fn query(address: &str) -> BTreeMap<String, String> {
    let u: axum::http::Uri = address.parse().unwrap();
    axum::extract::Query::<BTreeMap<String, String>>::try_from_uri(&u).unwrap().0
}

impl Browser {
    /// Goes to the provider. Gives its address.
    async fn leave(&mut self, org: &str) -> String {
        let (status, h, body) =
            self.send("GET", &format!("/auth/sso/{org}?then=/{org}/members"), "", String::new()).await;
        assert_eq!(status, StatusCode::SEE_OTHER, "{body}");
        h["location"].to_str().unwrap().into()
    }
    /// Comes back with what the provider gave, through the page that passes it on.
    async fn come_back(&mut self, body: &str) -> Answer {
        self.send("POST", "/auth/sso/finish", "application/x-www-form-urlencoded", body.into()).await
    }
    async fn through(&mut self, p: &Provider, org: &str) -> Answer {
        let address = self.leave(org).await;
        self.come_back(&p.ask(&address)).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_identity_provider_opens_its_own_organization_and_nothing_else() {
    let site = Site::new("oidc");
    let p = Provider::start().await;
    let (mut boss, _) = Browser::sign_up(&site, "Boss", "boss@example.com").await;
    boss.create("red").await;
    let (mut ana, _) = Browser::sign_up(&site, "Ana", "ana@example.com").await;
    ana.create("home").await;

    let provider = json!({ "oidc": { "issuer": p.url, "client": "us" } });
    let set = |required: bool, joins: bool| json!({ "provider": provider, "required": required, "joins": joins });
    boss.op("red", "access.set_single_sign_on", set(false, false)).await;
    boss.ok("/auth/sso/red/secret", json!({ "secret": "hush" })).await;
    let shown = boss.op("red", "access.single_sign_on", json!({})).await;
    assert!(shown["has_secret"] == true && !shown.to_string().contains("hush"), "{shown}");

    // Known to the provider, but nobody asked them to join. No account is left behind.
    p.is("77", "ana@example.com");
    let mut new = Browser::new(&site);
    let (status, _, page) = new.through(&p, "red").await;
    assert_eq!((status, page.contains("Ask an administrator to invite you")), (StatusCode::FORBIDDEN, true), "{page}");
    assert!(!new.cookies.contains_key("account"));

    boss.op("red", "access.set_single_sign_on", set(false, true)).await;
    let (status, h, page) = new.through(&p, "red").await;
    assert_eq!(
        (status, h.get("location").map(|l| l.to_str().unwrap())),
        (StatusCode::SEE_OTHER, Some("/red/members")),
        "{page}"
    );
    assert_eq!(new.op("red", "access.me", json!({})).await["name"], "Ana Provided");
    // The provider said ana@example.com, which opens nothing of the person who has that address.
    assert_ne!(new.op("-", "account.me", json!({})).await["emails"], json!(["ana@example.com"]));
    assert_eq!(new.no("/api/v1/home/access.me", json!({})).await.0, StatusCode::UNAUTHORIZED);
    site.settle();
    assert_eq!(new.organizations().await, ["red"]);

    // An answer belongs to the browser that asked, and works once.
    let address = new.leave("red").await;
    let answer = p.ask(&address);
    let mut eve = Browser::new(&site);
    eve.leave("red").await;
    assert_eq!(eve.come_back(&answer).await.0, StatusCode::FORBIDDEN);
    assert_eq!(new.come_back(&answer).await.0, StatusCode::SEE_OTHER);
    assert_eq!(new.come_back(&answer).await.0, StatusCode::FORBIDDEN);

    // Required: a member with their own passkey is sent there, once, and an owner is not.
    let hash = sha256_hex(b"link");
    boss.op("red", "access.invite", json!({ "hash": hash })).await;
    ana.op("-", "account.join", json!({ "org": "red", "secret": "link" })).await;
    site.settle();
    assert_eq!(ana.op("red", "access.me", json!({})).await["name"], "Ana");
    boss.op("red", "access.set_single_sign_on", set(true, true)).await;
    let (_, v) = ana.post("/api/v1/red/access.me", json!({})).await;
    assert_eq!(v["detail"]["single_sign_on"], format!("{ORIGIN}/auth/sso/red"));
    boss.op("red", "access.me", json!({})).await;
    p.is("ana-at-provider", "ana@example.com");
    assert_eq!(ana.through(&p, "red").await.0, StatusCode::SEE_OTHER);
    assert_eq!(ana.op("red", "access.me", json!({})).await["name"], "Ana", "the same member as before");
    assert_eq!(ana.op("home", "access.me", json!({})).await["role"], "owner");

    // From now on the provider can say it is Ana, and that still opens only red.
    let mut elsewhere = Browser::new(&site);
    elsewhere.through(&p, "red").await;
    assert_eq!(elsewhere.op("red", "access.me", json!({})).await["name"], "Ana");
    for path in ["/api/v1/home/access.me", "/api/v1/-/account.me", "/api/v1/-/account.organizations"] {
        elsewhere.no(path, json!({})).await;
    }
    let (status, _) = elsewhere.add_passkey("").await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Nor does it let another organization's provider attach itself to Ana's account.
    boss.create("blue").await;
    boss.op("blue", "access.set_single_sign_on", set(false, true)).await;
    boss.ok("/auth/sso/blue/secret", json!({ "secret": "hush" })).await;
    p.is("someone-at-blue", "someone@example.com");
    assert_eq!(elsewhere.through(&p, "blue").await.0, StatusCode::SEE_OTHER);
    site.settle();
    assert_eq!(ana.organizations().await, ["home", "red"]);
}

/// An answer in the form it has once canonical, so that it can be signed as text.
fn saml(p: &Provider, asked: &str, org: &str, subject: &str) -> String {
    let at = |ahead: i64| {
        let seconds = (now() / 1000) as i64 + ahead;
        let (days, s) = (seconds / 86_400, seconds % 86_400);
        // Civil from days, as Howard Hinnant writes it.
        let z = days + 719_468;
        let (era, doe) = (z / 146_097, z % 146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
        let y = yoe + era * 400 + i64::from(m <= 2);
        format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
    };
    let id = format!("_{}", sha256_hex(asked.as_bytes()));
    let body = format!(
        "<Issuer>saml-id</Issuer>{{signature}}<Subject><NameID>{subject}</NameID><SubjectConfirmation \
         Method=\"urn:oasis:names:tc:SAML:2.0:cm:bearer\"><SubjectConfirmationData InResponseTo=\"{asked}\" \
         NotOnOrAfter=\"{}\" Recipient=\"{ORIGIN}/auth/sso/back\"></SubjectConfirmationData></SubjectConfirmation>\
         </Subject><Conditions NotOnOrAfter=\"{}\"><AudienceRestriction><Audience>{ORIGIN}/{org}</Audience>\
         </AudienceRestriction></Conditions><AuthnStatement AuthnInstant=\"{}\"></AuthnStatement>",
        at(300),
        at(300),
        at(-5),
    );
    let whole = |signature: &str| {
        let open = format!("<Assertion xmlns=\"urn:oasis:names:tc:SAML:2.0:assertion\" ID=\"{id}\" Version=\"2.0\">");
        format!("{open}{}</Assertion>", body.replace("{signature}", signature))
    };
    let digest = base64(&sha256(whole("").as_bytes()));
    let (c14n, xmldsig) = ("http://www.w3.org/2001/10/xml-exc-c14n#", "http://www.w3.org/2000/09/xmldsig#");
    let info = |ns: &str| {
        format!(
            "<SignedInfo{ns}><CanonicalizationMethod Algorithm=\"{c14n}\"></CanonicalizationMethod><SignatureMethod \
             Algorithm=\"http://www.w3.org/2001/04/xmldsig-more#ecdsa-sha256\"></SignatureMethod><Reference URI=\"#{id}\">\
             <Transforms><Transform Algorithm=\"{xmldsig}enveloped-signature\"></Transform><Transform Algorithm=\"{c14n}\">\
             </Transform></Transforms><DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"></DigestMethod>\
             <DigestValue>{digest}</DigestValue></Reference></SignedInfo>"
        )
    };
    let value = base64(&p.sign(&info(&format!(" xmlns=\"{xmldsig}\""))));
    let signature =
        format!("<Signature xmlns=\"{xmldsig}\">{}<SignatureValue>{value}</SignatureValue></Signature>", info(""));
    format!(
        "<p:Response xmlns:p=\"urn:oasis:names:tc:SAML:2.0:protocol\" ID=\"_r\"><p:Status><p:StatusCode \
         Value=\"urn:oasis:names:tc:SAML:2.0:status:Success\"/></p:Status>{}</p:Response>",
        whole(&signature)
    )
}

/// What an identity provider asks of the organization `red`.
async fn provision(site: &Site, method: &str, path: String, secret: &str, body: Value) -> (StatusCode, Value) {
    let r = Request::builder().method(method).uri(format!("/scim/red/{path}"));
    let r = r.header("authorization", format!("Bearer {secret}")).header("content-type", "application/scim+json");
    let r = r.body(Body::from(body.to_string())).unwrap();
    let r = server::http::router(site.engine.clone(), None).oneshot(r).await.unwrap();
    let status = r.status();
    let body = to_bytes(r.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice::<Value>(&body).unwrap_or(Value::Null))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_adds_people_lets_them_in_with_saml_and_removes_them() {
    let site = Site::new("saml");
    let p = Provider::start().await;
    let (mut boss, _) = Browser::sign_up(&site, "Boss", "boss@example.com").await;
    boss.create("red").await;
    boss.create("blue").await;
    let provider = json!({ "saml": { "issuer": "saml-id", "address": "http://localhost:1/sso", "certificates": [p.certificate] } });
    for org in ["red", "blue"] {
        boss.op(org, "access.set_single_sign_on", json!({ "provider": provider, "required": true })).await;
    }
    boss.op("red", "access.set_provisioning", json!({ "hash": sha256_hex(b"scim") })).await;

    let scim = |method, path: String, secret, body| provision(&site, method, path, secret, body);
    let ana = json!({ "userName": "ana@corp.example", "displayName": "Ana", "active": true });
    assert_eq!(scim("POST", "Users".into(), "guess", ana.clone()).await.0, StatusCode::UNAUTHORIZED);
    let (status, made) = scim("POST", "Users".into(), "scim", ana.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(scim("POST", "Users".into(), "scim", ana).await.0, StatusCode::CONFLICT);
    let find = "Users?filter=userName%20eq%20%22ANA@corp.example%22".to_owned();
    assert_eq!(scim("GET", find, "scim", Value::Null).await.1["totalResults"], 1);
    let id = made["id"].as_str().unwrap().to_owned();

    // There before she ever signs in, and the same member once she does.
    let mut b = Browser::new(&site);
    let asked = query(&b.leave("red").await)["RelayState"].clone();
    let form = |asked: &str, xml: &str| {
        let e = identity::saml::encode_uri;
        format!("RelayState={}&SAMLResponse={}", e(asked), e(&base64(xml.as_bytes())))
    };
    let xml = saml(&p, &asked, "red", "ana@corp.example");
    let forged = xml.replace("ana@corp.example", "boss@corp.example");
    assert_eq!(b.come_back(&form(&asked, &forged)).await.0, StatusCode::FORBIDDEN);
    let (status, _, page) = b.come_back(&form(&asked, &xml)).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "{page}");
    assert_eq!(b.op("red", "access.me", json!({})).await["id"], json!(id));

    // What red's provider says is no use at blue, which has the same one.
    let mut other = Browser::new(&site);
    let asked = query(&other.leave("blue").await)["RelayState"].clone();
    let (status, _, page) = other.come_back(&form(&asked, &saml(&p, &asked, "red", "ana@corp.example"))).await;
    assert_eq!((status, page.contains("for another application")), (StatusCode::FORBIDDEN, true), "{page}");

    // Taken away by the provider, she is out at once, also with a session that is still open.
    let off = json!({ "Operations": [{ "op": "Replace", "path": "active", "value": "False" }] });
    let (status, now_) = scim("PATCH", format!("Users/{id}"), "scim", off).await;
    assert_eq!((status, now_["active"].clone()), (StatusCode::OK, json!(false)));
    assert_eq!(b.no("/api/v1/red/access.me", json!({})).await.0, StatusCode::UNAUTHORIZED);
    let asked = query(&b.leave("red").await)["RelayState"].clone();
    let (status, _, _) = b.come_back(&form(&asked, &saml(&p, &asked, "red", "ana@corp.example"))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(scim("DELETE", format!("Users/{id}"), "scim", Value::Null).await.0, StatusCode::NO_CONTENT);
}

/// ACC-13: whatever the provider says, a person still owns the organization.
#[tokio::test(flavor = "multi_thread")]
async fn a_provider_cannot_remove_the_last_owner() {
    let site = Site::new("last");
    let (mut boss, _) = Browser::sign_up(&site, "Boss", "boss@example.com").await;
    boss.create("red").await;
    boss.op("red", "access.set_provisioning", json!({ "hash": sha256_hex(b"scim") })).await;
    let scim = |method, path: String, body| provision(&site, method, path, "scim", body);
    let mut ids = Vec::new();
    for name in ["ana", "ben"] {
        let who = json!({ "userName": format!("{name}@corp.example"), "displayName": name, "active": true });
        let id = scim("POST", "Users".into(), who).await.1["id"].as_str().unwrap().to_owned();
        boss.op("red", "access.set_role", json!({ "member": id, "role": "owner" })).await;
        ids.push(format!("Users/{id}"));
    }
    let me = boss.op("red", "access.me", json!({})).await["id"].clone();
    boss.op("red", "access.remove_member", json!({ "member": me })).await;
    // One of the two can go, and then the other cannot, in any of the ways to say it.
    assert_eq!(scim("DELETE", ids[0].clone(), Value::Null).await.0, StatusCode::NO_CONTENT);
    let off = json!({ "Operations": [{ "op": "replace", "path": "active", "value": false }] });
    let gone = json!({ "userName": "ben@corp.example", "displayName": "ben", "active": false });
    for (method, body) in [("DELETE", Value::Null), ("PATCH", off), ("PUT", gone)] {
        let (status, said) = scim(method, ids[1].clone(), body).await;
        assert_eq!(status, StatusCode::CONFLICT, "{method}: {said}");
        assert!(said["detail"].as_str().unwrap().contains("the only owner"), "{said}");
        assert_eq!(scim("GET", ids[1].clone(), Value::Null).await.1["active"], true, "{method}");
    }
}

/// ACC-15: a team whose people are those of a group of the provider, whatever way it says so.
#[tokio::test(flavor = "multi_thread")]
async fn a_team_follows_a_group_of_the_provider() {
    let site = Site::new("groups");
    let (mut boss, _) = Browser::sign_up(&site, "Boss", "boss@example.com").await;
    boss.create("red").await;
    boss.op("red", "access.set_provisioning", json!({ "hash": sha256_hex(b"scim") })).await;
    let scim = |method, path: String, body| provision(&site, method, path, "scim", body);
    let mut ids = Vec::new();
    for name in ["ana", "bo", "cy"] {
        let user = json!({ "userName": format!("{name}@corp.example"), "displayName": name });
        ids.push(scim("POST", "Users".into(), user).await.1["id"].as_str().unwrap().to_owned());
    }
    let [ana, bo, cy] = [&ids[0], &ids[1], &ids[2]];
    let one = |id: &str| json!({ "value": id });

    // The provider tells of a group. A group inside it is nobody here.
    let group = json!({ "displayName": "Payments EMEA", "externalId": "x1", "members": [one(ana), one("a-group")] });
    assert_eq!(provision(&site, "POST", "Groups".into(), "guess", group.clone()).await.0, StatusCode::UNAUTHORIZED);
    let (status, made) = scim("POST", "Groups".into(), group.clone()).await;
    assert_eq!((status, made["members"].as_array().unwrap().len()), (StatusCode::CREATED, 1), "{made}");
    assert_eq!(scim("POST", "Groups".into(), group).await.0, StatusCode::CONFLICT);
    let find = "Groups?excludedAttributes=members&filter=displayName%20eq%20%22payments%20emea%22".to_owned();
    let found = scim("GET", find, Value::Null).await.1;
    assert_eq!((&found["totalResults"], &found["Resources"][0]["members"]), (&json!(1), &Value::Null));
    let id = made["id"].as_str().unwrap().to_owned();
    let at = format!("Groups/{id}");

    boss.op("red", "access.create_team", json!({ "name": "Payments", "handle": "payments" })).await;
    let me = boss.op("red", "access.me", json!({})).await["id"].clone();
    let mut inside = Vec::new();
    let follows = boss.op("red", "access.follow_group", json!({ "team": "payments", "group": id })).await;
    assert_eq!((&follows["joins"], &follows["leaves"]), (&json!([ana]), &json!([me])));
    let mut now = boss.op("red", "access.team", json!({ "team": "payments" })).await;
    assert_eq!((&now["members"], &now["follows"]["name"]), (&json!([ana]), &json!("Payments EMEA")));

    // Whoever comes into the group comes into the team, and whoever goes leaves it.
    let changes = [
        json!([{ "op": "Add", "path": "members", "value": [one(bo), one(cy)] }]),
        json!([{ "op": "remove", "path": format!("members[value eq \"{ana}\"]") }]),
        json!([{ "op": "replace", "value": { "members": [one(ana), one(cy)] } }]),
    ];
    for ops in changes {
        let (status, body) = scim("PATCH", at.clone(), json!({ "Operations": ops })).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        now = boss.op("red", "access.team", json!({ "team": "payments" })).await;
        inside.push(now["members"].as_array().unwrap().len());
    }
    assert_eq!(inside, [3, 2, 2]);
    // Someone the provider lets go and takes back is in it again.
    for (active, people) in [(false, 1), (true, 2)] {
        let ops = json!({ "Operations": [{ "op": "replace", "value": { "active": active } }] });
        assert_eq!(scim("PATCH", format!("Users/{cy}"), ops).await.0, StatusCode::OK);
        now = boss.op("red", "access.team", json!({ "team": "payments" })).await;
        assert_eq!(now["members"].as_array().unwrap().len(), people);
    }
    // By hand, only agents come and go.
    let (_, no) = boss.no("/api/v1/red/access.add_to_team", json!({ "team": "payments", "member": bo })).await;
    assert!(no.to_string().contains("Change them there"), "{no}");
    let sponsor = json!({ "name": "Ada", "kind": "agent", "sponsor": { "member": me } });
    let ada = boss.op("red", "access.add_member", sponsor).await["id"].clone();
    boss.op("red", "access.add_to_team", json!({ "team": "payments", "member": ada })).await;

    // Without the group, its people leave and the agent stays. People are added here again.
    assert_eq!(scim("DELETE", at, Value::Null).await.0, StatusCode::NO_CONTENT);
    now = boss.op("red", "access.team", json!({ "team": "payments" })).await;
    assert_eq!((&now["members"], &now["follows"]), (&json!([ada]), &Value::Null));
    boss.op("red", "access.add_to_team", json!({ "team": "payments", "member": bo })).await;
}
