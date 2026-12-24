//! Routes. [`doors`] lists every one, each with what an agent uses in its place, and the parity page
//! shows that list. There is no other way to add a route, so nothing the screen can reach is
//! missing from it (G15, MCP-2).
//!
//! - `POST /api/v1/{org}/{operation}`: any operation. The body is its input. `Idempotency-Key`,
//!   `Expect-Version: subject@version` and `Preview: true` say how.

use crate::live::Live;
use crate::pages::{Asking, Pages};
use crate::who::{who, who_runs};
use crate::{Clock, auth, catalog, describe, follow, mcp, oauth, proofs, scim, sso};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, get, post};
use axum::{Json, Router};
use kernel::op::RefusalCode;
use kernel::{Actor, Engine, Fault, Refusal, Request};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path as FilePath;
use std::sync::Arc;
use tower_http::compression::predicate::{Predicate, SizeAbove};
use tower_http::compression::{CompressionLayer, CompressionLevel};
use tower_http::services::fs::ServeFileSystemResponseBody;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::{SetResponseHeader, SetResponseHeaderLayer};

/// The page that shows a repository's own view of evidence. The web app puts it in a frame.
const FRAME: &str = "frame.html";
/// What a view that others wrote may do there: run what it brought along, as nobody, and nothing over
/// the network. It cannot leave with what it was given either, since [`PAGE_MAY`] limits its frame.
const FRAME_MAY: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' blob:; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; font-src data:; worker-src blob:; form-action 'none'; base-uri 'none'; frame-ancestors 'self'";

