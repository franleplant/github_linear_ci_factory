//! Git LFS (CODE-1): large files beside a repository, for the `git lfs` program. What it asks for
//! is described at <https://github.com/git-lfs/git-lfs/tree/main/docs/api>.

use crate::files::{body_of, serve};
use crate::http::text;
use crate::{git, now};
use axum::Json;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use code::Repo;
use code::large::{self, FileLock, Pointer, is_hash};
use files::store::Files;
use hmac::{Hmac, Mac};
use kernel::op::RefusalCode;
use kernel::{Actor, Engine, Fault, Level, View};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Sha256;
use std::io::Read;
use std::sync::Arc;
use tokio_util::io::{StreamReader, SyncIoBridge};

/// The most one file can hold.
const LARGEST: u64 = 20 << 30;
/// How many files one request can ask about.
const MANY: usize = 1000;
const MEDIA: &str = "application/vnd.git-lfs+json";

/// Lets someone who has shown their key over SSH up- and download over HTTPS for an hour.
#[derive(Clone)]
pub struct Passes(Arc<[u8; 32]>);
const LASTS: u64 = 60 * 60 * 1000;
impl Passes {
    /// The secret has to be the same on every server.
    pub fn new(secret: [u8; 32]) -> Self {
        Passes(Arc::new(secret))
    }
    fn mac(&self, text: &str) -> Option<Hmac<Sha256>> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&*self.0).ok()?;
        mac.update(b"git-lfs pass\0");
        mac.update(text.as_bytes());
        Some(mac)
    }
    pub(crate) fn give(&self, org: &str, repo: &str, key: &str, now: u64) -> Option<String> {
        let text = json!([org, repo, key, now + LASTS]).to_string();
        let mac = self.mac(&text)?.finalize().into_bytes();
        Some(format!("Pass {}.{}", URL_SAFE_NO_PAD.encode(&text), URL_SAFE_NO_PAD.encode(mac)))
    }
    /// The key that this pass was given for, if it is good here and now.
    fn take(&self, given: &str, org: &str, repo: &str, now: u64) -> Option<String> {
        let (text, mac) = given.strip_prefix("Pass ")?.split_once('.')?;
        let text = String::from_utf8(URL_SAFE_NO_PAD.decode(text).ok()?).ok()?;
        self.mac(&text)?.verify_slice(&URL_SAFE_NO_PAD.decode(mac).ok()?).ok()?;
        let (o, r, key, until): (String, String, String, u64) = serde_json::from_str(&text).ok()?;
        (o == org && r == repo && now < until).then_some(key)
    }
}
pub(crate) const PASS_LASTS: u64 = LASTS / 1000;

#[derive(Clone)]
pub struct Site {
    pub engine: Arc<Engine>,
    /// Given out over SSH, if there is that.
    pub passes: Option<Passes>,
    /// Where people reach this server, such as `https://code.example.com`.
    pub address: Arc<str>,
}
pub fn routes(site: Site) -> axum::Router {
    let at = "/git/{org}/{repo}/info/lfs";
    axum::Router::new()
        .route(&format!("{at}/objects/batch"), post(batch))
        .route(&format!("{at}/objects/{{hash}}"), put(upload).layer(DefaultBodyLimit::disable()))
        .route(&format!("{at}/objects/{{hash}}"), get(download))
        .route(&format!("{at}/locks"), get(locks).post(lock))
        .route(&format!("{at}/locks/verify"), post(verify))
        .route(&format!("{at}/locks/{{lock}}/unlock"), post(unlock))
        .with_state(site)
}

