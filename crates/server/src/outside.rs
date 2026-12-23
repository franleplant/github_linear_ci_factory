//! Asking other services over HTTPS, at addresses that people type in.
//!
//! Such an address must not reach what only this machine can: a database, a cloud's own metadata.
//! So the address a name stands for is checked each time, when connecting.

use kernel::Fault;
use serde_json::Value;
use std::net::IpAddr;
use std::time::Duration;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use ureq::{Agent, Error};

/// Whether an address is on the public internet.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let [x, y, z, _] = a.octets();
            !(a.is_private()
                || a.is_loopback()
                || a.is_link_local()
                || a.is_multicast()
                || a.is_documentation()
                || x == 0
                || x >= 240
                || (x == 100 && (64..128).contains(&y))
                || (x == 192 && y == 0 && z == 0)
                || (x == 198 && (18..20).contains(&y)))
        }
        IpAddr::V6(a) => match (a.to_ipv4_mapped(), a.segments()) {
            (Some(v4), _) => is_public(v4.into()),
            // The ways to write an IPv4 address inside one.
            (None, [0x64, 0xff9b, ..] | [0x2002, ..]) => false,
            // Only this range is public, less what is set aside in it.
            (None, s) => s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && (s[1] < 0x200 || s[1] == 0xdb8)),
        },
    }
}

#[derive(Debug, Default)]
struct Public(DefaultResolver);
impl Resolver for Public {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        // One address inside is enough to refuse, whichever would have been tried first.
        if found.iter().all(|a| is_public(a.ip())) { Ok(found) } else { Err(Error::HostNotFound) }
    }
}

/// `local` is for a Plumbline on one's own machine, which can ask others there.
fn agent(local: bool) -> Agent {
    let config = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .https_only(!local)
        // Whatever a redirect leads to was not agreed on.
        .max_redirects(0)
        .max_redirects_will_error(true)
        .user_agent("plumbline");
    if local {
        config.build().into()
    } else {
        Agent::with_parts(config.build(), DefaultConnector::default(), Public::default())
    }
}
fn failed(url: &str, e: &Error) -> Fault {
    let host = url.split('/').nth(2).unwrap_or(url);
    let why = match e {
        Error::StatusCode(n) => format!("it answered {n}"),
        Error::Timeout(_) => "it did not answer in time".into(),
        Error::HostNotFound => "there is no public address by that name".into(),
        _ => "it cannot be reached".into(),
    };
    Fault::conflict(format!("Plumbline asked {host} and it did not work: {why}."))
}
/// The most that is read of an answer.
const LARGEST: u64 = 1 << 20;

pub fn get(url: &str, local: bool) -> Result<Value, Fault> {
    let answer = agent(local).get(url).header("accept", "application/json").call();
    answer.and_then(|mut a| a.body_mut().with_config().limit(LARGEST).read_json()).map_err(|e| failed(url, &e))
}
/// Sends a form, with a name and password if there are any.
pub fn post_form(url: &str, form: &[(&str, &str)], basic: Option<(&str, &str)>, local: bool) -> Result<Value, Fault> {
    let mut r = agent(local).post(url).header("accept", "application/json");
    if let Some((name, password)) = basic {
        let e = identity::saml::encode_uri;
        let both = identity::base64(format!("{}:{}", e(name), e(password)).as_bytes());
        r = r.header("authorization", format!("Basic {both}"));
    }
    r.send_form(form.iter().copied())
        .and_then(|mut a| a.body_mut().with_config().limit(LARGEST).read_json())
        .map_err(|e| failed(url, &e))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_inside_is_asked() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "::ffff:10.0.0.1",
            "::ffff:127.0.0.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "ff02::1",
            "2001:db8::1",
            "2001::1",
            "192.0.0.1",
            "198.18.0.1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "1.1.1.1", "100.128.0.1", "2606:4700::1111", "2001:4860:4860::8888"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
        for url in ["https://localhost:1/x", "https://127.0.0.1:1/x", "http://example.com"] {
            assert!(get(url, false).is_err(), "{url}");
        }
    }
}
