//! Lets people into what machines run: previews of a change, and terminals (CI-14, CI-17).
//!
//! - `GET /machines/{org}/line?run=…`: a WebSocket that a machine holds open for the next visitor.
//! - `GET /enter/{org}/{preview}?to=/path`: sends a signed-in person on to the preview's own address.
//! - `GET /terminal/{org}/{preview}`: a WebSocket to a terminal.
//! - `GET /editor/{org}/{workbench}`: a WebSocket on which the machine of a workbench speaks SSH.
//! - `GET /lines/{org}/{preview}`: another server asks for a line that a machine holds to this one.
//! - Everything at the preview's own address goes to the machine.
//!
//! What a preview serves is written by whoever wrote the change, so every preview has an origin of its
//! own. There it cannot read anything of Plumbline, nor act as whoever visits it. A visitor brings a
//! sealed pass from Plumbline, which becomes a cookie at that origin, and the machine never sees it.

use crate::front::Front;
use crate::http::{self, Shared, fault, text, work};
use crate::machines::{Which, machine};
use crate::now;
use crate::who::who;
use axum::body::Body;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use hyper_util::rt::TokioIo;
use kernel::{Actor, Engine, Fault};
use network::lines::{FOR_EDITORS, FOR_TERMINAL, Frame, Line, Refused, Said, Way, connect, pump};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::{Notify, oneshot};
use workflows::doors::{self, Door, DoorKind};

const COOKIE: &str = "plumbline_visit";
const ENTER: &str = "/.plumbline/enter";
/// A visitor has to be signed in again after this long.
const VISIT: u64 = 30 * 60_000;
const PASS: u64 = 60_000;
/// How long a visitor waits for a line. The machine opens a new one whenever one is taken.
const WAIT: Duration = Duration::from_secs(10);

type Wanted = oneshot::Sender<Line>;

/// The lines that machines hold to this server.
pub struct Doors {
    /// The address of a preview, such as `https://{}.previews.example`, split where its name goes.
    address: Option<(String, String)>,
    /// Where other servers reach this one, such as `http://10.0.0.3:8080`.
    me: Option<String>,
    lines: Mutex<BTreeMap<String, VecDeque<Waiting>>>,
    more: Notify,
}
/// Asks the task that keeps a waiting line for that line.
type Waiting = oneshot::Sender<Wanted>;

impl Doors {
    pub fn new(address: Option<&str>, me: Option<String>) -> Result<Self, String> {
        let address = match address {
            Some(a) => {
                let parts = a.trim_end_matches('/').split_once("{}").filter(|(b, after)| {
                    matches!(*b, "https://" | "http://") && after.starts_with('.') && !after.contains('/')
                });
                let (b, after) = parts.ok_or("PREVIEW_URL is written like https://{}.previews.example")?;
                Some((b.to_owned(), after.to_owned()))
            }
            None => None,
        };
        Ok(Doors { address, me, lines: Mutex::default(), more: Notify::new() })
    }
    fn origin(&self, org: &str, door: &str) -> Option<String> {
        self.address.as_ref().map(|(b, after)| format!("{b}{door}-{org}{after}"))
    }
    /// The preview and organization that a host name stands for.
    fn named(&self, host: &str) -> Option<(String, String)> {
        let (door, org) = host.strip_suffix(self.address.as_ref()?.1.as_str())?.split_once('-')?;
        Some((org.to_owned(), door.to_owned()))
    }
    fn wait(&self, key: &str) -> oneshot::Receiver<Wanted> {
        let (send, receive) = oneshot::channel();
        let mut all = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let these = all.entry(key.to_owned()).or_default();
        these.retain(|l| !l.is_closed());
        these.push_back(send);
        drop(all);
        self.more.notify_waiters();
        receive
    }
    fn next(&self, key: &str) -> Option<Waiting> {
        let mut all = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let these = all.get_mut(key)?;
        let found = std::iter::from_fn(|| these.pop_front()).find(|l| !l.is_closed());
        if these.is_empty() {
            all.remove(key);
        }
        found
    }
    /// A line that a machine holds to this server.
    async fn take(&self, key: &str) -> Option<Line> {
        while let Some(l) = self.next(key) {
            let (send, receive) = oneshot::channel();
            if l.send(send).is_ok()
                && let Ok(line) = receive.await
            {
                return Some(line);
            }
        }
        None
    }
}

