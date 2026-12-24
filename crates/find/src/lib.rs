//! One search over everything (NAV-5).
//!
//! A follower of the log keeps an [`Index`] of all that can be found. `crates/app` says what there
//! is to find ([`Sources`]), so no area knows of this one. What the index names is read again as
//! whoever asks before it is shown.

pub mod ask;
pub mod follow;
pub mod index;
pub mod ops;
pub mod suggest;
pub mod think;
pub mod trace;
pub mod wish;
pub mod words;

pub use index::{Entry, Hit, Index, Wanted};

use kernel::tx::Happened;
use kernel::*;
use std::sync::Arc;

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
    /// Whether it is still going on. Nothing for what never ends.
    pub open: Option<bool>,
    /// When it last changed.
    pub at: u64,
}

/// What there is to find. `crates/app` fills it in.
pub struct Sources {
    /// The kinds of things, as in the first part of their names, and what people call them.
    pub kinds: &'static [&'static str],
    /// The things that an event is about or changes.
    pub touched: fn(&Happened) -> Vec<String>,
    /// One of them, for whoever asks. Nothing if it is gone or they cannot see it.
    pub thing: fn(&View, &str) -> Result<Option<Thing>, Fault>,
}

/// The index of this server, as a service of the engine.
pub struct Indexed(pub Arc<dyn Index>);

pub fn register(r: Registry) -> Registry {
    r.query::<ops::Find>()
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
