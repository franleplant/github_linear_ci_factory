//! Finding messages (CHAT-12). Every word of a message is in an index, kept in the same commit, so
//! a message can be found as soon as it is sent.

use crate::model::*;
use crate::objects::Objects;
use crate::reading::{Found, found, operation};
use crate::spot::{self, me};
use crate::text::words;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::marker::PhantomData;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Has {
    File,
    /// A link to an object, such as a ticket.
    Link,
    Decision,
    Reaction,
}
operation!(Search: SearchIn => Page<Found>, "chat.search", "Search messages", "Messages you can read that have all of the words, newest first. Narrow it down by who wrote them, where, when, and what they have attached.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SearchIn {
    #[serde(default)]
    pub text: String,
    /// The member who wrote it.
    #[serde(default)]
    pub by: Option<String>,
    /// The channel it is in, threads included.
    #[serde(default)]
    pub channel: Option<String>,
    /// Written at or after this time. Milliseconds since 1970.
    #[serde(default)]
    pub from: Option<u64>,
    /// Written before this time.
    #[serde(default)]
    pub to: Option<u64>,
    #[serde(default)]
    pub has: Option<Has>,
    #[serde(default)]
    pub after: Option<String>,
}
impl<O: Objects> Query for Search<O> {
    fn run(v: &View, i: SearchIn) -> Result<Page<Found>, Fault> {
        const PAGE: usize = 30;
        /// How many messages one request looks at. A rare combination takes several requests,
        /// each of which is quick.
        const LOOK: usize = 1000;
        me(v)?;
        let wanted = words(&i.text);
        if i.text.trim().is_empty() && i.by.is_none() && i.channel.is_none() && i.has != Some(Has::File) {
            return Err(Fault::invalid(
                "Say what to look for: a word, who wrote it, a channel, or messages with files.",
            ));
        }
        if wanted.is_empty() && !i.text.trim().is_empty() {
            return Err(Fault::invalid("Look for at least one letter or digit."));
        }
        // The longest word is usually the rarest.
        let rarest = wanted.iter().max_by_key(|w| w.len());
        let place = i.channel.as_ref().map(|c| Scope::channel(c));
        let mut after = i.after;
        let mut items = Vec::new();
        for _ in 0..LOOK / PAGE {
            let more = after.as_deref();
            let page = match (rarest, &i.by, &place) {
                (Some(w), ..) => v.by::<Message>("word", &(w,), more, PAGE)?,
                (None, Some(by), _) => v.by::<Message>("by", &(by,), more, PAGE)?,
                (None, None, Some(p)) => v.by::<Message>("in", &(&p.0,), more, PAGE)?,
                (None, None, None) => v.by::<Message>("files", &(), more, PAGE)?,
            };
            after = page.next;
            for m in page.items {
                if i.from.is_some_and(|f| m.at < f) {
                    // They only get older from here.
                    return Ok(Page { items, next: None });
                }
                let fits = i.to.is_none_or(|t| m.at < t)
                    && i.by.as_ref().is_none_or(|b| m.by == *b)
                    && place.as_ref().is_none_or(|p| m.place == *p)
                    && match i.has {
                        None => true,
                        Some(Has::File) => !m.files.is_empty(),
                        Some(Has::Link) => !m.objects.is_empty(),
                        Some(Has::Decision) => m.decision.is_some(),
                        Some(Has::Reaction) => !v.list::<Reaction>(&(&m.id,), None, 1)?.items.is_empty(),
                    }
                    && (wanted.len() < 2 || wanted.is_subset(&words(&m.text)))
                    && spot::is_kept(v, &m)?;
                if fits {
                    items.push(found::<O>(v, m)?);
                }
            }
            if items.len() >= PAGE || after.is_none() {
                break;
            }
        }
        Ok(Page { items, next: after })
    }
}

operation!(Linked: LinkedIn => Page<Found>, "chat.linked", "Mentioned in", "Messages you can read that link to an object, show its discussion, or that it was made from, newest first.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LinkedIn {
    /// Such as `ticket:k3f9`.
    pub object: String,
    #[serde(default)]
    pub after: Option<String>,
}
impl<O: Objects> Query for Linked<O> {
    fn run(v: &View, i: LinkedIn) -> Result<Page<Found>, Fault> {
        me(v)?;
        let page = v.by::<Message>("object", &(&i.object,), i.after.as_deref(), 30)?;
        let mut items = Vec::new();
        for m in page.items {
            if spot::is_kept(v, &m)? {
                items.push(found::<O>(v, m)?);
            }
        }
        Ok(Page { items, next: page.next })
    }
}
