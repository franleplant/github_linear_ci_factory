//! Git over HTTPS (CODE-1): `git clone https://…/git/{organization}/{repository}`.
//!
//! Signing in uses an access token as the password, with any user name. Public repositories can be
//! read without one.

use crate::files::body_of;
use crate::http::{fault, text};
use crate::now;
use axum::Router;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use flate2::read::GzDecoder;
use githost::{Host, Trouble};
use kernel::op::RefusalCode;
use kernel::{Actor, Engine, Fault};
use serde::Deserialize;
use std::io::{self, Read, Write};
use std::sync::Arc;
use tokio::sync::{Semaphore, mpsc};
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::io::{StreamReader, SyncIoBridge};

struct Shared {
    host: Arc<Host>,
    engine: Arc<Engine>,
    /// Each fetch and push runs programs, so only so many go on at once. The rest wait.
    room: Arc<Semaphore>,
}
type Site = Arc<Shared>;
const AT_ONCE: usize = 64;

pub fn routes(engine: Arc<Engine>, host: Arc<Host>) -> Router {
    Router::new()
        .route("/git/{org}/{repo}/info/refs", get(offer))
        .route("/git/{org}/{repo}/git-upload-pack", post(fetch))
        .route("/git/{org}/{repo}/git-receive-pack", post(push))
        // Each side checks how much it takes as it arrives.
        .layer(DefaultBodyLimit::disable())
        .with_state(Arc::new(Shared { host, engine, room: Arc::new(Semaphore::new(AT_ONCE)) }))
}

pub(crate) fn who(e: &Engine, org: &str, h: &HeaderMap) -> Result<Actor, Fault> {
    let Some(given) = text(h, "authorization") else { return Ok(Actor::nobody("git")) };
    let secret = match given.split_once(' ') {
        Some((k, token)) if k.eq_ignore_ascii_case("bearer") => token.trim().to_owned(),
        Some((k, both)) if k.eq_ignore_ascii_case("basic") => {
            let both = STANDARD.decode(both.trim()).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
            let (name, password) = both.split_once(':').unwrap_or((&both, ""));
            // Some tools put the token where the name goes.
            if password.is_empty() || password == "x-oauth-basic" { name.to_owned() } else { password.to_owned() }
        }
        _ => String::new(),
    };
    e.sign_in(org, &secret, "git", now())
}

/// A refusal as Git shows it: the status, and the words. Git only asks for a password after 401,
/// so someone who has not signed in is told to, whether or not there is such a repository.
fn refuse(e: Trouble, signed_in: bool) -> Response {
    let f = match e {
        Trouble::Fault(f) => f,
        Trouble::Moved(org, name) => {
            Fault::conflict(format!("This repository is now {name} in the organization {org}: /git/{org}/{name}.git"))
        }
        Trouble::Broken(e) => Fault::Broken(e),
    };
    if let Fault::Refused(r) = &f {
        let sign_in = !signed_in && r.code == RefusalCode::NotFound || r.code == RefusalCode::SignIn;
        if sign_in {
            let how = [(header::WWW_AUTHENTICATE, "Basic realm=\"Plumbline\", charset=\"UTF-8\"")];
            return (StatusCode::UNAUTHORIZED, how, "Sign in with an access token as the password.\n").into_response();
        }
        let mut response = fault(f.clone());
        *response.body_mut() = Body::from(format!("{}\n", r.message));
        response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
        return response;
    }
    fault(f)
}

