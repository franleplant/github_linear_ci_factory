//! One step, from the moment this machine takes it until the server knows how it went.

use crate::client::{Server, again, call};
use crate::log::{self, Written};
use crate::mind::{self, Asked};
use crate::plain::Shell;
use crate::programs::{Users, confined, open_to, run, unprivileged};
use crate::proofs::Proofs;
use crate::{Result, Trouble, While, folder};
use base64::Engine as _;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use workflows::definition::CacheOf;
use workflows::engine::OUTPUT;
use workflows::expr::fits;
use workflows::hide::Hider;
use workflows::kept::Found;
use workflows::model::FailedCase;
use workflows::origin::UsedImage;
use workflows::runners::{Finished, HOLD, Part, Renewed, ValuesOut, Work};

/// What is the same for all steps on this machine.
pub struct Here {
    pub within: Within,
    pub users: Users,
    /// Where steps get their folders.
    pub steps: PathBuf,
    /// The certificates that steps should trust, if not those of their image or this machine.
    pub ca: Option<PathBuf>,
    /// The server's address, and its organization.
    pub url: String,
    pub org: String,
}
/// What a step runs in.
pub enum Within {
    #[cfg(target_os = "linux")]
    Containers(Box<crate::boxed::Containers>),
    /// Nothing. It is a program of this machine like any other.
    Nothing(Shell),
}
impl Here {
    /// The server's address as steps reach it.
    pub fn url_inside(&self) -> String {
        match &self.within {
            #[cfg(target_os = "linux")]
            Within::Containers(c) => c.url_inside(&self.url),
            Within::Nothing(_) => self.url.clone(),
        }
    }
}

/// How often the server is told that the step is still worked on.
const RENEW: Duration = Duration::from_secs(10);
/// Proofs of who a step is last for ten minutes, and a program may take some to use one.
const RENEW_PROOFS: Duration = Duration::from_secs(4 * 60);
/// The step may be given to another machine after this long without an answer.
const LAPSE: Duration = Duration::from_millis(HOLD - 10_000);
/// How long the server may be away when a step has ended.
const PATIENCE: Duration = Duration::from_secs(600);

/// What a workbench and whoever keeps it for this machine tell each other.
#[derive(Default)]
pub struct Signs {
    /// Somebody typed, or something was shown, since the server was last told.
    used: AtomicBool,
    /// It has to stop.
    close: AtomicBool,
}
impl Signs {
    pub fn is_used(&self) {
        self.used.store(true, Ordering::Relaxed);
    }
    pub fn has_to_close(&self) -> bool {
        self.close.load(Ordering::Relaxed)
    }
}

