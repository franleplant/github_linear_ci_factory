//! The only way out of a step's network. Programs in the step reach it as an ordinary HTTP proxy. It
//! lets a connection through if the workflow's `may.reach` names the host, and never into the
//! machine's own network, except to the server and to hosts that the machine's owner allows.
//!
//! It goes by the name a program asks for. It does not look inside encrypted connections, so where
//! many sites share one address, a program could ask that address for another of them.

use crate::mind::{self, Asked};
use network::is_public;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use workflows::definition::reaches;

/// Where programs in a step find it.
pub const PORT: u16 = 3128;
/// The server's name inside a step when it runs on this machine, where its own address would lead
/// to the step itself.
pub const HERE: &str = "forge.internal";
const PATIENCE: Duration = Duration::from_secs(20);

/// Where connections may go.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    /// As in a workflow: `example.com` or `*.example.com`.
    pub hosts: Vec<String>,
    /// The server's host and port, always reachable.
    pub server: (String, u16),
    /// Host names that may be in the machine's own network. A workflow still has to name them.
    pub inside: Vec<String>,
    /// The proxy that this machine itself has to use, as host and port, with its authorization.
    pub through: Option<((String, u16), Option<String>)>,
    /// Hosts that are reached without it.
    pub directly: Vec<String>,
}

/// Splits `host:port`, where the host may be a bracketed address.
pub fn split(authority: &str, port: u16) -> Option<(String, u16)> {
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !p.contains(']') => (h, p.parse().ok()?),
        _ => (authority, port),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']').trim_end_matches('.').to_ascii_lowercase();
    let good = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c));
    good.then_some((host, port))
}

