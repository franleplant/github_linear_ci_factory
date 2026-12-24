//! Lines: two-way connections that carry what a visitor and a program on a machine say to each
//! other. They are WebSockets, because those pass through what usually stands between a machine and
//! a server, and only one side has to connect.

use futures_util::{SinkExt, StreamExt};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, ServerName};
use rustls_platform_verifier::BuilderVerifierExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderValue, StatusCode};

/// How often a quiet line is tried. What stands in between often cuts what is quiet for a minute.
pub const TRY: Duration = Duration::from_secs(20);
/// A line on which nothing came for this long is dead.
pub const DEAD: Duration = Duration::from_secs(50);
/// One side has nothing more to say, and still listens.
const END: &str = "end";
const PIECE: usize = 32 << 10;
/// What the server says first to the machine of a workbench, for whoever comes.
pub const FOR_EDITORS: &str = "ssh";
pub const FOR_TERMINAL: &str = "terminal";

#[derive(Debug, PartialEq)]
pub enum Frame {
    Bytes(Vec<u8>),
    /// Something about the line itself, never part of what is said on it.
    Text(String),
}
/// Both ends of it are closed when either side drops its own.
pub struct Line {
    pub send: mpsc::Sender<Frame>,
    pub receive: mpsc::Receiver<Frame>,
}
impl Line {
    /// Two ends of one line.
    pub fn pair() -> (Line, Line) {
        let ((a, from_a), (b, from_b)) = (mpsc::channel(16), mpsc::channel(16));
        (Line { send: a, receive: from_b }, Line { send: b, receive: from_a })
    }
    /// The line as a stream of bytes. Has to be called where tokio runs.
    pub fn stream(self) -> DuplexStream {
        let (ours, theirs) = tokio::io::duplex(PIECE);
        tokio::spawn(self.carry(theirs));
        ours
    }
    /// Carries bytes between the line and `with` until both sides have ended.
    pub async fn carry(mut self, with: impl AsyncRead + AsyncWrite) {
        let (mut read, mut write) = tokio::io::split(with);
        let send = &self.send;
        let out = async move {
            let mut buffer = vec![0; PIECE];
            loop {
                match read.read(&mut buffer).await {
                    Ok(n @ 1..) => {
                        if send.send(Frame::Bytes(buffer[..n].to_vec())).await.is_err() {
                            return Err(());
                        }
                    }
                    Ok(_) => return send.send(Frame::Text(END.into())).await.map_err(|_| ()),
                    // Broken off, which must not look like an orderly end.
                    Err(_) => return Err(()),
                }
            }
        };
        let into = async move {
            let mut listens = true;
            while let Some(f) = self.receive.recv().await {
                match f {
                    // It may stop listening and still answer, for example that a file is too large.
                    Frame::Bytes(b) => {
                        listens = listens && write.write_all(&b).await.is_ok() && write.flush().await.is_ok();
                    }
                    Frame::Text(t) if t == END => {
                        let _ = write.shutdown().await;
                        return Ok(());
                    }
                    Frame::Text(_) => {}
                }
            }
            Err(())
        };
        // What breaks one direction ends both. The line itself stays until each side had its say.
        let _: Result<_, ()> = tokio::try_join!(out, into);
    }
}

/// Where a machine connects to, and through what.
#[derive(Clone, Default)]
pub struct Way {
    /// Such as `https://plumbline.example`, without a slash at the end.
    pub url: String,
    pub authorization: String,
    /// Trusted instead of the public certificates.
    pub ca: Option<PathBuf>,
    /// Trusts what this computer trusts, which may include an organization's own certificates.
    pub ours: bool,
    /// A proxy for `CONNECT`, and what to authorize with there.
    pub through: Option<((String, u16), Option<String>)>,
}
trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

#[derive(Debug)]
pub enum Refused {
    /// The server's answer. Trying again changes nothing.
    No,
    Away(String),
}

