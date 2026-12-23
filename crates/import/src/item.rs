//! What other services have, in words that fit all of them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ImportedWhat")]
pub enum What {
    Ticket,
    Comment,
    Link,
}
impl What {
    /// What has to be there before it. Lower ones are written first.
    pub fn phase(self) -> u8 {
        match self {
            What::Ticket => 1,
            What::Comment => 2,
            What::Link => 3,
        }
    }
    pub const PHASES: u8 = 4;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// Never changes there and is different for everything in one import, such as `bd-12`.
    pub key: String,
    /// Where to look at it, if it has an address.
    #[serde(default)]
    pub url: Option<String>,
    /// The [`Person`] who wrote it.
    #[serde(default)]
    pub by: Option<String>,
    /// When they did. Milliseconds since 1970.
    pub at: u64,
    /// What its text calls other items, and which those are. The text then links to them here.
    #[serde(default)]
    pub mentions: Vec<(String, String)>,
    pub data: Data,
}
impl Item {
    pub fn what(&self) -> What {
        match self.data {
            Data::Ticket(_) => What::Ticket,
            Data::Comment { .. } => What::Comment,
            Data::Link { .. } => What::Link,
        }
    }
    /// What to call it in a list.
    pub fn title(&self) -> String {
        let t = match &self.data {
            Data::Ticket(t) => t.title.clone(),
            Data::Comment { on, text } => format!("{on}: {text}"),
            Data::Link { from, to, kind } => format!("{from} {} {to}", kind.words()),
        };
        let line = t.lines().next().unwrap_or_default();
        line.chars().take(200).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Data {
    Ticket(Box<Ticket>),
    Comment {
        /// The ticket.
        on: String,
        text: String,
    },
    Link {
        from: String,
        to: String,
        kind: Link,
    },
}

/// How far along a ticket is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Triage,
    Backlog,
    #[default]
    NotStarted,
    InProgress,
    InReview,
    Done,
    Cancelled,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ticket {
    pub title: String,
    pub description: String,
    pub criteria: Vec<String>,
    pub kind: String,
    pub stage: Stage,
    /// What the stage is called there, if that says more than the stage does.
    pub status: Option<String>,
    /// 0 is the most urgent and 4 the least.
    pub priority: u8,
    pub assignee: Option<String>,
    pub labels: Vec<String>,
    pub estimate: Option<u32>,
    /// `2026-12-24`.
    pub start: Option<String>,
    pub due: Option<String>,
    pub put_off: Option<u64>,
    pub reason: Option<String>,
    pub closed_at: Option<u64>,
}

/// `from … to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    BlockedBy,
    ChildOf,
    RelatedTo,
    FoundWhile,
    Replaces,
    DuplicateOf,
}
impl Link {
    pub fn words(self) -> &'static str {
        match self {
            Link::BlockedBy => "is blocked by",
            Link::ChildOf => "is a part of",
            Link::RelatedTo => "is related to",
            Link::FoundWhile => "was found while working on",
            Link::Replaces => "replaces",
            Link::DuplicateOf => "is a duplicate of",
        }
    }
}

/// Someone there, who may be a member here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    /// Different for everyone in all of the service, such as `github:ada`.
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
}

/// Something that cannot come along, or not all of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NotImported")]
pub struct Missed {
    /// What it is called there.
    pub key: String,
    /// The part of it, if the rest is imported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    pub why: String,
    /// What to do about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<String>,
}

/// Some of what is there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    pub items: Vec<Item>,
    pub people: Vec<Person>,
    pub missed: Vec<Missed>,
    /// Where to go on reading. Nothing if this was the end.
    pub next: Option<String>,
}
