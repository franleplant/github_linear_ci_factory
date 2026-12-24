//! Files over HTTP: bytes too large for a message, in both directions.
//!
//! - `POST /files/{org}?name=…`: keeps the body as a file of the caller's own, and answers with
//!   what `files.put` answers.
//! - `GET /files/{org}/{file}`: the contents, to anyone who can read the file's place at that
//!   moment. Understands `Range`, for moving around in a video, and `If-None-Match`.
//! - `GET /exports/{org}/{export}`: an export's archive, which is put together while it is sent.
//! - `GET /unpushed/{org}/{workbench}`: what was not pushed from a workbench, as a Git bundle.
//! - `GET /raw/{org}/{repository}/{path}?at=…`: a file as it is in a repository, at a branch, tag
//!   or commit.

use crate::http::{Shared, fault, text, work};
use crate::who::who;
use axum::Json;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, get, post};
use files::File;
use files::store::{Contents, Files};
use kernel::{Fault, Level, Scope};
use serde::Deserialize;
use std::io;
use std::ops::Range;
use std::sync::Arc;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::io::{StreamReader, SyncIoBridge};

/// The most one upload can hold.
const LARGEST: usize = 5 << 30;

pub fn uploads() -> MethodRouter<Shared> {
    post(upload).layer(DefaultBodyLimit::max(LARGEST))
}
pub fn downloads() -> MethodRouter<Shared> {
    get(download)
}
pub fn exports() -> MethodRouter<Shared> {
    get(export)
}
pub fn from_workbenches() -> MethodRouter<Shared> {
    get(unpushed)
}
pub fn in_repositories() -> MethodRouter<Shared> {
    get(raw)
}

#[derive(Deserialize)]
struct Named {
    name: String,
}
async fn upload(
    State(e): State<Shared>,
    Path(org): Path<String>,
    Query(q): Query<Named>,
    h: HeaderMap,
    body: Request,
) -> Response {
    let actor = match who(&e, &org, &h, "api").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    let body = StreamReader::new(body_of(body));
    let mut body = SyncIoBridge::new(body);
    let done = work(move || {
        // Before anything is kept, so that only members can fill the store.
        let (files, _) = e.look(&org, actor.clone(), e.now(), |v| {
            v.require(&Scope::member(&v.actor().member), Level::Write)?;
            Ok(v.service::<Files>()?.clone())
        })?;
        let kept = files.put(&mut body)?;
        // The bytes are known to be the caller's here and nowhere else, so this is no operation
        // that could be called with someone else's hash.
        e.act(&org, "files.upload", actor, e.now(), move |tx| {
            Ok(serde_json::to_value(files::add(tx, &q.name, &kept)?)?)
        })
    });
    match done.await {
        Ok(r) => Json(r.output).into_response(),
        Err(f) => fault(f),
    }
}

/// A request's body as a stream of bytes, with the limit of its route.
pub(crate) fn body_of(r: Request) -> impl tokio_stream::Stream<Item = io::Result<axum::body::Bytes>> + Unpin {
    use axum::RequestExt;
    r.with_limited_body().into_body().into_data_stream().map(|b| b.map_err(io::Error::other))
}

async fn download(State(e): State<Shared>, Path((org, id)): Path<(String, String)>, h: HeaderMap) -> Response {
    let actor = match who(&e, &org, &h, "api").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    let found = work(move || {
        Ok(e.look(&org, actor, e.now(), |v| {
            let f = v.get::<File>(&id)?.ok_or_else(|| Fault::not_found("such file"))?;
            let contents = v.service::<Files>()?.open(&f.hash)?;
            Ok((f, contents))
        })?
        .0)
    });
    match found.await {
        Ok((f, contents)) => serve(&h, &f.name, &f.media, &f.hash, contents),
        Err(f) => fault(f),
    }
}

async fn unpushed(State(e): State<Shared>, Path((org, id)): Path<(String, String)>, h: HeaderMap) -> Response {
    let actor = match who(&e, &org, &h, "api").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    let found = work(move || {
        let look = |v: &kernel::View| {
            let (name, f) = workflows::workbenches::take_out(v, &id)?;
            let contents = v.service::<Files>()?.open(&f.hash)?;
            Ok((name, f, contents))
        };
        Ok(e.look(&org, actor, e.now(), look)?.0)
    });
    match found.await {
        Ok((name, f, contents)) => serve(&h, &name, "application/x-git-bundle", &f.hash, contents),
        Err(f) => fault(f),
    }
}

async fn export(State(e): State<Shared>, Path((org, id)): Path<(String, String)>, h: HeaderMap) -> Response {
    let actor = match who(&e, &org, &h, "api").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    let name = format!("{org}-{id}.tar");
    let found = work(move || {
        let (made, archive) = e.look(&org, actor, e.now(), |v| admin::export::download(v, &id))?.0;
        Ok((made.subject(), archive))
    });
    match found.await {
        Ok((tag, archive)) => serve(&h, &name, "application/x-tar", &tag, Arc::new(archive)),
        Err(f) => fault(f),
    }
}

#[derive(Deserialize)]
struct Version {
    #[serde(default)]
    at: String,
}
/// Contents that were put together from a repository.
struct Whole(Vec<u8>);
impl Contents for Whole {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        let rest = usize::try_from(at).ok().and_then(|at| self.0.get(at..)).unwrap_or_default();
        let n = into.len().min(rest.len());
        into[..n].copy_from_slice(&rest[..n]);
        Ok(n)
    }
}
async fn raw(
    State(e): State<Shared>,
    Path((org, repo, path)): Path<(String, String, String)>,
    Query(q): Query<Version>,
    h: HeaderMap,
) -> Response {
    let actor = match who(&e, &org, &h, "api").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    let now = e.now();
    match work(move || Ok(e.look(&org, actor, now, |v| code::ops::browse::raw(v, &repo, &q.at, &path))?.0)).await {
        Ok(f) => {
            // Uploading the real contents later changes what there is to see.
            let tag = format!("{}{}", f.id, if f.large.is_some() { "-large" } else { "" });
            serve(&h, &f.name, f.media, &tag, f.large.unwrap_or_else(|| Arc::new(Whole(f.data))))
        }
        Err(f) => fault(f),
    }
}