/// The addresses that lead to what machines run.
pub(crate) fn routes() -> Vec<http::Door> {
    vec![
        http::Door::new(
            "/machines/{org}/line",
            "A machine holds a line open for the next visitor of the preview or terminal that it runs.",
            "Only a machine that holds the step can use it, with its own key. An agent visits what it runs.",
            || get(hold),
        ),
        http::Door::new(
            "/enter/{org}/{door}",
            "Sends someone who may see a preview on to the preview's own address.",
            "This same address with the agent's access token. It leads to the preview and gives a cookie for it.",
            || get(enter),
        ),
        http::Door::new(
            "/terminal/{org}/{door}",
            "A terminal where a step failed, as a WebSocket.",
            "This same address with the agent's access token. What is typed goes in binary messages, and what is shown comes back in them.",
            || get(terminal),
        ),
        http::Door::new(
            "/editor/{org}/{door}",
            "SSH to a workbench for whoever opened it, as a WebSocket. An editor uses it through the command line program.",
            "This same address with the agent's access token, or `plumbline connect` for a program that speaks SSH.",
            || get(editor),
        ),
        http::Door::new(
            "/lines/{org}/{door}",
            "A server of this Plumbline asks another for a line that a machine holds to it.",
            "Only the servers use it among themselves, each with a pass that they seal. An agent uses the two addresses above.",
            || get(lend),
        ),
    ]
}

fn doors(e: &Engine) -> Result<&Doors, Fault> {
    e.service::<Doors>()
}

fn write(f: Frame) -> Message {
    match f {
        Frame::Bytes(b) => Message::Binary(b.into()),
        Frame::Text(t) => Message::Text(t.into()),
    }
}
fn read(m: Message) -> Said {
    match m {
        Message::Binary(b) => Said::Frame(Frame::Bytes(b.into())),
        Message::Text(t) => Said::Frame(Frame::Text(t.as_str().to_owned())),
        Message::Close(_) => Said::Closed,
        _ => Said::Nothing,
    }
}
fn ping() -> Message {
    Message::Ping(Vec::new().into())
}

/// A machine offers a line. It is let in only for a step it holds.
async fn hold(
    State(e): State<Shared>,
    Path(org): Path<String>,
    Query(q): Query<Which>,
    h: HeaderMap,
    up: WebSocketUpgrade,
) -> Response {
    let held = match machine(&h) {
        Ok(machine) => json!(doors::HeldIn { machine, attempt: q.attempt() }),
        Err(f) => return fault(f),
    };
    let (engine, realm) = (e.clone(), org.clone());
    let door = work(move || {
        let door: Door = serde_json::from_value(ask(&engine, &realm, Actor::nobody("api"), "machines.line", held)?)?;
        if let Some(me) = doors(&engine)?.me.clone() {
            let known = engine.look(&realm, Actor::nobody("system"), now(), |v| {
                v.as_system("servers find each other", |v| doors::holders(v, &door.id))
            });
            if !known?.0.contains(&me) {
                let id = door.id.clone();
                let note = move |tx: &mut kernel::Tx| doors::held_at(tx, &id, &me).map(|()| json!({}));
                engine.system(&realm, "door.held", now(), note)?;
            }
        }
        Ok(door)
    });
    let door = match door.await {
        Ok(d) => d,
        Err(f) => return fault(f),
    };
    up.on_upgrade(move |mut socket| async move {
        let Ok(doors) = doors(&e) else { return };
        let mut wanted = doors.wait(&format!("{org}/{}", door.id));
        let mut quiet = tokio::time::interval(network::lines::TRY);
        let mut heard = tokio::time::Instant::now();
        let visitor = loop {
            tokio::select! {
                w = &mut wanted => match w {
                    Ok(w) => break w,
                    Err(_) => return,
                },
                m = socket.recv() => match m {
                    Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                    Some(Ok(_)) => heard = tokio::time::Instant::now(),
                },
                _ = quiet.tick() => {
                    if heard.elapsed() > network::lines::DEAD || socket.send(ping()).await.is_err() {
                        return;
                    }
                }
            }
        };
        // The machine connects to what it runs, and opens another line.
        if socket.send(Message::Text("visit".into())).await.is_err() {
            return;
        }
        let (ours, theirs) = Line::pair();
        if visitor.send(theirs).is_ok() {
            pump(socket, ours, write, read, ping).await;
        }
    })
}

