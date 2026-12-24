//! The way out to other services, for steps that call one.
//!
//! A workflow's author decides which names it may reach, and names can point anywhere. So an
//! address inside this network is refused, or a workflow could reach what only the server can,
//! such as the database or the cloud provider's own service for machines. Names of your own
//! services inside the network are allowed one by one with `REACH_INSIDE`.

pub mod lines;

use std::collections::BTreeSet;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;
use ureq::config::Config;
use ureq::http::{Request, Response, Uri};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use ureq::{Agent, Body, Error, SendBody, Timeout};
use workflows::outside::{Answer, Ask, Fetched, Network, PATIENCE, Unanswered};

/// The most of an answer that is read.
const MOST: u64 = 1 << 20;

pub struct Internet {
    agent: Agent,
    /// For files, which take as long as they take.
    slow: Agent,
    inside: BTreeSet<String>,
}

impl Internet {
    /// `inside` are the host names that may be in this network.
    pub fn new(inside: BTreeSet<String>) -> Self {
        let agent = guarded(inside.clone(), Duration::from_millis(PATIENCE), false);
        let slow = guarded(inside.clone(), Duration::from_secs(1500), false);
        Internet { agent, slow, inside }
    }
}
/// Where a network looks into what leaves it, or a service inside it has a certificate of its own,
/// whoever runs the server names that certificate as they do for other programs.
fn trusted() -> TlsConfig {
    let own = std::env::var_os("SSL_CERT_FILE").is_some_and(|f| !f.is_empty());
    let roots = if own { RootCerts::PlatformVerifier } else { RootCerts::WebPki };
    TlsConfig::builder().root_certs(roots).build()
}
/// A client that reaches the internet, and in this network only the names in `inside`.
pub fn guarded(inside: BTreeSet<String>, patience: Duration, only_sealed: bool) -> Agent {
    let config = Config::builder()
        .tls_config(trusted())
        .https_only(only_sealed)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .timeout_global(Some(patience))
        .build();
    Agent::with_parts(config, DefaultConnector::default(), Guarded { inside, names: DefaultResolver::default() })
}

/// The way to another Git host, for mirrors. What is fetched and pushed can be large and take long.
pub struct ToGit(Agent);
impl ToGit {
    /// `local` is for a Plumbline on one's own machine, which can ask others there.
    pub fn new(inside: BTreeSet<String>, local: bool) -> Self {
        const HOUR: Duration = Duration::from_secs(3600);
        let config = Config::builder()
            .tls_config(trusted())
            .https_only(!local)
            // Whatever a redirect leads to was not agreed on, and would get the password as well.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(600)))
            .timeout_global(Some(HOUR))
            .user_agent("git/plumbline")
            .build();
        let names = DefaultResolver::default();
        ToGit(if local {
            config.into()
        } else {
            Agent::with_parts(config, DefaultConnector::default(), Guarded { inside, names })
        })
    }
    /// Sends one request, or says in plain words why it could not.
    pub fn pass(&self, request: Request<Option<Box<dyn Read + Send>>>) -> Result<Response<Body>, String> {
        let (parts, body) = request.into_parts();
        let sent = match body {
            Some(mut b) => self.0.run(Request::from_parts(parts, SendBody::from_reader(&mut b))),
            None => self.0.run(Request::from_parts(parts, ())),
        };
        sent.map_err(|e| plainly(&e).unwrap_or("It cannot be reached.").into())
    }
}

