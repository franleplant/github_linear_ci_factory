//! Finding a conversation and who may do what in it.

use crate::model::*;
use crate::objects::Objects;
use kernel::op::RefusalCode;
use kernel::*;
use rules::chat;

/// A conversation as someone may use it.
pub struct Spot {
    pub id: String,
    pub place: Scope,
    /// The channel whose settings apply, unless it is about an object.
    pub channel: Option<Channel>,
    /// For a thread, the message it is under, if that is still kept.
    pub root: Option<Message>,
    /// The level needed to write here. Commenting on an object needs only read (ACC-13).
    pub needs: Level,
}
impl Spot {
    pub fn is_thread(&self) -> bool {
        self.id.starts_with("thread:")
    }
}

/// The member who is acting. Refused for someone who has not signed in.
pub fn me(v: &View) -> Result<String, Fault> {
    let id = &v.actor().member;
    if id.is_empty() {
        return Err(Fault::refuse(RefusalCode::SignIn, "Sign in to do this."));
    }
    Ok(id.clone())
}

pub fn message_by_id(v: &View, id: &str) -> Result<Option<Message>, Fault> {
    Ok(v.by::<Message>("id", &(id,), None, 1)?.items.into_iter().next())
}

fn missing() -> Fault {
    Fault::not_found("such conversation")
}
/// The same for one that is not there and one that is not shown. A name of another form was never one.
fn no_such(id: &str) -> Fault {
    if id.contains(':') {
        return missing();
    }
    Fault::invalid(
        "This does not name a conversation. Write what it is and its id, such as channel:ID, thread:MESSAGE, ticket:ID or pull:ID. chat.channels lists the channels, and chat.open_direct answers with the one to someone.",
    )
}

/// The conversation called `id`, if `who` can read it.
pub fn spot<O: Objects>(v: &View, who: &Actor, id: &str) -> Result<Spot, Fault> {
    let found = v.as_system("access is checked just below, for whoever is acting", |v| find::<O>(v, id))?;
    let s = found.ok_or_else(|| no_such(id))?;
    if v.level_for(who, &s.place)? < Level::Read {
        return Err(missing());
    }
    // A thread outlives the message it is under for as long as it has replies.
    if let (true, None, Some(c)) = (s.is_thread(), &s.root, &s.channel)
        && !is_kept_at(v, c, crate::reading::line(v, &s.id)?.map_or(0, |l| l.last_at))?
    {
        return Err(missing());
    }
    Ok(s)
}

pub fn find<O: Objects>(v: &View, id: &str) -> Result<Option<Spot>, Fault> {
    let (kind, key) = id.split_once(':').unwrap_or_default();
    match kind {
        "channel" => Ok(v.get::<Channel>(&key.to_owned())?.map(|c| Spot {
            id: id.to_owned(),
            place: c.place(),
            channel: Some(c),
            root: None,
            needs: Level::Write,
        })),
        "thread" => {
            let root = message_by_id(v, key)?;
            let root = root.map(|m| Ok::<_, Fault>(is_kept(v, &m)?.then_some(m))).transpose()?.flatten();
            let Some(root) = root else {
                let Some(line) = crate::reading::line(v, id)? else { return Ok(None) };
                let above = line.channel.map(|c| format!("channel:{c}"));
                let Some(above) = above.map(|c| find::<O>(v, &c)).transpose()?.flatten() else { return Ok(None) };
                return Ok(Some(Spot { id: id.to_owned(), ..above }));
            };
            if let Some(object) = &root.shows {
                return find::<O>(v, object);
            }
            if root.is_in_thread() {
                // A thread has no threads: replies to a reply go where it is.
                return find::<O>(v, &root.conversation);
            }
            let Some(above) = find::<O>(v, &root.conversation)? else { return Ok(None) };
            Ok(Some(Spot { id: id.to_owned(), root: Some(root), ..above }))
        }
        _ => Ok(O::place(v, id)?.map(|place| Spot {
            id: id.to_owned(),
            place,
            channel: None,
            root: None,
            needs: Level::Read,
        })),
    }
}

