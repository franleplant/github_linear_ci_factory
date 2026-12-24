//! One step, from the moment this machine takes it until the server knows how it went.

use crate::client::{Server, again, call};
use crate::door::{self, Terminal};
use crate::hands::Hands;
use crate::image::{Image, Images};
use crate::limits::Limits;
use crate::log::{self, Written};
use crate::proofs::Proofs;
use crate::proxy::{HERE, Proxy, Reach, SOCKET, is_here};
use crate::sandbox::{At, OURS, Pod, Program, Running, Users, WORK, confined, open_to, run, unprivileged, way_out};
use crate::{Result, Trouble, While, folder};
use base64::Engine as _;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use workflows::definition::{CacheOf, Kind, Service};
use workflows::doors::DoorKind;
use workflows::engine::OUTPUT;
use workflows::expr::fits;
use workflows::hide::Hider;
use workflows::kept::Found;
use workflows::model::FailedCase;
use workflows::origin::UsedImage;
use workflows::runners::{Finished, HOLD, Part, Renewed, ValuesOut, Work};

/// Code that is in a folder of this machine, and not on a server.
#[derive(Clone, Debug)]
pub struct OnDisk {
    pub folder: PathBuf,
    pub commit: Option<String>,
}

/// What is the same for all steps on this machine.
pub struct Here {
    /// What steps work on, if not what their run is about.
    pub code: Option<OnDisk>,
    /// This program, to be started again inside a step's network.
    pub program: PathBuf,
    pub users: Users,
    pub images: Images,
    pub limits: Limits,
    /// Where steps get their folders.
    pub steps: PathBuf,
    /// For steps that name no image.
    pub image: String,
    /// The certificates that steps should trust, if not those of their image.
    pub ca: Option<PathBuf>,
    /// The server's address, and its organization.
    pub url: String,
    pub org: String,
    /// Everything but the hosts, which come from the workflow.
    pub reach: Reach,
}
impl Here {
    /// The server's address as steps reach it.
    fn url_inside(&self) -> String {
        let (host, port) = &self.reach.server;
        if is_here(host) { format!("http://{HERE}:{port}") } else { self.url.clone() }
    }
}

/// How often the server is told that the step is still worked on.
const RENEW: Duration = Duration::from_secs(10);
/// Proofs of who a step is last for ten minutes, and a program may take some to use one.
const RENEW_PROOFS: Duration = Duration::from_secs(4 * 60);
/// The step may be given to another machine after this long without an answer.
const LAPSE: Duration = Duration::from_millis(HOLD - 10_000);
/// How long the command of a preview may take before it answers.
const READY: Duration = Duration::from_secs(30 * 60);
/// How long the server may be away when a step has ended.
const PATIENCE: Duration = Duration::from_secs(600);

/// Does the work and reports it.
pub fn work(here: &Here, s: &dyn Server, w: &Work, token: &str) {
    let stop = AtomicBool::new(false);
    let over = AtomicBool::new(false);
    let images = Mutex::new(Vec::new());
    let result = std::thread::scope(|scope| {
        let keeper = scope.spawn(|| hold(s, w, &stop, &over));
        let result = attempt(here, s, w, token, &images, &|| !stop.load(Ordering::Relaxed));
        over.store(true, Ordering::Relaxed);
        keeper.thread().unpark();
        result
    });
    let (ok, output, note, by_command) = match result {
        Ok(output) => (true, output, String::new(), false),
        Err(Trouble::Command(why)) => (false, Value::Null, why, true),
        Err(Trouble::Failed(why)) => (false, Value::Null, why, false),
        // It is no longer this machine's to report on.
        Err(Trouble::Stopped) => return,
    };
    let images = images.into_inner().unwrap_or_default();
    let mut input =
        json!({ "attempt": w.attempt, "ok": ok, "output": output, "note": shortened(&note), "by_command": by_command });
    input["images"] = json!(images);
    let until = Instant::now() + PATIENCE;
    let told = call::<Finished>(s, "machines.finish", &input, || Instant::now() < until);
    if let Err(Trouble::Failed(why)) = told {
        eprintln!("The server did not take the result of {}: {why}", w.name);
    }
}
fn shortened(text: &str) -> String {
    if text.chars().count() <= 1000 { text.into() } else { text.chars().take(1000).chain(['…']).collect() }
}

/// Keeps the step for this machine, and notices when it has to stop.
fn hold(s: &dyn Server, w: &Work, stop: &AtomicBool, over: &AtomicBool) {
    let mut last = Instant::now();
    loop {
        std::thread::park_timeout(RENEW);
        if over.load(Ordering::Relaxed) {
            return;
        }
        let asked = Instant::now();
        let go_on = || !over.load(Ordering::Relaxed) && last.elapsed() < LAPSE;
        match call::<Renewed>(s, "machines.renew", &json!({ "attempt": w.attempt }), go_on) {
            Ok(Renewed { go_on: true, .. }) => last = asked,
            _ => return stop.store(true, Ordering::Relaxed),
        }
    }
}

