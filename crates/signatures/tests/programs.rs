//! Compared with the programs people sign with.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use signatures::{Kind, Signer, made_with, read_key, verify};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        // Short, because gpg keeps a socket in it.
        let d = std::env::temp_dir().join(format!("sig-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn write(&self, name: &str, what: &str) -> PathBuf {
        let p = self.0.join(name);
        fs::write(&p, what).unwrap();
        p
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(at: &Path, program: &str, args: &[&str]) -> (bool, String) {
    let out = Command::new(program).args(args).current_dir(at).env("GNUPGHOME", at).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr))
}
fn must(at: &Path, program: &str, args: &[&str]) -> String {
    let (ok, said) = run(at, program, args);
    assert!(ok, "{program} {args:?}: {said}");
    said
}

const DATA: &str = "tree 4b825dc642cb6eb9a060e54bf8d69288fbee4904\n\nA change\n";

#[test]
fn ssh_signatures_count_exactly_when_ssh_keygen_says_so() {
    let d = Dir::new("ssh");
    let mut keys = Vec::new();
    for (name, kind) in [("ed", &["ed25519"][..]), ("ec", &["ecdsa", "-b", "384"]), ("rsa", &["rsa", "-b", "2048"])] {
        must(&d.0, "ssh-keygen", &[&["-q", "-N", "", "-C", "someone@example.com", "-f", name, "-t"], kind].concat());
        d.write(name, &d.read(name));
        let key = read_key(&d.read(&format!("{name}.pub"))).unwrap();
        assert_eq!(key.kind, Kind::Ssh);
        assert!(!key.text.contains("example"), "the comment is left out: {}", key.text);
        assert!(must(&d.0, "ssh-keygen", &["-l", "-f", name]).contains(&key.fingerprint));
        fs::write(d.0.join("data"), DATA).unwrap();
        let _ = fs::remove_file(d.0.join("data.sig"));
        // It refuses keys that others can read.
        restrict(&d.0.join(name));
        must(&d.0, "ssh-keygen", &["-q", "-Y", "sign", "-f", name, "-n", "git", "data"]);
        let signature = d.read("data.sig");
        assert_eq!(made_with(&signature).as_deref(), Some(key.fingerprint.as_str()));
        assert!(verify(&key, DATA.as_bytes(), &signature));
        assert!(!verify(&key, b"another change", &signature));
        // A signature for signing in somewhere is not one for a commit.
        fs::remove_file(d.0.join("data.sig")).unwrap();
        must(&d.0, "ssh-keygen", &["-q", "-Y", "sign", "-f", name, "-n", "file", "data"]);
        assert!(!verify(&key, DATA.as_bytes(), &d.read("data.sig")));
        keys.push((key, signature));
    }
    for (i, (key, _)) in keys.iter().enumerate() {
        for (j, (_, signature)) in keys.iter().enumerate() {
            assert_eq!(verify(key, DATA.as_bytes(), signature), i == j);
        }
    }
    must(&d.0, "ssh-keygen", &["-q", "-N", "", "-f", "short", "-t", "rsa", "-b", "1024"]);
    assert!(read_key(&d.read("short.pub")).unwrap_err().0.contains("too short"));
    assert!(read_key(&d.read("ed")).unwrap_err().0.contains("private"));
}
fn restrict(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(p, fs::Permissions::from_mode(0o600)).unwrap();
}

#[test]
fn what_plumbline_signs_is_good_to_ssh_keygen() {
    let d = Dir::new("own");
    let signer = Signer::from_seed(&[7; 32]).unwrap();
    let again = Signer::read(&signer.to_text().unwrap()).unwrap();
    let signature = signer.sign(DATA.as_bytes()).unwrap();
    assert_eq!(again.sign(DATA.as_bytes()).unwrap(), signature, "the same each time");
    let key = signer.key().unwrap();
    assert!(verify(&key, DATA.as_bytes(), &signature));
    d.write("allowed", &format!("us {}\n", key.text));
    d.write("s", &signature);
    d.write("data", DATA);
    must(&d.0, "sh", &["-c", "ssh-keygen -Y verify -f allowed -I us -n git -s s < data"]);
}