fn plain(repo: &str) -> &str {
    repo.strip_suffix(".git").unwrap_or(repo)
}
/// The address of a repository's large files.
pub(crate) fn address(base: &str, org: &str, repo: &str) -> String {
    format!("{base}/git/{org}/{}.git/info/lfs", plain(repo))
}
fn who(s: &Site, org: &str, repo: &str, h: &HeaderMap) -> Result<Actor, Fault> {
    match text(h, "authorization").filter(|a| a.starts_with("Pass ")) {
        None => git::who(&s.engine, org, h),
        Some(p) => {
            let key = s.passes.as_ref().and_then(|x| x.take(p, org, plain(repo), now()));
            let known = key.map(|k| app::sign_in_with_key(&s.engine, org, &k, now())).transpose()?.flatten();
            known.ok_or_else(|| Fault::refuse(RefusalCode::SignIn, "This has expired. Run the command again."))
        }
    }
}
fn answer(status: StatusCode, v: &Value) -> Response {
    (status, [(header::CONTENT_TYPE, MEDIA)], v.to_string()).into_response()
}
fn refuse(f: Fault, h: &HeaderMap) -> Response {
    let mut r = crate::http::fault(f.clone());
    let Fault::Refused(why) = f else { return r };
    // Git LFS asks for a password only after this.
    if !h.contains_key("authorization") && matches!(why.code, RefusalCode::NotFound | RefusalCode::SignIn) {
        r = answer(StatusCode::UNAUTHORIZED, &Value::Null);
        let how = header::HeaderValue::from_static("Basic realm=\"Plumbline\", charset=\"UTF-8\"");
        r.headers_mut().insert("lfs-authenticate", how);
    }
    *r.body_mut() = Body::from(json!({ "message": why.message }).to_string());
    r.headers_mut().insert(header::CONTENT_TYPE, header::HeaderValue::from_static(MEDIA));
    r
}
async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, Fault> + Send + 'static) -> Result<T, Fault> {
    tokio::task::spawn_blocking(f).await.map_err(|e| Fault::Broken(e.to_string()))?
}
fn repository(v: &View, name: &str, level: Level) -> Result<Repo, Fault> {
    let r = code::ops::find(v, plain(name))?;
    v.require(&r.scope(), level)?;
    if code::transfer::moved(v, &r)?.is_some() {
        return Err(code::ops::closed(v, &r)?);
    }
    Ok(r)
}

type At = Path<(String, String)>;
type AtOne = Path<(String, String, String)>;

#[derive(Deserialize)]
struct Batch {
    operation: String,
    #[serde(default)]
    hash_algo: Option<String>,
    objects: Vec<Wanted>,
}
#[derive(Deserialize)]
struct Wanted {
    oid: String,
    size: u64,
}
async fn batch(State(s): State<Site>, Path((org, repo)): At, h: HeaderMap, Json(b): Json<Batch>) -> Response {
    let at = format!("{}/objects", address(&s.address, &org, &repo));
    let given = h.get("authorization").and_then(|v| v.to_str().ok()).map(str::to_owned);
    let headers = h.clone();
    let done = work(move || {
        let push = match b.operation.as_str() {
            "upload" => true,
            "download" => false,
            _ => return Err(Fault::invalid("Git LFS can upload and download, and nothing else.")),
        };
        if b.hash_algo.is_some_and(|a| a != "sha256") {
            return Err(Fault::invalid("Only SHA-256 names large files here."));
        }
        if b.objects.len() > MANY {
            return Err(Fault::invalid("Ask for at most 1,000 files at a time."));
        }
        let actor = who(&s, &org, &repo, &headers)?;
        let look = |v: &View| {
            let r = repository(v, &repo, if push { Level::Write } else { Level::Read })?;
            let one = |o: &Wanted| {
                let here = large::find(v, &r, &Pointer { hash: o.oid.clone(), size: o.size })?.is_some();
                let mut out = json!({ "oid": o.oid, "size": o.size, "authenticated": true });
                let mut action =
                    json!({ "href": format!("{at}/{}?size={}", o.oid, o.size), "expires_in": LASTS / 1000 });
                if let Some(g) = &given {
                    action["header"] = json!({ "Authorization": g });
                }
                let wrong = |code: u16, message: &str| json!({ "code": code, "message": message });
                match (push, here) {
                    _ if !is_hash(&o.oid) => out["error"] = wrong(422, "This is not a SHA-256."),
                    (true, _) if o.size > LARGEST => out["error"] = wrong(422, "A file can have at most 20 GB."),
                    (true, false) => out["actions"] = json!({ "upload": action }),
                    (true, true) => {}
                    (false, true) => out["actions"] = json!({ "download": action }),
                    (false, false) => out["error"] = wrong(404, "This file was never uploaded."),
                }
                Ok(out)
            };
            b.objects.iter().map(one).collect::<Result<Vec<Value>, Fault>>()
        };
        Ok(s.engine.look(&org, actor, now(), look)?.0)
    });
    match done.await {
        Ok(all) => answer(StatusCode::OK, &json!({ "transfer": "basic", "hash_algo": "sha256", "objects": all })),
        Err(f) => refuse(f, &h),
    }
}

