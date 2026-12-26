//! What stands in the way of taking a change back (EV-18). Each of three things is found, not found,
//! or not known. Nothing here says that taking it back is safe, since nobody can know that.

use crate::change::{self, FileChange, pieces};
use crate::impact::{Affects, Effect, hide, public};
use crate::intake::{damaged, links};
use crate::links::Since;
use crate::source::{self, Language};
use crate::standing::Pool;
use kernel::{Fault, View};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "RevertObstacleKind")]
pub enum What {
    /// Stored data that the version before cannot read any more.
    StoredData,
    /// Messages or calls that went outside and cannot be called back.
    SentOutside,
    /// Later changes that depend on this one.
    LaterChanges,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "RevertFinding")]
pub enum Found {
    Found,
    /// It was looked for and is not there, as far as `because` says.
    NotFound,
    NotKnown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "RevertBecause")]
pub enum Because {
    /// A statement deletes stored data or gives it another type.
    DataLost,
    /// Stored data is changed in a way that this cannot judge, such as by an update or by code.
    DataChanged,
    /// Statements only add places to store something in.
    DataOnlyAdded,
    /// No SQL and no migration is in the change. Data that code writes by itself is not looked at.
    NoStatements,
    /// Code that changed sends something, such as a request or an email.
    Sends,
    /// No code that changed calls anything known to send.
    SendsNothing,
    /// Files in languages that are not read here, or too large to read.
    Unread,
    /// The same files changed again, or something new uses what this change added or altered.
    BuiltOn,
    /// Other pull requests go into its branch.
    Stacked,
    /// It has not been merged, and no pull request goes into its branch.
    NotMerged,
    /// Nothing that came after touches its files or names what it added.
    NothingLater,
    /// Too much changed since, or the branch is gone.
    CannotTell,
}
/// A line that shows it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RevertPlace")]
pub struct Place {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RevertObstacle")]
pub struct Obstacle {
    pub what: What,
    pub found: Found,
    pub because: Because,
    /// Where it shows. At most ten.
    pub places: Vec<Place>,
    /// Pull requests that depend on it, such as `pull:12`, as far as you can see them.
    pub changes: Vec<String>,
    /// Open pull requests that were begun with this change in place and change the same files.
    #[serde(default)]
    pub open: Vec<String>,
}
/// What taking a change back needs, in one word. None of them says that it is safe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "RevertInAWord")]
pub enum Revert {
    /// Look at `obstacles` first.
    Care,
    /// It deletes something that taking it back does not bring back.
    Loses,
}
pub fn in_a_word(effects: &[Effect]) -> Revert {
    let loses = effects.iter().any(|e| e.affects == Affects::StoredData && e.breaking);
    if loses { Revert::Loses } else { Revert::Care }
}
/// How many places are named.
const PLACES: usize = 10;
/// How many files may have changed since for them to be looked through.
const SINCE: usize = 1000;

fn obstacle(what: What, (found, because): (Found, Because), places: Vec<Place>) -> Obstacle {
    let places: BTreeSet<Place> = places.into_iter().collect();
    Obstacle { what, found, because, places: places.into_iter().take(PLACES).collect(), changes: vec![], open: vec![] }
}

/// Whether the version before could still read what is stored.
pub fn stored(files: &[FileChange], effects: &[Effect]) -> Obstacle {
    let data = || effects.iter().filter(|e| e.affects == Affects::StoredData);
    let place = |e: &Effect| Place { path: e.path.clone(), line: e.line, text: e.after.clone() };
    let lost: Vec<Place> = data().filter(|e| e.breaking).map(place).collect();
    if !lost.is_empty() {
        return obstacle(What::StoredData, (Found::Found, Because::DataLost), lost);
    }
    let only_adds = |e: &&Effect| {
        let said = e.after.as_deref().unwrap_or_default().to_lowercase();
        // A new column without a default can stop the version before from writing.
        let adds = ["create table", "create index", "create unique", "create_table"].iter().any(|w| said.contains(w));
        adds && !said.contains("update ") && !said.contains("insert into")
    };
    let unclear: Vec<Place> = data().filter(|e| !only_adds(e)).map(place).collect();
    if !unclear.is_empty() {
        return obstacle(What::StoredData, (Found::NotKnown, Because::DataChanged), unclear);
    }
    let unread = files.iter().filter(|f| !f.read && f.path.ends_with(".sql"));
    let unread: Vec<Place> = unread.map(|f| Place { path: f.path.clone(), line: None, text: None }).collect();
    if !unread.is_empty() {
        return obstacle(What::StoredData, (Found::NotKnown, Because::Unread), unread);
    }
    let because = if data().next().is_some() { Because::DataOnlyAdded } else { Because::NoStatements };
    obstacle(What::StoredData, (Found::NotFound, because), vec![])
}

/// What code calls when it sends something, in lower case. They count where a name begins.
const SENDS: [&str; 38] = [
    "fetch(",
    "axios",
    "xmlhttprequest",
    "sendbeacon",
    "reqwest",
    "ureq",
    "hyper::",
    "requests.",
    "httpx",
    "urllib",
    "urlopen",
    "aiohttp",
    "http.post",
    "http.get",
    "http.do",
    "http.newrequest",
    "http.client",
    "httpclient",
    "okhttp",
    "resttemplate",
    "webclient",
    "send_mail",
    "sendmail",
    "send_email",
    "sendemail",
    "send_message",
    "sendmessage",
    "send_sms",
    "sendsms",
    "smtp",
    "smtplib",
    "mailer",
    "nodemailer",
    "sendgrid",
    "twilio",
    "webhook",
    "stripe",
    "publish(",
];
/// The lines that send something, counted from 1.
fn sending(bare: &str) -> BTreeSet<u32> {
    let low = bare.to_ascii_lowercase();
    let starts: Vec<usize> = low.match_indices('\n').map(|(at, _)| at).collect();
    let begins = |at: &usize| !low[..*at].ends_with(|c: char| c.is_alphanumeric());
    let all = SENDS.iter().flat_map(|w| low.match_indices(w).map(|(at, _)| at));
    all.filter(begins).map(|at| starts.partition_point(|s| *s < at) as u32 + 1).collect()
}
/// Files with code in a language that is not read here.
fn is_other_code(path: &str) -> bool {
    const ENDS: [&str; 22] = [
        "rb", "php", "cs", "c", "cc", "cpp", "h", "hpp", "swift", "scala", "sh", "bash", "ex", "exs", "clj", "dart",
        "zig", "lua", "pl", "r", "m", "vue",
    ];
    path.rsplit_once('.').is_some_and(|(_, e)| ENDS.contains(&e))
}

/// Whether code that changed sends something outside, which stays sent.
pub fn sent(files: &[FileChange]) -> Obstacle {
    let mut found = Vec::new();
    let mut unread = Vec::new();
    for f in files.iter().filter(|f| !f.generated && !f.is_test()) {
        if f.language().is_none_or(|l| matches!(l, Language::Lean | Language::Tla)) {
            if is_other_code(&f.path) {
                unread.push(Place { path: f.path.clone(), line: None, text: None });
            }
            continue;
        }
        if !f.read {
            unread.push(Place { path: f.path.clone(), line: None, text: None });
            continue;
        }
        let Some(text) = &f.after else { continue };
        let sends = sending(f.bare(true));
        if sends.is_empty() {
            continue;
        }
        let lines: Vec<&str> = text.lines().collect();
        // The whole piece, since what it sends changes with any line of it.
        for p in pieces(f).iter().filter(|p| !p.gone && p.what != Some(source::What::Test)) {
            if let Some(n) = sends.range(p.from..=p.to).next() {
                let text = lines.get(*n as usize - 1).map(|l| hide(l.trim()));
                found.push(Place { path: f.path.clone(), line: Some(*n), text });
            }
        }
    }
    let kind = What::SentOutside;
    if !found.is_empty() {
        obstacle(kind, (Found::Found, Because::Sends), found)
    } else if !unread.is_empty() {
        obstacle(kind, (Found::NotKnown, Because::Unread), unread)
    } else {
        obstacle(kind, (Found::NotFound, Because::SendsNothing), vec![])
    }
}

/// What came later and would no longer fit.
pub fn later(v: &View, pool: &Pool, files: &[FileChange], effects: &[Effect]) -> Result<Obstacle, Fault> {
    let kind = What::LaterChanges;
    Ok(match (links(v)?.since)(v, pool.change)? {
        Since::Waiting(on_top) if on_top.is_empty() => obstacle(kind, (Found::NotFound, Because::NotMerged), vec![]),
        Since::Waiting(on_top) => {
            Obstacle { changes: on_top, ..obstacle(kind, (Found::Found, Because::Stacked), vec![]) }
        }
        Since::Unknown => obstacle(kind, (Found::NotKnown, Because::CannotTell), vec![]),
        Since::Merged { landed, tip } => {
            let tree = |c| pool.code.commit(c).map(|c| c.tree).map_err(damaged);
            let since = objects::diff::trees(&&*pool.code, Some(tree(landed)?), Some(tree(tip)?)).map_err(damaged)?;
            if since.len() > SINCE {
                return Ok(obstacle(kind, (Found::NotKnown, Because::CannotTell), vec![]));
            }
            let since = change::files(&&*pool.code, Some(landed), tip).map_err(damaged)?;
            let built = built_on(files, effects, &since);
            let own: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
            let open = (links(v)?.open_on)(v, pool.change, &own)?;
            if built.is_empty() && open.is_empty() {
                obstacle(kind, (Found::NotFound, Because::NothingLater), vec![])
            } else {
                let paths: Vec<String> = built.iter().map(|p| p.path.clone()).collect();
                let changes = (links(v)?.later)(v, pool.change, &paths)?;
                Obstacle { changes, open, ..obstacle(kind, (Found::Found, Because::BuiltOn), built) }
            }
        }
    })
}
/// Where `since` changed the same files again, or uses a name for others that the change added, or
/// whose code it altered.
pub fn built_on(files: &[FileChange], effects: &[Effect], since: &[FileChange]) -> Vec<Place> {
    let new = effects.iter().filter(|e| e.affects == Affects::PublicInterface && e.before.is_none());
    let mut names: BTreeSet<String> = new.map(|e| e.what.clone()).filter(|w| !w.contains(' ')).collect();
    for f in files.iter().filter(|f| f.read && !f.is_test()) {
        let open = public(f, true);
        names.extend(pieces(f).into_iter().filter_map(|p| p.name).filter(|n| open.contains_key(n)));
    }
    let mut out = Vec::new();
    for s in since {
        let same = |f: &&FileChange| f.path == s.path || s.moved_from.as_ref() == Some(&f.path);
        if files.iter().any(|f| same(&f)) {
            let line = s.hunks.first().map(|h| h.after.start + 1);
            out.push(Place { path: s.path.clone(), line, text: None });
            continue;
        }
        let Some(text) = &s.after else { continue };
        let bare = s.bare(true);
        let lines: Vec<&str> = text.lines().collect();
        let word = |l: &str| l.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| names.contains(w));
        let changed = |n: u32| s.hunks.iter().any(|h| h.after.contains(&n));
        let uses = bare.lines().enumerate().find(|(n, l)| changed(*n as u32) && word(l));
        if let Some((n, _)) = uses {
            let text = lines.get(n).map(|l| hide(l.trim()));
            out.push(Place { path: s.path.clone(), line: Some(n as u32 + 1), text });
        }
    }
    out
}

pub fn obstacles(v: &View, pool: &Pool, files: &[FileChange], effects: &[Effect]) -> Result<Vec<Obstacle>, Fault> {
    Ok(vec![stored(files, effects), sent(files), later(v, pool, files, effects)?])
}
