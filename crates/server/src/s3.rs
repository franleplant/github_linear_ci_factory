//! Files in a bucket of S3, or of any service that speaks the same protocol.
//!
//! Contents are named by their hash, as everywhere, so nothing is ever overwritten with something
//! else. What was read is kept on this server's own disk, a block at a time, because reading code
//! asks for many small pieces of large files.

use crate::now;
use files::store::{Contents, Kept, Shelf};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::Duration;
use ureq::http::{Request, Response};
use ureq::{Agent, Body, SendBody};

pub struct Bucket {
    /// Such as `https://s3.eu-west-1.amazonaws.com`.
    pub endpoint: String,
    pub name: String,
    /// Put before every name, such as `plumbline/`. It can be empty.
    pub prefix: String,
    pub region: String,
    pub key: String,
    pub secret: String,
}

/// What is read at once and kept.
const BLOCK: u64 = 4 << 20;
/// The name of the secret that servers share. No hash is like it.
const SECRET: &str = "server-key";
const FRESH: u64 = 12 * 3_600_000;
/// How soon after looking at a file it has to be deleted.
const SURE: Duration = Duration::from_secs(2);
/// Larger files are sent in parts of this size.
pub const PART: u64 = 256 << 20;

pub struct S3 {
    bucket: Bucket,
    agent: Agent,
    /// Where blocks are kept, and new files while they are measured.
    folder: PathBuf,
    /// How large a file is sent at once, and how large its parts are if it is larger.
    part: u64,
    /// For how many milliseconds a file in the bucket counts as new. After that it is sent again if
    /// someone keeps it again. Shorter than what clearing up waits for.
    fresh: u64,
    /// How many bytes of blocks are kept at most.
    room: u64,
    next: AtomicU64,
    /// Files that someone has open now, so that all of them share what was read.
    open: Mutex<BTreeMap<String, Weak<Far>>>,
    /// The secret that all servers with this bucket share, once it was read.
    secret: OnceLock<[u8; 32]>,
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn sign(key: &[u8], text: &str) -> Vec<u8> {
    let Ok(mut m) = Hmac::<Sha256>::new_from_slice(key) else { return vec![] };
    m.update(text.as_bytes());
    m.finalize().into_bytes().to_vec()
}
/// As in `20261223T094500Z`.
fn stamp(ms: u64) -> String {
    let (days, rest) = (ms / 86_400_000, ms / 1000 % 86_400);
    // Counted in years that begin in March, so that a leap day comes last.
    let z = days + 719_468;
    let era = z / 146_097;
    let day = z % 146_097;
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let (d, month) = (of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    let year = year + era * 400 + u64::from(month <= 2);
    format!("{year:04}{month:02}{d:02}T{:02}{:02}{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}
impl Bucket {
    /// The headers that say who asks for this, in the way that AWS calls Signature Version 4.
    /// `query` is as it is in the address, with its parts in order.
    fn signed(&self, method: &str, path: &str, query: &str, body: &str, at: &str) -> Vec<(&'static str, String)> {
        let host = self.endpoint.split("://").nth(1).unwrap_or(&self.endpoint);
        let canonical = format!(
            "{method}\n{path}\n{query}\nhost:{host}\nx-amz-content-sha256:{body}\nx-amz-date:{at}\n\nhost;x-amz-content-sha256;x-amz-date\n{body}"
        );
        let day = at.get(..8).unwrap_or_default();
        let scope = format!("{day}/{}/s3/aws4_request", self.region);
        let text = format!("AWS4-HMAC-SHA256\n{at}\n{scope}\n{}", hex(&Sha256::digest(canonical)));
        let mut key = format!("AWS4{}", self.secret).into_bytes();
        for part in [day, &self.region, "s3", "aws4_request"] {
            key = sign(&key, part);
        }
        let signature = hex(&sign(&key, &text));
        let who = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature={signature}",
            self.key
        );
        vec![("x-amz-date", at.into()), ("x-amz-content-sha256", body.into()), ("authorization", who)]
    }
}
fn failed(what: &str, status: u16) -> io::Error {
    io::Error::other(format!("the bucket answered {status} to {what}"))
}

impl S3 {
    pub fn new(bucket: Bucket, folder: &Path, room: u64, part: u64, fresh: u64) -> io::Result<Self> {
        let blocks = folder.join("blocks");
        fs::create_dir_all(&blocks)?;
        fs::create_dir_all(folder.join("new"))?;
        let config = Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(120)))
            .timeout_global(Some(Duration::from_secs(3600)))
            .build();
        Ok(S3 {
            bucket,
            agent: config.into(),
            folder: folder.to_owned(),
            part,
            fresh,
            room,
            next: AtomicU64::new(0),
            open: Mutex::default(),
            secret: OnceLock::new(),
        })
    }
    /// Asks for what has this name, or with none for the bucket itself.
    fn ask(
        &self,
        method: &str,
        name: &str,
        query: &str,
        header: Option<(&str, String)>,
        body: Option<(&mut dyn Read, u64, &str)>,
    ) -> io::Result<Response<Body>> {
        let b = &self.bucket;
        let path = if name.is_empty() { format!("/{}", b.name) } else { format!("/{}/{}{name}", b.name, b.prefix) };
        let empty = hex(&Sha256::digest(b""));
        let digest = body.as_ref().map_or(empty.as_str(), |x| x.2);
        let mut r = Request::builder().method(method).uri(format!(
            "{}{path}{}{query}",
            b.endpoint,
            if query.is_empty() { "" } else { "?" }
        ));
        for (name, value) in b.signed(method, &path, query, digest, &stamp(now())) {
            r = r.header(name, value);
        }
        if let Some((name, value)) = header {
            r = r.header(name, value);
        }
        let done = match body {
            Some((from, size, _)) => {
                let r = r.header("content-length", size).body(SendBody::from_reader(from));
                r.map_err(ureq::Error::from).and_then(|r| self.agent.run(r))
            }
            None => r.body(()).map_err(ureq::Error::from).and_then(|r| self.agent.run(r)),
        };
        done.map_err(|e| io::Error::other(format!("the bucket cannot be reached: {e}")))
    }
    /// How large it is, if it is there.
    fn size(&self, hash: &str) -> io::Result<Option<u64>> {
        Ok(self.about(hash)?.map(|(size, _)| size))
    }
    /// How large it is and when it was last sent, in milliseconds since 1970, if it is there.
    fn about(&self, hash: &str) -> io::Result<Option<(u64, u64)>> {
        let r = self.ask("HEAD", hash, "", None, None)?;
        match r.status().as_u16() {
            200 => {
                let says = |name: &str| r.headers().get(name).and_then(|v| v.to_str().ok());
                let size = says("content-length").and_then(|v| v.parse().ok());
                let at = says("last-modified").and_then(|v| jiff::fmt::rfc2822::parse(v).ok());
                let at = at.and_then(|t| u64::try_from(t.timestamp().as_millisecond()).ok());
                let known = size.zip(at);
                Ok(Some(known.ok_or_else(|| io::Error::other("the bucket did not say how large and old a file is"))?))
            }
            404 => Ok(None),
            other => Err(failed("whether a file is there", other)),
        }
    }
    /// The shared secret as the bucket has it, if it has one.
    fn shared_secret(&self) -> io::Result<Option<[u8; 32]>> {
        let r = self.ask("GET", SECRET, "", None, None)?;
        match r.status().as_u16() {
            200 => {
                let mut key = Vec::new();
                r.into_body().into_reader().take(33).read_to_end(&mut key)?;
                key.try_into().map(Some).map_err(|_| io::Error::other(format!("{SECRET} is not 32 bytes long")))
            }
            404 => Ok(None),
            other => Err(failed("reading the secret of this server", other)),
        }
    }
    fn send(&self, file: &mut File, kept: &Kept) -> io::Result<()> {
        if kept.size <= self.part {
            file.seek(SeekFrom::Start(0))?;
            let r = self.ask("PUT", &kept.hash, "", None, Some((file, kept.size, &kept.hash)))?;
            return if r.status() == 200 { Ok(()) } else { Err(failed("a new file", r.status().as_u16())) };
        }
        let text = |mut r: Response<Body>, what: &str| {
            let text = r.body_mut().read_to_string().map_err(io::Error::other)?;
            // It can say in the text that it failed, after it began to answer that all is well.
            if r.status() == 200 && !text.contains("<Error>") {
                Ok(text)
            } else {
                Err(failed(what, r.status().as_u16()))
            }
        };
        let begun = text(
            self.ask("POST", &kept.hash, "uploads=", None, Some((&mut io::empty(), 0, &hex(&Sha256::digest(b"")))))?,
            "a large file",
        )?;
        let id = begun.split_once("<UploadId>").and_then(|x| x.1.split_once("</UploadId>")).map(|x| x.0);
        let id = encode(id.ok_or_else(|| io::Error::other("the bucket gave no name to a large file"))?);
        let mut parts = || {
            let mut list = String::from("<CompleteMultipartUpload>");
            for n in 0..kept.size.div_ceil(self.part) {
                let size = self.part.min(kept.size - n * self.part);
                file.seek(SeekFrom::Start(n * self.part))?;
                let mut sum = Sha256::new();
                io::copy(&mut Read::by_ref(file).take(size), &mut sum)?;
                let sum = hex(&sum.finalize());
                file.seek(SeekFrom::Start(n * self.part))?;
                let n = n + 1;
                let mut part = Read::by_ref(file).take(size);
                let r = self.ask(
                    "PUT",
                    &kept.hash,
                    &format!("partNumber={n}&uploadId={id}"),
                    None,
                    Some((&mut part, size, &sum)),
                )?;
                let tag = r.headers().get("etag").and_then(|t| t.to_str().ok()).unwrap_or_default().to_owned();
                if r.status() != 200 {
                    return Err(failed("part of a large file", r.status().as_u16()));
                }
                list += &format!("<Part><PartNumber>{n}</PartNumber><ETag>{tag}</ETag></Part>");
            }
            list += "</CompleteMultipartUpload>";
            let sum = hex(&Sha256::digest(&list));
            let body = Some((&mut list.as_bytes() as &mut dyn Read, list.len() as u64, sum.as_str()));
            text(self.ask("POST", &kept.hash, &format!("uploadId={id}"), None, body)?, "the end of a large file")
        };
        if let Err(e) = parts() {
            // Otherwise the parts would be paid for and never used.
            let _ = self.ask("DELETE", &kept.hash, &format!("uploadId={id}"), None, None);
            return Err(e);
        }
        Ok(())
    }
    /// Deletes the blocks of files that were not opened for the longest time, when there are too
    /// many.
    fn make_room(&self) -> io::Result<()> {
        let mut all = Vec::new();
        let mut size = 0;
        for f in fs::read_dir(self.folder.join("blocks"))? {
            let f = f?;
            // Another call may have deleted it in the meantime.
            let Ok(m) = f.metadata() else { continue };
            let held = std::os::unix::fs::MetadataExt::blocks(&m) * 512;
            size += held;
            all.push((m.modified()?, held, f.path()));
        }
        all.sort();
        for (_, held, path) in all {
            if size <= self.room {
                break;
            }
            // Whoever has it open can go on reading it.
            fs::remove_file(path)?;
            size -= held;
        }
        Ok(())
    }
}
/// For an address: everything but the plainest characters by its number.
fn encode(s: &str) -> String {
    let one = |b: u8| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
        _ => format!("%{b:02X}"),
    };
    s.bytes().map(one).collect()
}

