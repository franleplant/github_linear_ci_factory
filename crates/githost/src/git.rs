//! Running the `git` program.

use crate::{Result, Trouble};
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// `git` in a folder, reading no settings but the ones given here, and never asking anyone.
pub fn git(at: &Path) -> Command {
    let mut c = Command::new("git");
    let path = std::env::var_os("PATH").unwrap_or_default();
    c.env_clear().env("PATH", path).env("HOME", at).env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_TERMINAL_PROMPT", "0");
    c.env("LC_ALL", "C").env("GIT_DIR", at).current_dir(at);
    // The folder belongs to whoever runs the server, or to root in a container.
    for (k, v) in [("safe.directory", "*"), ("gc.auto", "0"), ("maintenance.auto", "false")] {
        c.arg("-c").arg(format!("{k}={v}"));
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

pub fn said(o: &Output) -> String {
    let text = String::from_utf8_lossy(&o.stderr);
    let lines: Vec<&str> =
        text.lines().map(|l| l.trim_start_matches("fatal: ").trim_start_matches("error: ")).collect();
    lines.join(" ")
}

/// Runs it to the end and gives what it printed.
pub fn output(c: &mut Command) -> Result<Vec<u8>> {
    let o = c.output()?;
    if o.status.success() { Ok(o.stdout) } else { Err(Trouble::Broken(format!("git: {}", said(&o)))) }
}
