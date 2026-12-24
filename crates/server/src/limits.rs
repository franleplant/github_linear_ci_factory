//! How many requests one sign-in may make, and saying so in each answer (MCP-15).
//!
//! Counted in the memory of this server, for each access token or signed-in device. Whoever has not
//! signed in is counted by the address they come from, and held back much sooner (ADM-13).

use crate::auth::device_of;
use crate::http::text;
use axum::Json;
use axum::extract::{ConnectInfo, Request};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use kernel::log::sha256_hex;
use rules::pace::{Pace, Pass, left, pass};
use serde_json::json;
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

/// Requests in each minute, for as long as one likes.
pub const A_MINUTE: u64 = 6000;
/// Requests at once, after a pause.
pub const AT_ONCE: u64 = 1000;
/// So much is forgotten once there is this much, starting with whoever has paused.
const MOST: usize = 100_000;
const MINUTE: u64 = 60_000_000;

/// The same for everyone at one address who has not signed in.
pub const OUTSIDE_A_MINUTE: u64 = 600;
pub const OUTSIDE_AT_ONCE: u64 = 200;

/// In microseconds.
const fn pace(a_minute: u64, at_once: u64) -> Pace {
    Pace { each: MINUTE / a_minute, ahead: MINUTE / a_minute * at_once }
}

/// Who is counted together, and how many requests they have.
struct Who {
    key: String,
    name: &'static str,
    a_minute: u64,
    at_once: u64,
}
/// Whether what a request shows is a sign-in that the organization knows.
pub type Known = Arc<dyn Fn(&str, &HeaderMap) -> bool + Send + Sync>;

/// What someone signs in with, as a hash.
fn sign_in_of(h: &HeaderMap) -> Option<String> {
    let shown = text(h, "authorization").or_else(|| device_of(h).filter(|d| !d.is_empty()))?;
    Some(sha256_hex(shown.as_bytes()))
}
fn is_inside(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_loopback() || a.is_private() || a.is_link_local(),
        IpAddr::V6(a) => a.is_loopback() || a.is_unique_local() || a.is_unicast_link_local(),
    }
}
/// The address someone comes from. What is in front of the server on the same machine or network
/// names it last in a header, which nobody from elsewhere can do. None for this machine itself, and
/// for a proxy that does not say, because everyone would seem to be the same.
fn address_of(r: &Request) -> Option<IpAddr> {
    let ip = r.extensions().get::<ConnectInfo<SocketAddr>>()?.0.ip().to_canonical();
    if !is_inside(&ip) {
        return Some(ip);
    }
    let named = r.headers().get_all("x-forwarded-for").iter().next_back()?.to_str().ok()?;
    let ip: IpAddr = named.rsplit(',').next()?.trim().parse().ok()?;
    Some(ip.to_canonical())
}
/// One household or machine has a whole range of the new addresses, so they count as one.
fn outside(ip: IpAddr) -> Who {
    let key = match ip {
        IpAddr::V4(a) => a.to_string(),
        IpAddr::V6(a) => format!("{:x?}", &a.segments()[..4]),
    };
    Who { key, name: "address", a_minute: OUTSIDE_A_MINUTE, at_once: OUTSIDE_AT_ONCE }
}

#[derive(Default)]
struct Counted(Mutex<BTreeMap<String, u64>>);
impl Counted {
    /// Whether this sign-in was found good a short while ago.
    fn has(&self, key: &str) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).contains_key(key)
    }
    fn pass(&self, who: &Who, now: u64) -> (Pass, u64) {
        let pace = pace(who.a_minute, who.at_once);
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let paid = all.get(&who.key).copied().unwrap_or(0);
        let answer = pass(pace, paid, now);
        if let Pass::Yes { paid } = answer {
            if all.len() >= MOST {
                all.retain(|_, p| *p > now);
            }
            // Full of others who are all at it: better to let one through than to stop everyone.
            if all.len() < MOST || all.contains_key(&who.key) {
                all.insert(who.key.clone(), paid);
            }
            return (answer, left(pace, paid, now));
        }
        (answer, 0)
    }
}

/// The organization that a request is for. None if it is not counted.
fn asked_of(r: &Request) -> Option<String> {
    let path = r.uri().path();
    let rest = ["/api/v1/", "/mcp/", "/files/"].iter().find_map(|p| path.strip_prefix(p))?;
    Some(rest.split('/').next().unwrap_or_default().to_owned())
}
/// Who a request counts for: whoever is signed in, or else the address it came from.
async fn who_of(org: String, headers: HeaderMap, from: Option<Who>, counted: &Counted, known: &Known) -> Option<Who> {
    if let Some(sign_in) = sign_in_of(&headers) {
        let key = format!("{sign_in} {org}");
        let who = Who { key, name: "sign-in", a_minute: A_MINUTE, at_once: AT_ONCE };
        if counted.has(&who.key) {
            return Some(who);
        }
        // Anyone can make something up and show it. Only what is good counts by itself.
        let known = Arc::clone(known);
        if tokio::task::spawn_blocking(move || known(&org, &headers)).await.unwrap_or(false) {
            return Some(who);
        }
    }
    from
}