/// The store, for use through [`files::store::Files`].
#[derive(Clone)]
pub struct Shared(pub Arc<S3>);
impl Shelf for Shared {
    fn put(&self, from: &mut dyn Read) -> io::Result<Kept> {
        let s = &self.0;
        let n = s.next.fetch_add(1, Ordering::Relaxed);
        let path = s.folder.join("new").join(n.to_string());
        let mut file = File::options().read(true).write(true).create_new(true).open(&path)?;
        // It goes away by itself when it is closed.
        fs::remove_file(&path)?;
        let kept = files::store::measure(from, &mut file)?;
        match s.about(&kept.hash)? {
            // It says that it is new, so nobody clears it up before a record names it.
            Some((size, at)) if size == kept.size && at + s.fresh > now() => {}
            None => s.send(&mut file, &kept)?,
            Some(_) => {
                s.send(&mut file, &kept)?;
                // Another server may have been about to delete the old one, which it does within
                // `SURE` of looking at it, or not at all.
                std::thread::sleep(2 * SURE);
                if s.about(&kept.hash)?.is_none() {
                    s.send(&mut file, &kept)?;
                }
            }
        }
        Ok(kept)
    }
    fn open(&self, hash: &str) -> io::Result<Option<Arc<dyn Contents>>> {
        if !files::store::is_hash(hash) {
            return Ok(None);
        }
        let s = &self.0;
        if let Some(f) = lock(&s.open).get(hash).and_then(Weak::upgrade) {
            return Ok(Some(f));
        }
        let Some(size) = s.size(hash)? else { return Ok(None) };
        s.make_room()?;
        let mut open = lock(&s.open);
        if let Some(f) = open.get(hash).and_then(Weak::upgrade) {
            return Ok(Some(f));
        }
        open.retain(|_, f| f.strong_count() > 0);
        let f = Arc::new(Far::open(s, hash, size)?);
        open.insert(hash.to_owned(), Arc::downgrade(&f));
        Ok(Some(f))
    }
    fn remove_older(&self, hash: &str, than: u64) -> io::Result<bool> {
        if !files::store::is_hash(hash) {
            return Ok(false);
        }
        let looked = std::time::Instant::now();
        let is_old = self.0.about(hash)?.is_some_and(|(_, at)| at < than.min(now().saturating_sub(self.0.fresh)));
        if !is_old || looked.elapsed() >= SURE {
            return Ok(false);
        }
        self.remove(hash)?;
        Ok(true)
    }
    fn key(&self) -> io::Result<[u8; 32]> {
        let s = &self.0;
        if let Some(k) = s.secret.get() {
            return Ok(*k);
        }
        let key = match s.shared_secret()? {
            Some(k) => k,
            None => {
                let mut new = [0; 32];
                getrandom::fill(&mut new).map_err(|e| io::Error::other(e.to_string()))?;
                let sum = hex(&Sha256::digest(new));
                let body = Some((&mut new.as_slice() as &mut dyn Read, 32, sum.as_str()));
                // Of several servers that start at once, only one gets to write it.
                let r = s.ask("PUT", SECRET, "", Some(("if-none-match", "*".into())), body)?;
                match r.status().as_u16() {
                    200 | 409 | 412 => {}
                    other => return Err(failed("a new secret", other)),
                }
                // Some services let the last one write it. Then all of them have to read that one.
                std::thread::sleep(Duration::from_secs(2));
                s.shared_secret()?.ok_or_else(|| io::Error::other("the bucket did not keep the secret"))?
            }
        };
        Ok(*s.secret.get_or_init(|| key))
    }
    fn list(&self, after: &str) -> io::Result<Vec<String>> {
        let s = &self.0;
        let prefix = &s.bucket.prefix;
        let mut from = format!("{prefix}{after}");
        loop {
            let query = format!("list-type=2&prefix={}&start-after={}", encode(prefix), encode(&from));
            let mut r = s.ask("GET", "", &query, None, None)?;
            if r.status() != 200 {
                return Err(failed("what files there are", r.status().as_u16()));
            }
            let text = r.body_mut().read_to_string().map_err(io::Error::other)?;
            let names: Vec<&str> =
                text.split("<Key>").skip(1).filter_map(|x| Some(x.split_once("</Key>")?.0)).collect();
            let hashes = names.iter().filter_map(|n| n.strip_prefix(prefix.as_str()));
            let hashes: Vec<String> = hashes.filter(|h| files::store::is_hash(h)).map(Into::into).collect();
            // Something else can be in the bucket too, even so much that it fills an answer.
            match names.last() {
                Some(last) if hashes.is_empty() => from = (*last).to_owned(),
                _ => return Ok(hashes),
            }
        }
    }
    fn remove(&self, hash: &str) -> io::Result<()> {
        if !files::store::is_hash(hash) {
            return Ok(());
        }
        let r = self.0.ask("DELETE", hash, "", None, None)?;
        match r.status().as_u16() {
            200 | 204 | 404 => Ok(()),
            other => Err(failed("deleting a file", other)),
        }
    }
}