/// Runs an operation and gives its answer.
fn ask(e: &Engine, org: &str, actor: Actor, op: &str, input: serde_json::Value) -> Result<serde_json::Value, Fault> {
    let r = kernel::Request { actor, op: op.into(), input, key: None, expect: None, preview: false };
    Ok(e.run(org, r, now())?.output)
}

/// A line to a door, from whichever server has one.
async fn line(e: &Arc<Engine>, org: &str, door: &str) -> Option<Line> {
    let doors = doors(e).ok()?;
    let key = format!("{org}/{door}");
    let until = tokio::time::Instant::now() + WAIT;
    loop {
        let more = doors.more.notified();
        if let Some(l) = doors.take(&key).await {
            return Some(l);
        }
        let (engine, realm, id) = (e.clone(), org.to_owned(), door.to_owned());
        let others = work(move || {
            let look = |v: &kernel::View| v.as_system("servers find each other", |v| doors::holders(v, &id));
            Ok(engine.look(&realm, Actor::nobody("system"), now(), look)?.0)
        });
        for server in others.await.unwrap_or_default().into_iter().filter(|s| Some(s) != doors.me.as_ref()) {
            let pass =
                pass(e, "server", &Pass { door: key.clone(), member: String::new(), until: now() + PASS }).ok()?;
            let way = Way { url: server, authorization: format!("Server {pass}"), ..Way::default() };
            match connect(&way, &format!("/lines/{org}/{door}")).await {
                Ok(l) => return Some(l),
                Err(Refused::No) => {}
                Err(Refused::Away(why)) => eprintln!("another server did not answer: {why}"),
            }
        }
        // Another try now and then, because the line may have come to another server.
        let pause = Duration::from_millis(500);
        if tokio::time::Instant::now() + pause > until {
            return None;
        }
        let _ = tokio::time::timeout(pause, more).await;
    }
}
async fn lend(
    State(e): State<Shared>,
    Path((org, door)): Path<(String, String)>,
    h: HeaderMap,
    up: WebSocketUpgrade,
) -> Response {
    let key = format!("{org}/{door}");
    let pass = text(&h, "authorization").and_then(|a| a.strip_prefix("Server "));
    if pass.and_then(|p| passed(&e, "server", p)).is_none_or(|p| p.door != key) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let line = match doors(&e) {
        Ok(d) => d.take(&key).await,
        Err(f) => return fault(f),
    };
    let Some(line) = line else { return StatusCode::NOT_FOUND.into_response() };
    up.on_upgrade(move |socket| pump(socket, line, write, read, ping))
}

#[derive(Serialize, Deserialize)]
struct Pass {
    door: String,
    /// Who visits. Nobody when a server asks.
    #[serde(default)]
    member: String,
    until: u64,
}
fn pass(e: &Engine, purpose: &str, p: &Pass) -> Result<String, Fault> {
    e.service::<Front>()?.seal(&format!("preview {purpose}"), &serde_json::to_vec(p)?)
}
fn passed(e: &Engine, purpose: &str, sealed: &str) -> Option<Pass> {
    let bytes = e.service::<Front>().ok()?.open(&format!("preview {purpose}"), sealed).ok()?;
    serde_json::from_slice::<Pass>(&bytes).ok().filter(|p| p.until > now())
}