/// Refuses unless `who` has this level where the conversation is.
pub fn needs(v: &View, who: &Actor, place: &Scope, level: Level) -> Result<(), Fault> {
    let has = v.level_for(who, place)?;
    if has >= level {
        return Ok(());
    }
    if who.member.is_empty() {
        return Err(Fault::refuse(RefusalCode::SignIn, "Sign in to do this."));
    }
    if has == Level::None {
        return Err(missing());
    }
    let word = match level {
        Level::Manage => "manage",
        _ => "write",
    };
    Err(Fault::refuse(
        RefusalCode::Forbidden,
        format!(
            "This needs {word} access here. In a public channel, joining it gives you write access. Otherwise, ask someone who manages it."
        ),
    ))
}

/// Refuses where order was called for (ADM-13).
pub fn may_go_on(v: &View, who: &Actor, s: &Spot) -> Result<(), Fault> {
    // A thread is locked with the conversation it is in.
    let above = s.root.as_ref().map_or(s.id.as_str(), |m| m.conversation.as_str());
    v.may_speak(who, &s.place, &[&s.id, above])
}

/// Refuses unless `who` can write here now.
pub fn may_write(v: &View, who: &Actor, s: &Spot) -> Result<(), Fault> {
    needs(v, who, &s.place, s.needs)?;
    may_go_on(v, who, s)?;
    if s.channel.as_ref().is_some_and(|c| c.over) {
        return Err(Fault::conflict(
            "Someone else answers for an agent in this conversation now, and may not read what was said here. Open a direct message with the same members to go on.",
        ));
    }
    if s.channel.as_ref().is_some_and(|c| c.archived) {
        return Err(Fault::conflict(
            "This channel is archived, so nothing can be added to it. Someone who manages it can open it again.",
        ));
    }
    Ok(())
}

pub(crate) fn setting(all: &Retention, kind: ChannelKind) -> Option<u32> {
    match kind {
        ChannelKind::Public => all.public,
        ChannelKind::Private => all.private,
        ChannelKind::Direct => all.direct,
    }
}
pub(crate) fn settings(v: &View) -> Result<Retention, Fault> {
    let found = v.as_system("the setting applies to everyone, including guests", |v| v.get::<Retention>(&()))?;
    Ok(found.unwrap_or_default())
}

/// How many days messages stay in a channel: the shortest of the settings that apply (CHAT-15).
pub fn days(v: &View, c: &Channel) -> Result<Option<u32>, Fault> {
    Ok(chat::shortest(&[setting(&settings(v)?, c.kind), c.keep_days, c.partner_days]))
}