#[derive(Deserialize)]
struct Size {
    size: u64,
}
async fn upload(
    State(s): State<Site>,
    Path((org, repo, hash)): AtOne,
    Query(q): Query<Size>,
    h: HeaderMap,
    r: Request,
) -> Response {
    let body = SyncIoBridge::new(StreamReader::new(body_of(r)));
    let headers = h.clone();
    let done = work(move || {
        let actor = who(&s, &org, &repo, &headers)?;
        let ready = |v: &View| {
            let r = repository(v, &repo, Level::Write)?;
            Ok((r, v.service::<Files>()?.clone()))
        };
        let ((r, files), _) = s.engine.look(&org, actor.clone(), now(), ready)?;
        if q.size > LARGEST {
            return Err(Fault::invalid("A file can have at most 20 GB."));
        }
        let kept = files.put(&mut body.take(q.size + 1))?;
        if kept.hash != hash || kept.size != q.size {
            return Err(Fault::invalid("What arrived is not what was announced. Push again."));
        }
        let add = move |tx: &mut kernel::Tx| {
            large::add(tx, &r, &kept.hash, kept.size)?;
            Ok(Value::Null)
        };
        s.engine.act(&org, "code.large_file", actor, now(), add)
    });
    match done.await {
        Ok(_) => StatusCode::OK.into_response(),
        Err(f) => refuse(f, &h),
    }
}
async fn download(
    State(s): State<Site>,
    Path((org, repo, hash)): AtOne,
    Query(q): Query<Size>,
    h: HeaderMap,
) -> Response {
    let headers = h.clone();
    let name = hash.clone();
    let done = work(move || {
        let actor = who(&s, &org, &repo, &headers)?;
        let look = |v: &View| {
            let r = repository(v, &repo, Level::Read)?;
            let found = large::find(v, &r, &Pointer { hash: hash.clone(), size: q.size })?;
            found.ok_or_else(|| Fault::not_found("such file"))
        };
        Ok(s.engine.look(&org, actor, now(), look)?.0)
    });
    match done.await {
        Ok(contents) => serve(&h, &name, "application/octet-stream", &name, contents),
        Err(f) => refuse(f, &h),
    }
}

/// RFC 3339, which is how the protocol writes times.
fn time(ms: u64) -> String {
    let (days, s) = ((ms / 86_400_000) as i64, ms / 1000 % 86_400);
    // Howard Hinnant's way from days since 1970 to a date.
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}
fn shown(s: &Site, org: &str, l: &FileLock) -> Value {
    let name = s.engine.look(org, Actor::nobody("system"), now(), |v| {
        v.as_system("a lock says who has it", |v| v.get::<kernel::access::Member>(&l.member))
    });
    let name = name.ok().and_then(|n| n.0).map_or_else(|| l.member.clone(), |m| m.name);
    json!({ "id": l.id, "path": l.path, "locked_at": time(l.at), "owner": { "name": name } })
}
/// Everything the lock routes do is an operation that others can call too.
fn run(s: &Site, org: &str, actor: Actor, op: &str, input: Value) -> Result<Value, Fault> {
    let r = kernel::Request { actor, op: op.into(), input, key: None, expect: None, preview: false };
    Ok(s.engine.run(org, r, now())?.output)
}
fn all(s: &Site, org: &str, actor: &Actor, repo: &str) -> Result<Vec<FileLock>, Fault> {
    let out = run(s, org, actor.clone(), "code.file_locks", json!({ "repo": plain(repo) }))?;
    Ok(serde_json::from_value(out)?)
}

