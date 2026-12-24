//! Files between a machine and the step it holds, too large for a message.
//!
//! - `POST /machines/{org}/files?run=…&at=…&item=…&attempt=…&keep=0&name=…`: keeps the body as a file that
//!   the step left behind, as entry 0 of its `keep` asks.
//! - The same with `&cache=NAME&key=…` instead: saves a cache.
//! - The same with `&unpushed=1` instead: keeps what a workbench has that is not pushed.
//! - `GET /machines/{org}/files/{file}?run=…`: a file that the step takes from an earlier one, or a cache.
//!
//! A machine signs in with `Authorization: Machine ID:KEY`.

use crate::files::{body_of, serve};
use crate::http::{Shared, fault, text, work};
use axum::Json;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, get, post};
use files::store::Files;
use kernel::op::RefusalCode;
use kernel::{Actor, Fault};
use serde::Deserialize;
use tokio_util::io::{StreamReader, SyncIoBridge};
use workflows::engine::Attempt;
use workflows::kept;
use workflows::runners::SignedIn;

/// The most one file can hold.
const LARGEST: usize = 5 << 30;

pub fn keeping() -> MethodRouter<Shared> {
    post(send).layer(DefaultBodyLimit::max(LARGEST))
}
pub fn fetching() -> MethodRouter<Shared> {
    get(fetch)
}

pub(crate) fn machine(h: &HeaderMap) -> Result<SignedIn, Fault> {
    text(h, "authorization")
        .and_then(|v| v.strip_prefix("Machine ")?.split_once(':'))
        .map(|(machine, key)| SignedIn { machine: machine.into(), key: key.into() })
        .ok_or_else(|| Fault::refuse(RefusalCode::SignIn, "Sign in with the machine's identifier and key."))
}

#[derive(Deserialize)]
pub(crate) struct Which {
    run: String,
    at: u64,
    item: u64,
    attempt: u64,
    keep: Option<usize>,
    cache: Option<String>,
    unpushed: Option<u8>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    key: String,
}
impl Which {
    pub(crate) fn attempt(&self) -> Attempt {
        Attempt { run: self.run.clone(), at: self.at, item: self.item, attempt: self.attempt }
    }
}

async fn send(
    State(e): State<Shared>,
    Path(org): Path<String>,
    Query(q): Query<Which>,
    h: HeaderMap,
    body: Request,
) -> Response {
    let machine = match machine(&h) {
        Ok(m) => m,
        Err(f) => return fault(f),
    };
    let mut body = SyncIoBridge::new(StreamReader::new(body_of(body)));
    let done = work(move || {
        let (a, nobody) = (q.attempt(), Actor::nobody("api"));
        // Before anything is kept, so that only a machine with this step can fill the store.
        let look = |v: &kernel::View| {
            kept::may_send(v, &machine, &a)?;
            Ok(v.service::<Files>()?.clone())
        };
        let files = e.look(&org, nobody.clone(), e.now(), look)?.0;
        let kept = files.put(&mut body)?;
        e.act(&org, "machines.send", nobody, e.now(), move |tx| match (q.keep, &q.cache) {
            (None, None) if q.unpushed.is_some() => kept::unpushed(tx, &machine, &a, &kept),
            (Some(which), None) => kept::keep(tx, &machine, &a, &q.name, which, &kept),
            (None, Some(name)) => kept::save(tx, &machine, &a, name, &q.key, &kept),
            _ => Err(Fault::invalid("Give either keep or cache.")),
        })
    });
    match done.await {
        Ok(r) => Json(r.output).into_response(),
        Err(f) => fault(f),
    }
}

async fn fetch(
    State(e): State<Shared>,
    Path((org, id)): Path<(String, String)>,
    Query(q): Query<Which>,
    h: HeaderMap,
) -> Response {
    let machine = match machine(&h) {
        Ok(m) => m,
        Err(f) => return fault(f),
    };
    let found = work(move || {
        let look = |v: &kernel::View| {
            let f = kept::fetch(v, &machine, &q.attempt(), &id)?;
            let contents = v.service::<Files>()?.open(&f.hash)?;
            Ok((f, contents))
        };
        Ok(e.look(&org, Actor::nobody("api"), e.now(), look)?.0)
    });
    match found.await {
        Ok((f, contents)) => serve(&h, &f.name, &f.media, &f.hash, contents),
        Err(f) => fault(f),
    }
}