/// Reading what anyone may read, such as published advisories and where packages come from.
pub struct Reading {
    agent: Agent,
    through: Option<String>,
}
impl Reading {
    /// `local` allows addresses without encryption, for a source on one's own machine.
    pub fn new(local: bool) -> Self {
        let config = Config::builder()
            .https_only(!local)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_global(Some(Duration::from_secs(1800)))
            .user_agent("plumbline")
            .build();
        Reading { agent: config.into(), through: None }
    }
    /// Sends every request to this address instead, with the whole address it is for after it. For
    /// tests, which must not depend on others.
    pub fn through(self, at: &str) -> Self {
        Reading { through: Some(at.into()), ..self }
    }
    /// The answer, or nothing if there is none at this address. Otherwise why not, in plain words.
    pub fn get(&self, url: &str) -> Result<Option<impl Read + 'static>, String> {
        let host = url.split('/').nth(2).unwrap_or(url);
        let at = self.through.as_ref().map(|t| format!("{t}/{url}"));
        let r = self
            .agent
            .get(at.as_deref().unwrap_or(url))
            .call()
            .map_err(|e| format!("{host} cannot be reached: {e}."))?;
        match r.status().as_u16() {
            200 => Ok(Some(r.into_body().into_with_config().limit(u64::MAX).reader())),
            404 | 410 => Ok(None),
            other => Err(format!("{host} answered with {other}.")),
        }
    }
}

#[derive(Debug)]
struct Guarded {
    inside: BTreeSet<String>,
    names: DefaultResolver,
}
impl Resolver for Guarded {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, Error> {
        let found = self.names.resolve(uri, config, timeout)?;
        // With a proxy, this is asked about the proxy, which decides for itself what it lets through.
        let trusted =
            uri.host().is_some_and(|h| self.inside.contains(h) || config.proxy().is_some_and(|p| p.host() == h));
        let mut out = self.empty();
        for a in found.iter().filter(|a| trusted || is_public(a.ip())) {
            out.push(*a);
        }
        // The address connected to is the one checked here, so a name cannot change in between.
        if out.is_empty() { Err(Error::Io(std::io::Error::other(INSIDE))) } else { Ok(out) }
    }
}
const INSIDE: &str = "it leads inside this server's own network";

pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let [x, y, z, _] = a.octets();
            let shared = x == 100 && (64..128).contains(&y);
            let special = x == 0 || x >= 240 || (x == 192 && y == 0 && z == 0) || (x == 198 && (y == 18 || y == 19));
            !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_multicast() || a.is_documentation())
                && !(shared || special)
        }
        IpAddr::V6(a) => {
            // Several kinds of address carry an older one inside them.
            let s = a.segments();
            let last = || IpAddr::V4(Ipv4Addr::from((u32::from(s[6]) << 16) | u32::from(s[7])));
            let sixth = || IpAddr::V4(Ipv4Addr::from((u32::from(s[1]) << 16) | u32::from(s[2])));
            if a == Ipv6Addr::UNSPECIFIED || a.is_loopback() || a.is_multicast() {
                false
            } else if s[..6] == [0, 0, 0, 0, 0, 0xffff] || s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] || s[..6] == [0; 6] {
                is_public(last())
            } else if s[0] == 0x2002 {
                is_public(sixth())
            } else {
                // Only this eighth of all addresses is given out for the internet.
                s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && s[1] < 0x200) && !(s[0] == 0x2001 && s[1] == 0xdb8)
            }
        }
    }
}

/// What whoever gave the address can do something about.
fn plainly(e: &Error) -> Option<&'static str> {
    match e {
        Error::HostNotFound => Some("There is no host with that name."),
        Error::Io(e) if e.to_string() == INSIDE => {
            Some("It leads inside this server's own network. Whoever runs the server can allow it with REACH_INSIDE.")
        }
        // A certificate that is refused while the two shake hands comes as either.
        Error::Io(e) if e.to_string().contains("certificate") => Some(UNTRUSTED),
        Error::Tls(_) | Error::Rustls(_) => Some(UNTRUSTED),
        Error::Timeout(_) => Some("It did not answer in time."),
        _ => None,
    }
}
const UNTRUSTED: &str =
    "It has no certificate that can be trusted. Whoever runs the server can name one of your own with SSL_CERT_FILE.";

/// Whether the request had certainly not left yet.
pub fn before_sending(e: &Error) -> bool {
    match e {
        Error::HostNotFound
        | Error::ConnectionFailed
        | Error::BadUri(_)
        | Error::Http(_)
        | Error::RequireHttpsOnly(_)
        | Error::ConnectProxyFailed(_)
        | Error::Tls(_)
        | Error::Timeout(Timeout::Resolve | Timeout::Connect) => true,
        Error::Io(e) => e.to_string() == INSIDE || e.kind() == std::io::ErrorKind::ConnectionRefused,
        _ => false,
    }
}