#[derive(Deserialize)]
struct Which {
    path: Option<String>,
    id: Option<String>,
}
async fn locks(State(s): State<Site>, Path((org, repo)): At, Query(q): Query<Which>, h: HeaderMap) -> Response {
    let headers = h.clone();
    let done = work(move || {
        let actor = who(&s, &org, &repo, &headers)?;
        let mut found = all(&s, &org, &actor, &repo)?;
        found.retain(|l| q.path.as_ref().is_none_or(|p| *p == l.path) && q.id.as_ref().is_none_or(|i| *i == l.id));
        Ok(found.iter().map(|l| shown(&s, &org, l)).collect::<Vec<_>>())
    });
    match done.await {
        Ok(l) => answer(StatusCode::OK, &json!({ "locks": l })),
        Err(f) => refuse(f, &h),
    }
}
async fn verify(State(s): State<Site>, Path((org, repo)): At, h: HeaderMap) -> Response {
    let headers = h.clone();
    let done = work(move || {
        let actor = who(&s, &org, &repo, &headers)?;
        s.engine.look(&org, actor.clone(), now(), |v| repository(v, &repo, Level::Write))?;
        let (ours, theirs): (Vec<_>, Vec<_>) =
            all(&s, &org, &actor, &repo)?.into_iter().partition(|l| l.member == actor.member);
        let list = |l: Vec<FileLock>| l.iter().map(|l| shown(&s, &org, l)).collect::<Vec<_>>();
        Ok(json!({ "ours": list(ours), "theirs": list(theirs) }))
    });
    match done.await {
        Ok(v) => answer(StatusCode::OK, &v),
        Err(f) => refuse(f, &h),
    }
}
#[derive(Deserialize)]
struct NewLock {
    path: String,
}
async fn lock(State(s): State<Site>, Path((org, repo)): At, h: HeaderMap, Json(l): Json<NewLock>) -> Response {
    let headers = h.clone();
    let done = work(move || {
        let actor = who(&s, &org, &repo, &headers)?;
        let input = json!({ "repo": plain(&repo), "path": l.path });
        match run(&s, &org, actor, "code.lock_file", input) {
            Ok(l) => Ok((StatusCode::CREATED, json!({ "lock": shown(&s, &org, &serde_json::from_value(l)?) }))),
            Err(Fault::Refused(r)) if r.detail["id"].is_string() => {
                let there = shown(&s, &org, &serde_json::from_value(r.detail)?);
                Ok((StatusCode::CONFLICT, json!({ "lock": there, "message": r.message })))
            }
            Err(f) => Err(f),
        }
    });
    match done.await {
        Ok((status, v)) => answer(status, &v),
        Err(f) => refuse(f, &h),
    }
}
#[derive(Deserialize)]
struct Force {
    #[serde(default)]
    force: bool,
}
async fn unlock(State(s): State<Site>, Path((org, repo, lock)): AtOne, h: HeaderMap, Json(f): Json<Force>) -> Response {
    let headers = h.clone();
    let done = work(move || {
        let actor = who(&s, &org, &repo, &headers)?;
        let input = json!({ "repo": plain(&repo), "lock": lock, "force": f.force });
        let l: FileLock = serde_json::from_value(run(&s, &org, actor, "code.unlock_file", input)?)?;
        Ok(json!({ "lock": shown(&s, &org, &l) }))
    });
    match done.await {
        Ok(v) => answer(StatusCode::OK, &v),
        Err(f) => refuse(f, &h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_is_good_only_for_what_it_was_given_for() {
        let p = Passes::new([7; 32]);
        let given = p.give("acme", "app", "SHA256:x", 1000).unwrap();
        assert_eq!(p.take(&given, "acme", "app", 1000).as_deref(), Some("SHA256:x"));
        assert_eq!(p.take(&given, "acme", "other", 1000), None);
        assert_eq!(p.take(&given, "other", "app", 1000), None);
        assert_eq!(p.take(&given, "acme", "app", 1000 + LASTS), None);
        assert_eq!(Passes::new([8; 32]).take(&given, "acme", "app", 1000), None);
        for i in 0..given.len() {
            let mut bad = given.clone().into_bytes();
            bad[i] ^= 1;
            let bad = String::from_utf8(bad).unwrap();
            assert!(p.take(&bad, "acme", "app", 1000).is_none() || i + 1 == given.len(), "{bad}");
        }
    }
    #[test]
    fn times_are_written_as_the_protocol_wants_them() {
        assert_eq!(time(0), "1970-01-01T00:00:00Z");
        assert_eq!(time(951_782_400_000), "2000-02-29T00:00:00Z");
        assert_eq!(time(1_798_761_599_000), "2026-12-31T23:59:59Z");
    }
}