/// A file in the bucket, and what is here of it. On disk, its blocks are where they are in the
/// file, and after them is a byte for each that says whether it is here.
struct Far {
    s: Arc<S3>,
    hash: String,
    size: u64,
    here: File,
    /// One at a time fetches, so that nothing is fetched twice.
    fetching: Mutex<()>,
}
impl Far {
    fn open(s: &Arc<S3>, hash: &str, size: u64) -> io::Result<Self> {
        let path = s.folder.join("blocks").join(hash);
        let here = File::options().read(true).write(true).create(true).truncate(false).open(path)?;
        let whole = size + size.div_ceil(BLOCK);
        if here.metadata()?.len() != whole {
            here.set_len(0)?;
            here.set_len(whole)?;
        }
        here.set_modified(std::time::SystemTime::now())?;
        Ok(Far { s: Arc::clone(s), hash: hash.into(), size, here, fetching: Mutex::new(()) })
    }
    fn is_here(&self, block: u64) -> io::Result<bool> {
        let mut mark = [0];
        self.here.read_exact_at(&mut mark, self.size + block)?;
        Ok(mark[0] == 1)
    }
    fn fetch(&self, block: u64) -> io::Result<()> {
        let _one = lock(&self.fetching);
        if self.is_here(block)? {
            return Ok(());
        }
        let from = block * BLOCK;
        let to = (from + BLOCK).min(self.size);
        let r = self.s.ask("GET", &self.hash, "", Some(("range", format!("bytes={from}-{}", to - 1))), None)?;
        if r.status() != 206 && !(r.status() == 200 && to - from == self.size) {
            return Err(failed("reading a file", r.status().as_u16()));
        }
        let mut data = Vec::new();
        r.into_body().into_reader().take(to - from).read_to_end(&mut data)?;
        if data.len() as u64 != to - from {
            return Err(io::Error::other("the bucket broke off in the middle of a file"));
        }
        self.here.write_all_at(&data, from)?;
        // Only now, and on disk in this order, so that a crash leaves no block that is not whole.
        self.here.sync_data()?;
        self.here.write_all_at(&[1], self.size + block)
    }
}
impl Contents for Far {
    fn size(&self) -> u64 {
        self.size
    }
    fn read_at(&self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        if at >= self.size || into.is_empty() {
            return Ok(0);
        }
        let block = at / BLOCK;
        if !self.is_here(block)? {
            self.fetch(block)?;
        }
        let left = ((block + 1) * BLOCK).min(self.size) - at;
        let n = into.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        self.here.read_exact_at(&mut into[..n], at)?;
        Ok(n)
    }
}

