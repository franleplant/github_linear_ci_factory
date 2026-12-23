//! Files over HTTP, against the real routes.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Scope};
use serde_json::{Value, json};
use sim::world;
use std::sync::Arc;
use tower::ServiceExt;

struct Site {
    engine: Arc<Engine>,
    folder: std::path::PathBuf,
}
impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl Site {
    fn new(name: &str) -> (Self, Actor) {
        let folder = std::env::temp_dir().join(format!("site-{name}-{}", std::process::id()));
        let files = Files::directory(&folder).unwrap();
        let engine = Arc::new(app::engine(Arc::new(MemStore::default()), files));
        let owner = world::found(&engine, "r").owner;
        (Site { engine, folder }, Actor::member(&owner, "api"))
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Value {
        world::ask(&self.engine, "r", who, op, input, None, 5).unwrap().output
    }
    /// A member with a token, which is their name.
    fn member(&self, boss: &Actor, name: &str) -> Actor {
        let id = self.ask(boss, "access.add_member", json!({ "name": name, "kind": "agent" }));
        let id = id["id"].as_str().unwrap();
        self.ask(boss, "access.add_token", json!({ "name": name, "hash": sha256_hex(name.as_bytes()), "member": id }));
        Actor::member(id, "api")
    }
    async fn send(&self, r: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let r = server::http::router(self.engine.clone(), None).oneshot(r).await.unwrap();
        let (status, headers) = (r.status(), r.headers().clone());
        (status, headers, to_bytes(r.into_body(), usize::MAX).await.unwrap().to_vec())
    }
    async fn get(&self, token: &str, file: &str, with: &[(&str, &str)]) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut r = Request::get(format!("/files/r/{file}")).header("authorization", format!("Bearer {token}"));
        for (k, v) in with {
            r = r.header(*k, *v);
        }
        self.send(r.body(Body::empty()).unwrap()).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_is_its_uploaders_until_it_is_placed_and_then_the_places() {
    let (site, boss) = Site::new("place");
    let ada = site.member(&boss, "ada");
    site.member(&boss, "ben");
    site.ask(&boss, "access.create_team", json!({ "name": "S", "handle": "secret", "visibility": "private" }));

    let bytes: Vec<u8> = b"\x89PNG\r\n\x1a\n".iter().copied().chain((0..200_000u32).map(|i| i as u8)).collect();
    let upload = |token: Option<&str>| {
        let mut r = Request::post("/files/r?name=C%3A%5Cshots%5Cbefore%20%E2%9C%93.png");
        if let Some(t) = token {
            r = r.header("authorization", format!("Bearer {t}"));
        }
        r.body(Body::from(bytes.clone())).unwrap()
    };
    assert_eq!(site.send(upload(None)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(std::fs::read_dir(&site.folder).unwrap().count(), 1, "nothing is kept for someone who may not upload");
    let (status, _, answer) = site.send(upload(Some("ada"))).await;
    assert_eq!(status, StatusCode::OK);
    let file: Value = serde_json::from_slice(&answer).unwrap();
    assert_eq!(
        (&file["name"], &file["media"], &file["size"], &file["hash"]),
        (&json!("before ✓.png"), &json!("image/png"), &json!(bytes.len()), &json!(sha256_hex(&bytes)))
    );
    let id = file["id"].as_str().unwrap().to_owned();

    let (status, headers, body) = site.get("ada", &id, &[]).await;
    assert_eq!((status, &body), (StatusCode::OK, &bytes));
    assert_eq!(headers["content-type"], "image/png");
    assert_eq!(headers["content-disposition"], "inline; filename*=UTF-8''before%20%E2%9C%93.png");
    assert!(headers["content-security-policy"].to_str().unwrap().contains("sandbox"));
    let tag = headers["etag"].to_str().unwrap().to_owned();
    assert_eq!(site.get("ada", &id, &[("if-none-match", &tag)]).await.0, StatusCode::NOT_MODIFIED);
    let (status, headers, body) = site.get("ada", &id, &[("range", "bytes=70000-140000")]).await;
    assert_eq!((status, body.as_slice()), (StatusCode::PARTIAL_CONTENT, &bytes[70_000..=140_000]));
    assert_eq!(headers["content-range"], format!("bytes 70000-140000/{}", bytes.len()));
    assert_eq!(site.get("ada", &id, &[("range", "bytes=999999-")]).await.0, StatusCode::RANGE_NOT_SATISFIABLE);

    // Nobody else sees it, and it looks just like one that is not there.
    let (hidden, missing) = (site.get("ben", &id, &[]).await, site.get("ben", "nothing", &[]).await);
    assert_eq!((hidden.0, &hidden.2), (StatusCode::NOT_FOUND, &missing.2));

    // Only its uploader can use it, once.
    let place = |who: &Actor, id: &str, to: Scope| {
        let id = id.to_owned();
        let to = move |tx: &mut kernel::Tx| Ok(json!(files::place(tx, &id, &to)?));
        site.engine.act("r", "test", who.clone(), 6, to).is_ok()
    };
    assert!(!place(&boss, &id, Scope::team("secret")));
    assert!(place(&ada, &id, Scope::team("secret")));
    assert!(!place(&ada, &id, Scope::member(&ada.member)));
    // Ada cannot read that team, so not the file either any more. That is checked each time.
    assert_eq!(site.get("ada", &id, &[("if-none-match", &tag)]).await.0, StatusCode::NOT_FOUND);
    site.ask(&boss, "access.give", json!({ "place": "team:secret", "to": { "member": ada.member }, "level": "read" }));
    assert_eq!(site.get("ada", &id, &[]).await.2, bytes);
}

#[tokio::test(flavor = "multi_thread")]
async fn agents_can_do_the_same_over_operations() {
    let (site, boss) = Site::new("ops");
    let html = "<script>alert(1)</script>";
    let f =
        site.ask(&boss, "files.put", json!({ "name": "page.html", "base64": "PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==" }));
    let id = f["id"].as_str().unwrap();
    assert_eq!(site.ask(&boss, "files.get", json!({ "file": id }))["base64"], "PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==");
    site.ask(&boss, "access.add_token", json!({ "name": "t", "hash": sha256_hex(b"t") }));
    let (_, headers, body) = site.get("t", id, &[]).await;
    // A page someone uploaded is never shown as one.
    assert_eq!(body, html.as_bytes());
    assert_eq!(headers["content-type"], "text/plain; charset=utf-8");
    assert!(headers["content-disposition"].to_str().unwrap().starts_with("attachment"));
    site.ask(&boss, "files.discard", json!({ "file": id }));
    assert_eq!(site.get("t", id, &[]).await.0, StatusCode::NOT_FOUND);
}
