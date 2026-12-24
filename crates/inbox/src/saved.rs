//! Saving something for later, with a note, and being reminded of it (NAV-16). A reminder arrives in
//! the inbox as everything else does, and by the ways chosen there.

use crate::model::{Why, operation, subject};
use crate::ops::me;
use crate::sort::Sources;
use crate::tell;
use kernel::record::index;
use kernel::tx::{Happened, Page};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Rings when someone asked to be reminded of something.
pub const REMIND: &str = "inbox.remind";
const YEARS: u64 = 5 * 366 * 24 * 60 * 60_000;

/// What has to happen to a saved thing for a reminder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RemindWhen {
    /// Anything that someone else does to it, such as an answer to a message.
    Changes,
    /// It is over: merged, done, decided, or closed in any other way.
    Over,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Saved {
    pub member: String,
    /// The object, such as `pull:12` or `message:k3f9`.
    pub about: String,
    pub note: String,
    pub at: u64,
    /// The position of the log then, because only what happens later counts.
    pub seq: u64,
    pub remind_at: Option<u64>,
    pub remind_when: Option<RemindWhen>,
    /// When the last reminder came.
    pub reminded: Option<u64>,
}
impl Record for Saved {
    const TABLE: &'static str = "inbox_saved";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.about.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("saved", (&self.member, u64::MAX - self.at))];
        if self.remind_when.is_some() {
            all.push(index("waits", (&self.about, &self.member)));
        }
        all
    }
}

/// What something is called, if whoever asks can read it and it is still there.
fn title(v: &View, about: &str) -> Result<Option<String>, Fault> {
    match v.place_of(about)? {
        Some(_) => (v.service::<Sources>()?.title)(v, about),
        None => Ok(None),
    }
}

/// Reminds whoever waits for something to happen to what this event is about.
pub(crate) fn happened(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    // An answer to a message is an event of the thread below it.
    let answered = h.event.data["conversation"].as_str().and_then(|c| c.strip_prefix("thread:"));
    let answered = answered.filter(|_| h.event.kind == "message.posted").map(|m| format!("message:{m}"));
    for about in std::iter::once(h.event.subject.clone()).chain(answered) {
        for s in tx.by::<Saved>("waits", &(&about,), None, usize::MAX)?.items {
            if h.seq <= s.seq {
                continue;
            }
            let what = match s.remind_when {
                Some(RemindWhen::Changes) if h.actor.member != s.member => {
                    "Something happened to this, and you asked to be reminded then."
                }
                Some(RemindWhen::Over) if (tx.service::<Sources>()?.is_over)(tx, &about)? => {
                    "This is over now, and you asked to be reminded then."
                }
                _ => continue,
            };
            remind(tx, Saved { remind_when: None, ..s }, what)?;
        }
    }
    Ok(())
}
/// The time that someone chose has come.
pub fn ring(tx: &mut Tx, which: &Value) -> Result<(), Fault> {
    let text = |k: &str| which[k].as_str().unwrap_or_default().to_owned();
    let found = tx.get::<Saved>(&(text("member"), text("about")))?;
    // They may have chosen another time since.
    match found.filter(|s| s.remind_at.is_some() && s.remind_at == which["at"].as_u64()) {
        Some(s) => remind(tx, Saved { remind_at: None, ..s }, "You asked to be reminded of this now."),
        None => Ok(()),
    }
}
fn remind(tx: &mut Tx, mut s: Saved, what: &str) -> Result<(), Fault> {
    s.reminded = Some(tx.now());
    tx.put(&s)?;
    tell::remind(tx, &s.member, &s.about, Why::Reminded, what)
}