/// What every route is given.
#[derive(Clone)]
pub struct Shared {
    pub engine: Arc<Engine>,
    pub clock: Clock,
    /// Where people reach this server, such as `https://plumbline.example.com`. Set with
    /// `PUBLIC_URL`. Without it, requests say.
    pub public: Option<String>,
    pub(crate) live: Arc<Live>,
    pub(crate) pages: Arc<Pages>,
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
    pub(crate) fn address(&self, h: &HeaderMap) -> String {
        self.public.clone().unwrap_or_else(|| format!("http://{}", text(h, "host").unwrap_or("localhost")))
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

impl Door {
    pub(crate) fn new(
        path: &'static str,
        what: &'static str,
        instead: &'static str,
        route: fn() -> MethodRouter<Shared>,
    ) -> Self {
        Door { path, what, instead, route: Some(route) }
    }
}

pub const OPERATIONS: &str = "/api/v1/{org}/{op}";

/// Every route apart from [`OPERATIONS`] and the web app's own files.
pub fn doors() -> Vec<Door> {
    let git = |path| Door {
        path,
        what: "Git over HTTPS, for git clone, fetch and push.",
        instead: "This same address, with the agent's access token as the password.",
        route: None,
    };
    let mut all = vec![
        Door::new("/mcp/{org}", "Model Context Protocol.", "This is how agents reach every operation.", || {
            post(model_context)
        }),
        Door::new(
            "/api/v1/{org}/follow",
            "What happens, as it happens, for keeping a page current.",
            "Follow a resource with subscriptions/listen.",
            || get(follow::follow),
        ),
        Door::new("/api/catalog", "Every operation and event.", "tools/list and resources/templates/list.", || {
            get(|State(s): State<Shared>| async move { Json(catalog::catalog(s.engine.registry())) })
        }),
        Door::new(
            "/api/catalog/{area}",
            "The operations of one area, for a program that carries out one command.",
            "tools/list with the areas it wants in the address.",
            || {
                get(|State(s): State<Shared>, Path(area): Path<String>| async move {
                    Json(catalog::area(s.engine.registry(), &area))
                })
            },
        ),
        Door::new(
            "/api/openapi.json",
            "The HTTP API in the form that tools for programmers read.",
            "tools/list, which describes the same operations.",
            || {
                get(|State(s): State<Shared>, h: HeaderMap| async move {
                    Json(describe::openapi(s.engine.registry(), &s.address(&h)))
                })
            },
        ),
        Door::new(
            "/files/{org}",
            "Takes a file of any size.",
            "files_put for up to 2 MB. For more, this same address with the agent's access token.",
            crate::files::uploads,
        ),
        Door::new(
            "/files/{org}/{file}",
            "Gives a file, or a part of it.",
            "files_get for up to 2 MB. For more, this same address with the agent's access token.",
            crate::files::downloads,
        ),
        Door::new(
            "/exports/{org}/{export}",
            "Gives an export as one archive, or a part of it.",
            "This same address with the access token of whoever asked for the export. exports_get says when it is ready.",
            crate::files::exports,
        ),
        Door::new(
            "/unpushed/{org}/{workbench}",
            "Gives whoever opened a workbench what they had not pushed from it, as a Git bundle.",
            "Agents open no workbenches, so there is nothing for them here.",
            crate::files::from_workbenches,
        ),
        Door::new(
            "/raw/{org}/{repo}/{*path}",
            "Gives a file as it is in a repository.",
            "code_file, or this same address with the agent's access token.",
            crate::files::in_repositories,
        ),
        Door::new(
            "/hooks/{org}/{workflow}/{name}",
            "Another service starts a workflow with a web request it signs.",
            "Start the workflow yourself with runs_start. This is for services that can only send web requests.",
            || post(hook),
        ),
        Door::new(
            "/connections/{org}/{connection}",
            "A connected service says that something happened there. It signs what it sends.",
            "Only the service itself can sign it. An agent reads what arrived with connections_get.",
            || post(outside),
        ),
        Door::new(
            "/machines/{org}/files",
            "A machine keeps a file or cache of the step it is running.",
            "Only a machine that holds the step can use it, with its own key. An agent reads what was kept from the run.",
            crate::machines::keeping,
        ),
        Door::new(
            "/machines/{org}/files/{file}",
            "A machine gets a file or cache that its step uses.",
            "Only a machine that holds the step can use it, with its own key. An agent reads what was kept from the run.",
            crate::machines::fetching,
        ),
        Door::new(
            "/.well-known/oauth-protected-resource/mcp/{org}",
            "Tells a program where to ask for access.",
            "The same: programs read it by themselves.",
            oauth::resource,
        ),
        Door::new(
            "/.well-known/oauth-authorization-server/oauth/{org}",
            "Tells a program how to ask for access.",
            "The same: programs read it by themselves.",
            oauth::server,
        ),
        Door::new(
            "/proofs/{organization}/.well-known/openid-configuration",
            "Tells another service how to check who a step of a workflow is.",
            "The same: such services read it by themselves. workflows_proofs says what to enter there.",
            proofs::about,
        ),
        Door::new(
            "/proofs/{organization}/keys",
            "The public keys with which another service checks who a step of a workflow is.",
            "The same: such services read it by themselves.",
            proofs::keys,
        ),
        Door::new(
            "/oauth/{org}/authorize",
            "Takes a person to the page where they decide about a program.",
            "programs_review and programs_approve do what that page does.",
            oauth::authorize,
        ),
        Door::new(
            "/oauth/{org}/token",
            "Gives a connected program its next access token.",
            "The same: programs use it by themselves.",
            oauth::token,
        ),
        Door::new(
            "/oauth/{org}/register",
            "Registers a program that has no page about itself.",
            "The same: programs use it by themselves.",
            oauth::register,
        ),
        Door::new(
            "/oauth/{org}/revoke",
            "Lets a program give up its access.",
            "The same, or programs_remove.",
            oauth::revoke,
        ),
        git("/git/{org}/{repo}/info/refs"),
        git("/git/{org}/{repo}/git-upload-pack"),
        git("/git/{org}/{repo}/git-receive-pack"),
    ];
    all.extend([auth::doors(), sso::doors(), scim::doors(), crate::doors::routes()].into_iter().flatten());
    all
}

/// The page may load from and talk to this server only, so the list of routes is all it can use.
const PAGE_MAY: &str = "default-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// Everything the server answers. A new address that is not an operation goes in [`doors`].
pub fn router(engine: Arc<Engine>, web: Option<&FilePath>) -> Router {
    router_at(engine, Arc::new(crate::now), web)
}
/// The same with a time of the caller's choosing.
pub fn router_at(engine: Arc<Engine>, clock: Clock, web: Option<&FilePath>) -> Router {
    let public = std::env::var("PUBLIC_URL").ok().map(|u| u.trim_end_matches('/').to_owned()).filter(|u| !u.is_empty());
    let mut r = Router::new().route(OPERATIONS, post(run));
    for d in doors() {
        if let Some(route) = d.route {
            r = r.route(d.path, route());
        }
    }
    // A route that takes more says so itself.
    let live = Live::new(Arc::clone(&engine), Arc::clone(&clock));
    let pages = Pages::new(Arc::clone(&engine), Arc::clone(&clock));
    let r = r.layer(DefaultBodyLimit::max(4 << 20)).with_state(Shared { engine, clock, public, live, pages });
    let r = match web {
        // Addresses inside the web app are its own to understand.
        Some(dir) => {
            let files = ServeDir::new(dir).fallback(ServeFile::new(dir.join("index.html")));
            let limits = HeaderValue::from_static(FRAME_MAY);
            let frame =
                SetResponseHeader::overriding(ServeFile::new(dir.join(FRAME)), header::CONTENT_SECURITY_POLICY, limits);
            // Their names change with what is in them, so a browser never has to ask for one again.
            let forever = SetResponseHeader::overriding(
                ServeDir::new(dir.join("assets")),
                header::CACHE_CONTROL,
                |r: &axum::http::Response<ServeFileSystemResponseBody>| {
                    r.status().is_success().then(|| HeaderValue::from_static("public, max-age=31536000, immutable"))
                },
            );
            r.route_service(&format!("/{FRAME}"), frame).nest_service("/assets", forever).fallback_service(files)
        }
        None => r,
    };
    // What is sent piece by piece as it happens is not text in this sense, and pictures and packed
    // files would only take time.
    let text = |_: StatusCode, _: axum::http::Version, headers: &HeaderMap, _: &axum::http::Extensions| {
        let kind = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default();
        ["application/json", "text/html", "text/css", "text/javascript", "application/javascript"]
            .iter()
            .any(|k| kind.starts_with(k))
    };
    let smaller = CompressionLayer::new().quality(CompressionLevel::Fastest);
    let r = r.layer(smaller.compress_when(SizeAbove::new(1024).and(text)));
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

/// Where a person sees exactly what is asked and confirms it (MCP-3): in the organization, or for
/// what concerns their account, in none. What is asked is after the `#`, which browsers do not
/// send, so it is in no server's log.
pub fn confirm_link(address: &str, org: Option<&str>, op: &str, input: &Value, key: Option<&str>) -> String {
    use base64::Engine as _;
    let asked = json!({ "input": input, "key": key }).to_string();
    let asked = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(asked);
    format!("{address}/{}/confirm/{op}#{asked}", org.unwrap_or("account"))
}

/// Runs blocking work away from the threads that serve connections.
pub(crate) async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, Fault> + Send + 'static) -> Result<T, Fault> {
    tokio::task::spawn_blocking(f).await.unwrap_or_else(|e| Err(Fault::Broken(e.to_string())))
}

/// How many commands wait for their turn on a thread. All commands of an organization are carried out
/// one after the other, so hundreds can wait at once. There are 512 threads for blocking work, and
/// the rest is for everything else, so that reading never waits for changes (QUAL-1).
static CHANGES: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(384);

/// The same as [`work`] for a command, if `changes`. The others wait without a thread, in order.
async fn work_if<T: Send + 'static>(
    changes: bool,
    f: impl FnOnce() -> Result<T, Fault> + Send + 'static,
) -> Result<T, Fault> {
    let _turn = if changes { CHANGES.acquire().await.ok() } else { None };
    work(f).await
}

pub(crate) fn text<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get(name).and_then(|v| v.to_str().ok())
}

