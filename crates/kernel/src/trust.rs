//! Where content came from, and whether it may be relied on (ACC-14).
//!
//! A record that holds content keeps an [`Origin`] beside it and lists it in
//! [`Record::origins`]. The kernel then marks any run that reads it while it is untrusted, and
//! whatever that run writes from then on is untrusted too, without the area doing anything.

use crate::access::Scope;
use crate::record::Record;
use rules::access::Level;
use rules::trust as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Why content is untrusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Untrusted {
    /// Its author cannot write to the place it is in.
    Author,
    /// A run wrote it after reading or executing untrusted content.
    Run,
    /// It came from a web page, or an outside service or tool.
    Outside,
}
impl From<rule::Untrusted> for Untrusted {
    fn from(u: rule::Untrusted) -> Self {
        match u {
            rule::Untrusted::Author => Untrusted::Author,
            rule::Untrusted::Run => Untrusted::Run,
            rule::Untrusted::Outside => Untrusted::Outside,
        }
    }
}
impl From<Untrusted> for rule::Untrusted {
    fn from(u: Untrusted) -> Self {
        match u {
            Untrusted::Author => rule::Untrusted::Author,
            Untrusted::Run => rule::Untrusted::Run,
            Untrusted::Outside => rule::Untrusted::Outside,
        }
    }
}

/// Where one piece of content came from. Made by [`crate::Tx::origin`], and kept beside the content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Origin {
    /// Identifies the exact content, which is what someone accepts.
    pub hash: String,
    /// Absent when it was trusted from the start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub untrusted: Option<Untrusted>,
}

/// How exact content came to be accepted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// A person accepted it directly.
    Directly,
    /// A person approved the pull request that contains it.
    Review { pull: String },
    /// A policy for unattended merging did.
    Policy { set_by: String },
    /// An administrator accepted an import that contains it.
    Import { import: String },
}

/// Exact content that was accepted at one place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Acceptance {
    pub place: Scope,
    pub hash: String,
    /// The person who accepted it, or who set the policy that did.
    pub by: String,
    pub at: u64,
    pub how: How,
}
impl Record for Acceptance {
    const TABLE: &'static str = "acceptance";
    const WRITE: Level = Level::Write;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.place.0.clone(), self.hash.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}