impl Reach {
    pub fn allows(&self, host: &str, port: u16) -> bool {
        self.is_server(host, port) || self.hosts.iter().any(|r| reaches(&r.to_ascii_lowercase(), host))
    }
    fn is_server(&self, host: &str, port: u16) -> bool {
        port == self.server.1 && (host == self.server.0 || (host == HERE && is_here(&self.server.0)))
    }
    /// The proxy through which this machine reaches a host, if it needs one.
    pub fn through(&self, host: &str) -> Option<&((String, u16), Option<String>)> {
        let direct = |d: &String| {
            let d = d.trim_start_matches("*.").trim_start_matches('.');
            d == "*" || host == d || host.strip_suffix(d).is_some_and(|h| h.ends_with('.'))
        };
        self.through.as_ref().filter(|_| !is_here(host) && !self.directly.iter().any(direct))
    }
    fn connect(&self, host: &str, port: u16) -> io::Result<TcpStream> {
        let server = self.is_server(host, port);
        let host = if server { &self.server.0 } else { host };
        if let Some(((proxy, at), key)) = self.through(host) {
            let mut s = reached((proxy.as_str(), *at).to_socket_addrs()?)?;
            let key = key.as_ref().map_or(String::new(), |k| format!("Proxy-Authorization: {k}\r\n"));
            write!(s, "CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n{key}\r\n")?;
            let (head, _) = head(&mut s)?;
            let answer = head.lines().next().unwrap_or_default();
            return match answer.split(' ').nth(1) {
                Some("200") => Ok(s),
                _ => Err(io::Error::other(format!("this machine's own proxy answered {answer}"))),
            };
        }
        // The address connected to is the one checked here, so a name cannot change in between.
        let trusted = server || self.inside.iter().any(|i| i.eq_ignore_ascii_case(host));
        let found = (host, port).to_socket_addrs()?.filter(|a| trusted || is_public(a.ip())).collect::<Vec<_>>();
        if found.is_empty() {
            return Err(io::Error::other("it leads inside this machine's own network"));
        }
        reached(found.into_iter())
    }
}
pub fn is_here(host: &str) -> bool {
    host == "localhost" || host.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
}
fn reached(all: impl Iterator<Item = std::net::SocketAddr>) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "there is no such host");
    for a in all {
        match TcpStream::connect_timeout(&a, PATIENCE) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Reads to the end of an HTTP head, and not further. Also gives how many bytes that was.
fn head(s: &mut impl Read) -> io::Result<(String, usize)> {
    let mut all = Vec::new();
    let mut one = [0];
    while !all.ends_with(b"\r\n\r\n") {
        if all.len() > 64 << 10 {
            return Err(io::Error::other("the request's head is too long"));
        }
        s.read_exact(&mut one)?;
        all.push(one[0]);
    }
    Ok((String::from_utf8_lossy(&all).into_owned(), all.len()))
}

/// The name of the socket in a folder. Its whole path could be longer than sockets allow.
pub const SOCKET: &str = "proxy";
/// The folder in which [`back`] has its socket, which programs in the step's network may write to.
pub const BACK: &str = "back";
pub(crate) fn short(folder: &File) -> PathBuf {
    Path::new("/proc/self/fd").join(folder.as_raw_fd().to_string()).join(SOCKET)
}

/// Serves one step until it is dropped.
pub struct Proxy {
    folder: File,
    done: Arc<AtomicBool>,
    refused: Arc<Mutex<Vec<String>>>,
}
impl Proxy {
    /// Listens at `proxy` in the folder. `say` is told of each host that was refused, once. `tell` is told of
    /// each host other than the server before the first connection there, which is only made if it agrees.
    /// `asks` is given what agent programs ask their model here.
    pub fn serve(
        folder: &Path,
        reach: Reach,
        say: impl Fn(String) + Send + Sync + 'static,
        tell: impl Fn(&str) -> bool + Send + Sync + 'static,
        asks: Sender<Asked>,
    ) -> io::Result<Proxy> {
        let folder = File::open(folder)?;
        let listener = UnixListener::bind(short(&folder))?;
        let done = Arc::new(AtomicBool::new(false));
        let refused = Arc::new(Mutex::new(Vec::new()));
        let known = Arc::new(Mutex::new(BTreeSet::new()));
        let (over, list) = (done.clone(), refused.clone());
        let (reach, say, tell) = (Arc::new(reach), Arc::new(say), Arc::new(tell));
        thread::spawn(move || {
            for c in listener.incoming() {
                if over.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(c) = c else { continue };
                let (reach, list, known) = (reach.clone(), list.clone(), known.clone());
                let (say, tell, asks) = (say.clone(), tell.clone(), asks.clone());
                thread::spawn(move || {
                    let reached = |host: &str| {
                        // Locked while it is told, so that nobody else goes there meanwhile.
                        known.lock().is_ok_and(|mut l| l.contains(host) || (tell(host) && l.insert(host.to_owned())))
                    };
                    let _ = one(c, &reach, &reached, &asks, &|host| {
                        let new = list.lock().is_ok_and(|mut l| {
                            let new = !l.contains(&host) && l.len() < 100;
                            if new {
                                l.push(host.clone());
                            }
                            new
                        });
                        if new {
                            say(host);
                        }
                    });
                });
            }
        });
        Ok(Proxy { folder, done, refused })
    }
    /// The hosts that were asked for and not allowed.
    pub fn refused(&self) -> Vec<String> {
        self.refused.lock().map(|l| l.clone()).unwrap_or_default()
    }
}
impl Drop for Proxy {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
        // Wakes it up, so that it sees that it is done.
        let _ = UnixStream::connect(short(&self.folder));
    }
}

fn answer(s: &mut UnixStream, status: &str, why: &str) -> io::Result<()> {
    let length = why.len() + 1;
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{why}\n"
    )
}