/// A step's folder on this machine, gone when it has ended.
struct Room(PathBuf);
impl Drop for Room {
    fn drop(&mut self) {
        if let Err(e) = folder::remove(&self.0) {
            eprintln!("Cannot remove {}: {e}", self.0.display());
        }
    }
}

fn attempt(
    here: &Here,
    s: &dyn Server,
    w: &Work,
    token: &str,
    images: &Mutex<Vec<UsedImage>>,
    go_on: &(dyn Fn() -> bool + Sync),
) -> Result<Value> {
    let ValuesOut { values: secrets, proofs } = if w.secrets.is_empty() && w.prove.is_empty() {
        ValuesOut { values: BTreeMap::new(), proofs: BTreeMap::new() }
    } else {
        call(s, "machines.secrets", &json!({ "attempt": w.attempt }), go_on)?
    };
    let hide = secrets.values().cloned().chain([token.to_owned()]);
    let hide: Vec<String> = hide.chain(proofs.values().flat_map(|p| Proofs::hidden(p))).collect();
    let hider = Hider::new(hide.iter().map(String::as_str))?;
    let proofs = Proofs::new(proofs, here.users.root(), RENEW_PROOFS);
    // More are added while it runs.
    let hide = Mutex::new(hide);
    let over = AtomicBool::new(false);
    let (to, from) = std::sync::mpsc::channel();
    let result = std::thread::scope(|scope| {
        // The end of a log is worth sending even if the step has to stop.
        let until = Instant::now();
        let patient = move || go_on_for(until);
        scope.spawn(move || log::send(from, s, &w.attempt, hider, &patient));
        let (tell, told) = std::sync::mpsc::channel::<Tell>();
        scope.spawn(move || {
            // Ends with the step's way out, which holds the other end.
            for (host, answer) in told {
                let input = json!({ "attempt": w.attempt, "reaches": host });
                let agreed = call::<Renewed>(s, "machines.renew", &input, go_on).is_ok_and(|r| r.go_on);
                let _ = answer.send(agreed);
            }
        });
        let renewing = (!w.prove.is_empty()).then(|| {
            let (log, proofs, over, hide) = (to.clone(), &proofs, &over, &hide);
            scope.spawn(move || proofs.renew(s, w, over, go_on, hide, &log))
        });
        let step = Step { here, s, w, token, go_on, log: to, tell, images, hide: &hide, proofs: &proofs };
        let result = step.run(&secrets);
        over.store(true, Ordering::Relaxed);
        if let Some(r) = renewing {
            r.thread().unpark();
        }
        if let Err(Trouble::Failed(why) | Trouble::Command(why)) = &result {
            step.note(why);
        }
        result
    });
    let hide = hide.into_inner().unwrap_or_else(PoisonError::into_inner);
    // What the server keeps must not depend on it alone to hide them.
    match result {
        Ok(v) => {
            let text = Hider::text(&hide, &v.to_string())?;
            Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
        }
        Err(Trouble::Failed(why)) => Err(Trouble::Failed(Hider::text(&hide, &why)?)),
        Err(e) => Err(e),
    }
}
/// Copies a text file without the secrets of the step (G14). Gives false for one that is not text:
/// changing a program or a picture would break it.
fn hide_in(from: &Path, to: &Path, hide: &[String]) -> std::io::Result<bool> {
    let mut from = BufReader::new(fs::File::open(from)?);
    if from.fill_buf()?.contains(&0) {
        return Ok(false);
    }
    let mut hider = Hider::new(hide.iter().map(String::as_str)).map_err(std::io::Error::other)?;
    let mut to = BufWriter::new(fs::File::create(to)?);
    let mut buffer = vec![0; 256 << 10];
    loop {
        match from.read(&mut buffer)? {
            0 => break,
            n => to.write_all(&hider.feed(&buffer[..n]))?,
        }
    }
    to.write_all(&hider.finish())?;
    to.flush()?;
    Ok(true)
}
/// A log is only waited for as long as a result would be.
fn go_on_for(since: Instant) -> bool {
    since.elapsed() < Duration::from_secs(7 * 24 * 3600)
}

/// An address that the step is about to reach, and where to say whether it can.
type Tell = (String, Sender<bool>);

pub struct Step<'a> {
    pub here: &'a Here,
    pub s: &'a dyn Server,
    pub w: &'a Work,
    token: &'a str,
    pub go_on: &'a dyn Fn() -> bool,
    pub log: Sender<Written>,
    tell: Sender<Tell>,
    /// What it runs in, for the record of where its files came from.
    images: &'a Mutex<Vec<UsedImage>>,
    hide: &'a Mutex<Vec<String>>,
    proofs: &'a Proofs,
}

/// A cache of the step: where its folders are while the step runs.
struct Cached<'a> {
    of: &'a CacheOf,
    key: String,
    /// Another run already saved exactly this.
    exact: bool,
}