/// Answers with contents, or the part of them that was asked for.
pub(crate) fn serve(h: &HeaderMap, name: &str, media: &str, hash: &str, contents: Arc<dyn Contents>) -> Response {
    let size = contents.size();
    let tag = format!("\"{hash}\"");
    if text(h, "if-none-match").is_some_and(|t| t.split(',').any(|t| t.trim().trim_start_matches("W/") == tag)) {
        return (StatusCode::NOT_MODIFIED, [(header::ETAG, tag)]).into_response();
    }
    let asked = text(h, "range").filter(|_| text(h, "if-range").is_none_or(|t| t == tag));
    let (status, range) = match asked.map(|r| part(r, size)) {
        Some(Asked::Part(r)) => (StatusCode::PARTIAL_CONTENT, r),
        Some(Asked::Outside) => {
            return (StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE, format!("bytes */{size}"))])
                .into_response();
        }
        Some(Asked::Everything) | None => (StatusCode::OK, 0..size),
    };
    let kind = if files::media::is_shown(media) { "inline" } else { "attachment" };
    let headers = [
        (header::CONTENT_TYPE, media.to_owned()),
        (header::CONTENT_LENGTH, (range.end - range.start).to_string()),
        (header::ACCEPT_RANGES, "bytes".into()),
        (header::ETAG, tag),
        // Access can end at any moment, so a browser has to ask again each time.
        (header::CACHE_CONTROL, "private, no-cache".into()),
        // Someone else's file is never a page of this site.
        (header::CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox".into()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
        (header::CONTENT_DISPOSITION, format!("{kind}; filename*=UTF-8''{}", percent(name))),
    ];
    let mut response = (status, headers).into_response();
    if status == StatusCode::PARTIAL_CONTENT {
        let at = format!("bytes {}-{}/{size}", range.start, range.end - 1);
        if let Ok(v) = HeaderValue::from_str(&at) {
            response.headers_mut().insert(header::CONTENT_RANGE, v);
        }
    }
    *response.body_mut() = stream(contents, range);
    response
}

fn stream(contents: Arc<dyn Contents>, range: Range<u64>) -> Body {
    let (send, receive) = tokio::sync::mpsc::channel::<io::Result<Vec<u8>>>(4);
    tokio::task::spawn_blocking(move || {
        let mut at = range.start;
        while at < range.end {
            let want = usize::try_from(range.end - at).unwrap_or(usize::MAX).min(1 << 16);
            let mut buffer = vec![0; want];
            let read = contents.read_at(at, &mut buffer).and_then(|n| match n {
                0 => Err(io::ErrorKind::UnexpectedEof.into()),
                n => Ok(n),
            });
            let part = read.map(|n| {
                at += n as u64;
                buffer.truncate(n);
                buffer
            });
            let failed = part.is_err();
            if send.blocking_send(part).is_err() || failed {
                return;
            }
        }
    });
    Body::from_stream(ReceiverStream::new(receive))
}

#[derive(Debug, PartialEq)]
enum Asked {
    Part(Range<u64>),
    Outside,
    /// Several parts, or something not understood. The whole is always a right answer.
    Everything,
}
fn part(range: &str, size: u64) -> Asked {
    let Some((from, to)) = range.strip_prefix("bytes=").and_then(|r| r.split_once('-')) else {
        return Asked::Everything;
    };
    match (from.trim().parse::<u64>(), to.trim().parse::<u64>()) {
        (Ok(from), Ok(to)) if from <= to && from < size => Asked::Part(from..to.saturating_add(1).min(size)),
        (Ok(from), Err(_)) if to.trim().is_empty() && from < size => Asked::Part(from..size),
        (Err(_), Ok(last)) if from.trim().is_empty() && last > 0 && size > 0 => {
            Asked::Part(size - last.min(size)..size)
        }
        (Ok(from), Ok(to)) if from > to => Asked::Everything,
        (Ok(_), Err(_)) if !to.trim().is_empty() => Asked::Everything,
        (Err(_), Err(_)) => Asked::Everything,
        (Err(_), _) if !from.trim().is_empty() => Asked::Everything,
        _ => Asked::Outside,
    }
}

pub(crate) fn percent(s: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._~".contains(&b);
    s.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_is_what_was_asked_for_and_never_outside() {
        assert_eq!(part("bytes=0-0", 10), Asked::Part(0..1));
        assert_eq!(part("bytes=4-", 10), Asked::Part(4..10));
        assert_eq!(part("bytes=-3", 10), Asked::Part(7..10));
        assert_eq!(part("bytes=-30", 10), Asked::Part(0..10));
        assert_eq!(part("bytes=5-99", 10), Asked::Part(5..10));
        for outside in ["bytes=10-", "bytes=10-12", "bytes=-0"] {
            assert_eq!(part(outside, 10), Asked::Outside, "{outside}");
        }
        assert_eq!(part("bytes=0-", 0), Asked::Outside);
        for other in ["bytes=1-2,4-5", "bytes=7-3", "lines=1-2", "bytes=a-b", "bytes=-", "bytes=x-3"] {
            assert_eq!(part(other, 10), Asked::Everything, "{other}");
        }
    }
}
