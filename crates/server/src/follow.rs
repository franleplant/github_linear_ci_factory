//! Telling clients when something changes (MCP-11): events for the API, and for MCP a notice that
//! a resource now reads differently.

use crate::http::{Shared, fault, text, work};
use crate::live::{Follower, Line, STRETCH, next};
use crate::mcp;
use crate::who::who;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use kernel::engine::Listener;
use kernel::log::sha256_hex;
use kernel::op::ACCOUNTS;
use kernel::{Actor, Fault};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::sync::mpsc::channel;
use tokio::time::Instant;
use tokio_stream::wrappers::ReceiverStream;

/// How often it is checked that a follower is still signed in, when nothing about access changed in
/// their organization. Signing out on another device is only noticed this way.
const CHECK: Duration = Duration::from_secs(15);
/// How many events can wait for a slow connection before it has to start again.
const WAITING: usize = 1024;
/// How many resources one stream can follow.
const MOST: usize = 100;

fn stream(receive: tokio::sync::mpsc::Receiver<Result<Event, Infallible>>) -> Response {
    let mut r = Sse::new(ReceiverStream::new(receive)).keep_alive(KeepAlive::default()).into_response();
    // Asks proxies not to hold events back.
    r.headers_mut().insert("x-accel-buffering", HeaderValue::from_static("no"));
    r
}

async fn end_of_log(s: &Shared, org: &str, actor: Actor) -> Result<u64, Fault> {
    let (s, org) = (s.clone(), org.to_owned());
    work(move || Ok(s.look(&org, actor, s.now(), |v| v.position())?.0)).await
}

#[derive(Deserialize)]
pub struct After {
    /// The end of the log, if left out.
    after: Option<u64>,
    /// Only events about this object.
    subject: Option<String>,
    /// A name for this connection, new each time and hard to guess. Requests that give it in the header
    /// `page` are answered again here, as events called `read`. See [`crate::pages`]. Of what happens at
    /// about the same time, it is told only the newest event, as a sign to look again.
    page: Option<String>,
}
pub async fn follow(
    State(s): State<Shared>,
    Path(org): Path<String>,
    Query(q): Query<After>,
    h: HeaderMap,
) -> Response {
    let actor = match who(&s, &org, &h, "api").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    // A browser that reconnects says what it saw last.
    let from = text(&h, "last-event-id").and_then(|v| v.parse().ok()).or(q.after);
    let end = match end_of_log(&s, &org, actor.clone()).await {
        Ok(n) => n,
        Err(f) => return fault(f),
    };
    // A page reads everything it shows once it is connected, so it needs nothing from before.
    let mut after = if q.page.is_some() { end } else { from.unwrap_or(end) };
    let (send, receive) = channel::<Result<Event, Infallible>>(WAITING);
    // Firefox says that it is connected only once something arrives. Without this, a page there would
    // wait for the first sign of life, and take what it asked meanwhile for old.
    let _ = send.try_send(Ok(Event::default().comment("here")));
    let follower = Follower {
        actor: Mutex::new(actor.clone()),
        subject: q.subject,
        to: send,
        only_newest: q.page.is_some(),
        doubt: Notify::new(),
        end: Notify::new(),
    };
    let follower = Arc::new(follower);
    let f = Arc::clone(&follower);
    // Before the stream begins, so that whoever sees it begin can count on it.
    if let Some(name) = &q.page {
        s.pages.open(&s.live, &org, name, &follower);
    }
    let name = q.page.unwrap_or_default();
    tokio::spawn(async move {
        // What was missed, at the pace of whoever missed it. Not what happens from now on: when much
        // does, a thousand who each run after it would never get there.
        while after < end {
            let (engine, realm, a, now) = (s.clone(), org.clone(), actor.clone(), s.now());
            let told =
                work(move || engine.tell(&realm, &[Listener { actor: a, after, only_newest: false }], STRETCH, now))
                    .await;
            let Ok(told) = told else { return s.pages.close(&org, &name, &f) };
            for happened in told.shown[0].iter().map(|n| &told.happened[*n]) {
                if follower.subject.as_ref().is_some_and(|s| *s != happened.event.subject) {
                    continue;
                }
                let event = Event::default().id(happened.seq.to_string()).data(json!(happened).to_string());
                if follower.to.send(Ok(event)).await.is_err() {
                    return s.pages.close(&org, &name, &f);
                }
            }
            after = told.at;
            if !told.more {
                break;
            }
        }
        s.live.enter(&org, follower, after);
        // Their sign-in can have ended since it was checked above, before anyone listened for that.
        f.doubt.notify_one();
        // What they can see is looked up each time something is passed on. That their sign-in or
        // token still counts is checked here.
        let mut last = Instant::now();
        while f.check(last, CHECK).await {
            match who(&s, &org, &h, "api").await {
                // They are no member any more. Whoever follows asks again, and hears that.
                Ok(a) if a.member != actor.member => break,
                Ok(a) => *f.actor.lock().unwrap_or_else(PoisonError::into_inner) = a,
                Err(Fault::Store(_)) => {}
                Err(_) => break,
            }
            last = Instant::now();
        }
        s.live.leave(&org, &f);
        s.pages.close(&org, &name, &f);
    });
    stream(receive)
}