/// Puts the limit in front of every operation, MCP and files.
pub fn limited(app: axum::Router, clock: crate::Clock, known: Known) -> axum::Router {
    let counted = Arc::new(Counted::default());
    app.layer(from_fn(move |r: Request, next: Next| {
        let (counted, clock, known) = (counted.clone(), clock.clone(), known.clone());
        async move {
            let Some(org) = asked_of(&r) else { return next.run(r).await };
            let (headers, from) = (r.headers().clone(), address_of(&r).map(outside));
            let Some(who) = who_of(org, headers, from, &counted, &known).await else { return next.run(r).await };
            let (pass, left) = counted.pass(&who, clock().saturating_mul(1000));
            let mut answer = match pass {
                Pass::Yes { .. } => next.run(r).await,
                Pass::Wait { time } => too_many(&who, time.div_ceil(1_000_000)),
            };
            let h = answer.headers_mut();
            let policy = format!("\"{}\";q={};w=60;burst={}", who.name, who.a_minute, who.at_once);
            for (name, value) in [("ratelimit-policy", policy), ("ratelimit", format!("\"{}\";r={left}", who.name))] {
                if let Ok(value) = HeaderValue::from_str(&value) {
                    h.insert(name, value);
                }
            }
            answer
        }
    }))
}

fn too_many(who: &Who, seconds: u64) -> Response {
    let (a_minute, at_once) = (who.a_minute, who.at_once);
    let sign_in = if who.name == "address" { " Whoever signs in can make more." } else { "" };
    let message = format!(
        "These are too many requests. {a_minute} in a minute are fine, and {at_once} at once.{sign_in} Try again in {seconds} {}.",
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
        let app = limited(app, Arc::new(move || clock.load(Ordering::SeqCst)), Arc::new(|_, _| true));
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

    #[tokio::test]
    async fn who_has_not_signed_in_is_held_back_sooner_and_by_address() {
        let app = axum::Router::new().fallback(get(|| async { "fine" }));
        let known: Known = Arc::new(|_, h| h["authorization"] == "Bearer good");
        let app = limited(app, Arc::new(|| 1_800_000_000_000), known);
        let ask = async |from: &str, forwarded: Option<&str>, token: Option<&str>| {
            let mut r = axum::http::Request::get("/api/v1/acme/tickets.list");
            for (name, value) in [("x-forwarded-for", forwarded), ("authorization", token)] {
                if let Some(v) = value {
                    r = r.header(name, v);
                }
            }
            let mut r = r.body(Body::empty()).unwrap();
            let from: IpAddr = from.parse().unwrap();
            r.extensions_mut().insert(ConnectInfo(SocketAddr::new(from, 5000)));
            app.clone().oneshot(r).await.unwrap().status().as_u16()
        };
        // Whatever they claim about themselves, and with a different made-up token each time.
        for n in 0..OUTSIDE_AT_ONCE {
            let (claim, token) = (format!("198.51.100.{n}"), format!("Bearer {n}"));
            assert_eq!(ask("203.0.113.7", Some(&claim), (n % 2 == 0).then_some(token.as_str())).await, 200);
        }
        assert_eq!(ask("203.0.113.7", None, None).await, 429);
        assert_eq!(ask("203.0.113.7", None, Some("Bearer 1000")).await, 429);
        // Members at the same address, other addresses, and this machine are not held up.
        assert_eq!(ask("203.0.113.7", None, Some("Bearer good")).await, 200);
        assert_eq!(ask("203.0.113.8", None, None).await, 200);
        assert_eq!(ask("127.0.0.1", None, None).await, 200);
        // A proxy on the same network says who it is, and what it adds comes last.
        assert_eq!(ask("10.0.0.2", Some("192.0.2.1, 203.0.113.7"), None).await, 429);
        assert_eq!(ask("10.0.0.2", Some("203.0.113.7, 192.0.2.1"), None).await, 200);
        // Everything in one range of the new addresses is one.
        for n in 0..OUTSIDE_AT_ONCE {
            assert_eq!(ask(&format!("2001:db8:1:2::{n:x}"), None, None).await, 200);
        }
        assert_eq!(ask("2001:db8:1:2:ffff::1", None, None).await, 429);
        assert_eq!(ask("2001:db8:1:3::1", None, None).await, 200);
    }
}
