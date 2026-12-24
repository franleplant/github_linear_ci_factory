//! Talking to the server.

use crate::{Result, Trouble, While};
use network::lines::Way;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use ureq::Agent;
use ureq::tls::{PemItem, RootCerts, TlsConfig, parse_pem};
use workflows::engine::Attempt;
use workflows::runners::SignedIn;

#[derive(Debug)]
pub enum Unanswered {
    /// The server's own words. Trying again changes nothing.
    Refused(String),
    /// It could not be reached, or is in trouble. Trying again may help.
    Away(String),
}

/// What the runner needs from the server. Tests put something else in its place.
pub trait Server: Sync {
    /// Runs an operation as this machine.
    fn call(&self, operation: &str, input: Value) -> std::result::Result<Value, Unanswered>;
    /// Sends a file of a step. `what` says which: see `POST /machines/{org}/files`.
    fn send(&self, a: &Attempt, what: &[(&str, &str)], file: &Path) -> std::result::Result<(), Unanswered>;
    fn fetch(&self, a: &Attempt, id: &str, to: &Path) -> std::result::Result<(), Unanswered>;
    /// How to open a line for visitors of a step, and at which path. Nothing if nobody can visit.
    fn lines(&self, _: &Attempt) -> Option<(Way, String)> {
        None
    }
}

/// Runs an operation, trying again for as long as `go_on` says while the server is away.
pub fn call<O: DeserializeOwned>(
    s: &dyn Server,
    operation: &str,
    input: &impl Serialize,
    go_on: impl Fn() -> bool,
) -> Result<O> {
    let input = serde_json::to_value(input).while_(operation)?;
    let answer = again(go_on, || s.call(operation, input.clone()))?;
    serde_json::from_value(answer).while_("The server answered something unexpected")
}
pub fn again<T>(go_on: impl Fn() -> bool, mut f: impl FnMut() -> std::result::Result<T, Unanswered>) -> Result<T> {
    let mut pause = Duration::from_millis(250);
    loop {
        match f() {
            Ok(v) => return Ok(v),
            Err(Unanswered::Refused(why)) => return Err(Trouble::Failed(why)),
            Err(Unanswered::Away(_)) if !go_on() => return Err(Trouble::Stopped),
            Err(Unanswered::Away(_)) => std::thread::sleep(pause),
        }
        pause = (pause * 2).min(Duration::from_secs(10));
    }
}

pub struct Http {
    agent: Agent,
    /// Without a slash at the end.
    pub url: String,
    pub org: String,
    pub me: SignedIn,
    ca: Option<PathBuf>,
    through: Option<Through>,
}
/// A proxy's host and port, and what to authorize with there.
type Through = ((String, u16), Option<String>);
impl Http {
    /// `ca` is a file with the certificates to trust instead of the public ones.
    /// `through` is the proxy for lines, which need one of their own. The rest finds it by itself.
    pub fn new(url: &str, org: &str, me: SignedIn, ca: Option<PathBuf>, through: Option<Through>) -> Result<Self> {
        let mut config =
            Agent::config_builder().http_status_as_error(false).timeout_connect(Some(Duration::from_secs(10)));
        if let Some(ca) = &ca {
            let pem = std::fs::read(ca).while_(format!("Reading {}", ca.display()))?;
            let found = parse_pem(&pem).filter_map(|i| match i {
                Ok(PemItem::Certificate(c)) => Some(c),
                _ => None,
            });
            let roots = RootCerts::Specific(Arc::new(found.collect()));
            config = config.tls_config(TlsConfig::builder().root_certs(roots).build());
        }
        Ok(Http {
            agent: config.build().into(),
            url: url.trim_end_matches('/').into(),
            org: org.into(),
            me,
            ca,
            through,
        })
    }
    fn files(&self, id: Option<&str>) -> String {
        format!("{}/machines/{}/files{}", self.url, self.org, id.map_or(String::new(), |i| format!("/{i}")))
    }
    fn authorization(&self) -> String {
        format!("Machine {}:{}", self.me.machine, self.me.key)
    }
}

const PATIENCE: Duration = Duration::from_secs(30);
const TRANSFER: Duration = Duration::from_secs(3600);

fn away(e: ureq::Error) -> Unanswered {
    Unanswered::Away(e.to_string())
}
type Answer = ureq::http::Response<ureq::Body>;
/// Only a refusal is final. Anything else is the server, or something before it, in trouble.
fn checked(mut r: Answer) -> std::result::Result<Answer, Unanswered> {
    let status = r.status().as_u16();
    if (200..300).contains(&status) {
        return Ok(r);
    }
    let text = r.body_mut().read_to_string().unwrap_or_default();
    let said = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["message"].as_str().map(str::to_owned));
    Err(match said {
        Some(why) if (400..500).contains(&status) => Unanswered::Refused(why),
        why => Unanswered::Away(why.unwrap_or_else(|| format!("status {status}"))),
    })
}
fn of(a: &Attempt) -> [(&'static str, String); 4] {
    [("run", a.run.clone()), ("at", a.at.to_string()), ("item", a.item.to_string()), ("attempt", a.attempt.to_string())]
}

impl Server for Http {
    fn call(&self, operation: &str, mut input: Value) -> std::result::Result<Value, Unanswered> {
        input["machine"] = json!(self.me.machine);
        input["key"] = json!(self.me.key);
        let r = self.agent.post(format!("{}/api/v1/{}/{operation}", self.url, self.org));
        let r = r.config().timeout_global(Some(PATIENCE)).build();
        let r = r.header("content-type", "application/json").send(input.to_string()).map_err(away)?;
        let text = checked(r)?.body_mut().with_config().limit(64 << 20).read_to_string().map_err(away)?;
        let mut answer: Value = serde_json::from_str(&text).map_err(|e| Unanswered::Away(e.to_string()))?;
        Ok(answer["output"].take())
    }
    fn send(&self, a: &Attempt, what: &[(&str, &str)], file: &Path) -> std::result::Result<(), Unanswered> {
        let file = File::open(file).map_err(|e| Unanswered::Refused(e.to_string()))?;
        let r = self.agent.post(self.files(None)).query_pairs(of(a)).query_pairs(what.iter().copied());
        let r = r.config().timeout_global(Some(TRANSFER)).build();
        let r = r.header("authorization", self.authorization()).content_type("application/octet-stream");
        checked(r.send(file).map_err(away)?).map(|_| ())
    }
    fn fetch(&self, a: &Attempt, id: &str, to: &Path) -> std::result::Result<(), Unanswered> {
        let r = self.agent.get(self.files(Some(id))).query_pairs(of(a));
        let r = r.config().timeout_global(Some(TRANSFER)).build();
        let mut r = checked(r.header("authorization", self.authorization()).call().map_err(away)?)?;
        let mut file = File::create(to).map_err(|e| Unanswered::Refused(e.to_string()))?;
        io::copy(&mut r.body_mut().as_reader(), &mut file).map_err(|e| Unanswered::Away(e.to_string()))?;
        Ok(())
    }
    fn lines(&self, a: &Attempt) -> Option<(Way, String)> {
        let (url, authorization) = (self.url.clone(), self.authorization());
        // Of letters and digits, all of it.
        let which = of(a).map(|(k, v)| format!("{k}={v}")).join("&");
        let path = format!("/machines/{}/line?{which}", self.org);
        Some((Way { url, authorization, ca: self.ca.clone(), through: self.through.clone(), ..Way::default() }, path))
    }
}