/// Does the work and reports it.
pub fn work(here: &Here, s: &dyn Server, w: &Work, token: &str) {
    let stop = AtomicBool::new(false);
    let over = AtomicBool::new(false);
    let signs = Arc::new(Signs::default());
    let images = Mutex::new(Vec::new());
    let result = std::thread::scope(|scope| {
        let keeper = scope.spawn(|| hold(s, w, &stop, &over, &signs));
        let result = attempt(here, s, w, token, &images, &signs, &|| !stop.load(Ordering::Relaxed));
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
fn hold(s: &dyn Server, w: &Work, stop: &AtomicBool, over: &AtomicBool, signs: &Signs) {
    let mut last = Instant::now();
    loop {
        std::thread::park_timeout(RENEW);
        if over.load(Ordering::Relaxed) {
            return;
        }
        let asked = Instant::now();
        let go_on = || !over.load(Ordering::Relaxed) && last.elapsed() < LAPSE;
        let used = signs.used.swap(false, Ordering::Relaxed);
        match call::<Renewed>(s, "machines.renew", &json!({ "attempt": w.attempt, "used": used }), go_on) {
            Ok(Renewed { go_on: true, close, .. }) => {
                last = asked;
                signs.close.fetch_or(close, Ordering::Relaxed);
            }
            _ => return stop.store(true, Ordering::Relaxed),
        }
    }
}

/// A step's folder on this machine, gone when it has ended.
pub struct Room(pub PathBuf);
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
    signs: &Arc<Signs>,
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
        let (asks, asked) = std::sync::mpsc::channel::<Asked>();
        // Ends with the step's way out too.
        scope.spawn(move || mind::serve(scope, asked, s, &w.attempt, go_on));
        let renewing = (!w.prove.is_empty()).then(|| {
            let (log, proofs, over, hide) = (to.clone(), &proofs, &over, &hide);
            scope.spawn(move || proofs.renew(s, w, over, go_on, hide, &log))
        });
        let step = Step { here, s, w, token, go_on, log: to, tell, asks, images, signs, hide: &hide, proofs: &proofs };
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
pub type Tell = (String, Sender<bool>);

pub struct Step<'a> {
    pub here: &'a Here,
    pub s: &'a dyn Server,
    pub w: &'a Work,
    token: &'a str,
    pub go_on: &'a dyn Fn() -> bool,
    pub log: Sender<Written>,
    pub tell: Sender<Tell>,
    pub asks: Sender<Asked>,
    /// What it runs in, for the record of where its files came from.
    pub images: &'a Mutex<Vec<UsedImage>>,
    pub signs: &'a Arc<Signs>,
    hide: &'a Mutex<Vec<String>>,
    pub proofs: &'a Proofs,
}

/// What a step runs on, as far as its caches depend on it.
#[derive(Clone, Copy)]
pub struct On<'a> {
    pub digest: &'a str,
    /// Its image, if it has one.
    pub files: Option<&'a Path>,
}

/// A cache of the step: where its folders are while the step runs.
pub struct Cached<'a> {
    pub of: &'a CacheOf,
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
        let doing = "Making a folder for the step";
        let room = Room(self.here.steps.join(crate::random()?));
        fs::create_dir(&room.0).while_(doing)?;
        open_to(&room.0)?;
        for d in ["work", "ours", "caches"] {
            let at = folder::make(&room.0, d, self.here.users.root()).while_(doing)?;
            // Other people may use this machine.
            folder::allow(&at, 0o700).while_(doing)?;
        }
        match &self.here.within {
            #[cfg(target_os = "linux")]
            Within::Containers(c) => self.in_containers(c, &room.0, secrets),
            Within::Nothing(shell) => self.directly(*shell, &room.0, secrets),
        }
    }
    /// Puts what earlier steps left behind where it was. Gives false if nothing is left to do, because
    /// there are more parts than test files.
    pub fn fill(&self, room: &Path) -> Result<bool> {
        if let Some(s) = &self.w.split
            && self.divide(room, s)? == 0
        {
            self.note("There are more parts than files, and nothing is left for this one");
            return Ok(false);
        }
        for (name, id) in &self.w.take {
            self.take(room, name, id)?;
        }
        Ok(true)
    }
    /// What it was all for, once the command has ended.
    pub fn close(&self, room: &Path, caches: &[Cached], ended: Result<()>) -> Result<Value> {
        let result = ended.and_then(|()| self.output(room));
        // Also after a failure, when results and recordings are needed most.
        self.keep(room)?;
        if result.is_ok() {
            self.save_all(room, caches)?;
        }
        result
    }
    /// How a command ended, in words if it failed.
    pub fn ended(status: ExitStatus) -> Result<()> {
        match status.code() {
            Some(0) => Ok(()),
            Some(n) => Err(Trouble::Command(format!("The command ended with code {n}."))),
            None => Err(Trouble::Failed("The command was ended from outside.".into())),
        }
    }
    /// Writes down for the step what it was given, in its folder `ours`.
    pub fn hand_over(&self, ours: &Path) -> Result<()> {
        let doing = "Preparing the step";
        fs::write(ours.join("output"), "").while_(doing)?;
        // One on each line: the test, a tab, and its seed if it recorded one.
        let line = |c: &FailedCase| format!("{}\t{}\n", c.test, c.seed.as_deref().unwrap_or_default());
        fs::write(ours.join("cases"), self.w.cases.iter().map(line).collect::<String>()).while_(doing)?;
        folder::own(&ours.join("output"), self.here.users.root()).while_(doing)
    }
    /// The step's own settings. It finds the server at `url`, and `ours` at `at`.
    pub fn settings(&self, url: &str, at: &str) -> Vec<(String, String)> {
        let w = self.w;
        let mut env = self.git(url);
        let set = [
            ("CI", "true"),
            ("FORGE_ORG", &self.here.org),
            ("FORGE_TOKEN", self.token),
            ("RUN_ID", &w.attempt.run),
            ("STEP_NAME", &w.name),
            ("STEP_ATTEMPT", &w.attempt.attempt.to_string()),
            ("OUTPUT", &format!("{at}/output")),
            ("CASES", &format!("{at}/cases")),
            ("TESTS", &format!("{at}/tests")),
        ];
        env.extend(set.map(|(k, v)| (k.to_owned(), v.to_owned())));
        env.extend(w.contents.iter().map(|c| ("COMMIT".into(), c.commit.clone())));
        env
    }
    pub fn save_all(&self, room: &Path, caches: &[Cached]) -> Result<()> {
        for (n, c) in caches.iter().enumerate().filter(|(_, c)| !c.exact) {
            // The step did its work, so this only makes the next one slower.
            match self.save(room, n, c) {
                Err(Trouble::Failed(why)) => self.note(&format!("The cache {} was not saved: {why}", c.of.name)),
                done => done?,
            }
        }
        Ok(())
    }
    /// Runs Git in the step's folder, before anything of the step has run there. It can sign in to the
    /// server.
    pub fn git_with_server(&self, work: &Path, doing: &str, args: &[&str]) -> Result<Output> {
        // As the step's own user. Git takes its settings from here alone, and the key from its
        // environment, where other programs do not see it.
        let mut git = unprivileged(self.here.users, "git");
        git.args(args).current_dir(work);
        for v in ["HTTPS_PROXY", "https_proxy", "NO_PROXY", "no_proxy", "GIT_SSL_CAINFO", "SSL_CERT_FILE"] {
            git.envs(std::env::var_os(v).map(|is| (v, is)));
        }
        if let Some(ca) = &self.here.ca {
            git.env("GIT_SSL_CAINFO", ca);
        }
        git.envs(self.git(&self.here.url));
        git.env("HOME", "/nonexistent").env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_TERMINAL_PROMPT", "0");
        run(&mut git, doing, self.go_on)
    }
    /// Puts the commit that the run is about in the step's folder.
    pub fn check_out(&self, room: &Path) -> Result<()> {
        let Some(c) = &self.w.contents else { return Ok(()) };
        let doing = format!("Fetching {}", c.repo);
        let work = room.join("work");
        let git = |args: &[&str]| self.git_with_server(&work, &doing, args);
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
            if self.here.users == Users::Outside {
                folder::remove(&work.join(".git")).while_(&doing)?;
            } else {
                run(confined(self.here.users, &work, "rm").args(["-rf", ".git"]), &doing, self.go_on)?;
            }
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
    pub fn is_given(&self, name: &[u8]) -> bool {
        let only = &self.w.only;
        !name.is_empty() && (only.is_empty() || only.iter().any(|p| fits(p, &String::from_utf8_lossy(name))))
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

    pub fn fetch(&self, id: &str, to: &Path) -> Result<()> {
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
    pub fn keep(&self, room: &Path) -> Result<()> {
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
    pub fn restore<'c>(&self, room: &Path, n: usize, of: &'c CacheOf, on: On) -> Result<Cached<'c>> {
        let doing = format!("Preparing the cache {}", of.name);
        let work = room.join("work");
        let mut about = vec![on.digest.to_owned(), of.paths.join("\n")];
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
            let mut tar = confined(self.here.users, &caches, "tar");
            tar.args(["--extract", "--gzip", "--file"]).arg(&packed).arg("--directory").arg(&mine);
            run(&mut tar, &doing, self.go_on)?;
            fs::remove_file(&packed).while_(&doing)?;
        }
        for (i, path) in of.paths.iter().enumerate() {
            let name = i.to_string();
            let there = folder::inside(&mine, &name).while_(&doing)?;
            if path.starts_with('/') {
                let Some(files) = on.files else {
                    self.note(&format!(
                        "The cache {} is not used for {path}, which this machine keeps by itself",
                        of.name
                    ));
                    continue;
                };
                // The image may have something there, which would be hidden.
                let own = folder::inside(files, path).ok().filter(|p| p.is_dir());
                if !there.exists() {
                    folder::make(&mine, &name, root).while_(&doing)?;
                    if let Some(own) = own {
                        let mut copy = confined(self.here.users, &mine, "cp");
                        copy.args(["--archive", "--"]).arg(own.join(".")).arg(&there);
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
        let mut tar = confined(self.here.users, &caches, "tar");
        // Not every system's tar knows how to be told how hard to try.
        if self.here.users == Users::Outside {
            tar.args(["--create", "--gzip", "--file"]).arg(&packed);
        } else {
            tar.args(["--create", "--use-compress-program", "gzip -1", "--file"]).arg(&packed);
        }
        run(tar.arg("--directory").arg(&mine).arg("."), doing, self.go_on)?;
        let what = [("cache", c.of.name.as_str()), ("key", c.key.as_str())];
        again(self.go_on, || self.s.send(&self.w.attempt, &what, &packed))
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
