//! Starts another program in a container that is already running, for whoever connects their own editor
//! to a workbench (CI-20). It sees the same files, processes, network and settings as the container's
//! first program, and has no more rights.

use crate::programs::{Running, Users, WORK, clean};
use crate::sandbox::{CAPABILITIES, Pod, entered, joined};
use crate::{Result, Trouble, sftp};
use rustix::fs::{Mode, OFlags, open};
use rustix::thread::{
    CapabilitySet, CapabilitySets, LinkNameSpaceType, clear_ambient_capability_set, move_into_link_name_space,
    remove_capability_from_bounding_set, set_capabilities, set_no_new_privs,
};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// How to start programs in a container.
#[derive(Clone)]
pub struct Entrance {
    program: PathBuf,
    /// Who holds the container's network, and its first program.
    holder: u32,
    first: u32,
    users: Users,
    joins: Vec<PathBuf>,
}
/// What to do in there.
pub enum Do<'a> {
    /// Answers about files, at its input and output.
    Files,
    /// With a shell, or only in one if there is no command.
    Run { command: Option<&'a str>, terminal: Option<&'a str> },
}
impl Entrance {
    /// Waits until the container is ready. `running` is what was started into it.
    pub fn find(pod: &Pod, program: &Path, running: &Running) -> Result<Entrance> {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(first) = first(running.process()) {
                let (holder, users) = pod.holder();
                return Ok(Entrance { program: program.into(), holder, first, users, joins: pod.group.joins() });
            }
            if Instant::now() > until {
                return Err(Trouble::Failed("Letting editors in failed. The container did not start.".into()));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    pub fn users(&self) -> Users {
        self.users
    }
    pub fn command(&self, what: &Do) -> Command {
        let mut c = entered(self.holder, self.users);
        c.arg(&self.program).arg("inside").arg(self.first.to_string());
        match what {
            Do::Files => c.arg("files"),
            Do::Run { command, terminal } => {
                c.arg(if terminal.is_some() { "terminal" } else { "run" }).arg(terminal.unwrap_or_default());
                c.args(command)
            }
        };
        joined(&self.joins, &c)
    }
}

/// The first program that `started` runs in a container, whose own first process only looks after it.
fn first(started: u32) -> Option<u32> {
    let mut parents = BTreeMap::new();
    let mut found = Vec::new();
    for e in std::fs::read_dir("/proc").ok()?.flatten() {
        let Some(id) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        let Ok(text) = std::fs::read_to_string(e.path().join("status")) else { continue };
        let field = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)).unwrap_or_default();
        let ids = field("NSpid:").split_whitespace();
        parents.insert(id, (field("PPid:").trim().parse::<u32>().unwrap_or(0), ids.clone().count()));
        if ids.last() == Some("1") {
            found.push(id);
        }
    }
    let above = |id: &u32| parents.get(id).copied();
    let within = parents.get(&started)?.1;
    let looks = found.into_iter().find(|id| {
        above(id).is_some_and(|(_, deep)| deep > within)
            && std::iter::successors(Some(*id), |i| above(i).map(|a| a.0)).any(|i| i == started)
    })?;
    parents.iter().find(|(_, (parent, _))| *parent == looks).map(|(id, _)| *id)
}

/// Runs in the container's network, and goes into the rest of it. Gives the code to end with.
pub fn go(first: u32, what: &str, with: &[&str]) -> io::Result<u8> {
    let at = PathBuf::from(format!("/proc/{first}"));
    let env = std::fs::read(at.join("environ"))?;
    let all = [
        ("ipc", LinkNameSpaceType::InterProcessCommunication),
        ("uts", LinkNameSpaceType::HostNameAndNISDomainName),
        ("cgroup", LinkNameSpaceType::ControlGroup),
        ("pid", LinkNameSpaceType::ProcessID),
        // The last, because it takes /proc away.
        ("mnt", LinkNameSpaceType::Mount),
    ];
    let open = |(name, kind)| {
        let f = open(at.join("ns").join(name), OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty());
        Ok((f?, kind))
    };
    let all: Vec<_> = all.into_iter().map(open).collect::<io::Result<_>>()?;
    for (f, kind) in &all {
        move_into_link_name_space(f.as_fd(), Some(*kind))?;
    }
    // From here on only what the first program may do as well.
    let may = CAPABILITIES.iter().fold(CapabilitySet::empty(), |all, (_, c)| all | *c);
    for not in CapabilitySet::all().iter().filter(|c| c.bits().count_ones() == 1 && !may.contains(*c)) {
        match remove_capability_from_bounding_set(not) {
            // This kernel does not have it.
            Err(rustix::io::Errno::INVAL) => {}
            r => r?,
        }
    }
    clear_ambient_capability_set()?;
    set_no_new_privs(true)?;
    let none = CapabilitySet::empty();
    set_capabilities(None, CapabilitySets { effective: may, permitted: may, inheritable: none })?;
    std::env::set_current_dir(WORK)?;

    let (terminal, command) = match (what, with) {
        ("files", []) => return sftp::serve(io::stdin().lock(), io::stdout().lock()).map(|()| 0),
        ("terminal", [name, command @ ..]) => (Some(name), command),
        ("run", ["", command @ ..]) => (None, command),
        _ => return Err(io::Error::other("this is not understood")),
    };
    let mut c = clean("sh");
    c.env_clear().envs(env.split(|b| *b == 0).filter_map(|line| {
        let at = line.iter().position(|b| *b == b'=')?;
        Some((OsStr::from_bytes(&line[..at]), OsStr::from_bytes(&line[at + 1..])))
    }));
    if let Some(name) = terminal {
        rustix::process::setsid()?;
        rustix::process::ioctl_tiocsctty(io::stdin())?;
        c.env("TERM", name);
    }
    c.args(["-c", "command -v bash >/dev/null 2>&1 && exec bash \"$@\"; exec sh \"$@\"", "sh"]);
    if let [command] = command {
        c.args(["-c", command]);
    }
    let ended = c.status()?;
    Ok(ended.code().or(ended.signal().map(|s| 128 + s)).and_then(|n| u8::try_from(n).ok()).unwrap_or(1))
}
