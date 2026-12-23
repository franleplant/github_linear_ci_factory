//! Both stores keep what they are given, under a name that says what it is.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use proptest::prelude::*;
use std::collections::BTreeSet;
use std::io::{self, Read};
use std::path::PathBuf;

struct Temporary(PathBuf);
impl Temporary {
    fn new(name: &str) -> Self {
        let at = std::env::temp_dir().join(format!("files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        Temporary(at)
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 100, failure_persistence: None, ..ProptestConfig::default() })]
    #[test]
    fn a_directory_and_memory_keep_the_same_things(all in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..200), 1..8), at in 0u64..250, length in 0usize..250) {
        let folder = Temporary::new("same");
        let (a, b) = (Files::directory(&folder.0).unwrap(), Files::memory());
        let mut names = BTreeSet::new();
        for bytes in &all {
            let kept = a.put(&mut bytes.as_slice()).unwrap();
            prop_assert_eq!(&kept, &b.put(&mut bytes.as_slice()).unwrap());
            prop_assert_eq!(&kept.hash, &kernel::log::sha256_hex(bytes));
            names.insert(kept.hash.clone());
            for f in [&a, &b] {
                prop_assert_eq!(&f.read(&kept.hash).unwrap(), bytes);
                let mut part = vec![0; length];
                let n = f.open(&kept.hash).unwrap().read_at(at, &mut part).unwrap();
                let from = (at as usize).min(bytes.len());
                prop_assert_eq!(&part[..n], &bytes[from..(from + length).min(bytes.len())]);
            }
        }
        prop_assert_eq!(names.len(), all.iter().collect::<BTreeSet<_>>().len());
        for h in &names {
            a.remove(h).unwrap();
            prop_assert!(a.open(h).is_err());
        }
    }
}

struct Breaks(usize);
impl Read for Breaks {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.0 == 0 {
            return Err(io::ErrorKind::ConnectionReset.into());
        }
        self.0 -= 1;
        into[0] = b'x';
        Ok(1)
    }
}

#[test]
fn an_upload_that_breaks_off_leaves_nothing_and_no_name_reaches_outside() {
    let folder = Temporary::new("broken");
    let f = Files::directory(&folder.0).unwrap();
    assert!(f.put(&mut Breaks(5)).is_err());
    assert_eq!(std::fs::read_dir(folder.0.join("new")).unwrap().count(), 0);
    std::fs::write(folder.0.join("secret"), "s").unwrap();
    for name in ["../secret", "secret", "", "é", "../../../../etc/passwd"] {
        assert!(f.open(name).is_err(), "{name}");
        f.remove(name).unwrap();
    }
    assert!(folder.0.join("secret").exists());
}

#[test]
fn what_something_is_comes_from_its_contents() {
    use files::media::of;
    assert_eq!(of(b"\x89PNG\r\n\x1a\n...."), "image/png");
    assert_eq!(of(b"\0\0\0\x18ftypisom"), "video/mp4");
    assert_eq!(of(b"RIFF....WEBPVP8 "), "image/webp");
    assert_eq!(of(b"<html><script>"), "text/plain; charset=utf-8");
    assert_eq!(of("caf\u{e9}".as_bytes()), "text/plain; charset=utf-8");
    assert_eq!(of(&"caf\u{e9}".as_bytes()[..4]), "text/plain; charset=utf-8");
    assert_eq!(of(b"\xff\xfe\x00"), "application/octet-stream");
    assert_eq!(of(b""), "text/plain; charset=utf-8");
}
