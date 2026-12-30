//! What the program does by itself: registering, collecting its answer, and staying connected.
//! These are not operations, because whoever calls them is not signed in as anyone.

use crate::look_up::Described;
use crate::model::*;
use crate::ops::MOST;
use crate::{FORGET, ops};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use kernel::access::Client;
use kernel::*;
use rules::refresh::{self, Turn};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;
/// How long an answer waits to be collected.
pub const COLLECT: u64 = 5 * 60_000;
/// How long one access token works.
pub const WORKS: u64 = HOUR;
/// How long a program stays connected without being used.
pub const UNUSED: u64 = 60 * DAY;
/// How long a refresh token can be used again, for when an answer got lost.
const AGAIN: u64 = 60_000;

/// The command line program, which every server knows.
pub const BUILT_IN: &str = "plumbline";
pub(crate) fn built_in() -> Program {
    Program {
        id: BUILT_IN.into(),
        name: "Plumbline command line".into(),
        website: None,
        back: vec!["http://127.0.0.1/".into()],
        registered: true,
        problem: None,
        looking: false,
        at: 0,
    }
}

/// Why a program gets no token. The names are those of OAuth 2.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum No {
    /// Not good, used up, or over.
    InvalidGrant,
}
/// New tokens, given as hashes by whoever made them.
pub struct New {
    pub access: String,
    pub refresh: String,
}
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Connected {
    pub connection: String,
    pub level: String,
}
pub type Answered = Result<Connected, No>;

pub(crate) fn room(tx: &Tx) -> Result<(), Fault> {
    if tx.list::<Program>(&(), None, MOST)?.items.len() == MOST {
        return Err(Fault::conflict("Too many programs were registered lately. Try again tomorrow."));
    }
    Ok(())
}
pub(crate) fn forget_later(tx: &mut Tx, what: &str, id: &str, due: u64) -> Result<(), Fault> {
    tx.at(FORGET, &Scope::org(), json!({ "what": what, "id": id }), due)?;
    Ok(())
}
/// Removes what is no longer needed.
pub(crate) fn forget(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["id"].as_str().unwrap_or_default().to_owned();
    let now = tx.now();
    match payload["what"].as_str() {
        Some("grant") => tx.get::<Allowance>(&id)?.map_or(Ok(()), |g| tx.remove(&g)),
        Some("refresh") => tx.get::<Refresh>(&id)?.map_or(Ok(()), |r| tx.remove(&r)),
        Some("connection") => match tx.get::<Connection>(&id)? {
            // Its newest token is as good as it is.
            Some(c) if tx.by::<Refresh>("connection", &(&id,), None, 1)?.items.is_empty() => end(tx, &c, Why::Removed),
            _ => Ok(()),
        },
        Some("program") => {
            let Some(p) = tx.get::<Program>(&id)? else { return Ok(()) };
            let used = tx.list::<Connection>(&(), None, usize::MAX)?.items.iter().any(|c| c.program == id);
            if used || p.at + 2 * DAY > now {
                return forget_later(tx, "program", &id, now + 2 * DAY);
            }
            tx.remove(&p)
        }
        _ => Ok(()),
    }
}

/// Registers a program that has no page about itself (RFC 7591). `id` is made here.
pub fn register_program(tx: &mut Tx, d: Described) -> Result<String, Fault> {
    room(tx)?;
    let id = tx.new_id();
    let now = tx.now();
    let Described { name, website, back } = d;
    tx.put(&Program { id: id.clone(), name, website, back, registered: true, problem: None, looking: false, at: now })?;
    forget_later(tx, "program", &id, now + 2 * DAY)?;
    Ok(id)
}

fn next(tx: &mut Tx, mut c: Connection, new: New) -> Result<Connected, Fault> {
    let now = tx.now();
    let last = |t: u64| c.ends.map_or(t, |e| e.min(t));
    let refresh = Refresh {
        hash: new.refresh,
        connection: c.id.clone(),
        member: c.member.clone(),
        number: c.newest,
        until: last(now + UNUSED),
    };
    let token = Token {
        hash: new.access,
        member: c.member.clone(),
        name: c.name.clone(),
        caps: c.caps.clone(),
        expires: Some(last(now + WORKS)),
        created: now,
        last_used: None,
        made_by: c.made_by.clone(),
        for_run: None,
        connection: Some(c.id.clone()),
        may_end: false,
    };
    // Those before stay for as long as they last, because requests may be on their way with them.
    for old in tx.by::<Token>("client", &(&c.id,), None, usize::MAX)?.items {
        if old.expires.is_some_and(|e| e <= now) {
            tx.remove(&old)?;
        }
    }
    // Stays when the program is disconnected, so that what it did still says so (ACC-11).
    tx.put(&Client { id: c.id.clone(), name: c.name.clone(), member: c.member.clone() })?;
    tx.put(&token)?;
    tx.put(&refresh)?;
    forget_later(tx, "refresh", &refresh.hash, refresh.until)?;
    forget_later(tx, "connection", &c.id, refresh.until + 1)?;
    let level = level_name(&c.granted);
    let id = c.id.clone();
    c.newest = refresh.number;
    tx.put(&c)?;
    Ok(Connected { connection: id, level })
}
fn level_name(c: &Caps) -> String {
    // As scopes, each with the weaker ones in it.
    let most = c.places.values().copied().chain([c.elsewhere]).max().unwrap_or(Level::None);
    match most {
        Level::Manage => "read write manage",
        Level::Write => "read write",
        _ => "read",
    }
    .into()
}