/// Whether something said in a channel at `at` is still there. Past its time it counts as gone at
/// once, whether or not it has been removed yet, and it does not come back when the time is made
/// longer.
pub fn is_kept_at(v: &View, c: &Channel, at: u64) -> Result<bool, Fault> {
    if !chat::is_kept(at, v.now(), days(v, c)?) {
        return Ok(false);
    }
    for name in [c.kind.setting(), &c.id] {
        let gone = v.as_system("deciding what is still there", |v| v.get::<Cleared>(&name.to_owned()))?;
        if gone.is_some_and(|g| at <= g.upto) {
            return Ok(false);
        }
    }
    was_here(v, c, at)
}
/// Whether the actor could already read a conversation at that time. This only differs for those
/// who joined a team that answers for an agent in it.
pub fn was_here(v: &View, c: &Channel, at: u64) -> Result<bool, Fault> {
    if c.sponsors.is_empty() {
        return Ok(true);
    }
    let key = (c.id.clone(), v.actor().member.clone());
    let arrived = v.as_system("deciding what they may see", |v| v.get::<Arrived>(&key))?;
    if v.actor().audience.as_ref() == Some(&c.place()) && at <= all_here_since(v, c)? {
        return Ok(false);
    }
    Ok(arrived.is_none_or(|a| at > a.at))
}
/// Since when everyone who reads a conversation now could read it. An agent that answers there says
/// nothing from before (CHAT-8).
pub fn all_here_since(v: &View, c: &Channel) -> Result<u64, Fault> {
    let all = v.as_system("deciding what an answer may say", |v| v.list::<Arrived>(&(&c.id,), None, usize::MAX))?;
    Ok(all.items.into_iter().map(|a| a.at).max().unwrap_or(0))
}
/// A decision that the actor can read.
pub fn decision(v: &View, id: &str) -> Result<Option<Decision>, Fault> {
    let Some(d) = v.get::<Decision>(&id.to_owned())? else { return Ok(None) };
    Ok(reads(v, &d)?.then(|| d.at(v.now())))
}
/// Whether a decision was asked for while the actor could read the place.
pub fn reads(v: &View, d: &Decision) -> Result<bool, Fault> {
    let Some(id) = d.place.0.strip_prefix("channel:") else { return Ok(true) };
    let c = v.as_system("deciding what they may see", |v| v.get::<Channel>(&id.to_owned()))?;
    c.map_or(Ok(true), |c| was_here(v, &c, d.asked_at))
}
/// Notes what a setting has made go, before the setting changes.
pub fn clear(tx: &mut Tx, setting: &str, days: Option<u32>) -> Result<(), Fault> {
    let Some(upto) = days.and_then(|d| tx.now().checked_sub(u64::from(d) * chat::DAY)) else { return Ok(()) };
    let old = tx.as_system("deciding what is still there", |tx| tx.get::<Cleared>(&setting.to_owned()))?;
    let upto = old.map_or(upto, |o| o.upto.max(upto));
    save(tx, &Cleared { setting: setting.to_owned(), upto })
}
pub fn is_kept(v: &View, m: &Message) -> Result<bool, Fault> {
    let Some(id) = &m.channel else { return Ok(true) };
    match v.as_system("deciding how long it is kept", |v| v.get::<Channel>(id))? {
        Some(c) => is_kept_at(v, &c, m.at),
        None => Ok(false),
    }
}
/// The number of the first message of a conversation that is still kept, or one after the last.
pub fn first_kept(v: &View, c: &Conversation) -> Result<u64, Fault> {
    first(v, c, |m| Ok(!is_kept(v, m)?))
}
/// The number of the first message written at a time or later, or one after the last.
pub fn first_since(v: &View, c: &Conversation, time: u64) -> Result<u64, Fault> {
    first(v, c, |m| Ok(m.at < time))
}
/// The first message that is there and not `before`, which holds for earlier ones if for a later.
fn first(v: &View, c: &Conversation, before: impl Fn(&Message) -> Result<bool, Fault>) -> Result<u64, Fault> {
    let gone = |n: u64| -> Result<bool, Fault> {
        let key = (c.id.clone(), (n - 1) / BLOCK, n);
        let m = v.as_system("the caller checked the conversation", |v| v.get::<Message>(&key))?;
        Ok(match m {
            Some(m) => before(&m)?,
            None => true,
        })
    };
    // Mostly nothing has gone since it was last cleaned up. Otherwise, half of them can be left out
    // at each step.
    let (mut low, mut high) = (c.first, c.last + 1);
    if low >= high || !gone(low)? {
        return Ok(low);
    }
    while low + 1 < high {
        let middle = low + (high - low) / 2;
        if gone(middle)? { low = middle } else { high = middle }
    }
    Ok(high)
}

/// A message that the actor can read, if it is still kept.
pub fn message(v: &View, id: &str) -> Result<Message, Fault> {
    let gone = || Fault::not_found("such message");
    let m = message_by_id(v, id)?.ok_or_else(gone)?;
    if is_kept(v, &m)? { Ok(m) } else { Err(gone()) }
}

/// Saves what the actor may add, change or remove because of a check made by the caller: their own
/// message with only read access to the object, or their own place in a channel.
pub fn save<R: Record>(tx: &mut Tx, r: &R) -> Result<(), Fault> {
    tx.as_system("the caller checked that this may be changed", |tx| tx.put(r))
}
pub fn drop<R: Record>(tx: &mut Tx, r: &R) -> Result<(), Fault> {
    tx.as_system("the caller checked that this may be removed", |tx| tx.remove(r))
}
/// Reads the actor's own records. An agent's sponsor has no part in them, so the ordinary check,
/// which includes the sponsor, does not fit.
pub fn own<R: Record>(v: &View, key: &R::Key) -> Result<Option<R>, Fault> {
    let mine = Scope::member(&v.actor().member);
    let found = v.as_system("only the actor's own, checked below", |v| v.get::<R>(key))?;
    Ok(found.filter(|r| r.scope() == mine))
}
