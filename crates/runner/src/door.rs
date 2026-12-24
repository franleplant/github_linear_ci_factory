//! Lets people in while a step runs: to the port that it serves (CI-14), or to a terminal in its
//! environment (CI-17). The machine holds a few lines to the server open. Whoever visits takes one
//! of them, and the machine opens another in its place.

use crate::client::{Server, call};
use crate::job::Signs;
use crate::log::Written;
use crate::programs::Running;
use crate::proxy::{self, BACK};
use crate::sandbox::Pod;
use crate::ssh::Site;
use crate::{Result, Trouble, While};
use network::lines::{FOR_EDITORS, Frame, Line, Refused, Way, connect};
use rustix::pty::{OpenptFlags, grantpt, ioctl_tiocgptpeer, openpt, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};
use serde::Deserialize;
use serde_json::json;
use std::collections::VecDeque;
use std::fs::File;
use std::future::Future;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{Sender, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::{Semaphore, mpsc};
use workflows::engine::Attempt;
use workflows::ops::Done;

/// How many lines wait for visitors. A page asks for several files at once.
const WAITING: usize = 6;
/// How many visits there can be at once.
const MOST: usize = 256;
/// How much of what a terminal showed is shown again to whoever comes later.
const PAST: usize = 256 << 10;

/// Keeps lines open until it is dropped.
pub struct Open {
    _runtime: Runtime,
}
impl Open {
    /// Tells the server that visitors can come, and passes each to `meet`.
    pub fn new<F: Future<Output = ()> + Send + 'static>(
        s: &dyn Server,
        a: &Attempt,
        go_on: &dyn Fn() -> bool,
        meet: impl Fn(Line) -> F + Send + Sync + 'static,
    ) -> Result<Open> {
        let doing = "Letting visitors in";
        let (way, path) = s.lines(a).ok_or_else(|| Trouble::Failed("Nobody can visit this machine.".into()))?;
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build();
        let runtime = runtime.while_(doing)?;
        runtime.spawn(hold(way, path, Arc::new(meet)));
        call::<Done>(s, "machines.ready", &json!({ "attempt": a }), go_on)?;
        Ok(Open { _runtime: runtime })
    }
}
async fn hold<F: Future<Output = ()> + Send + 'static>(
    way: Way,
    path: String,
    meet: Arc<impl Fn(Line) -> F + Send + Sync + 'static>,
) {
    let (waiting, all) = (Arc::new(Semaphore::new(WAITING)), Arc::new(Semaphore::new(MOST)));
    let mut pause = Duration::from_millis(100);
    loop {
        let (Ok(one), Ok(of_all)) = (waiting.clone().acquire_owned().await, all.clone().acquire_owned().await) else {
            return;
        };
        match connect(&way, &path).await {
            Ok(mut line) => {
                pause = Duration::from_millis(100);
                let meet = meet.clone();
                tokio::spawn(async move {
                    // The server says when somebody takes the line, and not who.
                    let visited = line.receive.recv().await.is_some();
                    if !visited {
                        // It was cut. Not again at once, in case the server is restarting.
                        tokio::time::sleep(Duration::from_millis(500)).await;
                    }
                    drop(one);
                    if visited {
                        meet(line).await;
                    }
                    drop(of_all);
                });
            }
            // It is closed, or no longer this machine's, which the step learns another way.
            Err(Refused::No) => return,
            Err(Refused::Away(_)) => {
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(Duration::from_secs(10));
            }
        }
    }
}

/// Lets visitors reach a port inside the step's network.
pub fn port(
    s: &dyn Server,
    a: &Attempt,
    pod: &Pod,
    program: &Path,
    net: &Path,
    port: u16,
    go_on: &dyn Fn() -> bool,
) -> Result<(Running, Open)> {
    let doing = "Letting visitors in";
    let back = pod.back(program, port)?;
    let folder = Arc::new(File::open(net.join(BACK)).while_(doing)?);
    let open = Open::new(s, a, go_on, move |line| {
        let folder = folder.clone();
        async move {
            if let Ok(to) = tokio::net::UnixStream::connect(proxy::short(&folder)).await {
                line.carry(to).await;
            }
        }
    })?;
    Ok((back, open))
}

type Visitor = mpsc::Sender<Vec<u8>>;
#[derive(Default)]
struct Shown {
    past: VecDeque<u8>,
    now: Vec<Visitor>,
}
impl Shown {
    fn add(&mut self, bytes: &[u8]) {
        self.past.extend(bytes);
        if self.past.len() > PAST {
            // From the start of a line, so that what is shown first is whole.
            let least = self.past.len() - PAST;
            let more = self.past.iter().skip(least).position(|b| *b == b'\n').map_or(0, |n| n + 1);
            self.past.drain(..least + more);
        }
        // Whoever cannot keep up is let go, and sees the past when they come back.
        self.now.retain(|v| v.try_send(bytes.to_vec()).is_ok());
    }
}
/// A terminal that several people can look at and type in.
pub struct Terminal {
    ours: Arc<OwnedFd>,
    shown: Arc<Mutex<Shown>>,
    keys: SyncSender<Vec<u8>>,
    signs: Arc<Signs>,
}
#[derive(Deserialize)]
struct Resize {
    columns: u16,
    rows: u16,
}
pub fn sized(columns: u16, rows: u16) -> Winsize {
    Winsize { ws_col: columns.clamp(2, 1000), ws_row: rows.clamp(2, 1000), ws_xpixel: 0, ws_ypixel: 0 }
}