fn one(
    mut from: UnixStream,
    reach: &Reach,
    reached: &dyn Fn(&str) -> bool,
    asks: &Sender<Asked>,
    refuse: &dyn Fn(String),
) -> io::Result<()> {
    from.set_read_timeout(Some(PATIENCE))?;
    let (text, _) = head(&mut from)?;
    from.set_read_timeout(None)?;
    let mut lines = text.split("\r\n");
    let first: Vec<&str> = lines.next().unwrap_or_default().split(' ').collect();
    let [method, target, version] = first[..] else { return answer(&mut from, "400 Bad Request", "Not a request.") };
    if target.starts_with('/') {
        // To this itself, and not through it.
        let head: Vec<&str> = lines.take_while(|l| !l.is_empty()).collect();
        return mind::one(&mut from, method, target, &head, asks);
    }
    let open = method == "CONNECT";
    let (to, path) = if open {
        (split(target, 443), "")
    } else {
        // Without encryption, the whole address is in the request.
        let rest = target.strip_prefix("http://").unwrap_or_default();
        let end = rest.find(['/', '?']).unwrap_or(rest.len());
        (split(&rest[..end], 80), &rest[end..])
    };
    let Some((host, port)) = to else { return answer(&mut from, "400 Bad Request", "Use this as an HTTP proxy.") };
    if !reach.allows(&host, port) {
        let why = format!("This workflow may not reach {host}. Add it to may.reach in the workflow.");
        refuse(host);
        return answer(&mut from, "403 Forbidden", &why);
    }
    // Before anything can come back from there.
    if !reach.is_server(&host, port) && !reached(&host) {
        return answer(&mut from, "503 Service Unavailable", "Plumbline cannot be told of this connection.");
    }
    let mut to = match reach.connect(&host, port) {
        Ok(s) => s,
        Err(e) => return answer(&mut from, "502 Bad Gateway", &format!("Cannot reach {host}: {e}.")),
    };
    if open {
        from.write_all(b"HTTP/1.1 200 OK\r\n\r\n")?;
    } else {
        // One request for each connection, or a later one could name another host.
        let slash = if path.starts_with('/') { "" } else { "/" };
        let mut request = format!("{method} {slash}{path} {version}\r\nConnection: close\r\n");
        for l in lines.take_while(|l| !l.is_empty()) {
            let name = l.split(':').next().unwrap_or_default().to_ascii_lowercase();
            if !["connection", "proxy-connection", "proxy-authorization", "keep-alive", "host"].contains(&name.as_str())
            {
                request += &format!("{l}\r\n");
            }
        }
        // The server is asked by its own name: what stands in front of it may know no other.
        let host = if reach.is_server(&host, port) { reach.server.0.clone() } else { host };
        let host = if host.contains(':') { format!("[{host}]") } else { host };
        let host = if port == 80 { host } else { format!("{host}:{port}") };
        request += &format!("Host: {host}\r\n\r\n");
        to.write_all(request.as_bytes())?;
    }
    both(&from, &to)
}

/// A connection that can be used from two sides at once.
trait Side: Sync {
    fn reader(&self) -> Box<dyn Read + '_>;
    fn writer(&self) -> Box<dyn Write + '_>;
    fn close(&self, how: Shutdown);
}
macro_rules! side {
    ($t:ty) => {
        impl Side for $t {
            fn reader(&self) -> Box<dyn Read + '_> {
                Box::new(self)
            }
            fn writer(&self) -> Box<dyn Write + '_> {
                Box::new(self)
            }
            fn close(&self, how: Shutdown) {
                let _ = self.shutdown(how);
            }
        }
    };
}
side!(UnixStream);
side!(TcpStream);

/// Carries bytes both ways until both sides have ended.
fn both(a: &dyn Side, b: &dyn Side) -> io::Result<()> {
    let carry = |from: &dyn Side, to: &dyn Side| {
        let done = io::copy(&mut from.reader(), &mut to.writer());
        to.close(Shutdown::Write);
        if done.is_err() {
            from.close(Shutdown::Both);
        }
    };
    thread::scope(|s| {
        s.spawn(|| carry(b, a));
        carry(a, b);
    });
    Ok(())
}

