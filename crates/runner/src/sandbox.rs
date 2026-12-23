//! What isolates a step: a user, processes, files and a network of its own, by the kernel's
//! namespaces and with `bwrap` to set them up. The root user inside is nobody in particular outside.
//!
//! A step and its services share one network, which a small process of ours holds open. Each of them
//! is started into it, from its own image.

use crate::door::TOLD;
use crate::image::Image;
use crate::limits::Group;
use crate::proxy::{BACK, PORT};
use crate::{Result, Trouble, While, folder};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::Duration;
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
}
impl Users {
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
    fn enter(self) -> Command {
        let mut c = clean("unshare");
        c.arg("--user");
        match self {
            Users::Many => {
                let map = format!("0:{FIRST}:65536");
                c.args([&format!("--map-users={map}"), &format!("--map-groups={map}")]);
                c.args(["--setuid", "0", "--setgid", "0"]);
            }
            Users::One => {
                c.arg("--map-root-user");
            }
        }
        c.arg("--");
        c
    }
}
/// A command without the runner's environment, which can hold keys that a step must not find.
fn clean(program: &str) -> Command {
    let mut c = Command::new(program);
    c.env_clear().env("PATH", std::env::var_os("PATH").unwrap_or_default());
    c
}

/// A runner that was started in the background, or with nohup, was told to ignore signals such as
/// Ctrl-C, and every program that it starts would ignore them as well. A signal that has a handler
/// is back to normal in the programs, so what is ignored gets one that does nothing.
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
pub struct Running(Child);
impl Running {
    pub fn start(c: &mut Command) -> Result<Running> {
        static DONE: OnceLock<()> = OnceLock::new();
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
pub fn confined(users: Users, folder: &Path) -> Command {
    let mut c = users.enter();
    c.args(["bwrap", "--unshare-net", "--unshare-pid", "--unshare-ipc", "--die-with-parent", "--new-session"]);
    c.args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--bind"]);
    c.arg(folder).arg(folder).arg("--chdir").arg(folder).arg("--");
    c
}
/// A program that is nobody in particular, with the machine's network.
pub fn unprivileged(users: Users) -> Command {
    users.enter()
}

/// The network that a step and its services share.
pub struct Pod {
    // Dropped in this order: what holds the network, then the group, which has to be empty.
    holder: Running,
    pub group: Group,
    process: u32,
    users: Users,
    folder: PathBuf,
}
impl Pod {
    /// `folder` is the step's own on this machine. The way out is in `net` in it.
    pub fn open(program: &Path, users: Users, folder: &Path, group: Group) -> Result<Pod> {
        let doing = "Making a network for the step";
        let mut c = users.enter();
        c.args(["bwrap", "--unshare-net", "--die-with-parent", "--ro-bind", "/", "/", "--dev", "/dev", "--"]);
        c.arg(program).arg("forward").arg(folder.join("net"));
        let mut c = joined(&group, &c);
        c.stdin(Stdio::null()).stdout(Stdio::piped());
        let mut holder = Running::start(&mut c)?;
        let out = holder.0.stdout.take().ok_or_else(|| Trouble::Failed(doing.into()))?;
        let mut line = String::new();
        BufReader::new(out).read_line(&mut line).while_(doing)?;
        let process = line.trim().parse().map_err(|_| {
            Trouble::Failed(format!("{doing} failed. This machine has to allow user namespaces, and needs bwrap."))
        })?;
        Ok(Pod { holder, group, process, users, folder: folder.to_owned() })
    }
    pub fn alive(&mut self) -> bool {
        !self.holder.ended()
    }
    fn into(&self) -> Command {
        let mut c = clean("nsenter");
        c.args(["--target", &self.process.to_string(), "--user", "--net"]);
        if self.users == Users::One {
            c.arg("--preserve-credentials");
        }
        c.arg("--");
        c
    }
    /// Waits until something answers at a port of the shared network.
    pub fn answers(&self, program: &Path, port: u16) -> Result<Running> {
        let mut c = self.into();
        c.arg(program).args(["wait", &port.to_string()]);
        Running::start(c.stdin(Stdio::null()))
    }

    /// Carries connections from a socket in the step's folder to a port of the shared network.
    pub fn back(&self, program: &Path, port: u16) -> Result<Running> {
        let doing = "Letting visitors in";
        let at = folder::make(&self.folder.join("net"), BACK, self.users.root()).while_(doing)?;
        let mut c = self.into();
        c.arg(program).arg("back").arg(at).arg(port.to_string());
        let mut c = joined(&self.group, &c);
        let mut r = Running::start(c.stdin(Stdio::null()).stdout(Stdio::piped()))?;
        let out = r.0.stdout.take().ok_or_else(|| Trouble::Failed(doing.into()))?;
        match BufReader::new(out).read_line(&mut String::new()) {
            Ok(1..) => Ok(r),
            _ => Err(Trouble::Failed(format!("{doing} failed."))),
        }
    }

    /// Starts a program from an image. `name` is that of its folder for what it writes.
    pub fn start(&self, name: &str, image: &Image, p: &Program) -> Result<Running> {
        let doing = "Preparing the image's files";
        let root = self.users.root();
        let at = folder::make(&self.folder, name, None).while_(doing)?;
        open_to(&at)?;
        // On disk, because what is in memory counts against the step's limit.
        let (written, helper, temporary) = (at.join("written"), at.join("helper"), at.join("temporary"));
        for d in [&written, &helper, &temporary] {
            std::fs::create_dir(d).while_(doing)?;
            folder::own(d, root).while_(doing)?;
        }
        std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o1777)).while_(doing)?;
        let hosts = at.join("hosts");
        std::fs::write(&hosts, "127.0.0.1 localhost\n::1 localhost\n").while_(doing)?;

        let mut args: Vec<OsString> = Vec::new();
        let mut add = |all: &[&OsStr]| args.extend(all.iter().map(|a| (*a).to_owned()));
        fn s(text: &str) -> &OsStr {
            OsStr::new(text)
        }
        for a in ["pid", "ipc", "uts", "cgroup-try"] {
            add(&[s(&format!("--unshare-{a}"))]);
        }
        add(&[s("--die-with-parent"), s("--hostname"), s("step")]);
        // A program at a terminal has a session already, which belongs to that terminal.
        if matches!(p.output, At::File(_)) {
            add(&[s("--new-session")]);
        }
        // What programs in images expect of root, and nothing that reaches the machine or its network.
        add(&[s("--cap-drop"), s("ALL")]);
        for c in CAPABILITIES {
            add(&[s("--cap-add"), s(&format!("CAP_{c}"))]);
        }
        add(&[s("--overlay-src"), image.files.as_os_str()]);
        add(&[s("--overlay"), written.as_os_str(), helper.as_os_str(), s("/")]);
        add(&[s("--proc"), s("/proc"), s("--dev"), s("/dev"), s("--bind"), temporary.as_os_str(), s("/tmp")]);
        add(&[s("--perms"), s("1777"), s("--tmpfs"), s("/dev/shm")]);
        add(&[s("--ro-bind"), hosts.as_os_str(), s("/etc/hosts")]);
        for (from, to) in &p.folders {
            add(&[s("--bind"), from.as_os_str(), s(to)]);
        }
        add(&[s("--chdir"), s(&p.at), s("--clearenv")]);
        for (k, v) in &p.env {
            if k.is_empty() || k.contains(['=', '\0']) || v.contains('\0') {
                return Err(Trouble::Failed(format!("{k} cannot be an environment variable.")));
            }
            add(&[s("--setenv"), s(k), s(v)]);
        }

        // Settings can hold secrets, and other programs on this machine can see a program's
        // arguments, so they are given through a pipe.
        let mut c = self.into();
        let (told, out, err): (_, Stdio, Stdio) = match &p.output {
            At::File(o) => ("0", o.try_clone().while_(doing)?.into(), o.try_clone().while_(doing)?.into()),
            At::Terminal(o, program) => {
                c.arg(program).arg("lead");
                (TOLD, o.try_clone().while_(doing)?.into(), o.try_clone().while_(doing)?.into())
            }
        };
        c.args(["bwrap", "--args", told, "--"]).args(&p.command);
        let mut c = joined(&self.group, &c);
        c.stdin(Stdio::piped()).stdout(out).stderr(err);
        let mut r = Running::start(&mut c)?;
        let all = args.iter().fold(Vec::new(), |mut all, a| {
            all.extend(a.as_bytes());
            all.push(0);
            all
        });
        if let Some(mut input) = r.0.stdin.take() {
            input.write_all(&all).while_(doing)?;
        }
        Ok(r)
    }
}
const CAPABILITIES: [&str; 13] = [
    "CHOWN",
    "DAC_OVERRIDE",
    "FSETID",
    "FOWNER",
    "MKNOD",
    "NET_RAW",
    "SETGID",
    "SETUID",
    "SETFCAP",
    "SETPCAP",
    "NET_BIND_SERVICE",
    "SYS_CHROOT",
    "KILL",
];

