//! How much of the machine one step can use, kept by the kernel's control groups.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use workflows::definition::Size;

/// Enough for any build, and too few to stop the machine.
const PROCESSES: u64 = 8192;

/// Where this machine lets groups be made.
#[derive(Clone, Debug, PartialEq)]
pub enum Limits {
    /// Newer systems have one tree for everything.
    One(PathBuf),
    /// Older ones have a tree for each: memory, processor, processes.
    Three([PathBuf; 3]),
    /// Not allowed here. Steps can then use all of the machine.
    None,
}

fn own(line: impl Fn(&str) -> Option<String>) -> Option<String> {
    fs::read_to_string("/proc/self/cgroup").ok()?.lines().find_map(line)
}

impl Limits {
    pub fn find() -> Limits {
        let root = Path::new("/sys/fs/cgroup");
        let made = if root.join("cgroup.controllers").exists() {
            {
                // Its own part of the tree, if it is there alone, and otherwise next to everyone's.
                let mine = own(|l| l.strip_prefix("0::/").map(str::to_owned)).map(|at| root.join(at));
                mine.into_iter().chain([root.to_owned()]).find_map(|at| one(&at).ok()).map(Limits::One)
            }
        } else {
            let tree = |kind: &str| {
                let at = own(|l| {
                    let mut p = l.splitn(3, ':');
                    p.nth(1)?.split(',').any(|k| k == kind).then(|| p.next().map(str::to_owned))?
                })?;
                let at = root.join(kind).join(at.trim_start_matches('/')).join("steps");
                fs::create_dir_all(&at).ok()?;
                Some(at)
            };
            (|| Some(Limits::Three([tree("memory")?, tree("cpu")?, tree("pids")?])))()
        };
        // Someone with more rights may have made them, so whether they can be used is tried.
        let usable = |l: &Limits| l.group(&format!("try-{}", std::process::id()), Size::Small).is_ok();
        made.filter(usable).unwrap_or(Limits::None)
    }
    pub fn group(&self, name: &str, size: Size) -> io::Result<Group> {
        let (processors, gigabytes) = size.holds();
        let memory = (gigabytes << 30).to_string();
        let group = Group {
            at: match self {
                Limits::One(at) => vec![at.join(name)],
                Limits::Three(all) => all.iter().map(|at| at.join(name)).collect(),
                Limits::None => Vec::new(),
            },
        };
        group.at.iter().try_for_each(fs::create_dir)?;
        match &group.at[..] {
            [all] => {
                fs::write(all.join("memory.max"), &memory)?;
                // Not there where the system does not swap.
                let _ = fs::write(all.join("memory.swap.max"), "0");
                fs::write(all.join("cpu.max"), format!("{} 100000", processors * 100_000))?;
                fs::write(all.join("pids.max"), PROCESSES.to_string())?;
            }
            [m, c, p] => {
                fs::write(m.join("memory.limit_in_bytes"), &memory)?;
                let _ = fs::write(m.join("memory.memsw.limit_in_bytes"), &memory);
                fs::write(c.join("cpu.cfs_quota_us"), (processors * 100_000).to_string())?;
                fs::write(p.join("pids.max"), PROCESSES.to_string())?;
            }
            _ => {}
        }
        Ok(group)
    }
}
fn one(at: &Path) -> io::Result<PathBuf> {
    let give = |at: &Path| fs::write(at.join("cgroup.subtree_control"), "+cpu +memory +pids");
    if give(at).is_err() && at != Path::new("/sys/fs/cgroup") {
        // A group either has processes or divides what it has, so this one moves out of the way.
        let mine = at.join("runner");
        fs::create_dir_all(&mine)?;
        fs::write(mine.join("cgroup.procs"), std::process::id().to_string())?;
        give(at)?;
    }
    let steps = at.join("steps");
    fs::create_dir_all(&steps)?;
    // Fails if the line above did.
    give(&steps)?;
    Ok(steps)
}

/// One step's share.
#[derive(Debug)]
pub struct Group {
    at: Vec<PathBuf>,
}
impl Group {
    /// The files that a process writes its number to in order to join.
    pub fn joins(&self) -> Vec<PathBuf> {
        self.at.iter().map(|a| a.join("cgroup.procs")).collect()
    }
    /// Whether the kernel ended something because the memory was used up.
    pub fn ran_out(&self) -> bool {
        let Some(m) = self.at.first() else { return false };
        let text = ["memory.events", "memory.oom_control"].iter().find_map(|f| fs::read_to_string(m.join(f)).ok());
        text.is_some_and(|t| t.lines().any(|l| l.strip_prefix("oom_kill ").is_some_and(|n| n.trim() != "0")))
    }
}
impl Drop for Group {
    fn drop(&mut self) {
        for at in &self.at {
            // It is empty a moment after its last process ended.
            for _ in 0..50 {
                match fs::remove_dir(at) {
                    Err(e) if e.kind() == io::ErrorKind::ResourceBusy => {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                    _ => break,
                }
            }
        }
    }
}