impl Step<'_> {
    pub fn note(&self, text: &str) {
        let _ = self.log.send(Written::Note(text.to_owned()));
    }

    /// What never leaves this machine, as of now.
    pub fn hide(&self) -> Vec<String> {
        self.hide.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn run(&self, secrets: &BTreeMap<String, String>) -> Result<Value> {
        let (here, w) = (self.here, self.w);
        let doing = "Making a folder for the step";
        let room = Room(here.steps.join(crate::random()?));
        let root = here.users.root();
        fs::create_dir(&room.0).while_(doing)?;
        open_to(&room.0)?;
        fs::create_dir(room.0.join("net")).while_(doing)?;
        for d in ["work", "ours", "caches"] {
            let at = folder::make(&room.0, d, root).while_(doing)?;
            // Other people may use this machine.
            fs::set_permissions(&at, std::os::unix::fs::PermissionsExt::from_mode(0o700)).while_(doing)?;
        }

        // Fetched first, because they take longest and nothing else depends on them.
        let name = w.image.as_deref().unwrap_or(&here.image);
        let image = here.images.get(name, self.go_on)?;
        self.note(&format!("Image {name}, {}", image.digest));
        let images: Vec<Image> =
            w.services.iter().map(|v| here.images.get(&v.image, self.go_on)).collect::<Result<_>>()?;

        let names = std::iter::once(name).chain(w.services.iter().map(|v| v.image.as_str()));
        let used = names.zip(std::iter::once(&image).chain(&images));
        let used = used.map(|(n, i)| UsedImage { name: n.to_owned(), digest: i.digest.clone() });
        self.images.lock().unwrap_or_else(PoisonError::into_inner).extend(used);

        self.check_out(&room.0)?;
        if let Some(s) = &w.split
            && self.divide(&room.0, s)? == 0
        {
            self.note("There are more parts than files, and nothing is left for this one");
            return Ok(Value::Null);
        }
        for (name, id) in &w.take {
            self.take(&room.0, name, id)?;
        }
        let caches: Vec<Cached> =
            w.cache.iter().enumerate().map(|(n, c)| self.restore(&room.0, n, c, &image)).collect::<Result<_>>()?;

        let group = here.limits.group(&room.0.file_name().unwrap_or_default().to_string_lossy()[..16], w.size);
        let group = group.while_("Setting the step's limits")?;
        let mut reach = here.reach.clone();
        reach.hosts = w.reach.clone();
        let log = self.log.clone();
        let tell = self.tell.clone();
        let net = room.0.join("net");
        // Open until the step has ended.
        let _way_out = Proxy::serve(
            &net,
            reach,
            move |host| {
                let text = format!("Blocked a connection to {host}. Add it to may.reach in the workflow to allow it");
                let _ = log.send(Written::Note(text));
            },
            move |host| {
                let (answer, agreed) = std::sync::mpsc::channel();
                tell.send((host.to_owned(), answer)).is_ok() && agreed.recv().unwrap_or(false)
            },
        )
        .while_("Opening the way out")?;
        folder::own(&net.join(SOCKET), root).while_("Opening the way out")?;
        let mut pod = Pod::open(&here.program, here.users, &room.0, group)?;

        let mut services: Vec<Running> = Vec::new();
        for (n, (v, image)) in w.services.iter().zip(&images).enumerate() {
            services.push(self.serve(&pod, n, v, image)?);
        }
        let (env, folders) = self.prepare(&room.0, &image, &caches, secrets)?;
        let ended = match w.kind {
            Kind::Command => {
                let command = w.command.as_deref().unwrap_or_default();
                self.command(&pod, &room.0, command, &image, env, folders).map(Some)
            }
            Kind::Agent => {
                let hands = Hands { step: self, pod: &pod, room: &room.0 };
                hands.work(&image, env, folders).map(|()| None)
            }
            _ => Err(Trouble::Failed("This machine cannot do this kind of step. Update its runner program.".into())),
        }?;
        drop(services);
        let ran_out = pod.group.ran_out();
        let lost = !pod.alive();
        drop(pod);

        let Some(status) = ended else {
            self.keep(&room.0)?;
            self.save_all(&room.0, &caches)?;
            return Ok(Value::Null);
        };
        let result = if status.success() {
            self.output(&room.0)
        } else if ran_out {
            let (_, memory) = w.size.holds();
            Err(Trouble::Failed(format!("It used up the {memory} GB of memory of its machine size.")))
        } else if lost {
            Err(Trouble::Failed("The step's network was lost on this machine. Run it again.".into()))
        } else {
            Err(match status.code() {
                Some(n) => Trouble::Command(format!("The command ended with code {n}.")),
                None => Trouble::Failed("The command was ended from outside.".into()),
            })
        };
        // Also after a failure, when results and recordings are needed most.
        self.keep(&room.0)?;
        if result.is_ok() {
            self.save_all(&room.0, &caches)?;
        }
        result
    }
    fn save_all(&self, room: &Path, caches: &[Cached]) -> Result<()> {
        for (n, c) in caches.iter().enumerate().filter(|(_, c)| !c.exact) {
            // The step did its work, so this only makes the next one slower.
            match self.save(room, n, c) {
                Err(Trouble::Failed(why)) => self.note(&format!("The cache {} was not saved: {why}", c.of.name)),
                done => done?,
            }
        }
        Ok(())
    }
    /// Puts the commit that the run is about in the step's folder.
    fn check_out(&self, room: &Path) -> Result<()> {
        if let Some(c) = &self.here.code {
            return self.copy(room, c);
        }
        let Some(c) = &self.w.contents else { return Ok(()) };
        let doing = format!("Fetching {}", c.repo);
        let work = room.join("work");
        // As the step's own user. Git takes its settings from here alone, and the key from its
        // environment, where other programs do not see it.
        let git = |args: &[&str]| {
            let mut git = unprivileged(self.here.users);
            git.arg("git").args(args).current_dir(&work);
            for v in ["HTTPS_PROXY", "https_proxy", "NO_PROXY", "no_proxy", "GIT_SSL_CAINFO", "SSL_CERT_FILE"] {
                git.envs(std::env::var_os(v).map(|is| (v, is)));
            }
            if let Some(ca) = &self.here.ca {
                git.env("GIT_SSL_CAINFO", ca);
            }
            git.envs(self.git(&self.here.url));
            git.env("HOME", "/nonexistent").env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_TERMINAL_PROMPT", "0");
            run(&mut git, &doing, self.go_on)
        };
        let address = |url: &str| format!("{url}/git/{}/{}", self.here.org, c.repo);
        git(&["init", "--quiet", "--initial-branch", "main"])?;
        git(&["fetch", "--quiet", "--depth", "1", "--", &address(&self.here.url), &c.commit])?;
        if !self.w.only.is_empty() {
            let all = git(&["ls-tree", "-r", "-z", "--name-only", "FETCH_HEAD"])?.stdout;
            let names: Vec<&[u8]> = all.split(|b| *b == 0).filter(|n| self.is_given(n)).collect();
            let list = room.join("given");
            fs::write(&list, names.join(&0)).while_(&doing)?;
            folder::own(&list, self.here.users.root()).while_(&doing)?;
            if !names.is_empty() {
                let from = format!("--pathspec-from-file={}", list.display());
                git(&["--literal-pathspecs", "checkout", "--quiet", &from, "--pathspec-file-nul", "FETCH_HEAD"])?;
            }
            // Everything else is in there too.
            run(confined(self.here.users, &work).args(["rm", "-rf", ".git"]), &doing, self.go_on)?;
            fs::remove_file(&list).while_(&doing)?;
            let count = match names.len() {
                1 => "1 file".to_owned(),
                n => format!("{n} files"),
            };
            self.note(&format!("Checked out {} of {}, which is what this step depends on", count, c.commit));
            return Ok(());
        }
        git(&["checkout", "--quiet", "--detach", "FETCH_HEAD"])?;
        git(&["remote", "add", "origin", &address(&self.here.url_inside())])?;
        self.note(&format!("Checked out {}", c.commit));
        Ok(())
    }
    /// Whether the command gets to see this file of the repository.
    fn is_given(&self, name: &[u8]) -> bool {
        let only = &self.w.only;
        !name.is_empty() && (only.is_empty() || only.iter().any(|p| fits(p, &String::from_utf8_lossy(name))))
    }
    /// Copies what Git knows or would add, as it is now, with the last commit to compare to.
    fn copy(&self, room: &Path, c: &OnDisk) -> Result<()> {
        let doing = format!("Copying {}", c.folder.display());
        let ours = |program: &str, at: &Path| {
            let mut p = std::process::Command::new(program);
            p.current_dir(at).stdin(std::process::Stdio::null());
            p
        };
        let list = ours("git", &c.folder)
            .args(["ls-files", "--cached", "--others", "--exclude-standard", "-z"])
            .output()
            .while_(&doing)?;
        if !list.status.success() {
            return Err(Trouble::Failed(format!("{doing}: {}", String::from_utf8_lossy(&list.stderr).trim())));
        }
        // Git still lists what was deleted since the last commit.
        let there = |name: &&[u8]| {
            let name = Path::new::<std::ffi::OsStr>(std::os::unix::ffi::OsStrExt::from_bytes(name));
            !name.as_os_str().is_empty() && c.folder.join(name).symlink_metadata().is_ok()
        };
        let mut names: Vec<&[u8]> = list.stdout.split(|b| *b == 0).filter(there).filter(|n| self.is_given(n)).collect();
        names.sort_unstable();
        names.dedup();
        let count = names.len();
        let near = room.join("near");
        fs::create_dir(&near).while_(&doing)?;
        let (names_at, packed) = (near.join("names"), room.join("code.tar"));
        fs::write(&names_at, names.join(&0)).while_(&doing)?;
        let mut tar = ours("tar", &c.folder);
        tar.args(["--create", "--no-recursion", "--null", "--verbatim-files-from", "--files-from"]).arg(&names_at);
        run(tar.arg("--file").arg(&packed), &doing, self.go_on)?;
        if c.commit.is_some() && self.w.only.is_empty() {
            let copy = near.join("git");
            let from = format!("file://{}", c.folder.display());
            let mut git = ours("git", &near);
            git.args(["clone", "--quiet", "--depth", "1", "--no-checkout", "--", &from]).arg(&copy);
            run(&mut git, &doing, self.go_on)?;
            let mut git = ours("git", &copy);
            run(git.args(["reset", "--quiet"]), &doing, self.go_on)?;
            let mut git = ours("git", &copy);
            run(git.args(["remote", "remove", "origin"]), &doing, self.go_on)?;
            let mut tar = ours("tar", &copy);
            run(tar.arg("--append").arg("--file").arg(&packed).arg(".git"), &doing, self.go_on)?;
        }
        folder::own(&packed, self.here.users.root()).while_(&doing)?;
        let work = room.join("work");
        let mut tar = confined(self.here.users, &work);
        tar.args(["tar", "--extract", "--no-same-owner", "--file"]).arg(&packed).arg("--directory").arg(&work);
        run(&mut tar, &doing, self.go_on)?;
        fs::remove_file(&packed).while_(&doing)?;
        fs::remove_dir_all(&near).while_(&doing)?;
        self.note(&format!("Copied {count} files from {}", c.folder.display()));
        Ok(())
    }
    /// The settings with which Git signs in to the server as this run.
    fn git(&self, url: &str) -> Vec<(String, String)> {
        let key = base64::engine::general_purpose::STANDARD.encode(format!("run:{}", self.token));
        vec![
            ("GIT_CONFIG_COUNT".into(), "2".into()),
            ("GIT_CONFIG_KEY_0".into(), format!("http.{url}/.extraHeader")),
            ("GIT_CONFIG_VALUE_0".into(), format!("Authorization: Basic {key}")),
            ("GIT_CONFIG_KEY_1".into(), "advice.detachedHead".into()),
            ("GIT_CONFIG_VALUE_1".into(), "false".into()),
        ]
    }

    /// Lists this step's part of the test files, and says how many there are.
    fn divide(&self, room: &Path, s: &Part) -> Result<usize> {
        let doing = "Dividing the test files";
        let files = folder::find(&room.join("work"), &s.files).while_(doing)?;
        if files.is_empty() {
            return Err(Trouble::Failed(format!("There is no file {} to divide.", s.files)));
        }
        let all = files.len();
        let into = usize::try_from(s.into).unwrap_or(1);
        let parts = workflows::results::divide(files, &s.took, into);
        let mine = usize::try_from(s.part - 1).ok().and_then(|n| parts.into_iter().nth(n)).unwrap_or_default();
        let text = mine.iter().map(|f| format!("{f}\n")).collect::<String>();
        fs::write(room.join("ours/tests"), text).while_(doing)?;
        self.note(&format!("Part {} of {}: {} of {all} test files", s.part, s.into, mine.len()));
        Ok(mine.len())
    }

    fn fetch(&self, id: &str, to: &Path) -> Result<()> {
        again(self.go_on, || self.s.fetch(&self.w.attempt, id, to))
    }
    /// Puts a file that an earlier step left behind where it was.
    fn take(&self, room: &Path, name: &str, id: &str) -> Result<()> {
        let doing = format!("Taking {name} from an earlier step");
        let (work, root) = (room.join("work"), self.here.users.root());
        if let Some((folder, _)) = name.rsplit_once('/') {
            folder::make(&work, folder, root).while_(&doing)?;
        }
        let to = folder::inside(&work, name).while_(&doing)?;
        self.fetch(id, &to)?;
        folder::own(&to, root).while_(&doing)
    }
    /// Keeps what the step leaves behind.
    fn keep(&self, room: &Path) -> Result<()> {
        let work = room.join("work");
        for (n, k) in self.w.keep.iter().enumerate() {
            let doing = format!("Keeping {}", k.path);
            let found = folder::find(&work, &k.path).while_(&doing)?;
            if found.is_empty() {
                self.note(&format!("There is no file {} to keep", k.path));
            }
            for name in &found {
                let at = folder::inside(&work, name).while_(&doing)?;
                let clean = room.join("clean");
                let at = if hide_in(&at, &clean, &self.hide()).while_(&doing)? { clean } else { at };
                let what = [("keep", n.to_string()), ("name", name.clone())];
                let what = what.each_ref().map(|(k, v)| (*k, v.as_str()));
                again(self.go_on, || self.s.send(&self.w.attempt, &what, &at)).map_err(|e| match e {
                    Trouble::Failed(why) => Trouble::Failed(format!("{doing}: {why}")),
                    e => e,
                })?;
            }
        }
        Ok(())
    }

    /// Finds out what a cache depends on, and puts back what an earlier run saved.
    fn restore<'c>(&self, room: &Path, n: usize, of: &'c CacheOf, image: &Image) -> Result<Cached<'c>> {
        let doing = format!("Preparing the cache {}", of.name);
        let work = room.join("work");
        let mut about = vec![image.digest.clone(), of.paths.join("\n")];
        for pattern in &of.key {
            for name in folder::find(&work, pattern).while_(&doing)? {
                let bytes = fs::read(folder::inside(&work, &name).while_(&doing)?).while_(&doing)?;
                about.extend([name, kernel::log::sha256_hex(&bytes)]);
            }
        }
        let key = kernel::log::sha256_hex(json!(about).to_string().as_bytes());
        let ask = json!({ "attempt": self.w.attempt, "name": of.name, "wanted": key });
        let found: Found = call(self.s, "machines.cache", &ask, self.go_on)?;
        let root = self.here.users.root();
        let caches = room.join("caches");
        let mine = folder::make(&caches, &n.to_string(), root).while_(&doing)?;
        if let Some(id) = &found.file {
            let packed = caches.join(format!("{n}.tar.gz"));
            self.fetch(id, &packed)?;
            folder::own(&packed, root).while_(&doing)?;
            let mut tar = confined(self.here.users, &caches);
            tar.args(["tar", "--extract", "--gzip", "--file"]).arg(&packed).arg("--directory").arg(&mine);
            run(&mut tar, &doing, self.go_on)?;
            fs::remove_file(&packed).while_(&doing)?;
        }
        for (i, path) in of.paths.iter().enumerate() {
            let name = i.to_string();
            let there = folder::inside(&mine, &name).while_(&doing)?;
            if path.starts_with('/') {
                // The image may have something there, which would be hidden.
                let own = folder::inside(&image.files, path).ok().filter(|p| p.is_dir());
                if !there.exists() {
                    folder::make(&mine, &name, root).while_(&doing)?;
                    if let Some(own) = own {
                        let mut copy = confined(self.here.users, &mine);
                        copy.args(["cp", "--archive", "--"]).arg(own.join(".")).arg(&there);
                        run(&mut copy, &doing, self.go_on)?;
                    }
                }
            } else if there.exists() {
                let above = path.trim_end_matches('/').rsplit_once('/').map_or("", |(a, _)| a);
                folder::make(&work, above, root).while_(&doing)?;
                let to = folder::inside(&work, path).while_(&doing)?;
                if to.exists() {
                    self.note(&format!("The cache {} was not used for {path}, which the code has too", of.name));
                } else {
                    fs::rename(&there, &to).while_(&doing)?;
                }
            }
        }
        let how = match (&found.file, found.exact) {
            (None, _) => "is empty",
            (_, true) => "is up to date",
            (_, false) => "is from an earlier version",
        };
        self.note(&format!("The cache {} {how}", of.name));
        Ok(Cached { of, key, exact: found.exact })
    }
    fn save(&self, room: &Path, n: usize, c: &Cached) -> Result<()> {
        let doing = "packing it";
        let (work, caches) = (room.join("work"), room.join("caches"));
        let mine = folder::inside(&caches, &n.to_string()).while_(doing)?;
        for (i, path) in c.of.paths.iter().enumerate().filter(|(_, p)| !p.starts_with('/')) {
            let from = folder::inside(&work, path).while_(doing)?;
            if from.exists() {
                fs::rename(&from, mine.join(i.to_string())).while_(doing)?;
            }
        }
        let packed = caches.join(format!("{n}.tar.gz"));
        let mut tar = confined(self.here.users, &caches);
        tar.args(["tar", "--create", "--use-compress-program", "gzip -1", "--file"]).arg(&packed);
        run(tar.arg("--directory").arg(&mine).arg("."), doing, self.go_on)?;
        let what = [("cache", c.of.name.as_str()), ("key", c.key.as_str())];
        again(self.go_on, || self.s.send(&self.w.attempt, &what, &packed))
    }

    /// Starts another program that the step uses, and waits until it answers.
    fn serve(&self, pod: &Pod, n: usize, v: &Service, image: &Image) -> Result<Running> {
        let doing = format!("Starting the service {}", v.image);
        let (said, output) = std::io::pipe().while_(&doing)?;
        let output = std::os::fd::OwnedFd::from(output).into();
        let mut env = image.env.clone();
        env.extend(v.env.clone());
        let command = match &v.run {
            Some(run) => vec!["sh".into(), "-ec".into(), run.clone()],
            None => image.command.clone(),
        };
        if command.is_empty() {
            return Err(Trouble::Failed(format!("{doing}: the image runs nothing by itself. Give it a run.")));
        }
        let p = Program { command, at: image.at.clone(), env, folders: Vec::new(), output: At::File(&output) };
        let mut service = pod.start(&format!("service-{n}"), image, &p)?;
        drop(output);
        // The last it said explains why it does not start.
        let last = Arc::new(Mutex::new(VecDeque::new()));
        let kept = last.clone();
        let reading = std::thread::spawn(move || {
            for line in BufReader::new(said).split(b'\n').map_while(std::result::Result::ok) {
                if let Ok(mut l) = kept.lock() {
                    l.push_back(String::from_utf8_lossy(&line[..line.len().min(2000)]).into_owned());
                    if l.len() > 20 {
                        l.pop_front();
                    }
                }
            }
        });
        let seconds = v.seconds.unwrap_or(60);
        let until = Instant::now() + Duration::from_secs(seconds);
        let mut answers = pod.answers(&self.here.program, v.port)?;
        let why = loop {
            if answers.ended() {
                self.note(&format!("Service {} answers at port {}", v.image, v.port));
                return Ok(service);
            } else if service.ended() {
                break "it ended by itself".to_owned();
            } else if Instant::now() > until {
                break format!("nothing answered at port {} after {seconds} seconds", v.port);
            } else if !(self.go_on)() {
                return Err(Trouble::Stopped);
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        drop(service);
        // What it said may still be on its way. Something it started could hold on for longer.
        let until = Instant::now() + Duration::from_secs(2);
        while !reading.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let last = last.lock().map(|l| Vec::from(l.clone()).join("\n")).unwrap_or_default();
        let _ = self.log.send(Written::Bytes(format!("{last}\n").into_bytes()));
        Err(Trouble::Failed(format!("{doing} failed: {why}.")))
    }

    /// The environment of the step's own programs, and the folders they find.
    #[allow(clippy::type_complexity)]
    fn prepare(
        &self,
        room: &Path,
        image: &Image,
        caches: &[Cached],
        secrets: &BTreeMap<String, String>,
    ) -> Result<(Vec<(String, String)>, Vec<(PathBuf, String)>)> {
        let doing = "Preparing the step";
        let (here, w) = (self.here, self.w);
        let ours = room.join("ours");
        if let Some(s) = &w.setup {
            fs::write(ours.join("setup"), s).while_(doing)?;
        }
        fs::write(ours.join("output"), "").while_(doing)?;
        // One on each line: the test, a tab, and its seed if it recorded one.
        let line = |c: &FailedCase| format!("{}\t{}\n", c.test, c.seed.as_deref().unwrap_or_default());
        fs::write(ours.join("cases"), w.cases.iter().map(line).collect::<String>()).while_(doing)?;
        folder::own(&ours.join("output"), here.users.root()).while_(doing)?;
        if let Some(ca) = &here.ca {
            fs::copy(ca, ours.join("ca.pem")).while_(doing)?;
        }
        let url = here.url_inside();
        let mut env: Vec<(String, String)> = vec![
            ("PATH".into(), "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".into()),
            ("HOME".into(), "/root".into()),
        ];
        env.extend(image.env.clone());
        env.extend(way_out(&url, here.ca.is_some()));
        env.extend(self.git(&url));
        let set = [
            ("CI", "true"),
            ("FORGE_ORG", &here.org),
            ("FORGE_TOKEN", self.token),
            ("RUN_ID", &w.attempt.run),
            ("STEP_NAME", &w.name),
            ("STEP_ATTEMPT", &w.attempt.attempt.to_string()),
            ("OUTPUT", &format!("{OURS}/output")),
            ("CASES", &format!("{OURS}/cases")),
            ("TESTS", &format!("{OURS}/tests")),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()));
        env.extend(set);
        env.extend(w.contents.iter().map(|c| ("COMMIT".into(), c.commit.clone())));
        env.extend(here.code.iter().filter_map(|c| Some(("COMMIT".into(), c.commit.clone()?))));
        env.extend(w.env.clone());
        env.extend(secrets.clone());

        let proofs = room.join("proofs");
        if !w.prove.is_empty() {
            for d in [&proofs, &ours.join("proofs")] {
                fs::create_dir(d).while_(doing)?;
                fs::set_permissions(d, std::os::unix::fs::PermissionsExt::from_mode(0o755)).while_(doing)?;
            }
            env.extend(self.proofs.put(&proofs)?);
        }
        let mut folders = vec![(room.join("work"), WORK.to_owned()), (ours, OURS.to_owned())];
        if !w.prove.is_empty() {
            folders.push((proofs, format!("{OURS}/proofs")));
        }
        for (n, c) in caches.iter().enumerate() {
            for (i, path) in c.of.paths.iter().enumerate().filter(|(_, p)| p.starts_with('/')) {
                folders.push((room.join(format!("caches/{n}/{i}")), path.clone()));
            }
        }
        Ok((env, folders))
    }
    /// Runs what the step is about.
    fn command(
        &self,
        pod: &Pod,
        room: &Path,
        command: &str,
        image: &Image,
        mut env: Vec<(String, String)>,
        folders: Vec<(PathBuf, String)>,
    ) -> Result<ExitStatus> {
        let doing = "Preparing the command";
        let (here, w) = (self.here, self.w);
        fs::write(room.join("ours/script"), command).while_(doing)?;
        // Stops at the first command that fails, also in the middle of a pipe where the shell can.
        let with_shell = |file: &str| {
            format!(
                "if command -v bash >/dev/null 2>&1; then exec bash -eo pipefail {OURS}/{file}; fi; exec sh -e {OURS}/{file}"
            )
        };
        let setup = w.setup.as_ref().map_or(String::new(), |_| {
            let run = with_shell("setup");
            format!(
                "({run}) || {{ code=$?; echo \"[Setting up the environment ended with code $code.]\"; exit $code; }}; "
            )
        });
        let start = with_shell("script");
        if let Some(d) = w.door.as_ref().filter(|d| d.kind == DoorKind::Terminal) {
            env.push(("TERM".into(), "xterm-256color".into()));
            let first = if d.command_first {
                format!("({setup}{start}); code=$?; echo; echo \"The step's command ended with code $code.\"; ")
            } else if w.setup.is_some() {
                // They look into it too if it is what fails.
                format!("({}); ", with_shell("setup"))
            } else {
                String::new()
            };
            let shell = format!(
                "{first}echo \"The step's command is in {OURS}/script. Its secrets are not set here.\"; \
                 if command -v bash >/dev/null 2>&1; then exec bash; fi; exec sh"
            );
            let command = vec!["sh".into(), "-c".into(), shell];
            let (terminal, theirs) = Terminal::new()?;
            folder::own_open(&theirs, here.users.root()).while_(doing)?;
            let p = Program { command, at: WORK.into(), env, folders, output: At::Terminal(&theirs, &here.program) };
            let mut running = pod.start("command", image, &p)?;
            drop(theirs);
            let reader = std::thread::spawn(terminal.show(&self.log)?);
            let open = terminal.open(self.s, &w.attempt, self.go_on)?;
            let status = running.wait(self.go_on);
            drop(running);
            let _ = reader.join();
            drop(open);
            // How the last thing they typed ended says nothing about the terminal.
            return status.map(|_| ExitStatus::default());
        }
        let (said, output) = std::io::pipe().while_(doing)?;
        let output = std::os::fd::OwnedFd::from(output).into();
        let command = vec!["sh".into(), "-c".into(), setup + &start];
        let p = Program { command, at: WORK.into(), env, folders, output: At::File(&output) };
        let mut running = pod.start("command", image, &p)?;
        drop(output);
        let log = self.log.clone();
        let reader = std::thread::spawn(move || log::read(said, &log));
        let status = match &w.door {
            Some(d) => self.preview(pod, room, d.port, &mut running),
            None => running.wait(self.go_on),
        };
        // Whatever it left running is ended with it.
        drop(running);
        let _ = reader.join();
        status
    }

    /// Lets visitors in once the command answers at its port, and until it ends.
    fn preview(&self, pod: &Pod, room: &Path, port: u16, running: &mut Running) -> Result<ExitStatus> {
        let until = Instant::now() + READY;
        let mut answers = pod.answers(&self.here.program, port)?;
        while !answers.ended() {
            if running.ended() {
                return running.wait(self.go_on);
            } else if Instant::now() > until {
                let minutes = READY.as_secs() / 60;
                return Err(Trouble::Failed(format!("Nothing answered at port {port} after {minutes} minutes.")));
            } else if !(self.go_on)() {
                return Err(Trouble::Stopped);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.note(&format!("It answers at port {port}. The preview is open"));
        let net = room.join("net");
        let _open = door::port(self.s, &self.w.attempt, pod, &self.here.program, &net, port, self.go_on)?;
        running.wait(self.go_on)
    }

    /// What the step gives to later ones.
    fn output(&self, room: &Path) -> Result<Value> {
        let doing = "Reading the step's output";
        let ours = room.join("ours");
        let at = folder::inside(&ours, "output").while_(doing)?;
        let size = fs::metadata(&at).while_(doing)?.len();
        if size > OUTPUT as u64 {
            return Err(Trouble::Failed("An output has at most 64 KB. Keep larger results as files.".into()));
        }
        parse(&fs::read_to_string(&at).while_(doing)?)
    }
}

/// An output is a JSON object, or lines of `name=value`. A value of several lines is written as
/// `name<<END`, its lines, and `END`.
fn parse(text: &str) -> Result<Value> {
    if text.trim_start().starts_with('{') {
        return serde_json::from_str(text).while_("The step's output is not right");
    }
    let mut all = Map::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.trim().is_empty() {
            continue;
        }
        let (name, value) = match (line.split_once('='), line.split_once("<<")) {
            (Some((n, v)), other) if other.is_none_or(|(o, _)| o.len() > n.len()) => (n, v.to_owned()),
            (_, Some((n, end))) => {
                let mut value = Vec::new();
                loop {
                    match lines.next() {
                        Some(l) if l == end => break,
                        Some(l) => value.push(l),
                        None => return Err(Trouble::Failed(format!("The output {n} does not end with {end}."))),
                    }
                }
                (n, value.join("\n"))
            }
            _ => return Err(Trouble::Failed(format!("Write each output as name=value, not as {line:?}."))),
        };
        all.insert(name.trim().to_owned(), Value::String(value));
    }
    Ok(if all.is_empty() { Value::Null } else { Value::Object(all) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_output_is_read_in_each_way_it_can_be_written() {
        assert_eq!(parse("").unwrap(), Value::Null);
        assert_eq!(parse("a=1\n\nb=x=y<<z\n").unwrap(), json!({ "a": "1", "b": "x=y<<z" }));
        assert_eq!(parse("t<<E\none\n\na=b\nE\nu=2").unwrap(), json!({ "t": "one\n\na=b", "u": "2" }));
        assert_eq!(parse(" {\"n\": 3}").unwrap(), json!({ "n": 3 }));
        for bad in ["word", "t<<E\none", "{"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
