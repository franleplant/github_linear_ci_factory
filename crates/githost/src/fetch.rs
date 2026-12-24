//! Clone and fetch: `git upload-pack` on the working copy.

use crate::git::git;
use crate::{Repository, Result, Trouble, lines};
use std::io::{self, Read, Write};
use std::process::{ChildStdin, Command, Stdio};

/// Which version of the protocol a client offers. Passed on only if it is one of these.
fn protocol(asked: Option<&str>) -> &'static str {
    let has = |v: &str| asked.is_some_and(|a| a.split(':').any(|p| p == v));
    if has("version=2") {
        "version=2"
    } else if has("version=1") {
        "version=1"
    } else {
        ""
    }
}

impl Repository<'_> {
    /// Git, which does not offer what this actor is not to be offered.
    fn offering(&self) -> Command {
        let mut c = git(&self.at);
        for name in &self.hidden {
            c.arg("-c").arg(format!("uploadpack.hideRefs={name}"));
        }
        c
    }
    /// What a client is told first, over HTTP.
    pub fn offer_fetch(&self, asked: Option<&str>, to: &mut dyn Write) -> Result<()> {
        let protocol = protocol(asked);
        if protocol != "version=2" {
            lines::write(to, b"# service=git-upload-pack\n")?;
            lines::flush(to)?;
        }
        let mut c = self.offering();
        c.env("GIT_PROTOCOL", protocol).args(["upload-pack", "--strict", "--stateless-rpc", "--advertise-refs", "."]);
        to.write_all(&crate::git::output(&mut c)?)?;
        Ok(())
    }

    /// Answers one request over HTTP, or a whole conversation over a lasting connection.
    pub fn fetch(
        &self,
        asked: Option<&str>,
        one_request: bool,
        from: impl Read + Send + 'static,
        to: &mut dyn Write,
    ) -> Result<()> {
        let mut c = self.offering();
        c.env("GIT_PROTOCOL", protocol(asked)).args(["upload-pack", "--strict"]);
        if one_request {
            c.arg("--stateless-rpc");
        }
        let mut child = c.arg(".").stdin(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let (input, output) = (child.stdin.take(), child.stdout.take());
        // Not waited for: over a lasting connection it only ends when the client hangs up.
        std::thread::spawn(move || input.map(|i| feed(from, i)));
        let done = match output {
            Some(o) => pass(o, to),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        };
        if done.is_err() {
            // The client went away, so nobody needs the rest.
            let _ = child.kill();
        }
        let status = child.wait()?;
        done?;
        if status.success() { Ok(()) } else { Err(Trouble::Broken("git upload-pack stopped early".into())) }
    }
}

fn feed(from: impl Read, to: ChildStdin) {
    let _ = pass(from, &mut { to });
}
/// Copies what there is as soon as it is there, so that progress shows as it happens.
fn pass(mut from: impl Read, to: &mut dyn Write) -> io::Result<()> {
    let mut buffer = vec![0; 1 << 16];
    loop {
        match from.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                to.write_all(&buffer[..n])?;
                to.flush()?;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}