/// The same command, but it joins the group before it starts.
fn joined(group: &Group, c: &Command) -> Command {
    let mut j = clean("sh");
    j.args(["-c", "while [ \"$1\" != -- ]; do echo $$ > \"$1\" || exit 1; shift; done; shift; exec \"$@\"", "sh"]);
    j.args(group.joins()).arg("--").arg(c.get_program()).args(c.get_args());
    j
}

/// Lets the users of steps through a folder, without showing them what is in it.
pub fn open_to(at: &Path) -> Result<()> {
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o711)).while_(format!("Opening {}", at.display()))
}

/// What to start in an image.
pub struct Program<'a> {
    pub command: Vec<String>,
    /// The folder it starts in.
    pub at: String,
    pub env: Vec<(String, String)>,
    /// Folders of this machine, and where the program finds them.
    pub folders: Vec<(PathBuf, String)>,
    pub output: At<'a>,
}
/// Where a program writes.
pub enum At<'a> {
    File(&'a File),
    /// Also where it reads. With this program, which gives the terminal to the one it starts.
    Terminal(&'a std::os::fd::OwnedFd, &'a Path),
}

/// The settings with which programs find the way out.
pub fn way_out(server: &str, ca: bool) -> Vec<(String, String)> {
    let proxy = format!("http://127.0.0.1:{PORT}");
    let mut env = Vec::new();
    let mut set = |k: &str, v: &str| env.push((k.to_owned(), v.to_owned()));
    for k in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
        set(k, &proxy);
    }
    for k in ["NO_PROXY", "no_proxy"] {
        set(k, "localhost,127.0.0.1,::1");
    }
    set("FORGE_URL", server);
    if ca {
        let at = format!("{OURS}/ca.pem");
        for k in [
            "SSL_CERT_FILE",
            "CURL_CA_BUNDLE",
            "REQUESTS_CA_BUNDLE",
            "NODE_EXTRA_CA_CERTS",
            "GIT_SSL_CAINFO",
            "CARGO_HTTP_CAINFO",
            "PIP_CERT",
            "AWS_CA_BUNDLE",
        ] {
            set(k, &at);
        }
    }
    env
}
