//! The services that an import can read, each in a file of its own. They only read, and say what is
//! there as [`crate::item`]s.

pub mod adf;
pub mod beads;
pub mod github;
pub mod gitlab;
pub mod jira;
pub mod linear;
pub mod send;
pub mod slack;

use crate::item::Missed;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use workflows::outside::{Answer, Ask, Network};

/// The way to a service, with the key someone gave for it.
pub struct Out<'a> {
    pub network: &'a dyn Network,
    /// Without a slash at the end.
    pub address: String,
    pub key: String,
    /// The account the key belongs to, where a service wants both.
    pub user: String,
}
/// Why there is no answer to work with.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// Trying again in a while can help.
    Later(String),
    /// It cannot, and this says what to do.
    Never(String),
}
impl Trouble {
    pub fn of(a: &Answer, service: &str) -> Self {
        match a.status {
            429 | 500..=599 => Trouble::Later(format!("{service} answers with status {}.", a.status)),
            403 => {
                Trouble::Never(format!("The key may not read this in {service}. Give one that may, and start again."))
            }
            s => Trouble::Never(format!("{service} answers with status {s}. Check the address and the key.")),
        }
    }
}
impl Out<'_> {
    pub fn basic(&self) -> String {
        format!("Basic {}", STANDARD.encode(format!("{}:{}", self.user, self.key)))
    }
    /// What to say for a file at this address. Nothing if that is not the service itself.
    pub fn for_files(&self, url: &str) -> Option<String> {
        let own = url.strip_prefix(&self.address).is_some_and(|rest| rest.starts_with('/'));
        (own && !self.key.is_empty()).then(|| format!("Bearer {}", self.key))
    }
    pub fn get(&self, path: &str, headers: &[(&str, &str)]) -> Result<Answer, Trouble> {
        self.call("GET", path, headers, None)
    }
    pub fn post(&self, path: &str, headers: &[(&str, &str)], body: &Value) -> Result<Answer, Trouble> {
        self.call("POST", path, headers, Some(body.to_string()))
    }
    pub fn put(&self, path: &str, headers: &[(&str, &str)], body: &Value) -> Result<Answer, Trouble> {
        self.call("PUT", path, headers, Some(body.to_string()))
    }
    pub fn patch(&self, path: &str, headers: &[(&str, &str)], body: &Value) -> Result<Answer, Trouble> {
        self.call("PATCH", path, headers, Some(body.to_string()))
    }
    fn call(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<String>,
    ) -> Result<Answer, Trouble> {
        let mut all = [("Accept".to_owned(), "application/json".to_owned())].to_vec();
        // Some refuse whoever does not say what they are.
        all.push(("User-Agent".into(), "Plumbline".into()));
        if body.is_some() {
            all.push(("Content-Type".into(), "application/json".into()));
        }
        all.extend(headers.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())));
        let ask = Ask {
            method: method.into(),
            url: format!("{}{path}", self.address),
            headers: all.into_iter().collect(),
            body,
        };
        self.network.call(&ask).map_err(|e| Trouble::Later(e.why))
    }
}

/// Which of all there is, for an import that is kept in step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Only<'a> {
    /// What changed after this moment, and how long that is ago. Everything if left out.
    pub since: Option<(u64, u64)>,
    /// This one alone.
    pub key: Option<&'a str>,
}
/// As services want to be told a moment.
pub fn moment(at: u64) -> String {
    let at = i64::try_from(at).ok().and_then(|t| jiff::Timestamp::from_millisecond(t).ok());
    at.map(|t| t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()).unwrap_or_default()
}

/// Something that only some people see there, where everyone who sees the ticket would see it.
pub fn closed_off(key: &str, part: Option<&str>) -> Missed {
    Missed {
        key: key.into(),
        part: part.map(Into::into),
        why: "Only some people see it there, and everyone in the team would see it here.".into(),
        instead: Some("Copy it to a place here that only the same people see.".into()),
    }
}

pub fn when(s: &str) -> Option<u64> {
    s.parse::<jiff::Timestamp>().ok().and_then(|t| u64::try_from(t.as_millisecond()).ok()).filter(|t| *t > 0)
}
/// The day of a moment, as `2026-12-24`.
pub fn day(at: u64) -> String {
    let at = i64::try_from(at).ok().and_then(|t| jiff::Timestamp::from_millisecond(t).ok());
    at.map(|t| t.strftime("%Y-%m-%d").to_string()).unwrap_or_default()
}