/// What a resource reads as now, in short. A refusal is an answer too: losing access is a change.
fn print(s: &Shared, org: &str, actor: &Actor, uri: &str) -> Result<String, Fault> {
    let caller = mcp::Caller { engine: s, realm: org, actor: actor.clone(), areas: vec![], address: "", now: s.now() };
    match mcp::look(&caller, uri) {
        Ok(v) => Ok(sha256_hex(v.to_string().as_bytes())),
        Err(Fault::Refused(r)) => Ok(json!(r).to_string()),
        Err(f) => Err(f),
    }
}

/// `subscriptions/listen`. After a break, a client listens again and gives the last position it was
/// told of as `io.plumbline/after` in `_meta`. If anything has happened since, it is told to read
/// again whatever it follows.
pub async fn listen(s: Shared, org: String, bearer: HeaderMap, address: String, message: Value) -> Response {
    let params = &message["params"];
    let id = message["id"].clone();
    let wanted = params["notifications"]["resourceSubscriptions"].as_array().cloned().unwrap_or_default();
    let uris: Vec<String> = wanted.iter().filter_map(|u| Some(u.as_str()?.to_owned())).take(MOST).collect();
    let after = params["_meta"][AFTER].as_u64();
    let mut actor = match who(&s, &org, &bearer, "mcp").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    // Those that are not something to read are left out of what is agreed to.
    let known: Vec<String> = uris.into_iter().filter(|u| mcp::resources::read(s.registry(), u).is_some()).collect();
    let (send, receive) = channel::<Result<Event, Infallible>>(64);
    let tag = move |mut params: Value, at: u64| {
        params["_meta"] = json!({ "io.modelcontextprotocol/subscriptionId": id, AFTER: at });
        params
    };
    let _ = address;
    // What concerns their own account happens in a log of its own.
    let personal = |u: &str| mcp::resources::read(s.registry(), u).is_some_and(|(op, _)| op.personal);
    let own: BTreeSet<String> = known.iter().filter(|u| personal(u)).cloned().collect();
    tokio::spawn(async move {
        let mut last: BTreeMap<String, String> = BTreeMap::new();
        let mut seen: Option<(u64, u64)> = None;
        let (mut news, mut theirs) = (s.live.news(&org), s.live.news(ACCOUNTS));
        let accounts = !own.is_empty();
        loop {
            match who(&s, &org, &bearer, "mcp").await {
                Ok(a) if a.member != actor.member => return,
                Ok(a) => actor = a,
                Err(Fault::Store(_)) => {}
                // The access token ended, so this does too.
                Err(_) => return,
            }
            let (s2, org2, a, uris) = (s.clone(), org.clone(), actor.clone(), known.clone());
            let looked = work(move || {
                // The position first: a change in between is then looked at again, never missed.
                let at = s2.look(&org2, a.clone(), s2.now(), |v| v.position())?.0;
                let position = |v: &kernel::View| v.position();
                let theirs =
                    if accounts { s2.look(ACCOUNTS, Actor::nobody("system"), s2.now(), position)?.0 } else { 0 };
                if seen == Some((at, theirs)) {
                    return Ok(((at, theirs), vec![]));
                }
                let prints: Result<Vec<_>, Fault> =
                    uris.into_iter().map(|u| Ok((print(&s2, &org2, &a, &u)?, u))).collect();
                Ok(((at, theirs), prints?))
            });
            if let Ok(((at, theirs), prints)) = looked.await {
                let opening = seen.is_none();
                if opening {
                    let agreed = json!({ "notifications": { "resourceSubscriptions": known } });
                    if !tell(&send, "notifications/subscriptions/acknowledged", tag(agreed, at)).await {
                        return;
                    }
                }
                for (print, uri) in prints {
                    // The position a client gives says nothing about the log of accounts, so it reads those again.
                    let missed = after.is_some_and(|n| n < at || own.contains(&uri));
                    let changed = if opening { missed } else { last.get(&uri) != Some(&print) };
                    if changed && !tell(&send, "notifications/resources/updated", tag(json!({ "uri": uri }), at)).await
                    {
                        return;
                    }
                    last.insert(uri, print);
                }
                seen = Some((at, theirs));
            }
            tokio::select! {
                () = next(&mut news) => {}
                () = next(&mut theirs), if accounts => {}
                () = send.closed() => return,
            }
        }
    });
    stream(receive)
}
const AFTER: &str = "io.plumbline/after";

async fn tell(to: &Line, method: &str, params: Value) -> bool {
    let message = json!({ "jsonrpc": "2.0", "method": method, "params": params });
    to.send(Ok(Event::default().data(message.to_string()))).await.is_ok()
}