/// Opens a line at a path of a server.
pub async fn connect(way: &Way, path: &str) -> Result<Line, Refused> {
    let late = |_| Err(Refused::Away("nothing answered in time".into()));
    tokio::time::timeout(TRY, connected(way, path)).await.unwrap_or_else(late)
}
async fn connected(way: &Way, path: &str) -> Result<Line, Refused> {
    let away = |e: &dyn std::fmt::Display| Refused::Away(e.to_string());
    let (secure, rest) = match (way.url.strip_prefix("https://"), way.url.strip_prefix("http://")) {
        (Some(r), _) => (true, r),
        (_, Some(r)) => (false, r),
        _ => return Err(Refused::No),
    };
    let port = if secure { 443 } else { 80 };
    let (host, port) = match rest.rsplit_once(':') {
        Some((h, p)) if !p.contains(']') => (h, p.parse().map_err(|_| Refused::No)?),
        _ => (rest, port),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let tcp = match &way.through {
        Some((at, key)) => {
            let mut t = TcpStream::connect((at.0.as_str(), at.1)).await.map_err(|e| away(&e))?;
            let key = key.as_ref().map(|k| format!("Proxy-Authorization: {k}\r\n")).unwrap_or_default();
            let ask = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n{key}\r\n");
            t.write_all(ask.as_bytes()).await.map_err(|e| away(&e))?;
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                if head.len() > 8192 {
                    return Err(away(&"the proxy's answer is too long"));
                }
                head.push(t.read_u8().await.map_err(|e| away(&e))?);
            }
            if head.split(|b| *b == b' ').nth(1) != Some(b"200") {
                return Err(away(&"the proxy did not connect"));
            }
            t
        }
        None => TcpStream::connect((host, port)).await.map_err(|e| away(&e))?,
    };
    let _ = tcp.set_nodelay(true);
    let stream: Box<dyn Stream> = if secure {
        // The other one has to be built from C, which not every machine can. The rest of Plumbline uses this too.
        #[allow(deprecated)]
        let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| away(&e))?;
        let config = if way.ours {
            config.with_platform_verifier().map_err(|e| away(&e))?
        } else {
            let mut roots = RootCertStore::empty();
            match &way.ca {
                Some(ca) => {
                    let all = CertificateDer::pem_file_iter(ca).map_err(|e| away(&e))?;
                    roots.add_parsable_certificates(all.filter_map(Result::ok));
                }
                None => roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()),
            }
            config.with_root_certificates(roots)
        };
        let config = config.with_no_client_auth();
        let name = ServerName::try_from(host.to_owned()).map_err(|_| Refused::No)?;
        Box::new(TlsConnector::from(Arc::new(config)).connect(name, tcp).await.map_err(|e| away(&e))?)
    } else {
        Box::new(tcp)
    };
    let address = format!("{}://{rest}{path}", if secure { "wss" } else { "ws" });
    let mut request = address.into_client_request().map_err(|_| Refused::No)?;
    let key = HeaderValue::from_str(&way.authorization).map_err(|_| Refused::No)?;
    request.headers_mut().insert("authorization", key);
    let (socket, _) = tokio_tungstenite::client_async(request, stream).await.map_err(|e| match e {
        tokio_tungstenite::tungstenite::Error::Http(r)
            if r.status().is_client_error() && r.status() != StatusCode::TOO_MANY_REQUESTS =>
        {
            Refused::No
        }
        e => away(&e),
    })?;
    let (ours, theirs) = Line::pair();
    tokio::spawn(pump(
        socket,
        theirs,
        |f| match f {
            Frame::Bytes(b) => Message::Binary(b.into()),
            Frame::Text(t) => Message::Text(t.into()),
        },
        |m| match m {
            Message::Binary(b) => Said::Frame(Frame::Bytes(b.into())),
            Message::Text(t) => Said::Frame(Frame::Text(t.as_str().to_owned())),
            Message::Close(_) => Said::Closed,
            _ => Said::Nothing,
        },
        || Message::Ping(Vec::new().into()),
    ));
    Ok(ours)
}