/// What a page says about itself when it reads something. See [`crate::pages`].
fn asking(h: &HeaderMap) -> Option<Asking> {
    let shows = text(h, "shows").unwrap_or_default().split(',').filter_map(|n| n.parse().ok()).collect();
    let turn = text(h, "turn")?.parse().ok()?;
    Some(Asking { page: text(h, "page")?.to_owned(), number: text(h, "question")?.parse().ok()?, shows, turn })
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
    let end = describe::leaving().into_iter().find(|l| l.op == op);
    let route = if text(&h, "client") == Some("cli") { "cli" } else { "api" };
    // For whoever cannot confirm it from where they are.
    let key = text(&h, "idempotency-key");
    let org_shown = s.engine.registry().ops.get(op.as_str()).filter(|o| !o.personal).map(|_| org.as_str());
    let link = confirm_link(&s.address(&h), org_shown, &op, &input, key);
    let (org, mut actor) = match who_runs(&s, &org, &h, &op, route).await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    if let Some(asking) = asking(&h).filter(|_| s.registry().ops.get(op.as_str()).is_some_and(|o| o.is_query())) {
        let (s, org, op, input, actor) = (s.clone(), org.clone(), op.clone(), input.clone(), actor.clone());
        let answer = work(move || Ok(s.pages.answer(&org, &actor, &asking, &op, &input))).await;
        match answer {
            Ok(None) => {}
            Ok(Some(Ok(a))) => return Json(a).into_response(),
            Ok(Some(Err(f))) | Err(f) => return fault(f),
        }
    }
    if let Some(id) = text(&h, "suggestion").map(str::to_owned) {
        let (s, org, who, op, input) = (s.clone(), org.clone(), actor.clone(), op.clone(), input.clone());
        let same = {
            let id = id.clone();
            work(move || s.engine.look(&org, who, s.now(), |v| find::suggest::check(v, &id, &op, &input))).await
        };
        match same {
            Ok(_) => actor.suggested = Some(id),
            Err(f) => return fault(f),
        }
    }
    let request = Request {
        actor,
        op,
        input,
        key: text(&h, "idempotency-key").map(Into::into),
        expect,
        preview: text(&h, "preview") == Some("true"),
    };
    let now = s.now();
    let page = text(&h, "page").filter(|_| !request.preview).map(|p| (p.to_owned(), request.actor.clone()));
    let (engine, realm) = (Arc::clone(&s.engine), org.clone());
    let changes = s.registry().ops.get(request.op.as_str()).is_some_and(|o| !o.is_query());
    match work_if(changes, move || engine.run(&realm, request, now)).await {
        Ok(r) => {
            let mut said = json!({ "seq": r.seq, "output": r.output, "events": r.events, "repeated": r.repeated });
            if page.is_some_and(|(page, who)| s.pages.acted(&org, &who, &page, r.seq)) {
                said["sends"] = json!(true);
            }
            going(end.as_ref(), Json(said).into_response())
        }
        Err(Fault::Refused(r)) if r.code == RefusalCode::NeedsPerson => {
            let mut said = refused(&r);
            said["link"] = json!(link);
            (StatusCode::FORBIDDEN, Json(said)).into_response()
        }
        Err(f) => going(end.as_ref(), fault(f)),
    }
}
/// Says in the answer that this operation will end (RFC 9745 and RFC 8594).
fn going(end: Option<&describe::Leaving>, mut r: Response) -> Response {
    let Some(l) = end else { return r };
    let help = "</api/openapi.json>; rel=\"deprecation\"";
    for (name, value) in [
        ("deprecation", format!("@{}", l.said / 1000)),
        ("sunset", describe::http_date(l.until)),
        ("link", help.into()),
    ] {
        if let Ok(value) = HeaderValue::from_str(&value) {
            r.headers_mut().insert(name, value);
        }
    }
    r
}

