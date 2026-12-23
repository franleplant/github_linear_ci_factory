//! Routes. [`doors`] lists every one, each with what an agent uses in its place, and the parity page
//! shows that list. There is no other way to add a route, so nothing the screen can reach is
//! missing from it (G15, MCP-2).
//!
//! - `POST /api/v1/{org}/{operation}`: any operation. The body is its input. `Idempotency-Key`,
//!   `Expect-Version: subject@version` and `Preview: true` say how.

use crate::{Clock, catalog, mcp};
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, get, post};
use axum::{Json, Router};
use kernel::op::RefusalCode;
use kernel::{Actor, Engine, Fault, Refusal, Request};
use serde::Deserialize;
use serde_json::{Value, json};
use std::convert::Infallible;
use std::path::Path as FilePath;
use std::sync::Arc;
use std::time::Duration;
use tokio_stream::wrappers::ReceiverStream;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

const COOKIE: &str = "session";

/// What every route is given.
#[derive(Clone)]
pub struct Shared {
    pub engine: Arc<Engine>,
    pub clock: Clock,
}
impl std::ops::Deref for Shared {
    type Target = Engine;
    fn deref(&self) -> &Engine {
        &self.engine
    }
}
impl Shared {
    pub(crate) fn now(&self) -> u64 {
        (self.clock)()
    }
}

/// One route that is not an operation, and what an agent uses in its place.
pub struct Door {
    pub path: &'static str,
    pub what: &'static str,
    /// How an agent gets the same, or why MCP-3 leaves it to a person.
    pub instead: &'static str,
    /// Absent where another part of the server answers, as `git` does.
    route: Option<fn() -> MethodRouter<Shared>>,
}

pub const OPERATIONS: &str = "/api/v1/{org}/{op}";

/// Every route apart from [`OPERATIONS`] and the web app's own files.
pub fn doors() -> Vec<Door> {
    let door =
        |path, what, instead, route: fn() -> MethodRouter<Shared>| Door { path, what, instead, route: Some(route) };
    let git = |path| Door {
        path,
        what: "Git over HTTPS, for git clone, fetch and push.",
        instead: "This same address, with the agent's access token as the password.",
        route: None,
    };
    vec![
        door("/mcp/{org}", "Model Context Protocol.", "This is how agents reach every operation.", || {
            post(model_context)
        }),
        door(
            "/api/v1/{org}/follow",
            "What happens, as it happens, for keeping a page current.",
            "Follow a resource with subscriptions/listen.",
            || get(follow),
        ),
        door("/api/catalog", "Every operation and event.", "tools/list and resources/templates/list.", || {
            get(|State(s): State<Shared>| async move { Json(catalog::catalog(s.engine.registry())) })
        }),
        door(
            "/files/{org}",
            "Takes a file of any size.",
            "files_put for up to 2 MB. For more, this same address with the agent's access token.",
            crate::files::uploads,
        ),
        door(
            "/files/{org}/{file}",
            "Gives a file, or a part of it.",
            "files_get for up to 2 MB. For more, this same address with the agent's access token.",
            crate::files::downloads,
        ),
        door(
            "/sign-in/{org}",
            "Signs a person in, in their browser.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(sign_in),
        ),
        door(
            "/sign-out",
            "Forgets the browser's sign-in.",
            "Nothing to do: an agent is not signed in between requests.",
            || post(|| async { with_cookie(json!({}), "", 0) }),
        ),
        git("/git/{org}/{repo}/info/refs"),
        git("/git/{org}/{repo}/git-upload-pack"),
        git("/git/{org}/{repo}/git-receive-pack"),
    ]
}

