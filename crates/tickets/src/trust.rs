//! Whether a document can be relied on: what others changed since someone read it, and who said
//! that it is right (PLAN-11). Agents write and change many documents, and a page looks the same
//! after they did.

use crate::documents::{self, Doc, DocChecked};
use crate::operation;
use crate::ops::Changed;
use kernel::access::Member;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Edits are looked through this far back. Whoever is further behind has much to read anyway.
const BACK: u64 = 2000;

/// The version someone read last. Only they can see it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct DocRead {
    pub member: String,
    pub document: String,
    pub version: u64,
    pub at: u64,
}
impl Record for DocRead {
    const TABLE: &'static str = "document_read";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.document.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}
/// A person who said that a document is right.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Checked {
    pub by: Author,
    pub at: u64,
    /// The version of the text they meant.
    pub version: u64,
}
impl Doc {
    /// Whether a person stands for the text as it is now. What a program said for them does not
    /// count: it has not read it with their eyes (ACC-11).
    pub fn is_checked(&self) -> bool {
        self.checked.as_ref().is_some_and(|c| c.version == self.version && c.by.client.is_none())
    }
}
/// What others changed since someone read a document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct News {
    /// The version they had read. `documents.compare` from here shows what is different.
    pub from: u64,
    /// When they had read it.
    pub read_at: u64,
    /// Whoever changed it, latest first.
    pub by: Vec<Author>,
    /// When it was changed last.
    pub at: u64,
}

pub(crate) fn read_by_me(v: &View, document: &str) -> Result<Option<DocRead>, Fault> {
    let me = &v.actor().member;
    if me.is_empty() {
        return Ok(None);
    }
    // An agent that may work only in some places may not write in its own, but what it read it still read.
    v.as_system("only what they themselves read", |v| v.get::<DocRead>(&(me.clone(), document.to_owned())))
}
/// Whether a person began it or said that it is right.
pub(crate) fn by_person(v: &View, d: &Doc) -> Result<bool, Fault> {
    Ok(d.checked.as_ref().is_some_and(|c| c.by.client.is_none())
        || v.get::<Member>(&d.created_by.member)?.is_some_and(|m| !m.is_agent()))
}
/// Whoever else changed the text after a version, and when, latest first: at most so many edits.
pub(crate) fn by_others(v: &View, d: &Doc, version: u64, most: usize) -> Result<Vec<(Author, u64)>, Fault> {
    let me = &v.actor().member;
    let mut found = Vec::new();
    for n in (version.max(d.version.saturating_sub(BACK)) + 1..=d.version).rev() {
        let e = documents::edits(v, d, n - 1, n)?.pop();
        found.extend(e.filter(|e| e.by.member != *me).map(|e| (e.by, e.at)));
        if found.len() >= most {
            break;
        }
    }
    Ok(found)
}
pub(crate) fn news(v: &View, d: &Doc) -> Result<Option<News>, Fault> {
    let Some(read) = read_by_me(v, &d.id)? else { return Ok(None) };
    let all = by_others(v, d, read.version, usize::MAX)?;
    let Some(at) = all.first().map(|(_, at)| *at) else { return Ok(None) };
    let mut by: Vec<Author> = Vec::new();
    for (who, _) in all {
        if !by.iter().any(|b| b.member == who.member) {
            by.push(who);
        }
    }
    Ok(Some(News { from: read.version, read_at: read.at, by, at }))
}
/// Keeps what someone has read. It never goes back, because two windows can say so in any order.
pub(crate) fn has_read(tx: &mut Tx, d: &Doc, version: u64) -> Result<(), Fault> {
    let before = read_by_me(tx, &d.id)?;
    if before.is_some_and(|b| b.version >= version) {
        return Ok(());
    }
    let member = tx.actor().member.clone();
    if member.is_empty() {
        return Ok(());
    }
    let read = DocRead { member, document: d.id.clone(), version, at: tx.now() };
    tx.as_system("only what they themselves read", |tx| tx.put(&read))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MarkReadIn {
    pub document: String,
    /// The version of the text you have read.
    pub version: u64,
}
operation!(MarkRead: MarkReadIn => Changed, "documents.mark_read", "Mark document as read", "Keeps which version of a document you have read, so that you are shown what others change after it. Only you see this.");
impl Command for MarkRead {
    fn run(tx: &mut Tx, i: MarkReadIn) -> Result<Changed, Fault> {
        let d = documents::load(tx, &i.document)?;
        if tx.actor().member.is_empty() {
            return Err(Fault::refuse(RefusalCode::SignIn, "Sign in to keep what you have read."));
        }
        has_read(tx, &d, i.version.min(d.version))?;
        Ok(Changed {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CheckIn {
    pub document: String,
    /// The version of the text you have read.
    pub version: u64,
    /// `false` takes back what was said before.
    pub right: bool,
}
operation!(Check: CheckIn => Doc, "documents.check", "Say document is right", "Says that a document is right as it is now, with your name. Readers and agents see it, and see when the text was changed afterwards. Only a person who can write there can say so. Said through a program, it is shown as that and does not count.");
impl Command for Check {
    fn run(tx: &mut Tx, i: CheckIn) -> Result<Doc, Fault> {
        let mut d = documents::open(tx, &i.document)?;
        if !tx.get::<Member>(&tx.actor().member)?.is_some_and(|m| m.is_active_person()) {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person can say that a document is right. Comment on it, and ask someone to look.",
            ));
        }
        if i.right && i.version != d.version {
            return Err(Fault::refuse(
                RefusalCode::Stale,
                "Someone has changed the text since you read it. Look at it again first.",
            )
            .with(serde_json::json!({ "version": d.version })));
        }
        d.checked = i.right.then(|| Checked { by: tx.actor().author(), at: tx.now(), version: d.version });
        if i.right {
            has_read(tx, &d, d.version)?;
        }
        tx.put(&d)?;
        let e = DocChecked { document: d.id.clone(), version: d.version, right: i.right };
        tx.emit(&d.place, &d.subject(), &e)?;
        Ok(d)
    }
}
