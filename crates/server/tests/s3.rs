//! Files in a bucket, with a real service that speaks the protocol of S3.

// The service it is tested with is only in the development shell of Linux.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::{Files, Shelf};
use server::s3::{Bucket, S3, Shared};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

const MB: u64 = 1 << 20;

struct Service {
    child: Child,
    folder: PathBuf,
    port: u16,
}
impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
fn free() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}
impl Service {
    fn start() -> Self {
        let folder = std::env::temp_dir().join(format!("s3-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (at, port, rpc) = (folder.display(), free(), free());
        let secret = "ab".repeat(32);
        let settings = format!(
            "metadata_dir = \"{at}/meta\"\ndata_dir = \"{at}/data\"\ndb_engine = \"sqlite\"\nreplication_factor = 1\nrpc_bind_addr = \"127.0.0.1:{rpc}\"\nrpc_public_addr = \"127.0.0.1:{rpc}\"\nrpc_secret = \"{secret}\"\n[s3_api]\ns3_region = \"here\"\napi_bind_addr = \"127.0.0.1:{port}\"\n"
        );
        std::fs::write(folder.join("garage.toml"), settings).unwrap();
        let mut c = Self::command(&folder);
        let log = std::fs::File::create(folder.join("log")).unwrap();
        let child = c.arg("server").stdout(Stdio::null()).stderr(log).spawn().unwrap();
        let s = Service { child, folder, port };
        let id = (0..100)
            .find_map(|_| {
                std::thread::sleep(Duration::from_millis(100));
                let o = Self::command(&s.folder).args(["node", "id", "-q"]).output().unwrap();
                let up = Self::command(&s.folder).arg("status").output().unwrap().status.success();
                up.then(|| String::from_utf8(o.stdout).unwrap().split('@').next().unwrap().to_owned())
            })
            .expect("the service starts");
        s.run(&["layout", "assign", "-z", "one", "-c", "1G", &id]);
        s.run(&["layout", "apply", "--version", "1"]);
        s.run(&["bucket", "create", "files"]);
        s.run(&["key", "import", "--yes", "-n", "us", KEY, SECRET]);
        s.run(&["bucket", "allow", "--read", "--write", "files", "--key", "us"]);
        s
    }
    fn command(folder: &Path) -> Command {
        let mut c = Command::new("garage");
        c.arg("-c").arg(folder.join("garage.toml"));
        c
    }
    fn run(&self, args: &[&str]) {
        let o = Self::command(&self.folder).args(args).output().unwrap();
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }
    fn open(&self, cache: &str, secret: &str, room: u64) -> Shared {
        self.open_with(cache, secret, room, 3_600_000)
    }
    fn open_with(&self, cache: &str, secret: &str, room: u64, fresh: u64) -> Shared {
        let bucket = Bucket {
            endpoint: format!("http://127.0.0.1:{}", self.port),
            name: "files".into(),
            prefix: "plumbline/".into(),
            region: "here".into(),
            key: KEY.into(),
            secret: secret.into(),
        };
        Shared(Arc::new(S3::new(bucket, &self.folder.join(cache), room, 5 * MB, fresh).unwrap()))
    }
    fn kept(&self, cache: &str) -> u64 {
        let all = std::fs::read_dir(self.folder.join(cache).join("blocks")).unwrap();
        all.map(|f| f.unwrap().metadata().unwrap().blocks() * 512).sum()
    }
}
const KEY: &str = "GK0123456789abcdef01234567";
const SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Different everywhere, and the same each time.
fn data(size: u64, seed: u64) -> Vec<u8> {
    let mut x = seed;
    let mut next = || {
        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (x >> 56) as u8
    };
    (0..size).map(|_| next()).collect()
}

#[test]
fn files_are_kept_in_a_bucket_and_read_in_parts() {
    let s = Service::start();
    let one = Files::new(s.open("one", SECRET, 1 << 30));
    // Empty, small, and so large that it is sent in parts.
    let sizes = [0, 5, 4 * MB, 23 * MB + 7];
    let all: Vec<(Vec<u8>, String)> = sizes
        .into_iter()
        .map(|n| {
            let d = data(n, n + 1);
            let kept = one.put(&mut d.as_slice()).unwrap();
            assert_eq!((kept.size, &kept.hash), (n, &kernel::log::sha256_hex(&d)));
            // Again is no harm.
            assert_eq!(one.put(&mut d.as_slice()).unwrap(), kept);
            (d, kept.hash)
        })
        .collect();

    // Another server has them at once, and reads only what it needs.
    let two = Files::new(s.open("two", SECRET, 1 << 30));
    let mut listed = Vec::new();
    two.each(|h| {
        listed.push(h.to_owned());
        Ok(())
    })
    .unwrap();
    let mut hashes: Vec<String> = all.iter().map(|(_, h)| h.clone()).collect();
    hashes.sort();
    assert_eq!(listed, hashes);
    assert_eq!(s.open("two", SECRET, 1 << 30).list(&hashes[1]).unwrap(), hashes[2..]);
    // All servers have the same secret, also when they start at the same time, and after a restart.
    let secret = std::thread::scope(|t| {
        let other = t.spawn(|| one.secret("a").unwrap());
        assert_eq!(two.secret("a").unwrap(), other.join().unwrap());
        two.secret("a").unwrap()
    });
    assert_eq!(Files::new(s.open("later", SECRET, 1 << 30)).secret("a").unwrap(), secret);
    assert_ne!(two.secret("b").unwrap(), secret);
    let (large, hash) = &all[3];
    let f = two.open(hash).unwrap();
    let mut some = [0; 100];
    assert_eq!((f.size(), f.read_at(9 * MB, &mut some).unwrap()), (large.len() as u64, 100));
    assert_eq!(some, large[9 << 20..][..100]);
    assert!(s.kept("two") <= 5 * MB, "one block, not all of it");
    std::thread::scope(|t| {
        for _ in 0..4 {
            t.spawn(|| all.iter().for_each(|(d, h)| assert!(two.read(h).unwrap() == *d)));
        }
    });

    // After a restart what was read is still here, also when the bucket is gone.
    let again = s.open("two", SECRET, 1 << 30);
    let f = again.open(hash).unwrap().unwrap();
    two.remove(hash).unwrap();
    f.read_at(20 * MB, &mut some).unwrap();
    assert_eq!(some, large[20 << 20..][..100]);
    assert!(s.open("three", SECRET, 1 << 30).open(hash).unwrap().is_none());
    assert!(one.open("../secret").is_err() && one.open(&"0".repeat(64)).is_err());

    // Only what was not kept again lately can be cleared up.
    let (brief, small) = (s.open_with("brief", SECRET, 1 << 30, 3000), &all[1]);
    let now = || server::now() + 60_000;
    assert!(!two.remove_older(&small.1, now()).unwrap(), "it is new");
    std::thread::sleep(Duration::from_secs(5));
    let begun = server::now();
    assert!(!brief.remove_older(&small.1, begun - 60_000).unwrap());
    Files::new(brief.clone()).put(&mut small.0.as_slice()).unwrap();
    assert!(!brief.remove_older(&small.1, begun - 2000).unwrap(), "it was kept again");
    std::thread::sleep(Duration::from_secs(4));
    assert!(brief.remove_older(&small.1, now()).unwrap());
    assert!(!brief.remove_older(&small.1, now()).unwrap() && two.open(&small.1).is_err());
    two.put(&mut small.0.as_slice()).unwrap();

    // Little room is made by leaving out what was not used for the longest time.
    let small = Files::new(s.open("small", SECRET, 5 * MB));
    for (_, h) in &all[..3] {
        small.read(h).unwrap();
    }
    let new: Vec<String> = (0..4).map(|n| small.put(&mut data(3 * MB, 100 + n).as_slice()).unwrap().hash).collect();
    for (n, h) in new.iter().enumerate() {
        assert!(small.read(h).unwrap() == data(3 * MB, 100 + n as u64));
    }
    assert!(s.kept("small") <= 9 * MB, "{}", s.kept("small"));

    // The wrong password is a problem that passes, not a missing file.
    let wrong = Files::new(s.open("wrong", &"0".repeat(64), 1 << 30));
    assert!(matches!(wrong.open(&all[1].1).map(|_| ()), Err(kernel::Fault::Store(_))));
}