/// The page may load from and talk to this server only, so the list of routes is all it can use.
const PAGE_MAY: &str = "default-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// Everything the server answers. A new address that is not an operation goes in [`doors`].
pub fn router(engine: Arc<Engine>, web: Option<&FilePath>) -> Router {
    router_at(engine, Arc::new(crate::now), web)
}
/// The same with a time of the caller's choosing.
pub fn router_at(engine: Arc<Engine>, clock: Clock, web: Option<&FilePath>) -> Router {
    let mut r = Router::new().route(OPERATIONS, post(run));
    for d in doors() {
        if let Some(route) = d.route {
            r = r.route(d.path, route());
        }
    }
    // A route that takes more says so itself.
    let r = r.layer(DefaultBodyLimit::max(4 << 20)).with_state(Shared { engine, clock });
    let r = match web {
        // Addresses inside the web app are its own to understand.
        Some(dir) => r.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(dir.join("index.html")))),
        None => r,
    };
    // A file sets a stricter policy of its own.
    let always = |name, value| SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value));
    r.layer(always(header::CONTENT_SECURITY_POLICY, PAGE_MAY))
        .layer(always(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(always(header::REFERRER_POLICY, "same-origin"))
}

pub(crate) fn fault(f: Fault) -> Response {
    let (status, body) = match f {
        Fault::Refused(r) => {
            let status = match r.code {
                RefusalCode::NotFound => StatusCode::NOT_FOUND,
                RefusalCode::Forbidden | RefusalCode::NeedsPerson => StatusCode::FORBIDDEN,
                RefusalCode::Invalid => StatusCode::BAD_REQUEST,
                RefusalCode::Conflict | RefusalCode::KeyReused => StatusCode::CONFLICT,
                RefusalCode::Stale => StatusCode::PRECONDITION_FAILED,
                RefusalCode::SignIn => StatusCode::UNAUTHORIZED,
            };
            (status, refused(&r))
        }
        Fault::Store(e) => {
            eprintln!("storage: {e:?}");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                json!({ "code": "unavailable", "try_again": "with_the_same_key", "message": "Plumbline cannot reach its storage. Try again with the same key." }),
            )
        }
        Fault::Broken(e) => {
            eprintln!("defect: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "code": "broken", "try_again": "no", "message": "Something is wrong inside Plumbline. Trying again will not help." }),
            )
        }
    };
    (status, Json(body)).into_response()
}

/// A refusal as every route writes it: what is wrong, what to do, and whether trying again can
/// help (MCP-8).
pub fn refused(r: &Refusal) -> Value {
    let mut out = json!(r);
    out["try_again"] = match r.code {
        RefusalCode::NotFound | RefusalCode::Forbidden | RefusalCode::NeedsPerson => "no",
        RefusalCode::Invalid | RefusalCode::KeyReused | RefusalCode::Stale | RefusalCode::SignIn => "after_a_change",
        RefusalCode::Conflict => "later",
    }
    .into();
    out
}

/// Runs blocking work away from the threads that serve connections.
pub(crate) async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, Fault> + Send + 'static) -> Result<T, Fault> {
    tokio::task::spawn_blocking(f).await.unwrap_or_else(|e| Err(Fault::Broken(e.to_string())))
}

pub(crate) fn text<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get(name).and_then(|v| v.to_str().ok())
}

pub(crate) async fn who(s: &Shared, org: &str, h: &HeaderMap, bearer_route: &'static str) -> Result<Actor, Fault> {
    let bearer = text(h, "authorization").and_then(|v| v.strip_prefix("Bearer "));
    let cookie = text(h, "cookie")
        .into_iter()
        .flat_map(|c| c.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('=')?.split_once('.'))
        .filter(|(o, _)| *o == org);
    let (secret, route) = match (bearer, cookie) {
        (Some(b), _) => (b.to_owned(), bearer_route),
        (None, Some((_, c))) => (c.to_owned(), "web"),
        (None, None) => return Ok(Actor::nobody(bearer_route)),
    };
    let (e, org, now) = (s.engine.clone(), org.to_owned(), s.now());
    work(move || e.sign_in(&org, &secret, route, now)).await
}

async fn run(
    State(s): State<Shared>,
    Path((org, op)): Path<(String, String)>,
    h: HeaderMap,
    Json(input): Json<Value>,
) -> Response {
    let expect = match text(&h, "expect-version")
        .map(|v| v.rsplit_once('@').and_then(|(s, n)| Some((s.to_owned(), n.parse().ok()?))))
    {
        Some(None) => return fault(Fault::invalid("Expect-Version is written subject@version.")),
        given => given.flatten(),
    };
    let route = if text(&h, "client") == Some("cli") { "cli" } else { "api" };
    let actor = match who(&s, &org, &h, route).await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    let request = Request {
        actor,
        op,
        input,
        key: text(&h, "idempotency-key").map(Into::into),
        expect,
        preview: text(&h, "preview") == Some("true"),
    };
    let now = s.now();
    match work(move || s.engine.run(&org, request, now)).await {
        Ok(r) => Json(json!({ "seq": r.seq, "output": r.output, "events": r.events, "repeated": r.repeated }))
            .into_response(),
        Err(f) => fault(f),
    }
}