/// Our side of a new terminal, and the one at which a program is started.
pub fn open_terminal(size: Winsize) -> Result<(OwnedFd, OwnedFd)> {
    let doing = "Opening a terminal";
    let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
    let ours = openpt(flags).while_(doing)?;
    grantpt(&ours).while_(doing)?;
    unlockpt(&ours).while_(doing)?;
    let theirs = ioctl_tiocgptpeer(&ours, flags).while_(doing)?;
    tcsetwinsize(&ours, size).while_(doing)?;
    Ok((ours, theirs))
}
impl Terminal {
    /// Gives also the side at which a program is started.
    pub fn new(signs: Arc<Signs>) -> Result<(Terminal, OwnedFd)> {
        let doing = "Opening a terminal";
        let (ours, theirs) = open_terminal(sized(80, 24))?;
        let (keys, typed) = sync_channel::<Vec<u8>>(64);
        let mut to = File::from(ours.try_clone().while_(doing)?);
        // Waits while the program inside does not read, and ends with the terminal.
        std::thread::spawn(move || {
            while let Ok(k) = typed.recv() {
                if to.write_all(&k).is_err() {
                    return;
                }
            }
        });
        Ok((Terminal { ours: Arc::new(ours), shown: Arc::default(), keys, signs }, theirs))
    }
    /// Shows something that no program wrote.
    pub fn say(&self, text: &str) {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner).add(text.as_bytes());
    }
    /// Shows what programs write until all of them have ended, also in the log if there is one.
    pub fn show(&self, log: Option<&Sender<Written>>) -> Result<impl FnOnce() + Send + 'static> {
        let mut from = File::from(self.ours.try_clone().while_("Opening a terminal")?);
        let (shown, log, signs) = (self.shown.clone(), log.cloned(), self.signs.clone());
        Ok(move || {
            let mut buffer = vec![0; 16 << 10];
            while let Ok(n @ 1..) = from.read(&mut buffer) {
                shown.lock().unwrap_or_else(PoisonError::into_inner).add(&buffer[..n]);
                signs.is_used();
                if let Some(log) = &log {
                    let _ = log.send(Written::Bytes(buffer[..n].to_vec()));
                }
            }
            shown.lock().unwrap_or_else(PoisonError::into_inner).now.clear();
        })
    }
    /// Lets people in to this terminal, and with `site` also their editors.
    pub fn open(&self, s: &dyn Server, a: &Attempt, site: Option<Site>, go_on: &dyn Fn() -> bool) -> Result<Open> {
        let (ours, shown, keys, signs) = (self.ours.clone(), self.shown.clone(), self.keys.clone(), self.signs.clone());
        let site = site.map(Arc::new);
        Open::new(s, a, go_on, move |mut line| {
            let site = site.clone();
            let (ours, shown, keys, signs) = (ours.clone(), shown.clone(), keys.clone(), signs.clone());
            async move {
                if let Some(site) = site {
                    // The server says first what they come for.
                    match line.receive.recv().await {
                        Some(Frame::Text(t)) if t == FOR_EDITORS => return site.meet(line).await,
                        Some(_) => {}
                        None => return,
                    }
                }
                visit(line, ours, shown, keys, signs).await;
            }
        })
    }
}
async fn visit(
    mut line: Line,
    ours: Arc<OwnedFd>,
    shown: Arc<Mutex<Shown>>,
    keys: SyncSender<Vec<u8>>,
    signs: Arc<Signs>,
) {
    let (me, mut news) = mpsc::channel(256);
    let past: Vec<u8> = {
        let mut s = shown.lock().unwrap_or_else(PoisonError::into_inner);
        s.now.push(me);
        s.past.iter().copied().collect()
    };
    if line.send.send(Frame::Bytes(past)).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            n = news.recv() => match n {
                Some(b) => if line.send.send(Frame::Bytes(b)).await.is_err() {
                    return;
                },
                None => return,
            },
            f = line.receive.recv() => match f {
                // What is typed faster than any program reads is lost, as in every terminal.
                Some(Frame::Bytes(b)) => {
                    signs.is_used();
                    drop(keys.try_send(b));
                }
                Some(Frame::Text(t)) => if let Ok(r) = serde_json::from_str::<Resize>(&t) {
                    let _ = tcsetwinsize(&ours, sized(r.columns, r.rows));
                },
                None => return,
            },
        }
    }
}

/// Runs in the step's network, just before what is started at a terminal: makes it the one that
/// belongs to the program. It is at the output, and the input holds what `bwrap` is told.
pub fn lead(program: &str, args: &[&str]) -> std::io::Result<()> {
    use std::os::fd::IntoRawFd;
    use std::os::unix::process::CommandExt;
    rustix::process::setsid()?;
    rustix::process::ioctl_tiocsctty(std::io::stdout())?;
    // It stays open in the program that takes the place of this one.
    let told = rustix::io::dup(std::io::stdin())?.into_raw_fd().to_string();
    rustix::stdio::dup2_stdin(std::io::stdout().as_fd())?;
    let args = args.iter().map(|a| if *a == TOLD { &told } else { *a });
    Err(Command::new(program).args(args).exec())
}
/// Stands for the number of what `bwrap` is told.
pub const TOLD: &str = "@told";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_past_of_a_terminal_is_bounded_and_starts_with_a_line() {
        let mut s = Shown::default();
        let line = format!("{}\n", "x".repeat(99));
        for _ in 0..PAST / 100 + 50 {
            s.add(line.as_bytes());
        }
        assert!(s.past.len() <= PAST && s.past.len() > PAST - 200);
        assert!(s.past.iter().take(99).all(|b| *b == b'x') && s.past[99] == b'\n');
    }
}