#[derive(Deserialize)]
struct To {
    #[serde(default)]
    to: String,
    #[serde(default)]
    pass: String,
}
impl To {
    /// Only a path, so that nobody can be sent elsewhere.
    fn path(&self) -> &str {
        let inside = self.to.starts_with('/') && !self.to.starts_with("//") && !self.to.contains('\\');
        if inside && HeaderValue::from_str(&self.to).is_ok() { &self.to } else { "/" }
    }
}
async fn enter(
    State(e): State<Shared>,
    Path((org, door)): Path<(String, String)>,
    Query(to): Query<To>,
    h: HeaderMap,
) -> Response {
    // Its page asks them to sign in, or says that it is not open.
    let page = format!("/{org}/workflows/preview/{}", door);
    let Ok(actor) = who(&e, &org, &h, "web").await else { return Redirect::to(&page).into_response() };
    let done = work(move || {
        let member = actor.member.clone();
        let d: Door = serde_json::from_value(ask(&e, &org, actor, "previews.enter", json!({ "preview": door }))?)?;
        let at = doors(&e)?.origin(&org, &d.id).filter(|_| d.kind == DoorKind::Preview);
        let at = at.ok_or_else(|| {
            Fault::conflict("This Plumbline has no address for previews. Whoever runs it can set PREVIEW_URL.")
        })?;
        let pass = pass(&e, "pass", &Pass { door: format!("{org}/{}", d.id), member, until: now() + PASS })?;
        Ok(format!("{at}{ENTER}?pass={pass}&to={}", crate::files::percent(to.path())))
    });
    match done.await {
        Ok(at) => Redirect::to(&at).into_response(),
        Err(Fault::Refused(_)) => Redirect::to(&page).into_response(),
        Err(f) => fault(f),
    }
}

/// Takes what is addressed to a preview. Nothing of Plumbline itself can be reached at that address.
pub async fn before(State(e): State<Arc<Engine>>, r: Request, next: Next) -> Response {
    let host = text(r.headers(), "host").or_else(|| r.uri().authority().map(|a| a.as_str()));
    match host.and_then(|h| doors(&e).ok()?.named(h)) {
        Some((org, door)) => visit(e, org, door, r).await,
        None => next.run(r).await,
    }
}
fn say(status: StatusCode, words: &str) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], words.to_owned()).into_response()
}
async fn visit(e: Arc<Engine>, org: String, door: String, r: Request) -> Response {
    let key = format!("{org}/{door}");
    let Ok((site, secure)) = e.service::<Front>().map(|f| (f.site.origin.clone(), f.secure)) else {
        return say(StatusCode::INTERNAL_SERVER_ERROR, "Something is wrong inside Plumbline.");
    };
    if r.uri().path() == ENTER {
        let Ok(Query(to)) = Query::<To>::try_from_uri(r.uri()) else {
            return say(StatusCode::BAD_REQUEST, "This address is not complete.");
        };
        let Some(p) = passed(&e, "pass", &to.pass).filter(|p| p.door == key) else {
            return Redirect::to(&format!("{site}/enter/{org}/{door}?to={}", crate::files::percent(to.path())))
                .into_response();
        };
        let visit = match pass(&e, "visit", &Pass { until: now() + VISIT, ..p }) {
            Ok(v) => v,
            Err(f) => return fault(f),
        };
        let secure = if secure { "; Secure" } else { "" };
        let cookie = format!("{COOKIE}={visit}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{secure}", VISIT / 1000);
        return ([(header::SET_COOKIE, cookie)], Redirect::to(to.path())).into_response();
    }
    let cookies = text(r.headers(), "cookie").unwrap_or_default().to_owned();
    let mine = |c: &&str| c.trim().split('=').next() == Some(COOKIE);
    let brought = cookies.split(';').find(mine).and_then(|c| c.trim().split_once('=')).map(|(_, v)| v);
    let Some(p) = brought.and_then(|v| passed(&e, "visit", v)).filter(|p| p.door == key) else {
        let to = r.uri().path_and_query().map_or("/", |p| p.as_str());
        let page = r.method() == axum::http::Method::GET;
        return if page {
            Redirect::to(&format!("{site}/enter/{org}/{door}?to={}", crate::files::percent(to))).into_response()
        } else {
            say(StatusCode::UNAUTHORIZED, "Open this preview again from Plumbline.")
        };
    };
    // It may have been closed, or they may have lost their access, since they came.
    let (engine, realm, id) = (e.clone(), org.clone(), door.clone());
    let look = move || Ok(engine.look(&realm, Actor::member(&p.member, "web"), now(), |v| doors::may_stay(v, &id))?.0);
    let open = work(look).await.unwrap_or(false);
    let others: Vec<&str> = cookies.split(';').filter(|c| !mine(c)).map(str::trim).filter(|c| !c.is_empty()).collect();
    let others = others.join("; ");
    let page = format!("{site}/{org}/workflows/preview/{door}");
    if !open {
        return say(StatusCode::NOT_FOUND, &format!("This preview is not open. See {page}"));
    }
    match line(&e, &org, &door).await {
        Some(l) => pass_on(l, r, &others, secure).await,
        None => say(StatusCode::BAD_GATEWAY, &format!("This preview does not answer. See {page}")),
    }
}

