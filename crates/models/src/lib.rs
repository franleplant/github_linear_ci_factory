//! The way to the models agents think with: the Claude API, and services that speak the chat
//! completions protocol, as most programs that serve a model of your own do.
//!
//! Someone who manages an organization names the address, so it is guarded like every other call
//! that leaves: nothing inside this server's own network is reached unless `REACH_INSIDE` names
//! it. Only there may a connection be in the open.

mod claude;
mod compatible;

use agents::talk::{Answer, Ask, Connection, Failure, Kind, Models, PATIENCE, Trouble};
use serde_json::Value;
use std::collections::BTreeSet;
use std::io::Read;
use std::time::Duration;
use ureq::Agent;
use ureq::http::{HeaderMap, Request, Uri};

/// The most of an answer that is read. The longest there is stays far below it.
const MOST: u64 = 64 << 20;

pub struct Providers {
    inside: BTreeSet<String>,
    sealed: Agent,
    open: Agent,
}
impl Providers {
    /// `inside` are the host names that may be in this network.
    pub fn new(inside: BTreeSet<String>) -> Self {
        let client = |sealed| network::guarded(inside.clone(), Duration::from_millis(PATIENCE), sealed);
        Providers { sealed: client(true), open: client(false), inside }
    }
    fn client(&self, address: &str) -> Result<Agent, Failure> {
        let uri: Option<Uri> = address.parse().ok();
        let host = uri.as_ref().and_then(Uri::host).unwrap_or_default();
        if address.starts_with("https://") {
            Ok(self.sealed.clone())
        } else if self.inside.contains(host) {
            Ok(self.open.clone())
        } else {
            Err(invalid(format!(
                "The connection to {host} is not encrypted, so its key and everything agents read could be seen on the way. Use https, or have whoever runs the server list {host} in REACH_INSIDE."
            )))
        }
    }
}
impl Models for Providers {
    fn answer(&self, ask: &Ask) -> Result<Answer, Failure> {
        let client = self.client(&ask.to.address)?;
        match ask.to.kind {
            Kind::Anthropic => claude::answer(client, ask),
            Kind::Compatible => compatible::answer(&client, ask),
        }
    }
    fn pass(&self, to: &Connection, body: &Value) -> Result<(Answer, Value), Failure> {
        let client = self.client(&to.address)?;
        match to.kind {
            Kind::Anthropic => claude::pass(client, to, body),
            Kind::Compatible => compatible::pass(&client, to, body),
        }
    }
}

struct Reply {
    status: u16,
    headers: HeaderMap,
    body: Vec<u8>,
}
/// Why nothing came back, and whether it may have arrived.
struct Lost {
    may_have_arrived: bool,
    why: String,
}
fn send(client: &Agent, request: Request<Vec<u8>>) -> Result<Reply, Lost> {
    let lost = |e: ureq::Error| Lost { may_have_arrived: !network::before_sending(&e), why: e.to_string() };
    let mut answer = client.run(request).map_err(lost)?;
    let mut body = Vec::new();
    let read = answer.body_mut().as_reader().take(MOST).read_to_end(&mut body);
    read.map_err(|e| Lost { may_have_arrived: true, why: e.to_string() })?;
    Ok(Reply { status: answer.status().as_u16(), headers: answer.headers().clone(), body })
}

fn invalid(why: String) -> Failure {
    Failure { trouble: Trouble::Invalid, why, may_cost: false }
}
/// A refusal in the words of the service, which say best what is wrong. They may quote what was
/// sent, but never the key, which is left out in any case.
fn refused(to: &Connection, status: u16, message: &str) -> Failure {
    let trouble = match status {
        401 => Trouble::Key,
        402 | 403 => Trouble::Lacks,
        408 | 409 | 425 | 429 | 500.. => Trouble::Busy,
        _ => Trouble::Invalid,
    };
    let mut why: String = message.trim().chars().take(500).collect();
    if !to.key.is_empty() {
        why = why.replace(&to.key, "(the key)");
    }
    let why = match (trouble, why.is_empty()) {
        (Trouble::Key | Trouble::Lacks, true) => format!("It does not accept the key (status {status})."),
        (Trouble::Key | Trouble::Lacks, false) => {
            format!("It does not accept the key, or the key may not use this model: {why}")
        }
        (_, true) => format!("It answered with status {status}."),
        (_, false) => why,
    };
    Failure { trouble, why, may_cost: false }
}

#[cfg(test)]
mod tests;