/// Whether its member can still have programs act for them, and this one is allowed.
fn may_stay(tx: &Tx, c: &Connection) -> Result<bool, Fault> {
    let active = tx.get::<Member>(&c.member)?.is_some_and(|m| m.active);
    let maker = match &c.made_by {
        Some(m) => !tx.by::<Token>("client", &(m,), None, 1)?.items.is_empty() || tx.is_taken::<Connection>(m)?,
        None => true,
    };
    Ok(active && maker && c.ends.is_none_or(|e| tx.now() < e) && ops::rules(tx)?.lets(c.host.as_deref()))
}

/// Exchanges a code for the first tokens. Runs as the system.
pub fn collect(
    tx: &mut Tx,
    code: &str,
    program: &str,
    back: Option<&str>,
    verifier: &str,
    new: New,
) -> Result<Answered, Fault> {
    let Some(mut g) = tx.get::<Allowance>(&code.to_owned())? else { return Ok(Err(No::InvalidGrant)) };
    if g.connection.program != program || back.is_some_and(|b| b != g.back) {
        return Ok(Err(No::InvalidGrant));
    }
    if g.collected {
        // Someone else has seen the code, and may have been first (OAuth 2.1, 4.1.3).
        if let Some(c) = tx.get::<Connection>(&g.connection.id)? {
            end(tx, &c, Why::Copied)?;
        }
        return Ok(Err(No::InvalidGrant));
    }
    let shown = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    if shown != g.challenge || tx.now() >= g.until || !may_stay(tx, &g.connection)? {
        return Ok(Err(No::InvalidGrant));
    }
    g.collected = true;
    tx.put(&g)?;
    let mut c = g.connection;
    let first = refresh::first();
    (c.newest, c.before) = (first.newest, first.before);
    tx.put(&Client { id: c.id.clone(), name: c.name.clone(), member: c.member.clone() })?;
    tx.emit(&Scope::member(&c.member), &format!("program:{}", c.id), &Added { connection: c.id.clone() })?;
    next(tx, c, new).map(Ok)
}

/// Exchanges a refresh token for the next tokens. Runs as the system.
pub fn renew(tx: &mut Tx, shown: &str, program: &str, new: New) -> Result<Answered, Fault> {
    let Some(r) = tx.get::<Refresh>(&shown.to_owned())? else { return Ok(Err(No::InvalidGrant)) };
    let Some(mut c) = tx.get::<Connection>(&r.connection)? else { return Ok(Err(No::InvalidGrant)) };
    if c.program != program || tx.now() >= r.until || !may_stay(tx, &c)? {
        return Ok(Err(No::InvalidGrant));
    }
    match refresh::show(c.chain(), r.number, tx.now(), AGAIN) {
        Turn::End => {
            end(tx, &c, Why::Copied)?;
            Ok(Err(No::InvalidGrant))
        }
        Turn::Next(n) => {
            (c.newest, c.before) = (n.newest, n.before);
            next(tx, c, new).map(Ok)
        }
    }
}

/// The program gives its access up (RFC 7009). Says nothing about whether it had any.
pub fn give_up(tx: &mut Tx, shown: &str) -> Result<(), Fault> {
    let id = match tx.get::<Refresh>(&shown.to_owned())? {
        Some(r) => Some(r.connection),
        None => tx.get::<Token>(&shown.to_owned())?.and_then(|t| t.connection),
    };
    match id.map(|id| tx.get::<Connection>(&id)).transpose()?.flatten() {
        Some(c) => end(tx, &c, Why::Removed),
        None => Ok(()),
    }
}

/// Ends a connection with every token of it, and those that were made with it.
pub(crate) fn end(tx: &mut Tx, c: &Connection, why: Why) -> Result<(), Fault> {
    let below = tx.as_system("decided by whoever asks", |tx| {
        for r in tx.by::<Refresh>("connection", &(&c.id,), None, usize::MAX)?.items {
            tx.remove(&r)?;
        }
        let mut tokens = tx.by::<Token>("client", &(&c.id,), None, usize::MAX)?.items;
        tokens.extend(tx.by::<Token>("made_by", &(&c.id,), None, usize::MAX)?.items);
        for t in &tokens {
            tx.remove(t)?;
        }
        tx.remove(c)?;
        let all = tx.list::<Connection>(&(), None, usize::MAX)?.items;
        Ok(all.into_iter().filter(|o| o.made_by.as_deref() == Some(&c.id)).collect::<Vec<_>>())
    })?;
    tx.emit(&Scope::member(&c.member), &format!("program:{}", c.id), &Ended { connection: c.id.clone(), why })?;
    below.iter().try_for_each(|b| end(tx, b, why))
}