/// Sends a request over a line, and the answer back. A change of protocol goes through as well,
/// which is how pages under development reload themselves.
async fn pass_on(line: Line, mut r: Request, cookies: &str, secure: bool) -> Response {
    let gone = |_| say(StatusCode::BAD_GATEWAY, "The preview ended this connection without an answer.");
    let (mut send, connection) = match hyper::client::conn::http1::handshake(TokioIo::new(line.stream())).await {
        Ok(c) => c,
        Err(e) => return gone(e),
    };
    tokio::spawn(connection.with_upgrades());
    let path = r.uri().path_and_query().map_or("/", |p| p.as_str()).to_owned();
    let Ok(path) = path.parse() else { return say(StatusCode::BAD_REQUEST, "This address cannot be read.") };
    *r.uri_mut() = path;
    *r.version_mut() = axum::http::Version::HTTP_11;
    let h = r.headers_mut();
    let upgrades = h.get(header::UPGRADE).cloned();
    let host = h.remove(header::HOST);
    // Servers for development often refuse names they do not know.
    h.insert(header::HOST, HeaderValue::from_static("localhost"));
    if let Some(host) = host {
        h.insert("x-forwarded-host", host);
    }
    h.insert("x-forwarded-proto", HeaderValue::from_static(if secure { "https" } else { "http" }));
    h.remove(header::COOKIE);
    if let (false, Ok(c)) = (cookies.is_empty(), HeaderValue::from_str(cookies)) {
        h.insert(header::COOKIE, c);
    }
    let changes = upgrades.is_some();
    h.insert(header::CONNECTION, HeaderValue::from_static(if changes { "upgrade" } else { "close" }));
    let visitor = changes.then(|| hyper::upgrade::on(&mut r));
    let mut answer = match send.send_request(r).await {
        Ok(a) => a,
        Err(e) => return gone(e),
    };
    if let (StatusCode::SWITCHING_PROTOCOLS, Some(visitor)) = (answer.status(), visitor) {
        let machine = hyper::upgrade::on(&mut answer);
        tokio::spawn(async move {
            if let (Ok(v), Ok(m)) = tokio::join!(visitor, machine) {
                let _ = tokio::io::copy_bidirectional(&mut TokioIo::new(v), &mut TokioIo::new(m)).await;
            }
        });
    } else {
        for name in [header::CONNECTION, header::TRANSFER_ENCODING] {
            answer.headers_mut().remove(name);
        }
        answer.headers_mut().remove("keep-alive");
    }
    // Its pages are of no use to anyone else, and what it serves changes.
    answer.headers_mut().insert("x-robots-tag", HeaderValue::from_static("noindex"));
    answer.map(Body::new)
}

