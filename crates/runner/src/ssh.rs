//! Lets people connect their own editor to a workbench (CI-20), with SSH, which every editor that works
//! on another machine speaks. It offers what they need: commands, terminals, files, and the ports in
//! the workbench's own network. It does not carry anything the other way.
//!
//! Nobody signs in here. The server lets only whoever opened the workbench onto the line that this is
//! spoken on, just as with its terminal, and nothing listens on this machine.

use crate::door::{open_terminal, sized};
use crate::inside::{Do, Entrance};
use crate::job::Signs;
use crate::programs::Running;
use crate::proxy::short;
use crate::{Result, While, folder};
use network::lines::Line;
use russh::server::{Auth, ChannelOpenHandle, Config, Handle, Handler, Msg, Session};
use russh::{Channel, ChannelId, ChannelMsg, ChannelOpenFailure, MethodKind, MethodSet, Pty};
use rustix::termios::{Winsize, tcsetwinsize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::unix::AsyncFd;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::net::unix::pipe;
use tokio::sync::oneshot;

type Done = std::result::Result<(), russh::Error>;

/// What all connections to a workbench have in common.
pub struct Site {
    entrance: Entrance,
    /// Where connections to its ports begin.
    ports: File,
    signs: Arc<Signs>,
    config: Arc<Config>,
}
impl Site {
    pub fn new(entrance: Entrance, ports: File, signs: Arc<Signs>) -> Result<Site> {
        let doing = "Making a key for editors";
        // A new one each time. The line comes from the server, over a connection that is checked.
        let mut random = [0; 32];
        getrandom::fill(&mut random).while_(doing)?;
        let key = russh::keys::ssh_key::private::Ed25519Keypair::from_seed(&random);
        let mut config = Config::default();
        config.server_id = russh::SshId::Standard("SSH-2.0-Workbench".into());
        config.methods = MethodSet::from([MethodKind::None].as_slice());
        config.inactivity_timeout = None;
        config.nodelay = true;
        config.channel_buffer_size = 1000;
        config.keys = vec![russh::keys::PrivateKey::from(key)];
        Ok(Site { entrance, ports, signs, config: Arc::new(config) })
    }
    pub async fn meet(self: Arc<Self>, line: Line) {
        let config = self.config.clone();
        let visit = Visit { site: self, waiting: BTreeMap::new(), sizes: BTreeMap::new() };
        if let Ok(session) = russh::server::run_stream(config, line.stream(), visit).await {
            let _ = session.await;
        }
    }
}

/// What a client asked for before it said what to run.
struct Waiting {
    channel: Channel<Msg>,
    terminal: Option<(String, Winsize)>,
}
/// One connection.
struct Visit {
    site: Arc<Site>,
    waiting: BTreeMap<ChannelId, Waiting>,
    /// The terminals, to change how large they are.
    sizes: BTreeMap<ChannelId, Arc<AsyncFd<OwnedFd>>>,
}
fn size(columns: u32, rows: u32) -> Winsize {
    let n = |n: u32| u16::try_from(n).unwrap_or(u16::MAX);
    // Some clients do not know.
    if columns == 0 || rows == 0 { sized(80, 24) } else { sized(n(columns), n(rows)) }
}
impl Visit {
    fn start(&mut self, id: ChannelId, what: Option<&str>, files: bool, s: &mut Session) -> Done {
        let Some(w) = self.waiting.remove(&id) else { return s.channel_failure(id) };
        self.site.signs.is_used();
        let entrance = &self.site.entrance;
        let terminal = w.terminal.as_ref().filter(|_| !files);
        let what = match files {
            true => Do::Files,
            false => Do::Run { command: what, terminal: terminal.map(|(name, _)| name.as_str()) },
        };
        let mut c = entrance.command(&what);
        let at = match terminal.map(|(_, size)| at_terminal(entrance, &mut c, *size)).transpose() {
            Ok(at) => at,
            Err(_) => return s.channel_failure(id),
        };
        s.channel_success(id)?;
        if let Some(at) = &at {
            self.sizes.insert(id, at.clone());
        }
        let (signs, handle) = (self.site.signs.clone(), s.handle());
        tokio::spawn(async move {
            let done = match at {
                Some(at) => shown(w.channel, at, c, &signs).await,
                None => piped(w.channel, c, &signs).await,
            };
            end(&handle, id, done.unwrap_or(1)).await;
        });
        Ok(())
    }
}
async fn end(h: &Handle, id: ChannelId, code: u32) {
    let _ = h.exit_status_request(id, code).await;
    let _ = h.eof(id).await;
    let _ = h.close(id).await;
}

impl Handler for Visit {
    type Error = russh::Error;

    async fn auth_none(&mut self, _: &str) -> std::result::Result<Auth, Self::Error> {
        Ok(Auth::Accept)
    }
    async fn channel_open_session(&mut self, c: Channel<Msg>, reply: ChannelOpenHandle, _: &mut Session) -> Done {
        self.waiting.insert(c.id(), Waiting { channel: c, terminal: None });
        reply.accept().await;
        Ok(())
    }
    async fn channel_close(&mut self, id: ChannelId, _: &mut Session) -> Done {
        self.waiting.remove(&id);
        self.sizes.remove(&id);
        Ok(())
    }
    async fn pty_request(
        &mut self,
        id: ChannelId,
        name: &str,
        columns: u32,
        rows: u32,
        _: u32,
        _: u32,
        _: &[(Pty, u32)],
        s: &mut Session,
    ) -> Done {
        match self.waiting.get_mut(&id) {
            Some(w) if !name.contains('\0') => {
                w.terminal = Some((name.to_owned(), size(columns, rows)));
                s.channel_success(id)
            }
            _ => s.channel_failure(id),
        }
    }
    async fn window_change_request(
        &mut self,
        id: ChannelId,
        columns: u32,
        rows: u32,
        _: u32,
        _: u32,
        _: &mut Session,
    ) -> Done {
        if let Some(t) = self.sizes.get(&id) {
            let _ = tcsetwinsize(t.get_ref(), size(columns, rows));
        }
        Ok(())
    }
    async fn shell_request(&mut self, id: ChannelId, s: &mut Session) -> Done {
        self.start(id, None, false, s)
    }
    async fn exec_request(&mut self, id: ChannelId, data: &[u8], s: &mut Session) -> Done {
        match std::str::from_utf8(data) {
            Ok(command) if !command.contains('\0') => self.start(id, Some(command), false, s),
            _ => s.channel_failure(id),
        }
    }
    async fn subsystem_request(&mut self, id: ChannelId, name: &str, s: &mut Session) -> Done {
        if name == "sftp" { self.start(id, None, true, s) } else { s.channel_failure(id) }
    }
    /// A port in the workbench's own network, and none elsewhere: the rest of what it reaches goes
    /// through what its workflow allows.
    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<Msg>,
        host: &str,
        port: u32,
        _: &str,
        _: u32,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Done {
        let port = u16::try_from(port).ok().filter(|p| *p > 0);
        let Some(port) = port.filter(|_| ["localhost", "127.0.0.1", "::1"].contains(&host)) else {
            reply.reject(ChannelOpenFailure::AdministrativelyProhibited).await;
            return Ok(());
        };
        let Ok(mut to) = UnixStream::connect(short(&self.site.ports)).await else {
            reply.reject(ChannelOpenFailure::ConnectFailed).await;
            return Ok(());
        };
        reply.accept().await;
        let signs = self.site.signs.clone();
        tokio::spawn(async move {
            if to.write_all(&port.to_be_bytes()).await.is_ok() {
                let (from, into) = tokio::io::split(channel.into_stream());
                let (read, write) = to.into_split();
                let count = AtomicU64::new(0);
                tokio::join!(carry(from, write, &signs, &count), carry(read, into, &signs, &count));
            }
        });
        Ok(())
    }
}

/// Carries bytes until there are no more, and says to the other side that this was all.
async fn carry(mut from: impl AsyncRead + Unpin, mut to: impl AsyncWrite + Unpin, signs: &Signs, count: &AtomicU64) {
    let mut buffer = vec![0; 32 << 10];
    while let Ok(n @ 1..) = from.read(&mut buffer).await {
        signs.is_used();
        count.fetch_add(1, Ordering::Relaxed);
        if to.write_all(&buffer[..n]).await.is_err() || to.flush().await.is_err() {
            return;
        }
    }
    let _ = to.shutdown().await;
}

/// Starts it in a thread of its own, because it may go on after whoever started it has left.
fn started(mut c: Command) -> oneshot::Receiver<u32> {
    let (say, ended) = oneshot::channel();
    std::thread::spawn(move || {
        let p = Running::start(&mut c);
        // The pipes and the terminal would stay open with it.
        drop(c);
        let status = p.and_then(|mut p| p.0.wait().while_("Waiting for a program"));
        let code = status.map_or(1, |s| s.code().or(s.signal().map(|n| 128 + n)).unwrap_or(1));
        let _ = say.send(code.unsigned_abs());
    });
    ended
}
/// What was written before a program ended still arrives. What it left running in the background may
/// hold on to its output, so that is not waited for once it is quiet.
async fn rest(ended: oneshot::Receiver<u32>, output: impl Future<Output = ()>, count: &AtomicU64) -> io::Result<u32> {
    tokio::pin!(ended, output);
    let code = tokio::select! {
        code = &mut ended => code,
        () = &mut output => return ended.await.map_err(io::Error::other),
    };
    let mut seen = count.load(Ordering::Relaxed);
    while tokio::time::timeout(Duration::from_millis(500), &mut output).await.is_err() {
        let now = count.load(Ordering::Relaxed);
        if now == seen {
            break;
        }
        seen = now;
    }
    code.map_err(io::Error::other)
}
async fn piped(channel: Channel<Msg>, mut c: Command, signs: &Signs) -> io::Result<u32> {
    let ((theirs_in, ours_in), (ours_out, theirs_out)) = (io::pipe()?, io::pipe()?);
    let (ours_err, theirs_err) = io::pipe()?;
    c.stdin(theirs_in).stdout(theirs_out).stderr(theirs_err);
    let ended = started(c);
    let to = pipe::Sender::from_owned_fd(ours_in.into())?;
    let (out, err) = (pipe::Receiver::from_owned_fd(ours_out.into())?, pipe::Receiver::from_owned_fd(ours_err.into())?);
    let (mut read, write) = channel.split();
    let count = AtomicU64::new(0);
    // Its input can end long before its output, and the other way around.
    let input = async {
        let mut from = read.make_reader();
        carry(&mut from, to, signs, &AtomicU64::new(0)).await;
        drop(from);
        // Until it is closed, because what is not taken holds up the whole connection.
        while read.wait().await.is_some() {}
        std::future::pending::<()>().await;
    };
    let output = async {
        let (a, b) = (write.make_writer(), write.make_writer_ext(Some(1)));
        tokio::join!(said(out, a, signs, &count), said(err, b, signs, &count));
    };
    tokio::select! {
        code = rest(ended, output, &count) => code,
        () = input => Ok(1),
    }
}
/// Like [`carry`], without saying that this was all, because the other output may go on.
async fn said(mut from: impl AsyncRead + Unpin, mut to: impl AsyncWrite + Unpin, signs: &Signs, count: &AtomicU64) {
    let mut buffer = vec![0; 32 << 10];
    while let Ok(n @ 1..) = from.read(&mut buffer).await {
        signs.is_used();
        count.fetch_add(1, Ordering::Relaxed);
        if to.write_all(&buffer[..n]).await.is_err() || to.flush().await.is_err() {
            return;
        }
    }
}

fn at_terminal(entrance: &Entrance, c: &mut Command, size: Winsize) -> Result<Arc<AsyncFd<OwnedFd>>> {
    let doing = "Opening a terminal";
    let (ours, theirs) = open_terminal(size)?;
    folder::own_open(&theirs, entrance.users().root()).while_(doing)?;
    let another = || theirs.try_clone().map(Stdio::from).while_(doing);
    c.stdin(another()?).stdout(another()?).stderr(another()?);
    rustix::io::ioctl_fionbio(&ours, true).while_(doing)?;
    // Its warning is about types that do not keep what they stand for open, which this one does.
    #[allow(deprecated)]
    let ours = AsyncFd::new(ours).while_(doing)?;
    Ok(Arc::new(ours))
}
async fn shown(channel: Channel<Msg>, at: Arc<AsyncFd<OwnedFd>>, c: Command, signs: &Signs) -> io::Result<u32> {
    let ended = started(c);
    let (mut read, write) = channel.split();
    let count = AtomicU64::new(0);
    let output = async {
        let (mut to, mut buffer) = (write.make_writer(), vec![0; 16 << 10]);
        loop {
            let Ok(mut ready) = at.readable().await else { return };
            match ready.try_io(|t| Ok(rustix::io::read(t, &mut buffer)?)) {
                Ok(Ok(n @ 1..)) => {
                    signs.is_used();
                    count.fetch_add(1, Ordering::Relaxed);
                    if to.write_all(&buffer[..n]).await.is_err() || to.flush().await.is_err() {
                        return;
                    }
                }
                Ok(_) => return,
                Err(_) => {}
            }
        }
    };
    let input = async {
        while let Some(m) = read.wait().await {
            let ChannelMsg::Data { data } = m else { continue };
            signs.is_used();
            let mut left = &data[..];
            while !left.is_empty() {
                let Ok(mut ready) = at.writable().await else { return };
                match ready.try_io(|t| Ok(rustix::io::write(t, left)?)) {
                    Ok(Ok(n)) => left = &left[n..],
                    // The program has ended, and its status is on the way.
                    Ok(Err(_)) => break,
                    Err(_) => {}
                }
            }
        }
        // Whoever was there is gone, and with this the terminal, which programs in it are told.
    };
    tokio::select! {
        code = rest(ended, output, &count) => code,
        () = input => Ok(1),
    }
}