async fn hook(
    State(s): State<Shared>,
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
    match work_if(true, move || s.run(&org, request, s.now())).await {
        Ok(r) => (StatusCode::ACCEPTED, Json(r.output)).into_response(),
        Err(f) => fault(f),
    }
}

async fn outside(
    State(s): State<Shared>,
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
    match work_if(true, move || s.run(&org, request, s.now())).await {
        // Slack only accepts an address that says back what it was asked.
        Ok(r) => Json(r.output).into_response(),
        Err(f) => fault(f),
    }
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
    if let Err(f) = same_origin(&s, &h) {
        return f;
    }
    if let Err(e) = mcp::headers_agree(&message, |name| text(&h, name)) {
        return (StatusCode::BAD_REQUEST, Json(e)).into_response();
    }
    // Never the browser's cookie, which another page could make it send.
    let mut bearer = HeaderMap::new();
    bearer.extend(h.get(header::AUTHORIZATION).map(|v| (header::AUTHORIZATION, v.clone())));
    let actor = match who(&s, &org, &bearer, "mcp").await {
        Ok(a) if !a.member.is_empty() => a,
        Ok(_) => {
            let first =
                "Connect first. Programs that know MCP ask their person by themselves. An access token works too.";
            return sign_in_first(
                Fault::refuse(RefusalCode::SignIn, first),
                &oauth::challenge(&s.address(&h), &org, false),
            );
        }
        Err(f) => return sign_in_first(f, &oauth::challenge(&s.address(&h), &org, true)),
    };
    let areas = q.areas.split(',').filter(|a| !a.is_empty()).map(Into::into).collect();
    let address = s.address(&h);
    if message["method"] == "subscriptions/listen" && mcp::is_newer(&message) {
        return follow::listen(s, org, bearer, address, message).await;
    }
    let (now, newer) = (s.now(), mcp::is_newer(&message));
    let answer = work_if(mcp::changes(s.registry(), &message), move || {
        let caller = mcp::Caller { engine: &s, realm: &org, actor, areas, address: &address, now };
        Ok(mcp::answer(&caller, &message))
    });
    match answer.await {
        Ok(Some(a)) => {
            let status = match a["error"]["code"].as_i64() {
                Some(-32601) if newer => StatusCode::NOT_FOUND,
                _ => StatusCode::OK,
            };
            (status, Json(a)).into_response()
        }
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(f) => fault(f),
    }
}

