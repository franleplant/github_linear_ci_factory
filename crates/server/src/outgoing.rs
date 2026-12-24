//! Sends outgoing web requests (MCP-16). `crates/outgoing` decides what is sent, and when.

use kernel::{Engine, Fault};
use outgoing::{Attempt, SEND, ToSend, to_send};
use serde_json::json;
use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

/// How long a receiver has to answer. The hold on the work is longer, so nobody else starts it.
const PATIENCE: Duration = Duration::from_secs(15);
const HOLD: u64 = 60_000;
/// How many are sent at once, so that a slow receiver does not hold up the others.
pub const AT_ONCE: usize = 16;

/// Whether an address is on the open internet. Otherwise someone could use Plumbline to reach
/// what only this server can: its database, its neighbours, or its cloud's own service.
pub fn is_outside(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_multicast()
                || v.is_broadcast()
                || v.is_documentation()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 192 && b == 88 && c == 99)
                || (a == 198 && (b == 18 || b == 19)))
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            // The forms that carry an IPv4 address: mapped, NAT64 and 6to4.
            let v4 = |high: u16, low: u16| {
                let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
                is_outside(IpAddr::from([a, b, c, d]))
            };
            match s {
                [0, 0, 0, 0, 0, 0xffff, high, low]
                | [0x64, 0xff9b, 0, 0, 0, 0, high, low]
                | [0x2002, high, low, ..] => v4(high, low),
                // Only 2000::/3 is given out to the internet. 2001:db8::/32 is for examples, and
                // 2001::/23 for protocols such as Teredo.
                [first, second, ..] => {
                    (0x2000..0x4000).contains(&first) && !(first == 0x2001 && (second == 0xdb8 || second < 0x200))
                }
            }
        }
    }
}

/// Looks a name up and keeps only what is outside. The connection is then made to exactly these,
/// so a name cannot lead elsewhere the second time.
#[derive(Debug)]
struct Outside;
impl Resolver for Outside {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut kept = self.empty();
        for a in DefaultResolver::default()
            .resolve(uri, config, timeout)?
            .iter()
            .filter(|a: &&SocketAddr| is_outside(a.ip()))
        {
            kept.push(*a);
        }
        if kept.is_empty() { Err(ureq::Error::Other(Box::new(Inside))) } else { Ok(kept) }
    }
}
#[derive(Debug)]
struct Inside;
impl std::fmt::Display for Inside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("This address is on a private network, where Plumbline does not send. Whoever runs this server can allow it with ALLOW_PRIVATE_ADDRESSES=1.")
    }
}
impl std::error::Error for Inside {}

pub struct Sender {
    pub(crate) agent: ureq::Agent,
    /// Names this server's hold on what it is sending.
    name: String,
}
impl Sender {
    /// `inside` also allows private networks and addresses without TLS, for a company that runs
    /// Plumbline beside its own services.
    pub fn new(inside: bool) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(PATIENCE))
            .http_status_as_error(false)
            // Wherever it leads was not agreed to.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .https_only(!inside)
            // A proxy would do its own looking up, past the check above.
            .proxy(None)
            .user_agent("Plumbline")
            .build();
        let connector = DefaultConnector::default();
        let agent = if inside {
            ureq::Agent::with_parts(config, connector, DefaultResolver::default())
        } else {
            ureq::Agent::with_parts(config, connector, Outside)
        };
        Sender { agent, name: format!("server-{}", std::process::id()) }
    }

    fn send(&self, s: &ToSend, at: u64) -> Attempt {
        let started = Instant::now();
        let answer = self
            .agent
            .post(&s.url)
            .header("content-type", "application/json")
            .header("webhook-id", &s.id)
            .header("webhook-timestamp", (at / 1000).to_string())
            .header("webhook-signature", &s.signature)
            .send(&s.body);
        let milliseconds = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let (status, problem) = match answer {
            Ok(mut r) => {
                let status = r.status().as_u16();
                // A little is read, so that the connection can be used again. What it says is not
                // shown, because it could come from somewhere the address's owner may not read.
                let _ = r.body_mut().as_reader().take(4096).read_to_end(&mut Vec::new());
                let problem = match status {
                    200..300 => None,
                    300..400 => Some("It answered with another address. Give that one instead, if it is yours.".into()),
                    _ => Some(format!(
                        "It answered with status {status}. Any status from 200 to 299 means that it arrived."
                    )),
                };
                (Some(status), problem)
            }
            Err(e) => (None, Some(explain(&e))),
        };
        Attempt { at, status, problem, milliseconds }
    }

    /// Sends the next one that is due. False if there is none.
    pub fn next(&self, engine: &Engine, realm: &str, now: &dyn Fn() -> u64) -> Result<bool, Fault> {
        let at = now();
        let Some(work) = engine.take_effect(realm, SEND, &self.name, HOLD, at)? else { return Ok(false) };
        let look =
            |v: &kernel::View| v.as_system("the server sends it and shows it to nobody", |v| to_send(v, &work.payload));
        let nobody = kernel::Actor::nobody("system");
        let attempt = engine.look(realm, nobody, at, look)?.0.map(|s| self.send(&s, at));
        engine.finish_effect(realm, &work, json!(attempt), now())?;
        Ok(true)
    }
}

pub(crate) fn explain(e: &ureq::Error) -> String {
    match e {
        ureq::Error::HostNotFound => "There is no server with this name.".into(),
        ureq::Error::Timeout(_) => format!("It did not answer within {} seconds.", PATIENCE.as_secs()),
        ureq::Error::RequireHttpsOnly(_) => "Plumbline sends only to addresses that start with https://.".into(),
        ureq::Error::Other(e) => e.to_string(),
        e => format!("It could not be reached: {e}."),
    }
}

/// Starts sending in the background, for as long as the server runs.
pub fn start(engine: &Arc<Engine>) {
    let inside = std::env::var("ALLOW_PRIVATE_ADDRESSES").is_ok_and(|v| v == "1");
    let sender = Arc::new(Sender::new(inside));
    for _ in 0..AT_ONCE {
        let (e, s) = (Arc::clone(engine), Arc::clone(&sender));
        std::thread::spawn(move || {
            crate::upkeep::keep(&e, "outgoing web requests", &|realm| s.next(&e, realm, &crate::now))
        });
    }
    for _ in 0..crate::push::AT_ONCE {
        let (e, s) = (Arc::clone(engine), Arc::clone(&sender));
        std::thread::spawn(move || {
            crate::upkeep::keep(&e, "alerts", &|realm| crate::push::next(&e, realm, &s, &crate::now))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::is_outside;

    #[test]
    fn only_the_open_internet_is_outside() {
        for a in ["1.1.1.1", "93.184.216.34", "2606:4700::1111", "100.63.0.1", "172.32.0.1", "64:ff9b::101:101"] {
            assert!(is_outside(a.parse().unwrap()), "{a}");
        }
        for a in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "255.255.255.255",
            "224.0.0.1",
            "198.18.0.1",
            "::1",
            "::",
            "fe80::1",
            "fd00:ec2::254",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::a9fe:a9fe",
            "2002:7f00:1::",
            "2001:db8::1",
            "ff02::1",
            "::127.0.0.1",
        ] {
            assert!(!is_outside(a.parse().unwrap()), "{a}");
        }
    }
}