/// The bucket that the settings of this server name, if they do.
pub fn from_settings(get: impl Fn(&str) -> Option<String>, folder: &Path) -> Result<Option<Shared>, String> {
    let Some(name) = get("S3_BUCKET") else { return Ok(None) };
    let need = |n: &str| get(n).ok_or_else(|| format!("S3_BUCKET is set, so {n} is needed as well."));
    let region = get("AWS_REGION").unwrap_or_else(|| "us-east-1".into());
    let (name, prefix) = name.split_once('/').map_or((name.as_str(), ""), |x| x);
    let plain = |s: &str| s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._/".contains(&b));
    if !plain(name) || !plain(prefix) {
        return Err("S3_BUCKET is the name of a bucket, with a path after a slash if you like. Use letters, digits, dots, dashes and slashes.".into());
    }
    let prefix = if prefix.is_empty() { String::new() } else { format!("{}/", prefix.trim_end_matches('/')) };
    let bucket = Bucket {
        endpoint: get("S3_ENDPOINT")
            .unwrap_or_else(|| format!("https://s3.{region}.amazonaws.com"))
            .trim_end_matches('/')
            .into(),
        name: name.into(),
        prefix,
        region,
        key: need("AWS_ACCESS_KEY_ID")?,
        secret: need("AWS_SECRET_ACCESS_KEY")?,
    };
    let room = match get("S3_CACHE_GB") {
        None => 20,
        Some(n) => n.parse::<u64>().map_err(|_| "S3_CACHE_GB is a whole number.")?,
    };
    let s = S3::new(bucket, folder, room << 30, PART, FRESH)
        .map_err(|e| format!("Cannot use {}: {e}", folder.display()))?;
    // Better now than when someone needs a file.
    let s = Shared(Arc::new(s));
    s.0.size(&"0".repeat(64)).map_err(|e| format!("Cannot use the bucket {}: {e}", s.0.bucket.name))?;
    Ok(Some(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_written_as_the_protocol_wants_it() {
        assert_eq!(stamp(0), "19700101T000000Z");
        assert_eq!(stamp(1_709_210_096_000), "20240229T123456Z");
        assert_eq!(stamp(1_797_983_102_000), "20261222T234502Z");
    }

    /// From the documentation of Signature Version 4, "GET bucket lifecycle".
    #[test]
    fn a_request_is_signed_as_in_the_documentation() {
        let b = Bucket {
            endpoint: "https://examplebucket.s3.amazonaws.com".into(),
            name: String::new(),
            prefix: String::new(),
            region: "us-east-1".into(),
            key: "AKIAIOSFODNN7EXAMPLE".into(),
            secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
        };
        let headers = b.signed("GET", "/", "lifecycle=", &hex(&Sha256::digest(b"")), "20130524T000000Z");
        let signature = "fea454ca298b7da1c68078a5d1bdbfbbe0d65c699e0f91ac7a200a0136783543";
        assert!(headers[2].1.ends_with(signature), "{}", headers[2].1);
    }
}
