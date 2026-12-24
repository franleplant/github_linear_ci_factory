//! What makes pages of the web app open quickly (QUAL-1): what is sent, and what a browser keeps.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod common;

use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use common::{How, Side, Way, secret};
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;
use tower::ServiceExt;

async fn send(app: &axum::Router, r: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
    let r = app.clone().oneshot(r).await.unwrap();
    let (status, headers) = (r.status(), r.headers().clone());
    (status, headers, to_bytes(r.into_body(), usize::MAX).await.unwrap().to_vec())
}
fn unpacked(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes).read_to_end(&mut out).unwrap();
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn long_answers_are_sent_smaller_to_whoever_takes_them_so() {
    let s = Side::new().await;
    let ask = |op: &str, gzip: bool| {
        let r = Request::post(format!("/api/v1/r/{op}"))
            .header("authorization", format!("Bearer {}", secret("owner")))
            .header("content-type", "application/json");
        let r = if gzip { r.header("accept-encoding", "gzip, br") } else { r };
        r.body(Body::from("{}")).unwrap()
    };
    for n in 0..30 {
        let member = json!({ "name": format!("Member {n}"), "kind": "agent" });
        s.ask(Way::Api, "owner", "access.add_member", &member, &How::default()).await.unwrap();
    }
    let (_, plain, long) = send(&s.router, ask("access.members", false)).await;
    let (status, headers, small) = send(&s.router, ask("access.members", true)).await;
    assert_eq!((status, headers["content-encoding"].to_str().unwrap()), (StatusCode::OK, "gzip"));
    assert!(!plain.contains_key("content-encoding") && small.len() * 3 < long.len());
    let read = |b: &[u8]| serde_json::from_slice::<Value>(b).unwrap()["output"].clone();
    assert_eq!(read(&unpacked(&small)), read(&long));
    // Too short to gain anything.
    assert!(!send(&s.router, ask("access.organization", true)).await.1.contains_key("content-encoding"));

    // What is told as it happens must not wait until there is enough to pack.
    let follow = Request::get("/api/v1/r/follow")
        .header("authorization", format!("Bearer {}", secret("owner")))
        .header("accept-encoding", "gzip");
    let r = s.router.clone().oneshot(follow.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert!(!r.headers().contains_key("content-encoding"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_keeps_the_files_of_the_app_but_never_the_page_that_names_them() {
    let web = Path::new(env!("CARGO_TARGET_TMPDIR")).join("web-app");
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::write(web.join("index.html"), "<!doctype html>the app").unwrap();
    let script = "export const x = 1;\n".repeat(500);
    std::fs::write(web.join("assets/index-abc.js"), &script).unwrap();
    let s = Side::new().await;
    let app = server::http::router(s.engine.clone(), Some(&web));
    let get = |path: &str| Request::get(path).header("accept-encoding", "gzip").body(Body::empty()).unwrap();

    let (status, headers, body) = send(&app, get("/assets/index-abc.js")).await;
    assert_eq!((status, unpacked(&body)), (StatusCode::OK, script.into_bytes()));
    assert!(headers["cache-control"].to_str().unwrap().contains("immutable"));
    assert!(headers.contains_key("content-security-policy"));
    // One of another release. Were the page itself the answer, a browser would keep that instead.
    let (status, headers, _) = send(&app, get("/assets/index-old.js")).await;
    assert_eq!((status, headers.contains_key("cache-control")), (StatusCode::NOT_FOUND, false));
    for page in ["/", "/r/tickets"] {
        let (status, headers, body) = send(&app, get(page)).await;
        assert_eq!((status, body.as_slice()), (StatusCode::OK, "<!doctype html>the app".as_bytes()));
        assert!(!headers.contains_key("cache-control"));
    }
}
