//! Legal holds (ADM-14): content of named people or places that stays although it is deleted,
//! changed, or past its time.
//!
//! It is part of the kernel because every record is saved and removed here, so no area can forget
//! it. Deleting works as always, and to everyone something deleted looks deleted. What it said is
//! copied to a table of its own, which only an announced export reads (ACC-13). Files last as long
//! as a record names them, and the copy does.

use crate::access::{Author, Scope};
use crate::log::sha256_hex;
use crate::op::Fault;
use crate::record::{Record, index, primary};
use crate::tx::{State, Tx, View};
use rules::hold::{Change, Old, On, keeps};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// What a hold is on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "HoldOn")]
pub enum Whose {
    /// All that this member wrote, wherever it is.
    Member(String),
    /// All that is in this place, such as `channel:k3f9` or `repo:site`.
    Place(Scope),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "LegalHold")]
pub struct Hold {
    pub id: String,
    pub on: Whose,
    pub reason: String,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    /// After how many days an owner is asked whether it is still needed.
    pub days: u32,
    /// When an owner is asked next.
    pub confirm_by: u64,
    /// Who last said that it is still needed, and when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<Said>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Said>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "HoldDecision")]
pub struct Said {
    pub by: Author,
    pub at: u64,
    pub reason: String,
}
impl Record for Hold {
    const TABLE: &'static str = "legal_hold";
    const WRITE: crate::Level = crate::Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::owners()
    }
}

/// An old version of something under a hold, as it was before it was changed or removed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "HeldContent")]
pub struct Kept {
    pub hold: String,
    /// The hash of what is kept, so that the same is kept once.
    pub hash: String,
    /// Which kind of record it was.
    pub kind: String,
    /// Where it was.
    pub place: Scope,
    pub at: u64,
    /// Whether it was removed. Otherwise it is there still, and says something else.
    pub removed: bool,
    /// The record as it was.
    pub content: Value,
}
impl Record for Kept {
    const TABLE: &'static str = "legal_hold_content";
    const WRITE: crate::Level = crate::Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.hold.clone(), self.hash.clone())
    }
    fn scope(&self) -> Scope {
        Scope::owners()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("newest", (&self.hold, u64::MAX - self.at, &self.hash))]
    }
}

/// Fields that say who wrote a record.
const WRITERS: [&str; 4] = ["by", "author", "created_by", "member"];

fn is_by(record: &Value, member: &str) -> bool {
    WRITERS.iter().any(|f| record[*f] == member || record[*f]["member"] == member)
}
/// Everything a record says in words, or names by its hash.
fn said<'a>(v: &'a Value, all: &mut BTreeSet<&'a str>) {
    match v {
        Value::String(s) => {
            all.insert(s);
        }
        Value::Array(a) => a.iter().for_each(|x| said(x, all)),
        Value::Object(o) => o.values().for_each(|x| said(x, all)),
        _ => {}
    }
}
fn lost(old: &Value, new: &Value) -> bool {
    let (mut before, mut after) = (BTreeSet::new(), BTreeSet::new());
    said(old, &mut before);
    said(new, &mut after);
    !before.is_subset(&after)
}

/// Holds that did not end.
pub(crate) fn standing(state: &State) -> Result<Vec<Hold>, Fault> {
    Ok(state.list::<Hold>(&())?.into_iter().filter(|h| h.ended.is_none()).collect())
}

/// Copies what `old` says for every hold that it is under, before it changes to `new` or goes.
pub(crate) fn before<R: Record>(tx: &mut Tx, old: &R, new: Option<&R>) -> Result<(), Fault> {
    if [Hold::TABLE, Kept::TABLE].contains(&R::TABLE) {
        return Ok(());
    }
    // Most changes only move things on, such as a counter. Those are looked at only if someone
    // wrote what is in the record.
    if new.is_some() && old.origins().is_empty() {
        return Ok(());
    }
    let holds = standing(tx.state)?;
    if holds.is_empty() {
        return Ok(());
    }
    let place = old.scope();
    let content = serde_json::to_value(old)?;
    let change = match new {
        None => Change::Removed,
        Some(new) if lost(&content, &serde_json::to_value(new)?) => Change::Lost,
        Some(_) => Change::Added,
    };
    let private_to_one = place.0.starts_with("member:");
    for h in holds {
        let (on, theirs, there) = match &h.on {
            Whose::Member(m) => (On::Person, is_by(&content, m), false),
            Whose::Place(p) => (On::Place, false, *p == place),
        };
        if !keeps(on, Old { theirs, there, private_to_one }, change) {
            continue;
        }
        let mut bytes = primary::<R>(&old.key());
        bytes.extend(serde_json::to_vec(&content)?);
        let kept = Kept {
            hold: h.id,
            hash: sha256_hex(&bytes)[..32].to_owned(),
            kind: R::TABLE.to_owned(),
            place: place.clone(),
            at: tx.now(),
            removed: change == Change::Removed,
            content: content.clone(),
        };
        tx.as_system("a hold keeps it, whoever deletes it", |tx| tx.put(&kept))?;
    }
    Ok(())
}

impl View<'_> {
    /// Whether anything is under a legal hold, so that the organization cannot be erased.
    pub fn is_held(&self) -> Result<bool, Fault> {
        Ok(!standing(self.state)?.is_empty())
    }
}
