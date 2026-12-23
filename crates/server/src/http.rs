//! Routes:
//!
//! - `POST /api/{org}/{operation}`: any operation. The body is its input. `Idempotency-Key`,
//!   `Expect-Version: subject@version` and `Preview: true` say how.
//! - `GET /api/{org}/follow?after=n`: what happens after log position `n`, or from now on, as server-sent events.
//! - `POST /mcp/{org}?areas=a,b`: Model Context Protocol.
//! - `POST /hooks/{org}/{workflow}/{name}`: another service starts a workflow. `X-Signature-256` or
//!   `X-Hub-Signature-256` signs the body, and `X-Request-Id` or `X-GitHub-Delivery` lets a repeat count once.
//! - `POST /connections/{org}/{connection}`: a connected service says that something happened there. It is
//!   let in by the signature that this service uses.
//! - `GET /api/catalog`: every operation and event.
//! - `POST /files/{org}?name=…` with a file as the body, and `GET /files/{org}/{file}`. See [`crate::files`].
//! - `/machines/{org}/files`: files of the steps that machines run. See [`crate::machines`].
//! - `POST /sign-in/{org}` with `{"token": …}` and `POST /sign-out`: the browser's cookie.

use crate::who::{who, who_runs};
use crate::{catalog, mcp, now};
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use kernel::op::RefusalCode;
use kernel::{Actor, Engine, Fault, Request};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::path::Path as FilePath;
use std::sync::Arc;
use std::time::Duration;
use tokio_stream::wrappers::ReceiverStream;
use tower_http::services::{ServeDir, ServeFile};

pub(crate) type Shared = Arc<Engine>;
pub(crate) const COOKIE: &str = "session";

pub fn router(engine: Shared, web: Option<&FilePath>) -> Router {
    let r = Router::new()
        .route("/api/catalog", get(|State(e): State<Shared>| async move { Json(catalog::catalog(e.registry())) }))
        .route("/api/{org}/follow", get(follow))
        .route("/api/{org}/{op}", post(run))
        .route("/hooks/{org}/{workflow}/{name}", post(hook))
        .route("/connections/{org}/{connection}", post(outside))
        .route("/mcp/{org}", post(model_context))
        .route("/sign-in/{org}", post(sign_in))
        .route("/sign-out", post(|| async { with_cookie(json!({}), "", 0) }))
        .layer(DefaultBodyLimit::max(4 << 20))
        .merge(crate::files::routes())
        .merge(crate::auth::routes())
        .merge(crate::sso::routes())
        .merge(crate::scim::routes())
        .merge(crate::machines::routes())
        .with_state(engine);
    match web {
        // Addresses inside the web app are its own to understand.
        Some(dir) => r.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(dir.join("index.html")))),
        None => r,
    }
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
            (status, json!(r))
        }
        Fault::Store(e) => {
            eprintln!("storage: {e:?}");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                json!({ "code": "unavailable", "message": "Plumbline cannot reach its storage. Try again with the same key." }),
            )
        }
        Fault::Broken(e) => {
            eprintln!("defect: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "code": "broken", "message": "Something is wrong inside Plumbline. Trying again will not help." }),
            )
        }
    };
    (status, Json(body)).into_response()
}

/// Runs blocking work away from the threads that serve connections.
pub(crate) async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, Fault> + Send + 'static) -> Result<T, Fault> {
    tokio::task::spawn_blocking(f).await.unwrap_or_else(|e| Err(Fault::Broken(e.to_string())))
}

pub(crate) fn text<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get(name).and_then(|v| v.to_str().ok())
}

