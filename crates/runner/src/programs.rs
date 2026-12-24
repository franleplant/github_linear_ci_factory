//! Programs that the runner starts: with what rights and settings, and how they end.

use crate::{Result, Trouble, While, folder};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;
#[cfg(target_os = "linux")]
use tokio::signal::unix::{SignalKind, signal};

/// The first of the users outside that stand for those inside.
const FIRST: u32 = 100_000;
/// Where a step finds what the runner gives it, and leaves its output.
pub const OURS: &str = "/.step";
/// Where a step starts.
pub const WORK: &str = "/work";

/// Which users there are inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Users {
    /// All that images expect. The runner has to be started by root for it.
    Many,
    /// Only one, who is the user that started the runner.
    One,
    /// There is no inside. Everything runs as the user that started the runner.
    Outside,
}
impl Users {
    #[cfg(target_os = "linux")]
    pub fn find() -> Users {
        let root = std::fs::read_to_string("/proc/self/status").is_ok_and(|s| {
            s.lines().any(|l| l.strip_prefix("Uid:").is_some_and(|r| r.split_whitespace().nth(1) == Some("0")))
        });
        if root { Users::Many } else { Users::One }
    }
    /// Who outside is root inside.
    pub fn root(self) -> Option<u32> {
        (self == Users::Many).then_some(FIRST)
    }
    /// A command that is root inside, with none of the runner's own rights and settings.
    pub fn enter(self, program: &str) -> Command {
        if self == Users::Outside {
            return clean(program);
        }
        let mut c = clean("unshare");
        c.arg("--user");
        match self {
            Users::Many => {
                let map = format!("0:{FIRST}:65536");
                c.args([&format!("--map-users={map}"), &format!("--map-groups={map}")]);
                c.args(["--setuid", "0", "--setgid", "0"]);
            }
            Users::One | Users::Outside => {
                c.arg("--map-root-user");
            }
        }
        c.arg("--").arg(program);
        c
    }
}
/// A command without the runner's environment, which can hold keys that a step must not find.
pub fn clean(program: &str) -> Command {
    let mut c = Command::new(program);
    // Hardly any program starts on Windows without the settings of the system.
    if cfg!(windows) {
        c.env_remove(KEY);
    } else {
        c.env_clear().env("PATH", std::env::var_os("PATH").unwrap_or_default());
    }
    c
}
/// The setting with which the runner gets the machine's key.
pub const KEY: &str = "RUNNER_KEY";

/// A runner that was started in the background, or with nohup, was told to ignore signals such as
/// Ctrl-C, and every program that it starts would ignore them as well. A signal that has a handler
/// is back to normal in the programs, so what is ignored gets one that does nothing.
#[cfg(target_os = "linux")]
fn listen_again() -> std::io::Result<()> {
    let told = std::fs::read_to_string("/proc/self/status")?;
    let ignored = told.lines().find_map(|l| l.strip_prefix("SigIgn:"));
    let ignored = ignored.and_then(|m| u64::from_str_radix(m.trim(), 16).ok()).unwrap_or(0);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let _inside = runtime.enter();
    for kind in [SignalKind::hangup(), SignalKind::interrupt(), SignalKind::quit(), SignalKind::terminate()] {
        if ignored >> (kind.as_raw_value() - 1) & 1 == 1 {
            // The handler stays when this is dropped.
            drop(signal(kind)?);
        }
    }
    Ok(())
}

/// Ends the process if this is dropped.
pub struct Running(pub Child);
impl Running {
    pub fn start(c: &mut Command) -> Result<Running> {
        #[cfg(target_os = "linux")]
        static DONE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        #[cfg(target_os = "linux")]
        if DONE.get().is_none() {
            listen_again().while_("Setting up signals")?;
            let _ = DONE.set(());
        }
        let name = c.get_program().to_string_lossy().into_owned();
        c.spawn().map(Running).while_(format!("Starting {name}"))
    }
    /// Its status once it has ended. Looks at `go_on` while it waits.
    pub fn wait(&mut self, go_on: &dyn Fn() -> bool) -> Result<std::process::ExitStatus> {
        let mut pause = Duration::from_millis(5);
        loop {
            if let Some(s) = self.0.try_wait().while_("Waiting for a program")? {
                return Ok(s);
            }
            if !go_on() {
                return Err(Trouble::Stopped);
            }
            std::thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_millis(100));
        }
    }
    pub fn process(&self) -> u32 {
        self.0.id()
    }
    pub fn ended(&mut self) -> bool {
        !matches!(self.0.try_wait(), Ok(None))
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Runs a program to its end. What it says is only shown if it fails.
pub fn run(c: &mut Command, doing: &str, go_on: &dyn Fn() -> bool) -> Result<Output> {
    let (mut said, out) = std::io::pipe().while_(doing)?;
    c.stdin(Stdio::null()).stderr(out.try_clone().while_(doing)?).stdout(out);
    let mut p = Running::start(c)?;
    // The command keeps this end of the pipe, which would then never end.
    c.stdout(Stdio::null()).stderr(Stdio::null());
    let reader = std::thread::spawn(move || {
        let mut all = Vec::new();
        std::io::Read::read_to_end(&mut said, &mut all).map(|_| all)
    });
    let status = p.wait(go_on)?;
    let stdout = reader.join().ok().and_then(std::result::Result::ok).unwrap_or_default();
    if status.success() {
        return Ok(Output { status, stdout, stderr: Vec::new() });
    }
    let text = String::from_utf8_lossy(&stdout);
    let last: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).rev().take(3).collect();
    let last: Vec<&str> = last.into_iter().rev().collect();
    Err(Trouble::Failed(format!("{doing} failed: {}", last.join(" / "))))
}

/// A program of this machine that only gets to change `folder`, and has no network. For work on
/// files that a step may have prepared.
pub fn confined(users: Users, folder: &Path, program: &str) -> Command {
    if users == Users::Outside {
        let mut c = clean(program);
        c.current_dir(folder);
        return c;
    }
    let mut c = users.enter("bwrap");
    c.args(["--unshare-net", "--unshare-pid", "--unshare-ipc", "--die-with-parent", "--new-session"]);
    c.args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--bind"]);
    c.arg(folder).arg(folder).arg("--chdir").arg(folder).arg("--").arg(program);
    c
}
/// A program that is nobody in particular, with the machine's network.
pub fn unprivileged(users: Users, program: &str) -> Command {
    users.enter(program)
}

/// Lets the users of steps through a folder, without showing them what is in it.
pub fn open_to(at: &Path) -> Result<()> {
    folder::allow(at, 0o711).while_(format!("Opening {}", at.display()))
}

/// The settings with which programs trust the certificates in a file.
pub fn trusts(file: &str) -> Vec<(String, String)> {
    let all = [
        "SSL_CERT_FILE",
        "CURL_CA_BUNDLE",
        "REQUESTS_CA_BUNDLE",
        "NODE_EXTRA_CA_CERTS",
        "GIT_SSL_CAINFO",
        "CARGO_HTTP_CAINFO",
        "PIP_CERT",
        "AWS_CA_BUNDLE",
    ];
    all.map(|k| (k.to_owned(), file.to_owned())).into()
}
