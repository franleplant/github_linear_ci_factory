//! How many requests one sign-in may make, and saying so in each answer (MCP-15).
//!
//! Counted in the memory of this server, for each access token or signed-in device. Whoever has not
//! signed in is not counted: what stands in front of the server knows better who that is.

use crate::http::text;
use axum::Json;
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use kernel::log::sha256_hex;
use rules::pace::{Pace, Pass, left, pass};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Requests in each minute, for as long as one likes.
pub const A_MINUTE: u64 = 6000;
/// Requests at once, after a pause.
pub const AT_ONCE: u64 = 1000;
/// So much is forgotten once there is this much, starting with whoever has paused.
const MOST: usize = 100_000;
const MINUTE: u64 = 60_000_000;

/// In microseconds.
const PACE: Pace = Pace { each: MINUTE / A_MINUTE, ahead: MINUTE / A_MINUTE * AT_ONCE };

/// What someone signs in with, as a hash.
fn sign_in_of(h: &HeaderMap) -> Option<String> {
    let shown = text(h, "authorization").or_else(|| text(h, "cookie").filter(|c| c.contains('=')))?;
    Some(sha256_hex(shown.as_bytes()))
}

#[derive(Default)]
struct Counted(Mutex<BTreeMap<String, u64>>);
impl Counted {
    fn pass(&self, who: String, now: u64) -> (Pass, u64) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let paid = all.get(&who).copied().unwrap_or(0);
        let answer = pass(PACE, paid, now);
        if let Pass::Yes { paid } = answer {
            if all.len() >= MOST {
                all.retain(|_, p| *p > now);
            }
            // Full of others who are all at it: better to let one through than to stop everyone.
            if all.len() < MOST || all.contains_key(&who) {
                all.insert(who, paid);
            }
            return (answer, left(PACE, paid, now));
        }
        (answer, 0)
    }
}

/// Puts the limit in front of every operation, MCP and files.
pub fn limited(app: axum::Router, clock: crate::Clock) -> axum::Router {
    let counted = Arc::new(Counted::default());
    app.layer(from_fn(move |r: Request, next: Next| {
        let (counted, clock) = (counted.clone(), clock.clone());
        async move {
            let covers = ["/api/v1/", "/mcp/", "/files/"].iter().any(|p| r.uri().path().starts_with(p));
            let Some(who) = sign_in_of(r.headers()).filter(|_| covers) else { return next.run(r).await };
            let (pass, left) = counted.pass(who, clock().saturating_mul(1000));
            let mut answer = match pass {
                Pass::Yes { .. } => next.run(r).await,
                Pass::Wait { time } => too_many(time.div_ceil(1_000_000)),
            };
            let h = answer.headers_mut();
            let policy = format!("\"sign-in\";q={A_MINUTE};w=60;burst={AT_ONCE}");
            for (name, value) in [("ratelimit-policy", policy), ("ratelimit", format!("\"sign-in\";r={left}"))] {
                if let Ok(value) = HeaderValue::from_str(&value) {
                    h.insert(name, value);
                }
            }
            answer
        }
    }))
}

fn too_many(seconds: u64) -> Response {
    let message = format!(
        "These are too many requests. {A_MINUTE} in a minute are fine, and {AT_ONCE} at once. Try again in {seconds} {}.",
        if seconds == 1 { "second" } else { "seconds" }
    );
    let body =
        json!({ "code": "too_many", "message": message, "try_again": "later", "detail": { "seconds": seconds } });
    (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, seconds.to_string())], Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::routing::get;
    use std::sync::atomic::{AtomicU64, Ordering};
    use tower::ServiceExt;

    #[tokio::test]
    async fn the_stated_number_of_requests_passes_and_then_waiting_as_told_helps() {
        let time = Arc::new(AtomicU64::new(1_800_000_000_000));
        let clock = time.clone();
        let app = axum::Router::new().fallback(get(|| async { "fine" }));
        let app = limited(app, Arc::new(move || clock.load(Ordering::SeqCst)));
        let ask = async |path: &str, who: Option<&str>| {
            let mut r = axum::http::Request::get(path);
            if let Some(w) = who {
                r = r.header("authorization", w);
            }
            app.clone().oneshot(r.body(Body::empty()).unwrap()).await.unwrap()
        };
        for n in 1..=AT_ONCE {
            let r = ask("/api/v1/acme/tickets.list", Some("Bearer a")).await;
            assert_eq!(r.status(), StatusCode::OK);
            assert_eq!(r.headers()["ratelimit"], format!("\"sign-in\";r={}", AT_ONCE - n));
        }
        let no = ask("/mcp/acme", Some("Bearer a")).await;
        assert_eq!((no.status(), &no.headers()["retry-after"]), (StatusCode::TOO_MANY_REQUESTS, &"1".parse().unwrap()));
        // Others, those who have not signed in, and the pages themselves are not held up.
        for (path, who) in [("/mcp/acme", Some("Bearer b")), ("/mcp/acme", None), ("/acme/tickets", Some("Bearer a"))] {
            assert_eq!(ask(path, who).await.status(), StatusCode::OK, "{path} {who:?}");
        }
        time.fetch_add(1000, Ordering::SeqCst);
        assert_eq!(ask("/mcp/acme", Some("Bearer a")).await.status(), StatusCode::OK);
    }
}