/// Runs inside the step's network: carries connections from its port to the socket in the folder.
pub fn forward(folder: &Path) -> io::Result<()> {
    let folder = Arc::new(File::open(folder)?);
    let listener = TcpListener::bind(("127.0.0.1", PORT))?;
    // The runner reads this to know that it can start, and which process to find the network at.
    println!("{}", std::process::id());
    for c in listener.incoming() {
        let Ok(c) = c else { continue };
        let folder = folder.clone();
        thread::spawn(move || UnixStream::connect(short(&folder)).and_then(|s| both(&c, &s)));
    }
    Ok(())
}
/// Some programs only listen at the newer kind of address.
fn at_port(port: u16) -> io::Result<TcpStream> {
    TcpStream::connect(("127.0.0.1", port)).or_else(|e| TcpStream::connect(("::1", port)).map_err(|_| e))
}
/// Runs inside the step's network: waits until something answers at a port.
pub fn wait(port: u16) {
    while at_port(port).is_err() {
        thread::sleep(Duration::from_millis(100));
    }
}
/// Runs inside the step's network: carries connections from a socket in the folder to a port,
/// or with 0 to the one that each names in its first two bytes.
pub fn back(folder: &Path, port: u16) -> io::Result<()> {
    let listener = UnixListener::bind(short(&File::open(folder)?))?;
    println!("listening");
    for c in listener.incoming() {
        let Ok(c) = c else { continue };
        thread::spawn(move || {
            let mut named = port.to_be_bytes();
            if port == 0 {
                (&c).read_exact(&mut named)?;
            }
            at_port(u16::from_be_bytes(named)).and_then(|p| both(&c, &p))
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_named_hosts_and_the_server_are_allowed() {
        let r = Reach {
            hosts: vec!["example.com".into(), "*.Example.org".into()],
            server: ("127.0.0.1".into(), 8080),
            ..Reach::default()
        };
        for (host, port) in [("example.com", 443), ("a.example.org", 80), ("127.0.0.1", 8080), (HERE, 8080)] {
            assert!(r.allows(host, port), "{host}");
        }
        for (host, port) in [("a.example.com", 443), ("example.org", 1), ("127.0.0.1", 22), (HERE, 22), ("x", 8080)] {
            assert!(!r.allows(host, port), "{host}");
        }
        // Somewhere else, its short name means nothing.
        let far = Reach { server: ("plumb.example".into(), 443), ..Reach::default() };
        assert!(!far.allows(HERE, 443) && far.allows("plumb.example", 443));
    }

    #[test]
    fn an_address_is_read_as_it_would_be_reached() {
        assert_eq!(split("Example.COM.:8443", 443), Some(("example.com".into(), 8443)));
        assert_eq!(split("[::1]:80", 443), Some(("::1".into(), 80)));
        assert_eq!(split("[::1]", 443), Some(("::1".into(), 443)));
        for bad in ["", ":80", "a b", "a\r\nX: y", "user@host", "host:port"] {
            assert_eq!(split(bad, 443), None, "{bad}");
        }
    }

    /// Under a name it does not know, a proxy in front of the server gives an empty answer, and Git
    /// takes that for an empty repository.
    #[test]
    fn the_server_is_asked_by_its_own_name() {
        let inside = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = inside.local_addr().unwrap().port();
        let reach = Reach { server: ("localhost".into(), port), ..Reach::default() };
        let (step, ours) = UnixStream::pair().unwrap();
        std::thread::spawn(move || one(ours, &reach, &|_| true, &std::sync::mpsc::channel().0, &|_| ()));
        write!(&step, "GET http://{HERE}:{port}/health HTTP/1.1\r\nHost: {HERE}:{port}\r\n\r\n").unwrap();
        let (asked, _) = head(&mut inside.accept().unwrap().0).unwrap();
        assert!(
            asked.starts_with("GET /health ") && asked.contains(&format!("\r\nHost: localhost:{port}\r\n")),
            "{asked}"
        );
    }

    #[test]
    fn a_named_host_that_leads_inside_is_not_connected_to() {
        let inside = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = inside.local_addr().unwrap().port();
        let mut r = Reach { hosts: vec!["localhost".into()], ..Reach::default() };
        assert!(r.allows("localhost", port));
        assert!(r.connect("localhost", port).unwrap_err().to_string().contains("inside"));
        r.inside.push("localhost".into());
        assert!(r.connect("localhost", port).is_ok());
    }
}