#[test]
fn openpgp_signatures_count_when_made_with_a_key_that_may_sign() {
    let d = Dir::new("pgp");
    restrict_dir(&d.0);
    let gpg = |args: &[&str]| must(&d.0, "gpg", &[&["--batch", "--yes", "--quiet", "--passphrase", ""], args].concat());
    let fingerprint = |who: &str| {
        let list = gpg(&["--with-colons", "--fingerprint", who]);
        list.lines().find_map(|l| l.strip_prefix("fpr:")).unwrap().trim_matches(':').to_owned()
    };
    // One key that signs by itself, and one with a part for signing.
    for (who, main, part) in [("one@example.com", "ed25519", None), ("two@example.com", "rsa2048", Some("ed25519"))] {
        gpg(&["--quick-generate-key", who, main, if part.is_some() { "cert" } else { "sign" }, "never"]);
        let id = fingerprint(who);
        if let Some(p) = part {
            gpg(&["--quick-add-key", &id, p, "sign", "never"]);
        }
        d.write("data", DATA);
        gpg(&["--armor", "--export", "--output", "key", who]);
        let key = read_key(&d.read("key")).unwrap();
        assert_eq!((key.kind, &key.fingerprint), (Kind::Pgp, &id));
        gpg(&["--armor", "--local-user", who, "--digest-algo", "SHA256", "--output", "sig", "--detach-sign", "data"]);
        let signature = d.read("sig");
        assert!(key.names.contains(&made_with(&signature).unwrap()));
        assert!(verify(&key, DATA.as_bytes(), &signature));
        assert!(!verify(&key, b"another change", &signature));
        // Reading what was kept gives the same key.
        assert_eq!(read_key(&key.text).unwrap(), key);
        if part.is_some() {
            let list = gpg(&["--with-colons", "--fingerprint", who]);
            let sub = list.lines().filter_map(|l| l.strip_prefix("fpr:")).nth(1).unwrap().trim_matches(':').to_owned();
            let edit = format!(
                "printf 'key 1\\nrevkey\\ny\\n0\\n\\ny\\nsave\\n' | gpg --no-tty --quiet --passphrase '' --pinentry-mode loopback --command-fd 0 --edit-key {id}"
            );
            must(&d.0, "sh", &["-c", &edit]);
            gpg(&["--armor", "--export", "--output", "key", who]);
            let key = read_key(&d.read("key")).unwrap();
            assert!(!verify(&key, DATA.as_bytes(), &signature), "{sub} was revoked");
        }
        let revoke = format!("sed 's/^:---/---/' openpgp-revocs.d/{id}.rev | gpg --no-tty --quiet --batch --import");
        must(&d.0, "sh", &["-c", &revoke]);
        gpg(&["--armor", "--export", "--output", "key", who]);
        assert!(read_key(&d.read("key")).unwrap_err().0.contains("revoked"));
    }
    let (_, _) = run(&d.0, "gpgconf", &["--kill", "all"]);
}
fn restrict_dir(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(p, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn an_expired_key_does_not_sign() {
    let d = Dir::new("old");
    restrict_dir(&d.0);
    let gpg = |args: &[&str]| must(&d.0, "gpg", &[&["--batch", "--yes", "--quiet", "--passphrase", ""], args].concat());
    gpg(&[
        "--faked-system-time",
        "20200101T000000",
        "--quick-generate-key",
        "old@example.com",
        "ed25519",
        "sign",
        "20200201T000000",
    ]);
    gpg(&["--armor", "--export", "--output", "key", "old@example.com"]);
    d.write("data", DATA);
    let key = read_key(&d.read("key")).unwrap();
    for (when, good) in [("20200115T000000", true), ("20200301T000000", false)] {
        // gpg refuses to use an expired key, so the date is moved in the key it signs with.
        if !good {
            gpg(&["--faked-system-time", "20200102T000000", "--quick-set-expire", key.fingerprint.as_str(), "0"]);
        }
        gpg(&["--faked-system-time", when, "--armor", "--output", "sig", "--detach-sign", "data"]);
        assert_eq!(verify(&key, DATA.as_bytes(), &d.read("sig")), good, "{when}");
    }
    let (_, _) = run(&d.0, "gpgconf", &["--kill", "all"]);
}

#[test]
fn nonsense_is_refused_without_harm() {
    for t in [
        "",
        "ssh-ed25519",
        "ssh-ed25519 AAAA",
        "-----BEGIN PGP PUBLIC KEY BLOCK-----\n\nAAAA\n-----END PGP PUBLIC KEY BLOCK-----",
    ] {
        assert!(read_key(t).is_err(), "{t}");
        assert_eq!(made_with(t), None);
    }
    let key = Signer::from_seed(&[1; 32]).unwrap().key().unwrap();
    assert!(!verify(&key, b"", "-----BEGIN SSH SIGNATURE-----\nAAAA\n-----END SSH SIGNATURE-----"));
}
