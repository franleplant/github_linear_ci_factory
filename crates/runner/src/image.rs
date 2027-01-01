//! Container images: fetched once, unpacked, and shared by all steps that use them, who cannot
//! change them.

use crate::programs::{Users, open_to, run};
use crate::{Result, Trouble, While};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// How long an image that no step uses is kept.
const UNUSED: Duration = Duration::from_secs(7 * 24 * 3600);
/// How long a name such as `node:22` is taken to mean the same image.
const FRESH: Duration = Duration::from_secs(600);
/// A registry that does not answer once in a while is asked again, and one that says no is not.
const AGAIN: &str = "--retry-times=2";

#[derive(Clone, Debug)]
pub struct Image {
    pub digest: String,
    /// Its files, unpacked.
    pub files: PathBuf,
    /// What it runs by itself.
    pub command: Vec<String>,
    pub at: String,
    pub env: Vec<(String, String)>,
}

/// The images on this machine.
pub struct Images {
    dir: PathBuf,
    users: Users,
    /// Where to look first for what is on Docker Hub, which counts how often it is asked.
    mirror: Option<String>,
    /// What each name meant when it was last looked up. Locked while an image is fetched, so that
    /// steps that need the same one fetch it once.
    known: Mutex<BTreeMap<String, (String, Instant)>>,
}
impl Images {
    pub fn open(dir: &Path, users: Users, mirror: Option<String>) -> Result<Images> {
        fs::create_dir_all(dir).while_(format!("Making {}", dir.display()))?;
        open_to(dir)?;
        Ok(Images { dir: dir.to_owned(), users, mirror, known: Mutex::default() })
    }

    pub fn get(&self, name: &str, go_on: &dyn Fn() -> bool) -> Result<Image> {
        // A name is given to a program, and must not be read as an option or another kind of place.
        if name.is_empty() || name.starts_with('-') || name.contains(|c: char| c.is_whitespace() || c.is_control()) {
            return Err(Trouble::Failed(format!("{name:?} is not the name of an image.")));
        }
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let digest = match (name.split_once('@'), known.get(name)) {
            (Some((_, d)), _) => d.to_owned(),
            (None, Some((d, at))) if at.elapsed() < FRESH => d.clone(),
            (None, _) => {
                let out = self.from(name, |from| {
                    let mut c = Command::new("skopeo");
                    c.args(["inspect", AGAIN, "--no-tags", "--format", "{{.Digest}}", from]);
                    run(&mut c, &format!("Looking up the image {name}"), go_on)
                })?;
                String::from_utf8_lossy(&out.stdout).lines().last().unwrap_or_default().trim().to_owned()
            }
        };
        let folder = digest.replace(':', "-");
        if !folder.starts_with("sha256-") || !folder.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(Trouble::Failed(format!("The image {name} has no usable digest: {digest}.")));
        }
        let at = self.dir.join(&folder);
        if !at.join("used").exists() {
            self.unpack(name, &digest, &at, go_on)?;
        }
        // Also what tells later that it is still needed.
        fs::write(at.join("used"), name).while_("Noting that an image is used")?;
        known.insert(name.to_owned(), (digest.clone(), Instant::now()));
        drop(known);
        read(&at, digest)
    }

    /// Asks each place that has the image, until one answers. They all have the same under one digest.
    fn from<T>(&self, name: &str, ask: impl Fn(&str) -> Result<T>) -> Result<T> {
        if let (Some(m), Some(rest)) = (&self.mirror, name.strip_prefix("docker.io/")) {
            match ask(&format!("docker://{m}/{rest}")) {
                Err(Trouble::Failed(_)) => {}
                done => return done,
            }
        }
        ask(&format!("docker://{name}"))
    }

    fn unpack(&self, name: &str, digest: &str, to: &Path, go_on: &dyn Fn() -> bool) -> Result<()> {
        let new = self.dir.join("new");
        // Left over from a runner that was ended in the middle.
        for old in [&new, to] {
            if old.exists() {
                fs::remove_dir_all(old).while_(format!("Removing {}", old.display()))?;
            }
        }
        fs::create_dir(&new).while_("Making room for an image")?;
        // By digest, so that it is the one looked up even if the name was given to another since.
        let plain = name.split_once('@').map_or(name, |(n, _)| n);
        let plain = match plain.rsplit_once(':') {
            Some((n, tag)) if !tag.contains('/') => n,
            _ => plain,
        };
        let place = format!("oci:{}:image", new.join("packed").display());
        self.from(&format!("{plain}@{digest}"), |from| {
            let mut c = Command::new("skopeo");
            // Which images to trust is decided by the workflow, which names them.
            c.args(["--insecure-policy", "copy", AGAIN, "--quiet", from, &place]);
            run(&mut c, &format!("Fetching the image {name}"), go_on)
        })?;

        let mut c = Command::new("umoci");
        c.args(["unpack", "--image"]).arg(format!("{}:image", new.join("packed").display()));
        match self.users.root() {
            Some(first) => {
                let map = format!("0:{first}:65536");
                c.args(["--uid-map", &map, "--gid-map", &map]);
            }
            None => {
                c.arg("--rootless");
            }
        }
        c.arg(new.join("image"));
        run(&mut c, &format!("Unpacking the image {name}"), go_on)?;
        open_to(&new.join("image"))?;
        fs::rename(new.join("image"), to).while_("Keeping an image")?;
        fs::remove_dir_all(&new).while_("Tidying up after an image")
    }

    /// Removes images that were not used for a while. For when nothing runs.
    pub fn tidy(&self) {
        let _all = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        for e in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let used = fs::metadata(e.path().join("used")).and_then(|m| m.modified());
            if used.is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d > UNUSED)) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
}

fn read(at: &Path, digest: String) -> Result<Image> {
    let text = fs::read(at.join("config.json")).while_("Reading how an image starts")?;
    let v: Value = serde_json::from_slice(&text).while_("Reading how an image starts")?;
    let p = &v["process"];
    let list = |v: &Value| -> Vec<String> {
        v.as_array().into_iter().flatten().filter_map(|a| a.as_str().map(str::to_owned)).collect()
    };
    let env = list(&p["env"]).iter().filter_map(|e| e.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
    Ok(Image {
        digest,
        files: at.join("rootfs"),
        command: list(&p["args"]),
        at: p["cwd"].as_str().unwrap_or("/").to_owned(),
        env,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn a_registry_that_breaks_off_is_asked_again() {
        let registry = TcpListener::bind("127.0.0.1:0").unwrap();
        let name = format!("{}/shop:1", registry.local_addr().unwrap());
        // It hangs up each time, which looks like trouble on the way and not like a no.
        let times = std::sync::Arc::new(Mutex::new(0));
        let heard = times.clone();
        std::thread::spawn(move || {
            for one in registry.incoming() {
                drop(one);
                *heard.lock().unwrap() += 1;
            }
        });
        let dir = std::env::temp_dir().join(format!("images-{}", std::process::id()));
        let images = Images::open(&dir, Users::One, None).unwrap();
        let said = images.get(&name, &|| true).unwrap_err();
        fs::remove_dir_all(&dir).unwrap();
        assert!(matches!(said, Trouble::Failed(_)), "{said:?}");
        assert!(*times.lock().unwrap() >= 3, "asked {} times", times.lock().unwrap());
    }
}