async fn run(
    State(e): State<Shared>,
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
    let (org, actor) = match who_runs(&e, &org, &h, &op).await {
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
    match work(move || e.run(&org, request, now())).await {
        Ok(r) => Json(json!({ "seq": r.seq, "output": r.output, "events": r.events, "repeated": r.repeated }))
            .into_response(),
        Err(f) => fault(f),
    }
}

async fn hook(
    State(e): State<Shared>,
    Path((org, workflow, name)): Path<(String, String, String)>,
    h: HeaderMap,
    body: String,
) -> Response {
    let first = |names: [&str; 2]| names.iter().find_map(|n| text(&h, n)).map(str::to_owned);
    let signature = first(["x-signature-256", "x-hub-signature-256"]).unwrap_or_default();
    let key = first(["x-request-id", "x-github-delivery"]).map(|id| format!("{workflow}/{name}/{id}"));
    let request = Request {
        actor: Actor::nobody("hook"),
        op: "workflows.receive".into(),
        input: json!({ "workflow": workflow, "name": name, "body": body, "signature": signature }),
        key,
        expect: None,
        preview: false,
    };
    match work(move || e.run(&org, request, now())).await {
        Ok(r) => (StatusCode::ACCEPTED, Json(r.output)).into_response(),
        Err(f) => fault(f),
    }
}

async fn outside(
    State(e): State<Shared>,
    Path((org, connection)): Path<(String, String)>,
    h: HeaderMap,
    body: String,
) -> Response {
    let headers: BTreeMap<String, String> =
        h.iter().filter_map(|(n, v)| Some((n.as_str().to_owned(), v.to_str().ok()?.to_owned()))).collect();
    let request = Request {
        actor: Actor::nobody("hook"),
        op: "connections.receive".into(),
        input: json!({ "connection": connection, "headers": headers, "body": body }),
        key: None,
        expect: None,
        preview: false,
    };
    match work(move || e.run(&org, request, now())).await {
        // Slack only accepts an address that says back what it was asked.
        Ok(r) => Json(r.output).into_response(),
        Err(f) => fault(f),
    }
}

#[derive(Deserialize)]
struct After {
    /// The end of the log, if left out.
    after: Option<u64>,
}
async fn follow(State(e): State<Shared>, Path(org): Path<String>, Query(q): Query<After>, h: HeaderMap) -> Response {
    let mut actor = match who(&e, &org, &h, "api").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    // A browser that reconnects says what it saw last.
    let from = text(&h, "last-event-id").and_then(|v| v.parse().ok()).or(q.after);
    let (engine, realm, a) = (e.clone(), org.clone(), actor.clone());
    let end = work(move || Ok(engine.look(&realm, a, now(), |_| Ok(()))?.1));
    let mut after = match (from, end.await) {
        (Some(n), _) | (None, Ok(n)) => n,
        (None, Err(f)) => return fault(f),
    };
    let (send, receive) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(64);
    tokio::spawn(async move {
        loop {
            // Whether they are still signed in is checked again each time, as access is.
            match who(&e, &org, &h, "api").await {
                Ok(a) => actor = a,
                Err(Fault::Store(_)) => {}
                Err(_) => return,
            }
            let (engine, realm, a) = (e.clone(), org.clone(), actor.clone());
            if let Ok((seen, at)) = work(move || Ok(engine.look(&realm, a, now(), |v| v.events(after, 200))?.0)).await {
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
    State(e): State<Shared>,
    Path(org): Path<String>,
    Query(q): Query<Areas>,
    h: HeaderMap,
    Json(message): Json<Value>,
) -> Response {
    // The newer version repeats the method and tool in headers, and a mismatch is refused.
    for (header, said) in [("mcp-method", &message["method"]), ("mcp-name", &message["params"]["name"])] {
        if text(&h, header).is_some_and(|v| said.as_str() != Some(v)) {
            let e = json!({ "code": -32020, "message": format!("The {header} header does not match the message.") });
            let body = json!({ "jsonrpc": "2.0", "id": message["id"], "error": e });
            return (StatusCode::BAD_REQUEST, Json(body)).into_response();
        }
    }
    let actor = match who(&e, &org, &h, "mcp").await {
        Ok(a) if !a.member.is_empty() => a,
        Ok(_) => {
            let mut r = fault(Fault::refuse(RefusalCode::SignIn, "Connect with an access token."));
            r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
            return r;
        }
        Err(f) => return fault(f),
    };
    let areas = q.areas.split(',').filter(|a| !a.is_empty()).map(Into::into).collect();
    let answer =
        work(move || Ok(mcp::answer(&mcp::Caller { engine: &e, realm: &org, actor, areas, now: now() }, &message)));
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
async fn sign_in(State(e): State<Shared>, Path(org): Path<String>, Json(i): Json<SignIn>) -> Response {
    let (secret, realm) = (i.token.clone(), org.clone());
    match work(move || e.sign_in(&realm, &secret, "web", now())).await {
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