/// Something you saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SavedThing {
    /// The object, such as `pull:12`.
    pub about: String,
    /// What it is called now. Absent if it is gone or you can no longer read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Your own note.
    pub note: String,
    /// Milliseconds since 1970, as the times below.
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind_when: Option<RemindWhen>,
    /// When you were last reminded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reminded: Option<u64>,
}
fn shown(v: &View, s: Saved) -> Result<SavedThing, Fault> {
    let Saved { about, note, at, remind_at, remind_when, reminded, .. } = s;
    Ok(SavedThing { title: title(v, &about)?, about, note, at, remind_at, remind_when, reminded })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SavedIn {
    /// Only this object, such as `pull:12`.
    #[serde(default)]
    pub about: Option<String>,
    /// `next` from the page before.
    #[serde(default)]
    pub after: Option<String>,
}
operation!(List: SavedIn => Page<SavedThing>, "inbox.saved", "Saved", "What you saved for later, newest first, with your notes and when you will be reminded.");
impl Query for List {
    fn run(v: &View, i: SavedIn) -> Result<Page<SavedThing>, Fault> {
        let me = me(v)?;
        let page = match i.about {
            Some(a) => Page { items: v.get::<Saved>(&(me, a))?.into_iter().collect(), next: None },
            None => v.by::<Saved>("saved", &(&me,), i.after.as_deref(), 50)?,
        };
        let items = page.items.into_iter().map(|s| shown(v, s)).collect::<Result<_, _>>()?;
        Ok(Page { items, next: page.next })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SaveIn {
    /// Any object, such as `ticket:k3f9`, `pull:12` or `message:k3f9`.
    pub about: String,
    /// For yourself. Nobody else sees it.
    #[serde(default)]
    pub note: String,
    /// Remind me then, in milliseconds since 1970.
    #[serde(default)]
    pub remind_at: Option<u64>,
    /// Remind me when this happens. With `remind_at` too, both remind you.
    #[serde(default)]
    pub remind_when: Option<RemindWhen>,
}
operation!(Save: SaveIn => SavedThing, "inbox.save", "Save for later", "Keeps any object or message for later, with a note that only you see. Reminds you of it in your inbox at a time, when anything happens to it, or when it is over. Saving it again replaces the note and the reminder.");
impl Command for Save {
    fn run(tx: &mut Tx, i: SaveIn) -> Result<SavedThing, Fault> {
        let me = me(tx)?;
        let note = i.note.trim().to_owned();
        if note.chars().count() > 1000 {
            return Err(Fault::invalid("A note has at most 1000 characters."));
        }
        let now = tx.now();
        if i.remind_at.is_some_and(|at| at <= now || at - now > YEARS) {
            return Err(Fault::invalid("Choose a time that is still to come, within five years."));
        }
        if title(tx, &i.about)?.is_none() {
            return Err(Fault::not_found("such object"));
        }
        if i.remind_when == Some(RemindWhen::Over) && (tx.service::<Sources>()?.is_over)(tx, &i.about)? {
            return Err(Fault::conflict("This is over already. Choose a time, or be reminded when anything happens."));
        }
        let old = tx.get::<Saved>(&(me.clone(), i.about.clone()))?;
        let s = Saved {
            member: me.clone(),
            about: i.about,
            note,
            at: old.as_ref().map_or(now, |o| o.at),
            seq: tx.seq(),
            remind_at: i.remind_at,
            remind_when: i.remind_when,
            reminded: old.and_then(|o| o.reminded),
        };
        tx.put(&s)?;
        if let Some(at) = s.remind_at {
            tx.at(REMIND, &s.scope(), json!({ "member": me, "about": s.about, "at": at }), at)?;
        }
        tx.emit(&s.scope(), &subject(&me), &crate::model::SavedChanged { member: me.clone() })?;
        shown(tx, s)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UnsaveIn {
    /// The object, such as `pull:12`.
    pub about: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Unsaved {
    pub about: String,
}
operation!(Unsave: UnsaveIn => Unsaved, "inbox.unsave", "Do not keep", "Takes something off what you saved, with its note and its reminder.");
impl Command for Unsave {
    fn run(tx: &mut Tx, i: UnsaveIn) -> Result<Unsaved, Fault> {
        let me = me(tx)?;
        let s = tx
            .get::<Saved>(&(me.clone(), i.about))?
            .ok_or_else(|| Fault::not_found("such thing among what you saved"))?;
        tx.remove(&s)?;
        tx.emit(&s.scope(), &subject(&me), &crate::model::SavedChanged { member: me.clone() })?;
        Ok(Unsaved { about: s.about })
    }
}