impl Internet {
    fn send(&self, agent: &Agent, ask: &Ask) -> Result<Response<Body>, Unanswered> {
        let failed = |e: Error| Unanswered {
            may_have_arrived: !before_sending(&e),
            why: plainly(&e).map_or_else(|| format!("The call failed: {e}."), Into::into),
        };
        // Only a name in this network can be reached without TLS, because there may be no certificate for it.
        let uri: Option<Uri> = ask.url.parse().ok();
        let sealed = uri.as_ref().is_some_and(|u| u.scheme_str() == Some("https"));
        if !sealed && !uri.as_ref().and_then(Uri::host).is_some_and(|h| self.inside.contains(h)) {
            return Err(failed(Error::RequireHttpsOnly(ask.url.clone())));
        }
        let mut request = Request::builder().method(ask.method.as_str()).uri(&ask.url);
        for (name, value) in &ask.headers {
            request = request.header(name, value);
        }
        let answer = match &ask.body {
            Some(b) => request.body(b.clone()).map_err(Error::Http).and_then(|r| agent.run(r)),
            None => request.body(()).map_err(Error::Http).and_then(|r| agent.run(r)),
        };
        answer.map_err(failed)
    }
}
impl Network for Internet {
    fn fetch(&self, ask: &Ask) -> Result<Fetched, Unanswered> {
        let answer = self.send(&self.slow, ask)?;
        let location = answer.headers().get("location").and_then(|v| v.to_str().ok()).map(Into::into);
        let status = answer.status().as_u16();
        // How much is taken is for whoever asks.
        let body = answer.into_body().into_with_config().limit(u64::MAX).reader();
        Ok(Fetched { status, location, body: Box::new(body) })
    }
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered> {
        let mut answer = self.send(&self.agent, ask)?;
        let media = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned();
        let headers = answer.headers().iter();
        let headers = headers.filter_map(|(n, v)| Some((n.as_str().to_owned(), v.to_str().ok()?.to_owned()))).collect();
        let mut body = Vec::new();
        // The status already says how it went, so a body that breaks off is only shorter.
        let _ = answer.body_mut().as_reader().take(MOST).read_to_end(&mut body);
        Ok(Answer {
            status: answer.status().as_u16(),
            media,
            body: String::from_utf8_lossy(&body).into_owned(),
            headers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_inside_a_network_is_public() {
        for inside in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "fc00::1",
            "fd00:ec2::254",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::a9fe:a9fe",
            "2002:7f00:1::",
            "ff02::1",
            "2001:db8::1",
            "::127.0.0.1",
        ] {
            assert!(!is_public(inside.parse().unwrap()), "{inside}");
        }
        for outside in ["1.1.1.1", "140.82.112.3", "2606:4700:4700::1111", "::ffff:1.1.1.1", "2002:101:101::"] {
            assert!(is_public(outside.parse().unwrap()), "{outside}");
        }
    }

    #[test]
    fn a_name_that_leads_inside_is_refused_before_anything_is_sent() {
        let net = Internet::new(BTreeSet::new());
        let ask =
            Ask { method: "POST".into(), url: "https://localhost:1/".into(), headers: Default::default(), body: None };
        let e = net.call(&ask).unwrap_err();
        assert!(!e.may_have_arrived, "{e:?}");
        assert!(e.why.contains("inside") || std::env::var("HTTPS_PROXY").is_ok(), "{e:?}");
    }

    #[test]
    fn only_names_in_this_network_are_reached_without_tls() {
        let why = |inside: &[&str]| {
            let net = Internet::new(inside.iter().map(|h| (*h).to_owned()).collect());
            let ask = Ask {
                method: "GET".into(),
                url: "http://localhost:1/".into(),
                headers: Default::default(),
                body: None,
            };
            net.call(&ask).unwrap_err()
        };
        let refused = why(&["other"]);
        assert!(!refused.may_have_arrived && refused.why.contains("http"), "{refused:?}");
        assert_ne!(why(&["localhost"]).why, refused.why);
    }
}
