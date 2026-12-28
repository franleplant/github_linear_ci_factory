//! One search over everything (NAV-5).
//!
//! A follower of the log keeps an [`Index`] of all that can be found. `crates/app` says what there
//! is to find ([`Sources`]), so no area knows of this one. What the index names is read again as
//! whoever asks before it is shown.

pub mod ask;
pub mod follow;
pub mod index;
pub mod known;
pub mod ops;
pub mod origin;
pub mod suggest;
pub mod think;
pub mod trace;
pub mod wish;
pub mod words;

pub use index::{Entry, Hit, Index, Wanted};

use kernel::tx::Happened;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How something stands: still open, or how it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ThingStands")]
pub enum Stands {
    Open,
    Merged,
    Closed,
    Done,
    Cancelled,
    /// There is another one for the same.
    Duplicate,
    Answered,
    Expired,
    Withdrawn,
    Refused,
    Succeeded,
    Failed,
    Live,
    Replaced,
    RolledBack,
    Archived,
    /// A document that a person said is right, and that nobody changed since.
    Checked,
}
impl Stands {
    /// In words, for a model.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Stands::Open => "still open",
            Stands::Merged => "merged",
            Stands::Closed => "closed",
            Stands::Done => "done",
            Stands::Cancelled => "cancelled",
            Stands::Duplicate => "closed as a duplicate",
            Stands::Answered => "answered",
            Stands::Expired => "ended without an answer",
            Stands::Withdrawn => "withdrawn",
            Stands::Refused => "refused",
            Stands::Succeeded => "succeeded",
            Stands::Failed => "failed",
            Stands::Live => "live",
            Stands::Replaced => "replaced by a later one",
            Stands::RolledBack => "rolled back",
            Stands::Archived => "archived",
            Stands::Checked => "a person said that it is right as it is",
        }
    }
}

/// Something that can be found, as it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub title: String,
    /// Everything written in it. Parts have a line between them.
    pub text: String,
    /// Where it can be read.
    pub place: Scope,
    /// Members who made it or work on it.
    pub who: Vec<String>,
    /// Whether it is still going on, or how it ended. Nothing for what never ends.
    pub stands: Option<Stands>,
    /// When it last changed.
    pub at: u64,
}

impl Thing {
    pub fn is_open(&self) -> Option<bool> {
        self.stands.map(|s| matches!(s, Stands::Open | Stands::Checked))
    }
}

/// What there is to find. `crates/app` fills it in.
pub struct Sources {
    /// The kinds of things, as in the first part of their names, and what people call them.
    pub kinds: &'static [&'static str],
    /// The things that an event is about or changes.
    pub touched: fn(&Happened) -> Vec<String>,
    /// One of them, for whoever asks. Nothing if it is gone or they cannot see it.
    pub thing: fn(&View, &str) -> Result<Option<Thing>, Fault>,
    /// What is written in one of them, by whom and when, for whoever asks.
    pub wrote: fn(&View, &str) -> Result<Vec<Wrote>, Fault>,
    /// What a question asks, and who asked it. Nothing for what is no question.
    pub question: fn(&View, &str) -> Result<Option<Asked>, Fault>,
}

/// One text in something, from one hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Wrote {
    pub text: String,
    /// The member. Empty if nobody is known to have written it.
    pub by: String,
    pub at: u64,
    /// It was or may have been changed since then, so part of it can be newer, and from someone else.
    pub changed: bool,
}

/// A question that someone was asked.
pub struct Asked {
    pub text: String,
    /// The member who asked.
    pub by: String,
}

/// The index of this server, as a service of the engine.
pub struct Indexed(pub Arc<dyn Index>);

pub fn register(r: Registry) -> Registry {
    r.query::<ops::Find>()
        .query::<known::Known>()
        .query::<origin::Origins>()
        .query::<trace::Show>()
        .query::<wish::Show>()
        .query::<wish::FindAstray>()
        .command::<wish::Want>()
        .event::<wish::WantedNow>()
        .command::<ask::Ask>()
        .query::<ask::Read>()
        .query::<ask::List>()
        .command::<suggest::Suggest>()
        .query::<suggest::Read>()
        .event::<ask::Asked>()
        .event::<ask::Went>()
        .event::<suggest::Told>()
        .event::<suggest::Suggested>()
        .reaction(suggest::agreed)
        .effect(ask::ASK, |_, _, _| Ok(()))
        .effect(suggest::SUGGEST, |_, _, _| Ok(()))
        .timer(ask::FORGET, ask::forget)
        .timer(suggest::FORGET, suggest::forget)
        .worker("search", follow::work)
        .worker("answers", ask::work)
        .worker("suggestions", suggest::work)
}
