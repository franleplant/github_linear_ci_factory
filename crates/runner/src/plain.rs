//! Steps that run directly on this machine, where it has no containers: on macOS and Windows, or on
//! Linux if whoever starts the runner wants that, such as for a graphics processor.
//!
//! Nothing shuts such a step in. It can do whatever the user can who started the runner, also read the
//! machine's key and leave things behind. The server knows that, and only sends steps of workflows
//! that may run directly (`may.directly`).

use crate::client::call;
use crate::job::{On, Step};
use crate::log::{self, Written};
use crate::programs::{KEY, Running, trusts};
use crate::{Result, Trouble, While, folder};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use workflows::definition::Kind;
use workflows::runners::Renewed;

/// What reads the commands of steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shell {
    /// It stops at the first command that fails, also in the middle of a pipe.
    Bash,
    PowerShell,
    /// The old one of Windows. It goes on after a command that fails.
    Cmd,
}
impl Shell {
    pub const USUAL: Shell = if cfg!(windows) { Shell::PowerShell } else { Shell::Bash };
    pub fn named(name: &str) -> Option<Shell> {
        [("bash", Shell::Bash), ("powershell", Shell::PowerShell), ("cmd", Shell::Cmd)]
            .into_iter()
            .find_map(|(n, s)| (n == name).then_some(s))
    }
    /// The file for a script, as this shell wants to have it.
    fn file(self, name: &str, script: &str) -> (String, Vec<u8>) {
        match self {
            Shell::Bash => (name.to_owned(), script.as_bytes().to_vec()),
            Shell::PowerShell => {
                // Without the mark at the start, the one that Windows brings along misreads other letters.
                let end = "if (Test-Path -LiteralPath variable:\\LASTEXITCODE) { exit $LASTEXITCODE }";
                let text = format!("\u{feff}$ErrorActionPreference = 'Stop'\r\n{script}\r\n{end}\r\n");
                (format!("{name}.ps1"), text.into_bytes())
            }
            Shell::Cmd => {
                let text = format!("@echo off\n{script}\n").replace("\r\n", "\n").replace('\n', "\r\n");
                (format!("{name}.cmd"), text.into_bytes())
            }
        }
    }
    fn start(self, file: &Path) -> Command {
        let (program, args): (_, &[&str]) = match self {
            Shell::Bash => ("bash", &["-eo", "pipefail"]),
            Shell::PowerShell => {
                ("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            }
            Shell::Cmd => ("cmd", &["/d", "/c"]),
        };
        let mut c = Command::new(program);
        c.args(args).arg(file);
        c
    }
}

/// A command with everything that it started. All of it ends when this is dropped.
struct Tree {
    command: Running,
    /// What Windows keeps processes together with. It ends them all when it is closed. What the command
    /// started before it was put here, in its first moment, is not in it.
    #[cfg(windows)]
    _job: win32job::Job,
}
impl Tree {
    #[cfg(unix)]
    fn start(c: &mut Command) -> Result<Tree> {
        std::os::unix::process::CommandExt::process_group(c, 0);
        Ok(Tree { command: Running::start(c)? })
    }
    #[cfg(windows)]
    fn start(c: &mut Command) -> Result<Tree> {
        use std::os::windows::io::AsRawHandle;
        let doing = "Keeping together what a step starts";
        let failed = |e: win32job::JobError| Trouble::Failed(format!("{doing}: {e}"));
        let mut limits = win32job::ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close();
        let job = win32job::Job::create_with_limit_info(&limits).map_err(failed)?;
        let command = Running::start(c)?;
        job.assign_process(command.0.as_raw_handle() as isize).map_err(failed)?;
        Ok(Tree { command, _job: job })
    }
}
#[cfg(unix)]
impl Drop for Tree {
    fn drop(&mut self) {
        if let Some(all) = i32::try_from(self.command.process()).ok().and_then(rustix::process::Pid::from_raw) {
            let _ = rustix::process::kill_process_group(all, rustix::process::Signal::KILL);
        }
    }
}

impl Step<'_> {
    pub fn directly(&self, shell: Shell, room: &Path, secrets: &BTreeMap<String, String>) -> Result<Value> {
        let w = self.w;
        if w.kind != Kind::Command || w.image.is_some() || !w.services.is_empty() || w.door.is_some() {
            return Err(Trouble::Failed("This step needs a container, and this machine has none.".into()));
        }
        // Before it starts, so that nothing relies on what it could have brought in.
        let told = json!({ "attempt": w.attempt, "reaches": "the network of its machine" });
        if !call::<Renewed>(self.s, "machines.renew", &told, self.go_on)?.go_on {
            return Err(Trouble::Stopped);
        }
        self.note("It runs directly on this machine, and nothing shuts it in");
        self.check_out(room)?;
        if !self.fill(room)? {
            return Ok(Value::Null);
        }
        let on = format!("directly on {}-{}", std::env::consts::OS, std::env::consts::ARCH);
        let on = On { digest: &on, files: None };
        let caches: Vec<_> =
            w.cache.iter().enumerate().map(|(n, c)| self.restore(room, n, c, on)).collect::<Result<_>>()?;

        let doing = "Preparing the step";
        let ours = room.join("ours");
        self.hand_over(&ours)?;
        let mut env = self.settings(&self.here.url, &ours.to_string_lossy());
        env.push(("FORGE_URL".into(), self.here.url.clone()));
        env.extend(self.here.ca.iter().flat_map(|ca| trusts(&ca.to_string_lossy())));
        env.extend(w.env.clone());
        env.extend(secrets.clone());
        if !w.prove.is_empty() {
            let at = folder::make(&ours, "proofs", None).while_(doing)?;
            env.extend(self.proofs.put(&at, &at.to_string_lossy())?);
        }
        if let Some((k, _)) = env.iter().find(|(k, v)| k.is_empty() || k.contains(['=', '\0']) || v.contains('\0')) {
            return Err(Trouble::Failed(format!("{k} cannot be an environment variable.")));
        }
        let mut ended = Ok(());
        for (name, script) in [("setup", w.setup.as_ref()), ("script", w.command.as_ref())] {
            let (Some(script), true) = (script, ended.is_ok()) else { continue };
            let (file, text) = shell.file(name, script);
            let file = ours.join(file);
            fs::write(&file, text).while_(doing)?;
            let mut c = shell.start(&file);
            c.current_dir(room.join("work")).envs(env.iter().map(|(k, v)| (k, v))).env_remove(KEY);
            ended = Self::ended(self.watch(&mut c)?);
            if name == "setup" && ended.is_err() {
                self.note("Setting up the environment failed");
            }
        }
        self.close(room, &caches, ended)
    }

    /// Sends on what a command writes until it ends, and ends what it leaves running.
    fn watch(&self, c: &mut Command) -> Result<ExitStatus> {
        let doing = "Starting the command";
        let (said, output) = std::io::pipe().while_(doing)?;
        c.stdin(Stdio::null()).stderr(output.try_clone().while_(doing)?).stdout(output);
        let mut tree = Tree::start(c)?;
        // The command keeps this end of the pipe, which would then never end.
        c.stdout(Stdio::null()).stderr(Stdio::null());
        let (to, from) = channel();
        // Not waited for: something that got away from its command could hold on for as long as it wants.
        std::thread::spawn(move || log::read(said, &to));
        let status = loop {
            self.pass_on(&from, Duration::from_millis(50));
            if tree.command.ended() {
                break tree.command.wait(self.go_on);
            } else if !(self.go_on)() {
                break Err(Trouble::Stopped);
            }
        };
        drop(tree);
        let until = Instant::now() + Duration::from_secs(2);
        while self.pass_on(&from, until.saturating_duration_since(Instant::now())) {}
        status
    }
    /// Sends one thing on, and says whether there was one.
    fn pass_on(&self, from: &Receiver<Written>, wait: Duration) -> bool {
        match from.recv_timeout(wait) {
            Ok(w) => self.log.send(w).is_ok(),
            Err(RecvTimeoutError::Timeout) => false,
            // Its command closed its output, and may go on for long.
            Err(RecvTimeoutError::Disconnected) => {
                std::thread::sleep(wait.min(Duration::from_millis(50)));
                false
            }
        }
    }
}