/// A page from somewhere else may not use this through a visitor's browser.
fn same_origin(s: &Shared, h: &HeaderMap) -> Result<(), Response> {
    let Some(origin) = text(h, "origin") else { return Ok(()) };
    let local = |o: &str| {
        let host = o.split_once("://").map_or(o, |(_, h)| h);
        let name = host.rsplit_once(':').map_or(host, |(n, _)| n);
        ["localhost", "127.0.0.1", "[::1]"].contains(&name)
    };
    let fine = match &s.public {
        // One's own machine has several names.
        Some(public) => origin == public || (local(public) && local(origin)),
        // Without a public address, this is a server for whoever is at this machine.
        None => local(origin),
    };
    if fine {
        Ok(())
    } else {
        Err((
            StatusCode::FORBIDDEN,
            Json(
                json!({ "jsonrpc": "2.0", "error": { "code": -32000, "message": "This page may not connect here." } }),
            ),
        )
            .into_response())
    }
}

/// Says how to sign in, along with what is wrong.
fn sign_in_first(f: Fault, how: &str) -> Response {
    let sign_in = matches!(&f, Fault::Refused(r) if r.code == RefusalCode::SignIn);
    let mut r = fault(f);
    if sign_in && let Ok(how) = HeaderValue::from_str(how) {
        r.headers_mut().insert(header::WWW_AUTHENTICATE, how);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_an_operation_that_ends_say_when() {
        let end = describe::Leaving {
            op: "tickets.old".into(),
            said: 1_798_000_000_000,
            until: 1_830_000_000_000,
            instead: "Use tickets.new.".into(),
        };
        let r = going(Some(&end), StatusCode::OK.into_response());
        assert_eq!(r.headers()["deprecation"], "@1798000000");
        assert_eq!(r.headers()["sunset"], "Tue, 28 Dec 2027 13:20:00 GMT");
        assert!(going(None, StatusCode::OK.into_response()).headers().get("sunset").is_none());
    }
}