/// A person's terminal, in a page of Plumbline itself.
async fn terminal(
    State(e): State<Shared>,
    Path((org, door)): Path<(String, String)>,
    h: HeaderMap,
    up: WebSocketUpgrade,
) -> Response {
    // Browsers let any page open a WebSocket to anywhere, with cookies, and say which page it was.
    let ours = match text(&h, "origin") {
        Some(o) => e.service::<Front>().is_ok_and(|f| o == f.site.origin),
        None => h.contains_key(header::AUTHORIZATION),
    };
    if !ours {
        return say(StatusCode::FORBIDDEN, "Open the terminal from its page.");
    }
    bring(e, org, door, h, up, FOR_TERMINAL).await
}
/// A program on someone's own computer, which shows their access token.
async fn editor(
    State(e): State<Shared>,
    Path((org, door)): Path<(String, String)>,
    h: HeaderMap,
    up: WebSocketUpgrade,
) -> Response {
    if !h.contains_key(header::AUTHORIZATION) || h.contains_key(header::ORIGIN) {
        return say(StatusCode::FORBIDDEN, "Connect with `plumbline connect`, which signs in for you.");
    }
    bring(e, org, door, h, up, FOR_EDITORS).await
}
async fn bring(
    e: Shared,
    org: String,
    door: String,
    h: HeaderMap,
    up: WebSocketUpgrade,
    comes_for: &'static str,
) -> Response {
    let actor = match who(&e, &org, &h, "web").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    let (engine, realm, a, id) = (e.clone(), org.clone(), actor, door.clone());
    let entered = work(move || {
        let d: Door = serde_json::from_value(ask(&engine, &realm, a, "previews.enter", json!({ "preview": id }))?)?;
        match d.kind {
            DoorKind::Preview => Err(Fault::conflict("This is not a terminal.")),
            DoorKind::Terminal if comes_for == FOR_EDITORS => {
                Err(Fault::conflict("Only a workbench lets an editor in. Open one on this branch."))
            }
            kind => Ok(kind),
        }
    });
    let kind = match entered.await {
        Ok(k) => k,
        Err(f) => return fault(f),
    };
    up.on_upgrade(move |mut socket: WebSocket| async move {
        let Some(line) = line(&e.engine, &org, &door).await else {
            let reason = "The machine does not answer.".into();
            let _ = socket.send(Message::Close(Some(CloseFrame { code: 1013, reason }))).await;
            return;
        };
        if kind == DoorKind::Workbench && line.send.send(Frame::Text(comes_for.into())).await.is_err() {
            return;
        }
        // An access token often ends before the work does, and then the program shows its next one.
        let shows = Mutex::new(h);
        let read = |m: Message| match read(m) {
            Said::Frame(Frame::Text(t)) if comes_for == FOR_EDITORS && t.starts_with("Bearer ") => {
                if let Ok(t) = HeaderValue::from_str(&t) {
                    shows.lock().unwrap_or_else(PoisonError::into_inner).insert(header::AUTHORIZATION, t);
                }
                Said::Nothing
            }
            other => other,
        };
        // Whoever loses their access is out within a minute.
        let watch = async {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                let h = shows.lock().unwrap_or_else(PoisonError::into_inner).clone();
                let Ok(actor) = who(&e, &org, &h, "web").await else { return };
                let (engine, realm, id) = (e.clone(), org.clone(), door.clone());
                let stay = work(move || Ok(engine.look(&realm, actor, now(), |v| doors::may_stay(v, &id))?.0));
                if matches!(stay.await, Ok(false) | Err(Fault::Refused(_))) {
                    return;
                }
            }
        };
        tokio::select! {
            () = pump(socket, line, write, read, ping) => {}
            () = watch => {}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preview_has_an_address_of_its_own() {
        let d = Doors::new(Some("https://{}.previews.example/"), None).unwrap();
        assert_eq!(d.origin("big-shop", "k3f9").unwrap(), "https://k3f9-big-shop.previews.example");
        assert_eq!(d.named("k3f9-big-shop.previews.example"), Some(("big-shop".into(), "k3f9".into())));
        for other in ["previews.example", "k3f9.previews.example", "k3f9-big-shop.previews.example.evil"] {
            assert_eq!(d.named(other), None, "{other}");
        }
        for bad in ["https://previews.example", "https://{}", "https://{}.a/b", "ftp://{}.a", "https://x{}.a"] {
            assert!(Doors::new(Some(bad), None).is_err(), "{bad}");
        }
    }
    #[test]
    fn nobody_is_sent_elsewhere() {
        for (to, is) in [("/a?b=c", "/a?b=c"), ("//evil", "/"), ("https://evil", "/"), ("/\\evil", "/"), ("", "/")] {
            assert_eq!(To { to: to.into(), pass: String::new() }.path(), is);
        }
    }
}