#[derive(Deserialize)]
struct After {
    /// The end of the log, if left out.
    after: Option<u64>,
}
async fn follow(State(s): State<Shared>, Path(org): Path<String>, Query(q): Query<After>, h: HeaderMap) -> Response {
    let mut actor = match who(&s, &org, &h, "api").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    // A browser that reconnects says what it saw last.
    let from = text(&h, "last-event-id").and_then(|v| v.parse().ok()).or(q.after);
    let (engine, realm, a, now) = (s.engine.clone(), org.clone(), actor.clone(), s.now());
    let end = work(move || Ok(engine.look(&realm, a, now, |_| Ok(()))?.1));
    let mut after = match (from, end.await) {
        (Some(n), _) | (None, Ok(n)) => n,
        (None, Err(f)) => return fault(f),
    };
    let (send, receive) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(64);
    tokio::spawn(async move {
        loop {
            // Whether they are still signed in is checked again each time, as access is.
            match who(&s, &org, &h, "api").await {
                Ok(a) => actor = a,
                Err(Fault::Store(_)) => {}
                Err(_) => return,
            }
            let (engine, realm, a, now) = (s.engine.clone(), org.clone(), actor.clone(), s.now());
            if let Ok((seen, at)) = work(move || Ok(engine.look(&realm, a, now, |v| v.events(after, 200))?.0)).await {
                let full = at >= after + 200;
                for happened in seen {
                    let event = Event::default().id(happened.seq.to_string()).data(json!(happened).to_string());
                    if send.send(Ok(event)).await.is_err() {
                        return;
                    }
                }
                after = at;
                if full {
                    continue;
                }
            }
            tokio::select! {
                () = tokio::time::sleep(Duration::from_millis(250)) => {}
                () = send.closed() => return,
            }
        }
    });
    Sse::new(ReceiverStream::new(receive)).keep_alive(KeepAlive::default()).into_response()
}

#[derive(Deserialize)]
struct Areas {
    #[serde(default)]
    areas: String,
}
async fn model_context(
    State(s): State<Shared>,
    Path(org): Path<String>,
    Query(q): Query<Areas>,
    h: HeaderMap,
    Json(message): Json<Value>,
) -> Response {
    if let Err(e) = mcp::headers_agree(&message, |name| text(&h, name)) {
        return (StatusCode::BAD_REQUEST, Json(e)).into_response();
    }
    let actor = match who(&s, &org, &h, "mcp").await {
        Ok(a) if !a.member.is_empty() => a,
        Ok(_) => {
            let mut r = fault(Fault::refuse(RefusalCode::SignIn, "Connect with an access token."));
            r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
            return r;
        }
        Err(f) => return fault(f),
    };
    let areas = q.areas.split(',').filter(|a| !a.is_empty()).map(Into::into).collect();
    let now = s.now();
    let answer =
        work(move || Ok(mcp::answer(&mcp::Caller { engine: &s.engine, realm: &org, actor, areas, now }, &message)));
    match answer.await {
        Ok(Some(a)) => Json(a).into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(f) => fault(f),
    }
}

#[derive(Deserialize)]
struct SignIn {
    token: String,
}
async fn sign_in(State(s): State<Shared>, Path(org): Path<String>, Json(i): Json<SignIn>) -> Response {
    let (secret, realm, now) = (i.token.clone(), org.clone(), s.now());
    match work(move || s.engine.sign_in(&realm, &secret, "web", now)).await {
        Ok(_) => with_cookie(json!({}), &format!("{org}.{}", i.token), 60 * 60 * 24 * 30),
        Err(f) => fault(f),
    }
}

/// The page itself cannot read the cookie, and other sites cannot make the browser send it.
fn with_cookie(body: Value, value: &str, seconds: u32) -> Response {
    let cookie = format!("{COOKIE}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={seconds}");
    match HeaderValue::from_str(&cookie) {
        Ok(v) => {
            let mut r = Response::new(Body::from(body.to_string()));
            r.headers_mut().insert(header::SET_COOKIE, v);
            r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
            r
        }
        Err(_) => fault(Fault::invalid("That is not an access token.")),
    }
}
