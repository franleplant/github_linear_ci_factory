//! What isolates a step: a user, processes, files and a network of its own, by the kernel's
//! namespaces and with `bwrap` to set them up. The root user inside is nobody in particular outside.
//!
//! A step and its services share one network, which a small process of ours holds open. Each of them
//! is started into it, from its own image.

use crate::door::TOLD;
use crate::image::Image;
use crate::limits::Group;
use crate::programs::{OURS, Running, Users, clean, open_to, trusts};
use crate::proxy::{BACK, PORT};
use crate::{Result, Trouble, While, folder};
use rustix::thread::CapabilitySet;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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
        let mut c = users.enter("bwrap");
        c.args(["--unshare-net", "--die-with-parent", "--ro-bind", "/", "/", "--dev", "/dev", "--"]);
        c.arg(program).arg("forward").arg(folder.join("net"));
        let mut c = joined(&group.joins(), &c);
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
    /// The process that holds its network, and who is root in it.
    pub fn holder(&self) -> (u32, Users) {
        (self.process, self.users)
    }
    pub fn alive(&mut self) -> bool {
        !self.holder.ended()
    }
    fn into(&self) -> Command {
        entered(self.process, self.users)
    }
    /// Waits until something answers at a port of the shared network.
    pub fn answers(&self, program: &Path, port: u16) -> Result<Running> {
        let mut c = self.into();
        c.arg(program).args(["wait", &port.to_string()]);
        Running::start(c.stdin(Stdio::null()))
    }

    /// Carries connections from a socket in the step's folder to a port of the shared network. With 0,
    /// each connection begins with the two bytes of the port that it is for.
    pub fn back(&self, program: &Path, port: u16) -> Result<Running> {
        let doing = "Letting visitors in";
        let at = folder::make(&self.folder.join("net"), BACK, self.users.root()).while_(doing)?;
        let mut c = self.into();
        c.arg(program).arg("back").arg(at).arg(port.to_string());
        let mut c = joined(&self.group.joins(), &c);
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
            add(&[s("--cap-add"), s(&format!("CAP_{}", c.0))]);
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
        let mut c = joined(&self.group.joins(), &c);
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
/// What root may do in a container.
pub const CAPABILITIES: [(&str, CapabilitySet); 13] = [
    ("CHOWN", CapabilitySet::CHOWN),
    ("DAC_OVERRIDE", CapabilitySet::DAC_OVERRIDE),
    ("FSETID", CapabilitySet::FSETID),
    ("FOWNER", CapabilitySet::FOWNER),
    ("MKNOD", CapabilitySet::MKNOD),
    ("NET_RAW", CapabilitySet::NET_RAW),
    ("SETGID", CapabilitySet::SETGID),
    ("SETUID", CapabilitySet::SETUID),
    ("SETFCAP", CapabilitySet::SETFCAP),
    ("SETPCAP", CapabilitySet::SETPCAP),
    ("NET_BIND_SERVICE", CapabilitySet::NET_BIND_SERVICE),
    ("SYS_CHROOT", CapabilitySet::SYS_CHROOT),
    ("KILL", CapabilitySet::KILL),
];

/// The start of a command that is root in the network that this process holds.
pub fn entered(holder: u32, users: Users) -> Command {
    let mut c = clean("nsenter");
    c.args(["--target", &holder.to_string(), "--user", "--net"]);
    if users == Users::One {
        c.arg("--preserve-credentials");
    }
    c.arg("--");
    c
}

/// The same command, but it joins a group before it starts, by these files.
pub fn joined(group: &[PathBuf], c: &Command) -> Command {
    let mut j = clean("sh");
    j.args(["-c", "while [ \"$1\" != -- ]; do echo $$ > \"$1\" || exit 1; shift; done; shift; exec \"$@\"", "sh"]);
    j.args(group).arg("--").arg(c.get_program()).args(c.get_args());
    j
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
        env.extend(trusts(&format!("{OURS}/ca.pem")));
    }
    env
}
