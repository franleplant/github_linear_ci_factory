//! Keeping mirrors in step with other Git hosts (CODE-15).
//!
//! The `git` program does the fetching and pushing, but only ever speaks to this process. Here
//! its requests are passed on to the one address that the mirror is for, with the password for
//! it. So `git` cannot be led anywhere else, and no password is written to a file, a command line
//! or a message.

use crate::now;
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, RawQuery, Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use code::gate::Move;
use code::mirror::{self, Direction, Job, Outcome, Seal};
use githost::{Host, Theirs, Trouble};
use kernel::{Actor, Engine, Fault};
use network::ToGit;
use objects::Oid;
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::io::{StreamReader, SyncIoBridge};
use workflows::vault::Vault;

/// How long one server has a mirror to itself. Longer than anything it does takes.
const HOLD: u64 = 2 * 3_600_000;

pub struct Sealed(pub Vault);
impl Seal for Sealed {
    fn seal(&self, purpose: &str, secret: &str) -> Result<String, Fault> {
        self.0.seal(purpose, secret)
    }
    fn open(&self, purpose: &str, sealed: &str) -> Result<String, Fault> {
        self.0.open(purpose, sealed)
    }
}

/// Where requests with one secret name lead for now.
#[derive(Clone)]
struct Way {
    url: String,
    authorization: Option<String>,
    /// Why the last request did not get through, in words for people.
    said: Arc<Mutex<Option<String>>>,
}
type Ways = Arc<Mutex<BTreeMap<String, Way>>>;
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Mirrors {
    engine: Arc<Engine>,
    host: Arc<Host>,
    ways: Ways,
    at: String,
    _runtime: tokio::runtime::Runtime,
}
impl Mirrors {
    pub fn new(engine: Arc<Engine>, host: Arc<Host>, out: ToGit) -> Result<Self, String> {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build();
        let runtime = runtime.map_err(|e| e.to_string())?;
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).map_err(|e| e.to_string())?;
        let at = listener.local_addr().map_err(|e| e.to_string())?.to_string();
        let ways = Ways::default();
        let app = Router::new().route("/{way}/{*rest}", any(pass)).with_state((Arc::clone(&ways), Arc::new(out)));
        runtime.spawn(async { axum::serve(listener, app).await });
        Ok(Mirrors { engine, host, ways, at, _runtime: runtime })
    }

    /// Brings one mirror in step, if any is due.
    pub fn work(&self, realm: &str) -> Result<bool, Fault> {
        let Some(e) = self.engine.take_effect(realm, "code.mirror", "server", HOLD, now())? else { return Ok(false) };
        let look = |v: &kernel::View| mirror::job(v, &e.payload);
        let outcome = match self.engine.look(realm, Actor::nobody("system"), now(), look)?.0 {
            None => Outcome::default(),
            Some(Err(why)) => Outcome { problem: Some(why), ..Outcome::default() },
            Some(Ok(job)) => self.keep(realm, &job)?,
        };
        self.engine.finish_effect(realm, &e, serde_json::to_value(outcome)?, now())?;
        Ok(true)
    }

    fn keep(&self, realm: &str, job: &Job) -> Result<Outcome, Fault> {
        let m = &job.mirror;
        let user = if m.user.is_empty() { "git" } else { &m.user };
        let basic = |s: &String| format!("Basic {}", identity::base64(format!("{user}:{s}").as_bytes()));
        let way = Way { url: m.url.clone(), authorization: job.secret.as_ref().map(basic), said: Arc::default() };
        let (name, _) = crate::front::secret()?;
        lock(&self.ways).insert(name.clone(), way.clone());
        let url = format!("http://{}/{name}/x", self.at);
        let actor = Actor::member(&m.set_by.member, "mirror");
        let done = match m.direction {
            Direction::From => self.fetch(realm, job, actor, &url),
            Direction::To => self.push(realm, job, actor, &url),
        };
        lock(&self.ways).remove(&name);
        let failed = |why: String| Outcome { problem: Some(why), known: m.known.clone(), wanted: m.wanted };
        match done {
            Ok(o) => Ok(o),
            Err(Trouble::Fault(Fault::Store(e))) => Err(Fault::Store(e)),
            Err(Trouble::Fault(Fault::Refused(r))) => Ok(failed(r.message)),
            Err(e) => {
                let said = lock(&way.said).take();
                if said.is_none() {
                    eprintln!("mirror {realm}/{}: {e:?}", m.repo);
                }
                let why = said.unwrap_or_else(|| "Git could not finish. It is tried again.".into());
                Ok(failed(format!("{}: {why}", m.host())))
            }
        }
    }

    fn fetch(&self, realm: &str, job: &Job, actor: Actor, url: &str) -> Result<Outcome, Trouble> {
        /// More would hold up everyone else who changes something.
        const MOVES: usize = 500;
        let m = &job.mirror;
        let r = self.host.open(realm, &m.repo, actor.clone(), true, now())?;
        let Theirs { default, refs } = r.look_there(url)?;
        let mut theirs: BTreeMap<String, Oid> = refs.into_iter().filter(|(name, _)| m.covers(name)).collect();
        let here: BTreeMap<&str, Oid> = r.refs.iter().map(|r| (r.name(), r.target())).collect();
        if m.beside {
            theirs.retain(|name, id| {
                let at = here.get(name.as_str());
                m.number(name).is_some()
                    || m.known.contains_key(name)
                    || match job.other.get(name) {
                        // It began here. What someone added there comes if nothing was added here.
                        Some(was) => was != id && at == Some(was),
                        // One with the same name began on both sides, and stays as it is on both.
                        None => at.is_none() || m.good_at.is_none(),
                    }
            });
        }
        let mut moves = Vec::new();
        // Those that went first, because a name can be a folder in a new one.
        for name in m.known.keys().filter(|n| !theirs.contains_key(*n)) {
            moves.push(Move { name: name.clone(), from: here.get(name.as_str()).copied(), to: None });
        }
        let mut new: Vec<(&String, &Oid)> = theirs
            .iter()
            // The commits of pull requests are under other names here, and nobody else moves those.
            .filter(|(name, id)| {
                m.known.get(*name) != Some(id) || (m.number(name).is_none() && here.get(name.as_str()) != Some(id))
            })
            .collect();
        // The first branch in an empty repository says which one is the main one.
        new.sort_by_key(|(name, _)| Some(*name) != default.as_ref());
        moves.extend(new.iter().map(|(n, id)| Move {
            name: (*n).clone(),
            from: here.get(n.as_str()).copied(),
            to: Some(**id),
        }));
        let mut pack = if moves.is_empty() { None } else { r.bring_from(url, &moves)? };
        let mut left = Vec::new();
        let first = usize::from(r.refs.is_empty() && default.is_some());
        let (alone, rest) = moves.split_at(first.min(moves.len()));
        for some in std::iter::once(alone).chain(rest.chunks(MOVES)).filter(|s| !s.is_empty()) {
            let (job, pack, some) = (job.clone(), pack.take(), some.to_vec());
            let run =
                move |tx: &mut kernel::Tx| Ok(serde_json::to_value(mirror::arrived(tx, &job, pack.clone(), &some)?)?);
            let r = self.engine.act(realm, "code.mirrored", actor.clone(), now(), run)?;
            left.extend(serde_json::from_value::<Vec<(String, String)>>(r.output).map_err(Fault::from)?);
        }
        Ok(Outcome { problem: (!left.is_empty()).then(|| several(&left)), known: BTreeMap::new(), wanted: m.wanted })
    }

    fn push(&self, realm: &str, job: &Job, actor: Actor, url: &str) -> Result<Outcome, Trouble> {
        let m = &job.mirror;
        let r = self.host.open(realm, &m.repo, actor, false, now())?;
        let all = r.refs.iter().filter(|r| m.covers(r.name()) && !(m.beside && job.other.contains_key(r.name())));
        let ours: BTreeMap<String, Oid> = all.map(|r| (r.name().to_owned(), r.target())).collect();
        let sent = r.send_to(url, &ours, &m.known)?;
        let why = |says: &str| {
            let moved = ["stale info", "fetch first", "non-fast-forward", "already exists"];
            if moved.iter().any(|w| says.contains(w)) {
                "it was changed there, and is left as it is. Bring what is there here first, or delete it there"
            } else {
                "the other host refused it. A rule there may protect it"
            }
        };
        let refused: Vec<(String, String)> =
            sent.refused.iter().map(|(n, says)| (n.clone(), format!("{}: {}.", short(n), why(says)))).collect();
        let problem = (!refused.is_empty()).then(|| several(&refused));
        Ok(Outcome { problem, known: sent.known, wanted: m.wanted })
    }
}
fn short(name: &str) -> &str {
    name.trim_start_matches("refs/heads/").trim_start_matches("refs/tags/")
}
/// The first few of what went wrong with branches and tags.
fn several(all: &[(String, String)]) -> String {
    let mut out: Vec<&str> = all.iter().take(3).map(|(_, why)| why.as_str()).collect();
    let more = format!("And {} more like these.", all.len().saturating_sub(3));
    if all.len() > 3 {
        out.push(&more);
    }
    out.join(" ")
}