#[derive(Deserialize)]
struct Offer {
    service: String,
}
async fn offer(
    State(s): State<Site>,
    Path((org, repo)): Path<(String, String)>,
    Query(q): Query<Offer>,
    h: HeaderMap,
) -> Response {
    let push = match q.service.as_str() {
        "git-receive-pack" => true,
        "git-upload-pack" => false,
        _ => return fault(Fault::invalid("There is no such Git service.")),
    };
    let protocol = text(&h, "git-protocol").map(str::to_owned);
    let signed_in = h.contains_key("authorization");
    let answer = tokio::task::spawn_blocking(move || {
        let actor = who(&s.engine, &org, &h)?;
        let r = s.host.open(&org, &repo, actor, push, now())?;
        let mut out = Vec::new();
        if push {
            r.offer_push(true, &mut out)?
        } else {
            r.offer_fetch(protocol.as_deref(), &mut out)?
        }
        Ok::<_, Trouble>(out)
    });
    match answer.await {
        Ok(Ok(out)) => reply(Body::from(out), &format!("application/x-{}-advertisement", q.service)),
        // Git goes on with the new address for the rest of what it does.
        Ok(Err(Trouble::Moved(org, name))) => {
            let to = format!("/git/{org}/{name}.git/info/refs?service={}", q.service);
            (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, to)]).into_response()
        }
        Ok(Err(e)) => refuse(e, signed_in),
        Err(e) => fault(Fault::Broken(e.to_string())),
    }
}

fn reply(body: Body, media: &str) -> Response {
    ([(header::CONTENT_TYPE, media.to_owned()), (header::CACHE_CONTROL, "no-cache".into())], body).into_response()
}

/// Passes on what is written, piece by piece, to a response on its way out.
struct Outward(mpsc::Sender<io::Result<Vec<u8>>>);
impl Write for Outward {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.blocking_send(Ok(bytes.to_vec())).map_err(|_| io::ErrorKind::BrokenPipe)?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

async fn fetch(State(s): State<Site>, Path(at): Path<(String, String)>, h: HeaderMap, r: Request) -> Response {
    talk(s, at, h, r, false).await
}
async fn push(State(s): State<Site>, Path(at): Path<(String, String)>, h: HeaderMap, r: Request) -> Response {
    talk(s, at, h, r, true).await
}
async fn talk(s: Site, (org, repo): (String, String), h: HeaderMap, r: Request, push: bool) -> Response {
    let signed_in = h.contains_key("authorization");
    let Ok(room) = Arc::clone(&s.room).acquire_owned().await else {
        return fault(Fault::Broken("the server is stopping".into()));
    };
    let packed = text(&h, "content-encoding") == Some("gzip");
    let protocol = text(&h, "git-protocol").map(str::to_owned);
    let body = SyncIoBridge::new(StreamReader::new(body_of(r)));
    let (send, receive) = mpsc::channel(8);
    // Says once whether there will be an answer to pass on, before any of it.
    let (opened, wait) = tokio::sync::oneshot::channel();
    tokio::task::spawn_blocking(move || {
        let _room = room;
        let open = || {
            let actor = who(&s.engine, &org, &h)?;
            s.host.open(&org, &repo, actor, push, now())
        };
        let r = match open() {
            Ok(r) => r,
            Err(e) => {
                let _ = opened.send(Err(e));
                return;
            }
        };
        let _ = opened.send(Ok(()));
        let body: Box<dyn Read + Send> = if packed { Box::new(GzDecoder::new(body)) } else { Box::new(body) };
        let mut to = io::BufWriter::with_capacity(1 << 16, Outward(send.clone()));
        let done = if push { r.push(true, body, &mut to) } else { r.fetch(protocol.as_deref(), true, body, &mut to) };
        if let Err(e) = done.and_then(|()| Ok(to.flush()?)) {
            // Ends the response in a way that the client can tell from a complete one.
            let _ = send.blocking_send(Err(io::Error::other(format!("{e:?}"))));
        }
    });
    let service = if push { "git-receive-pack" } else { "git-upload-pack" };
    match wait.await {
        Ok(Ok(())) => {
            reply(Body::from_stream(ReceiverStream::new(receive)), &format!("application/x-{service}-result"))
        }
        Ok(Err(e)) => refuse(e, signed_in),
        Err(e) => fault(Fault::Broken(e.to_string())),
    }
}