pub enum Said {
    Frame(Frame),
    /// A sign of life.
    Nothing,
    Closed,
}
/// Carries frames between a WebSocket of any library and a line, and tries it when it is quiet.
pub async fn pump<M, E, S>(
    socket: S,
    mut line: Line,
    write: impl Fn(Frame) -> M,
    read: impl Fn(M) -> Said,
    ping: impl Fn() -> M,
) where
    S: futures_util::Stream<Item = Result<M, E>> + futures_util::Sink<M>,
{
    let (mut out, mut from) = socket.split();
    let into = async {
        while let Ok(Some(Ok(m))) = tokio::time::timeout(DEAD, from.next()).await {
            match read(m) {
                Said::Frame(f) => {
                    if line.send.send(f).await.is_err() {
                        return;
                    }
                }
                Said::Nothing => {}
                Said::Closed => return,
            }
        }
    };
    let onto = async {
        loop {
            let m = match tokio::time::timeout(TRY, line.receive.recv()).await {
                Ok(Some(f)) => write(f),
                Ok(None) => break,
                Err(_) => ping(),
            };
            if out.send(m).await.is_err() {
                return;
            }
        }
        let _ = out.close().await;
    };
    tokio::select! {
        () = into => {}
        // What was sent last still has to arrive before this side goes.
        () = onto => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn each_side_of_a_line_ends_by_itself() {
        let (a, b) = Line::pair();
        let (mut a, mut b) = (a.stream(), b.stream());
        a.write_all(b"question").await.unwrap();
        a.shutdown().await.unwrap();
        let mut asked = Vec::new();
        b.read_to_end(&mut asked).await.unwrap();
        assert_eq!(asked, b"question");
        b.write_all(b"answer").await.unwrap();
        b.shutdown().await.unwrap();
        let mut answered = Vec::new();
        a.read_to_end(&mut answered).await.unwrap();
        assert_eq!(answered, b"answer");
    }

    /// A machine in an office: only a proxy leads out, and the server's certificate is its own.
    #[tokio::test]
    async fn a_line_goes_through_a_proxy_and_is_encrypted() {
        use tokio::net::TcpListener;
        use tokio_rustls::rustls::ServerConfig;
        let own = rcgen::generate_simple_self_signed(["plumb.example".to_owned()]).unwrap();
        let ca = std::env::temp_dir().join(format!("lines-{}.pem", std::process::id()));
        std::fs::write(&ca, own.cert.pem()).unwrap();
        #[allow(deprecated)]
        let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
        let key = rustls_pki_types::PrivatePkcs8KeyDer::from(own.signing_key.serialize_der());
        let config = ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions().unwrap();
        let config = config.with_no_client_auth().with_single_cert(vec![own.cert.der().clone()], key.into()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        // The proxy and the server behind it, in one.
        tokio::spawn(async move {
            loop {
                let (mut c, _) = listener.accept().await.unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(c.read_u8().await.unwrap());
                }
                let head = String::from_utf8(head).unwrap();
                assert!(head.starts_with("CONNECT plumb.example:443 ") && head.contains("Proxy-Authorization: K\r\n"));
                c.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
                let Ok(c) = tokio_rustls::TlsAcceptor::from(Arc::new(config.clone())).accept(c).await else { continue };
                let mut s = tokio_tungstenite::accept_async(c).await.unwrap();
                while let Some(Ok(m)) = s.next().await {
                    if m.is_binary() {
                        s.send(m).await.unwrap();
                    }
                }
            }
        });
        let mut way = Way {
            url: "https://plumb.example".into(),
            authorization: "Machine a:b".into(),
            ca: Some(ca.clone()),
            ours: false,
            through: Some((("127.0.0.1".into(), port), Some("K".into()))),
        };
        let mut line = connect(&way, "/x?y=1").await.unwrap();
        line.send.send(Frame::Bytes(b"hello".to_vec())).await.unwrap();
        assert_eq!(line.receive.recv().await, Some(Frame::Bytes(b"hello".to_vec())));
        drop(line);
        // Without that certificate the server could be anyone.
        way.ca = None;
        assert!(matches!(connect(&way, "/").await, Err(Refused::Away(_))));
        std::fs::remove_file(ca).unwrap();
    }
}