/// Passes one request of the `git` program on, if it is one of the four that Git makes.
async fn pass(
    State((ways, out)): State<(Ways, Arc<ToGit>)>,
    Path((way, rest)): Path<(String, String)>,
    RawQuery(query): RawQuery,
    method: Method,
    h: HeaderMap,
    r: Request,
) -> Response {
    let Some(way) = lock(&ways).get(&way).cloned() else { return StatusCode::NOT_FOUND.into_response() };
    let query = query.unwrap_or_default();
    let what = rest.strip_prefix("x/").unwrap_or_default();
    let known = match (&method, what) {
        (&Method::GET, "info/refs") => ["service=git-upload-pack", "service=git-receive-pack"].contains(&&*query),
        (&Method::POST, "git-upload-pack" | "git-receive-pack") => query.is_empty(),
        _ => false,
    };
    if !known {
        return StatusCode::NOT_FOUND.into_response();
    }
    let to = if query.is_empty() { format!("{}/{what}", way.url) } else { format!("{}/{what}?{query}", way.url) };
    let mut ask = axum::http::Request::builder().method(method.clone()).uri(to);
    for name in ["accept", "accept-encoding", "content-type", "content-encoding", "git-protocol"] {
        if let Some(v) = h.get(name) {
            ask = ask.header(name, v);
        }
    }
    if let Some(a) = &way.authorization {
        ask = ask.header("authorization", a);
    }
    let body = StreamReader::new(tokio_stream::StreamExt::map(r.into_body().into_data_stream(), |b| {
        b.map_err(io::Error::other)
    }));
    let body: Option<Box<dyn Read + Send>> =
        (method == Method::POST).then(|| Box::new(SyncIoBridge::new(body)) as Box<dyn Read + Send>);
    let Ok(ask) = ask.body(body) else { return StatusCode::BAD_REQUEST.into_response() };
    let (opened, wait) = tokio::sync::oneshot::channel();
    tokio::task::spawn_blocking(move || {
        let answer = match out.pass(ask) {
            Ok(a) => a,
            Err(why) => return drop(opened.send(Err(why))),
        };
        let (parts, body) = answer.into_parts();
        let (send, receive) = mpsc::channel::<io::Result<Vec<u8>>>(8);
        if opened.send(Ok((parts, receive))).is_err() {
            return;
        }
        // A host that never stops sending does not fill the disk.
        let mut body = body.into_reader().take(githost::LARGEST);
        let mut part = vec![0; 1 << 16];
        loop {
            let next = match body.read(&mut part) {
                Ok(0) => return,
                Ok(n) => Ok(part[..n].to_vec()),
                Err(e) => Err(e),
            };
            let ended = next.is_err();
            if send.blocking_send(next).is_err() || ended {
                return;
            }
        }
    });
    let refuse = |why: String| {
        *lock(&way.said) = Some(why);
        StatusCode::BAD_GATEWAY.into_response()
    };
    let (parts, receive) = match wait.await {
        Ok(Ok(a)) => a,
        Ok(Err(why)) => return refuse(why),
        Err(e) => return refuse(e.to_string()),
    };
    match parts.status.as_u16() {
        200 => {
            *lock(&way.said) = None;
            let mut answer = Response::new(Body::from_stream(ReceiverStream::new(receive)));
            for name in ["content-type", "content-encoding"] {
                if let (Some(v), Ok(name)) = (parts.headers.get(name), name.parse::<axum::http::HeaderName>()) {
                    answer.headers_mut().insert(name, v.clone());
                }
            }
            answer
        }
        401 | 403 => refuse("It refused the name and password. Give new ones that can read and write there.".into()),
        404 | 410 => refuse("There is no such repository, or the name and password do not open it.".into()),
        300..=399 => refuse("It has moved. Look up its new address there and set the mirror again.".into()),
        n => refuse(format!("It answered with error {n}.")),
    }
}
