//! Reading: conversations, what changed, what is unread, and catching up.

use crate::channels::{mine, name_for};
use crate::model::*;
use crate::objects::{Card, Objects};
use crate::spot::{self, Spot, me, own};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

pub fn line(v: &View, id: &str) -> Result<Option<Conversation>, Fault> {
    v.as_system("the caller checked the conversation", |v| v.get::<Conversation>(&id.to_owned()))
}

/// Who wrote something, for readers who may not see the list of members, such as guests.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Writer {
    pub id: String,
    pub name: String,
    pub kind: MemberKind,
}
pub fn author(v: &View, id: &str) -> Result<Writer, Fault> {
    let m = v.as_system("whoever reads a message sees who wrote it", |v| v.get::<Member>(&id.to_owned()))?;
    Ok(match m {
        Some(m) => Writer { id: m.id, name: m.name, kind: m.kind },
        None => Writer { id: id.to_owned(), name: "Plumbline".into(), kind: MemberKind::Agent },
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Reacted {
    pub emoji: String,
    pub count: u64,
    /// Whether you are one of them.
    pub mine: bool,
    /// The first few, by name.
    pub names: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ThreadInfo {
    /// Read it with `chat.read`.
    pub conversation: String,
    pub replies: u64,
    pub last_at: u64,
    pub lately: Vec<Writer>,
}
/// A file on a message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Attached {
    pub id: String,
    pub name: String,
    /// Such as `image/png`.
    pub media: String,
    pub size: u64,
}
/// A message as one reader sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MessageShown")]
pub struct Shown {
    #[serde(flatten)]
    pub message: Message,
    pub author: Writer,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attached: Vec<Attached>,
    /// The name of the program that posted it for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_name: Option<String>,
    pub reactions: Vec<Reacted>,
    pub thread: Option<ThreadInfo>,
    /// For a message that shows an object's discussion which you cannot read: only that there is
    /// a private conversation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// The message in a thread that this repeats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<Box<Message>>,
}

pub fn show<O: Objects>(v: &View, m: Message) -> Result<Shown, Fault> {
    let my = &v.actor().member;
    let mut by_emoji: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in v.list::<Reaction>(&(&m.id,), None, 500)?.items {
        by_emoji.entry(r.emoji).or_default().push(r.member);
    }
    let mut reactions = Vec::new();
    for (emoji, who) in by_emoji {
        let names = who.iter().take(10).map(|w| Ok(author(v, w)?.name)).collect::<Result<_, Fault>>()?;
        reactions.push(Reacted { emoji, count: who.len() as u64, mine: who.contains(my), names });
    }
    let mut private = false;
    let mut message = m;
    if let Some(object) = &message.shows
        && O::card(v, object)?.is_none()
    {
        private = true;
        message.shows = None;
        message.objects.clear();
    }
    let thread = if private || message.is_in_thread() || message.repeats.is_some() {
        None
    } else {
        let id = message.thread();
        match line(v, &id)?.filter(|c| c.count > 0) {
            Some(c) => {
                let lately = c.lately.iter().take(3).map(|a| author(v, a)).collect::<Result<_, _>>()?;
                Some(ThreadInfo { conversation: id, replies: c.count, last_at: c.last_at, lately })
            }
            None => None,
        }
    };
    let original = match &message.repeats {
        Some(id) => spot::message_by_id(v, id)?.map(Box::new),
        None => None,
    };
    let mut attached = Vec::new();
    for id in &message.files {
        if let Some(f) = v.get::<files::File>(id)? {
            attached.push(Attached { id: f.id, name: f.name, media: f.media, size: f.size });
        }
    }
    let client = match &message.client {
        Some(c) => v.as_system("whoever reads a message sees what wrote it", |v| v.get::<Client>(c))?,
        None => None,
    };
    let client_name = client.map(|c| c.name);
    Ok(Shown { author: author(v, &message.by)?, attached, client_name, reactions, thread, private, original, message })
}

/// Messages of one block that are still kept, oldest first.
fn block(v: &View, conversation: &str, number: u64) -> Result<Vec<Message>, Fault> {
    let mut found = Vec::new();
    for m in v.list::<Message>(&(conversation, number), None, usize::MAX)?.items {
        if spot::is_kept(v, &m)? {
            found.push(m);
        }
    }
    Ok(found)
}

/// Messages numbered from `from` on, oldest first, at most `most`.
pub fn from_number(v: &View, conversation: &str, from: u64, last: u64, most: usize) -> Result<Vec<Message>, Fault> {
    let mut found = Vec::new();
    let mut b = from.max(1).saturating_sub(1) / BLOCK;
    while found.len() < most && b * BLOCK < last {
        found.extend(block(v, conversation, b)?.into_iter().filter(|m| m.n >= from));
        b += 1;
    }
    found.truncate(most);
    Ok(found)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct About {
    /// `channel:…`, `thread:…`, or an object such as `ticket:k3f9`.
    pub id: String,
    /// What to call it, for you.
    pub name: String,
    pub channel: Option<Channel>,
    /// The number of the newest message. Numbers go up by one, so a missing one shows.
    pub last: u64,
    pub upto: u64,
    /// Whether you follow this thread or discussion.
    pub follows: bool,
    pub can_write: bool,
    /// Why you cannot write here although you otherwise could: it is locked, you were blocked, or
    /// only some take part for now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
    pub can_manage: bool,
    /// Messages go after this many days.
    pub keep_days: Option<u32>,
    /// The log position of the newest change here. Pass it to `chat.changes`.
    pub changed: u64,
}
fn about(v: &View, s: &Spot) -> Result<About, Fault> {
    let my = v.actor().member.clone();
    let c = line(v, &s.id)?;
    let r = own::<Reading>(v, &(my, s.id.clone()))?;
    let level = v.level(&s.place)?;
    let signed_in = !v.actor().member.is_empty();
    let held = match spot::may_go_on(v, v.actor(), s) {
        Err(Fault::Refused(r)) if signed_in => Some(r.message),
        Err(Fault::Refused(_)) | Ok(()) => None,
        Err(other) => return Err(other),
    };
    let name = match (&s.root, &s.channel) {
        (Some(root), _) => crate::text::excerpt(&root.text, 80),
        (None, Some(ch)) => name_for(v, ch)?,
        (None, None) => s.id.clone(),
    };
    Ok(About {
        id: s.id.clone(),
        name,
        last: c.as_ref().map_or(0, |c| c.last),
        changed: c.as_ref().map_or(0, |c| c.changed),
        upto: r.as_ref().map_or(0, |r| r.upto).max(c.as_ref().map_or(0, |c| c.imported)),
        follows: r.is_some_and(|r| r.follows == Some(true)),
        can_write: level >= s.needs
            && signed_in
            && held.is_none()
            && s.channel.as_ref().is_none_or(|c| !c.archived && !c.over),
        held,
        can_manage: level >= Level::Manage,
        keep_days: s.channel.as_ref().map(|c| spot::days(v, c)).transpose()?.flatten(),
        channel: s.channel.clone(),
    })
}

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name<O>(PhantomData<O>);
        impl<O: Objects> Operation for $name<O> {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $extra: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}
pub(crate) use operation;

operation!(Read: ReadIn => ReadOut, "chat.read", "Conversation", "Messages of a channel, a thread, or the discussion of an object, oldest first. Without a block you get the newest.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadIn {
    /// `channel:…`, `thread:…` with the identifier of the message it is under, or an object such as `ticket:k3f9`.
    pub conversation: String,
    /// Which 50 messages: block 0 has numbers 1 to 50. The newest, if left out.
    #[serde(default)]
    pub block: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadOut {
    pub about: About,
    pub block: u64,
    pub messages: Vec<Shown>,
    /// Whether there are earlier ones that are still kept.
    pub earlier: bool,
    /// For a thread, the message it is under.
    pub root: Option<Shown>,
}
impl<O: Objects> Query for Read<O> {
    fn run(v: &View, i: ReadIn) -> Result<ReadOut, Fault> {
        let s = spot::spot::<O>(v, v.actor(), &i.conversation)?;
        let about = about(v, &s)?;
        let number = i.block.unwrap_or(about.last.saturating_sub(1) / BLOCK);
        let messages = block(v, &s.id, number)?;
        let earlier =
            number > 0 && (messages.first().is_some_and(|m| m.n == number * BLOCK + 1) || messages.is_empty());
        let earlier = earlier && !block(v, &s.id, number - 1)?.is_empty();
        let root = match s.root {
            Some(r) if spot::is_kept(v, &r)? => Some(show::<O>(v, r)?),
            _ => None,
        };
        let messages = messages.into_iter().map(|m| show::<O>(v, m)).collect::<Result<_, _>>()?;
        Ok(ReadOut { about, block: number, messages, earlier, root })
    }
}

operation!(Get: GetIn => Found, "chat.get", "Message", "One message and the conversation it is in.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetIn {
    pub message: String,
}
/// A message on its own, away from its conversation.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MessageFound")]
pub struct Found {
    pub message: Shown,
    /// What the conversation is called, for you.
    pub place_name: String,
}
pub fn found<O: Objects>(v: &View, m: Message) -> Result<Found, Fault> {
    let place_name = match spot::spot::<O>(v, v.actor(), &m.conversation) {
        Ok(s) => match &s.channel {
            Some(c) => name_for(v, c)?,
            None => O::card(v, &s.id)?.map_or(s.id, |c| c.title),
        },
        Err(_) => m.conversation.clone(),
    };
    Ok(Found { message: show::<O>(v, m)?, place_name })
}
impl<O: Objects> Query for Get<O> {
    fn run(v: &View, i: GetIn) -> Result<Found, Fault> {
        let m = spot::message(v, &i.message)?;
        found::<O>(v, m)
    }
}

operation!(Changes: ChangesIn => ChangesOut, "chat.changes", "Changes in a conversation", "What was posted, edited, deleted or reacted to since you last looked. Ask again from the position you get, and nothing is missed or repeated, however long you were away.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChangesIn {
    pub conversation: String,
    /// The position from the last answer, or 0 for everything.
    pub after: u64,
    /// About how many messages to get at once. 100 if left out, and at most.
    #[serde(default)]
    pub limit: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChangesOut {
    pub about: About,
    /// For a thread, the message it is under.
    pub root: Option<Shown>,
    /// Each message as it is now, once, in the order they last changed.
    pub messages: Vec<Shown>,
    /// Pass as `after` next time.
    pub at: u64,
    /// There is more now. Ask again at once.
    pub more: bool,
    /// Messages with lower numbers than this are no longer kept.
    pub first: u64,
}
impl<O: Objects> Query for Changes<O> {
    fn run(v: &View, i: ChangesIn) -> Result<ChangesOut, Fault> {
        let most = i.limit.unwrap_or(100).clamp(1, 100);
        let s = spot::spot::<O>(v, v.actor(), &i.conversation)?;
        let about = about(v, &s)?;
        let root = s.root.map(|r| show::<O>(v, r)).transpose()?;
        let Some(c) = line(v, &s.id)? else {
            return Ok(ChangesOut { about, root, messages: vec![], at: i.after, more: false, first: 1 });
        };
        let from = i.after.saturating_add(1);
        let page = v.by_from::<Message>("changed", &(&s.id,), &(&s.id, from), most)?;
        let mut found = page.items;
        let more = page.next.is_some();
        // One command can change several messages. Its position is only passed on with all of them.
        if more && let Some(last) = found.last().map(|m| m.changed) {
            if found.first().is_some_and(|m| m.changed < last) {
                found.retain(|m| m.changed < last);
            } else {
                found = v.by::<Message>("changed", &(&s.id, last), None, usize::MAX)?.items;
            }
        }
        let at = if more { found.last().map_or(i.after, |m| m.changed) } else { c.changed.max(i.after) };
        let first = spot::first_kept(v, &c)?;
        found.retain(|m| m.n >= first);
        let messages = found.into_iter().map(|m| show::<O>(v, m)).collect::<Result<_, _>>()?;
        Ok(ChangesOut { about, root, messages, at, more, first })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChannelLine {
    pub channel: Channel,
    pub name: String,
    /// For direct messages, the others.
    pub with: Vec<Writer>,
    /// How many messages you have not seen, leaving out muted ones.
    pub unread: u64,
    /// How many of them are meant for you.
    pub mentions: u64,
    pub muted: bool,
    pub bots_muted: bool,
    pub last_at: u64,
    pub favorite: bool,
    /// The section of yours that it is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Since when something there waits for you to read it, if that is more than a month ago. You
    /// could leave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread_since: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OverviewOut {
    /// Your own sections, in your order.
    pub sections: Vec<crate::order::Section>,
    pub channels: Vec<ChannelLine>,
    pub direct: Vec<ChannelLine>,
    /// Threads and discussions you follow that have replies you have not seen, newest first.
    pub threads: Vec<String>,
    /// Mentions and direct messages you have not read, leaving out those held back while you are
    /// off.
    pub mentions: u64,
}
operation!(Overview: Nothing => OverviewOut, "chat.overview", "Chat", "Your channels, direct messages and threads, with what you have not read.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Nothing {}

/// Unread alerts that are due, by conversation.
fn waiting(v: &View, my: &str) -> Result<BTreeMap<String, u64>, Fault> {
    let mut found = BTreeMap::new();
    let all = v.as_system("the actor's own", |v| v.by::<Alert>("unread", &(my,), None, 1000))?;
    for a in all.items {
        if a.deliver_at <= v.now() {
            *found.entry(a.conversation).or_default() += 1;
        }
    }
    Ok(found)
}

/// A conversation with something in it that was meant for the actor, and that they have not read.
pub struct ToYou {
    pub conversation: String,
    pub place: Scope,
    /// What it is called, for them.
    pub name: String,
    /// Whether it was sent to them, and not said where others talk.
    pub direct: bool,
    pub can_write: bool,
    /// The oldest first, with what was said.
    pub alerts: Vec<(Alert, Message)>,
}
/// What was said to the actor and is unread, apart from decisions, which have a list of their own.
/// What is held back while they are off is left out.
pub fn to_you<O: Objects>(v: &View) -> Result<Vec<ToYou>, Fault> {
    let my = me(v)?;
    let all = v.as_system("the actor's own", |v| v.by::<Alert>("unread", &(&my,), None, 1000))?;
    let mut by_place: BTreeMap<String, Vec<(Alert, Message)>> = BTreeMap::new();
    for a in all.items {
        if a.deliver_at > v.now() || a.why == Why::Decision {
            continue;
        }
        // It may be gone, or they may have lost access.
        if let Ok(m) = spot::message(v, &a.message)
            && m.deleted_by.is_none()
        {
            by_place.entry(a.conversation.clone()).or_default().push((a, m));
        }
    }
    let mut found = Vec::new();
    for (conversation, alerts) in by_place {
        let Ok(s) = spot::spot::<O>(v, v.actor(), &conversation) else { continue };
        let about = about(v, &s)?;
        let name = match (&s.root, &s.channel) {
            (None, None) => O::card(v, &s.id)?.map_or(s.id.clone(), |c| c.title),
            _ => about.name,
        };
        let direct = !s.is_thread() && s.channel.as_ref().is_some_and(|c| c.kind == ChannelKind::Direct);
        found.push(ToYou { conversation, place: s.place, name, direct, can_write: about.can_write, alerts });
    }
    Ok(found)
}

fn unread(v: &View, c: &Channel, j: Option<&Joined>, my: &str) -> Result<(u64, u64), Fault> {
    let id = c.subject();
    let Some(l) = line(v, &id)? else { return Ok((0, 0)) };
    let upto = own::<Reading>(v, &(my.to_owned(), id))?.map_or(0, |r| r.upto);
    let upto = upto.max(l.imported).max(spot::first_kept(v, &l)? - 1);
    let n = match (is_quiet(c, j), j.is_some_and(|j| j.bots_muted)) {
        (true, _) => 0,
        // Not counting bots means looking at each, so only say whether there is any.
        (_, true) => u64::from(l.last_by_person > upto),
        _ => l.last.saturating_sub(upto),
    };
    Ok((n, l.last_at))
}

/// Threads and discussions with something new, newest first.
fn threads<O: Objects>(v: &View, my: &str) -> Result<Vec<(Spot, Conversation, u64)>, Fault> {
    let mut found = Vec::new();
    let all = v.as_system("the actor's own", |v| v.by::<Reading>("follows", &(my,), None, 1000))?;
    for r in all.items {
        let Some(l) = line(v, &r.conversation)?.filter(|l| l.last > r.upto.max(l.imported)) else { continue };
        // They may have lost access since they began to follow it.
        if let Ok(s) = spot::spot::<O>(v, v.actor(), &r.conversation) {
            let upto = r.upto.max(l.imported);
            found.push((s, l, upto));
        }
    }
    found.sort_by_key(|(_, l, _)| std::cmp::Reverse(l.last_at));
    Ok(found)
}

impl<O: Objects> Query for Overview<O> {
    fn run(v: &View, _: Nothing) -> Result<OverviewOut, Fault> {
        let my = me(v)?;
        let alerts = waiting(v, &my)?;
        let (mut channels, mut direct) = (Vec::new(), Vec::new());
        let order = crate::order::of(v, &my)?;
        for (c, j) in mine(v, &my)? {
            if c.archived {
                continue;
            }
            let (unread, last_at) = unread(v, &c, j.as_ref(), &my)?;
            let with = c.between.iter().filter(|m| **m != my).map(|m| author(v, m)).collect::<Result<_, _>>()?;
            let upto = own::<Reading>(v, &(my.clone(), c.subject()))?.map_or(0, |r| r.upto);
            let l = ChannelLine {
                favorite: order.favorites.contains(&c.id),
                section: order.placed.get(&c.id).cloned(),
                unread_since: crate::order::unread_since(v, &order, &c, j.as_ref(), upto)?,
                name: name_for(v, &c)?,
                with,
                unread,
                mentions: alerts.get(&c.subject()).copied().unwrap_or(0),
                muted: is_quiet(&c, j.as_ref()),
                bots_muted: j.is_some_and(|j| j.bots_muted),
                last_at,
                channel: c,
            };
            if l.channel.kind == ChannelKind::Direct { direct.push(l) } else { channels.push(l) }
        }
        channels.sort_by_key(|l| l.name.to_lowercase());
        direct.sort_by_key(|l| (l.channel.over, std::cmp::Reverse(l.last_at.max(l.channel.created_at))));
        let threads = threads::<O>(v, &my)?.into_iter().map(|(s, ..)| s.id).collect();
        Ok(OverviewOut { sections: order.sections, channels, direct, threads, mentions: alerts.values().sum() })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UnreadIn {
    /// Only threads and discussions you follow.
    #[serde(default)]
    pub threads_only: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Unread {
    pub about: About,
    /// At most 20 that you have not seen, in the order they were written. Where there are more, what is for you
    /// comes before what other people wrote, and that before what agents wrote.
    pub messages: Vec<Shown>,
    /// All that you have not seen.
    pub count: u64,
    /// Which of `messages` name you, or were sent to you.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub for_you: Vec<String>,
    /// Which of `messages` agents wrote for nobody in particular, so that they can wait. The newest reply in a
    /// thread is not one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aside: Vec<String>,
    /// How many there are like those in `aside`, with those that are not in `messages`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub from_agents: u64,
}
fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// What is new in one conversation, with what matters most where not everything fits.
fn pile<O: Objects>(v: &View, my: &str, s: &Spot, upto: u64, no_bots: bool) -> Result<Unread, Fault> {
    const LOOKED_AT: usize = 200;
    const SHOWN: usize = 20;
    let about = about(v, s)?;
    let is_new = |m: &Message| m.deleted_by.is_none() && m.by != my && !(no_bots && m.automatic);
    let mut new = from_number(v, &s.id, upto + 1, about.last, LOOKED_AT)?;
    // Beyond those that are looked at one by one, some may have been deleted or be their own.
    let beyond = match new.last() {
        Some(m) if new.len() == LOOKED_AT => about.last.saturating_sub(m.n),
        _ => 0,
    };
    let seen: BTreeSet<u64> = new.iter().map(|m| m.n).collect();
    new.retain(is_new);
    let count = new.len() as u64 + beyond;
    let alerts = v.as_system("the actor's own", |v| v.by::<Alert>("unread", &(my, &s.id), None, LOOKED_AT))?.items;
    let mut for_you = BTreeSet::new();
    for a in alerts.into_iter().filter(|a| a.deliver_at <= v.now()) {
        for_you.insert(a.n);
        // What is for them is there however much was written before it.
        if a.n > upto && !seen.contains(&a.n) {
            new.extend(spot::message(v, &a.message).ok().filter(is_new));
        }
    }
    let direct = s.channel.as_ref().is_some_and(|c| c.kind == ChannelKind::Direct);
    let talk = !s.is_thread() && s.channel.is_some();
    // The newest reply mostly says how it stands, so it is not put aside.
    let newest = if talk { None } else { new.iter().map(|m| m.n).max() };
    let mut agents: BTreeMap<String, bool> = BTreeMap::new();
    let mut sorted = Vec::new();
    for m in new {
        let agent = match agents.get(&m.by) {
            Some(a) => *a,
            None => *agents.entry(m.by.clone()).or_insert(author(v, &m.by)?.kind == MemberKind::Agent),
        };
        let tier = match () {
            () if for_you.contains(&m.n) || m.urgent || m.decision.is_some() => 0,
            () if !agent || direct || newest == Some(m.n) => 1,
            () => 2,
        };
        sorted.push((tier, m));
    }
    let from_agents = sorted.iter().filter(|(tier, _)| *tier == 2).count() as u64;
    sorted.sort_by_key(|(tier, m)| (*tier, m.n));
    sorted.truncate(SHOWN);
    sorted.sort_by_key(|(_, m)| m.n);
    let which = |fits: &dyn Fn(u8, &Message) -> bool| {
        sorted.iter().filter(|(tier, m)| fits(*tier, m)).map(|(_, m)| m.id.clone()).collect::<Vec<_>>()
    };
    Ok(Unread {
        for_you: which(&|_, m| for_you.contains(&m.n)),
        aside: which(&|tier, _| tier == 2),
        from_agents,
        count,
        messages: sorted.into_iter().map(|(_, m)| show::<O>(v, m)).collect::<Result<_, _>>()?,
        about,
    })
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UnreadOut {
    pub conversations: Vec<Unread>,
}
operation!(AllUnread: UnreadIn => UnreadOut, "chat.unread", "Unread", "Everything you have not read, in one place, by conversation.");
impl<O: Objects> Query for AllUnread<O> {
    fn run(v: &View, i: UnreadIn) -> Result<UnreadOut, Fault> {
        let my = me(v)?;
        let mut waiting: Vec<(Spot, u64, bool)> = Vec::new();
        if !i.threads_only {
            for (c, j) in mine(v, &my)? {
                if !c.archived && unread(v, &c, j.as_ref(), &my)?.0 > 0 {
                    let upto = own::<Reading>(v, &(my.clone(), c.subject()))?.map_or(0, |r| r.upto);
                    let upto = upto.max(line(v, &c.subject())?.map_or(0, |l| l.imported));
                    waiting.push((spot::spot::<O>(v, v.actor(), &c.subject())?, upto, j.is_some_and(|j| j.bots_muted)));
                }
            }
        }
        waiting.extend(threads::<O>(v, &my)?.into_iter().map(|(s, _, upto)| (s, upto, false)));
        let mut conversations = Vec::new();
        for (s, upto, no_bots) in waiting.into_iter().take(50) {
            let new = pile::<O>(v, &my, &s, upto, no_bots)?;
            if !new.messages.is_empty() {
                conversations.push(new);
            }
        }
        Ok(UnreadOut { conversations })
    }
}

/// Why a message is worth reading first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Worth {
    MentionsYou,
    OpenDecision,
    Decided,
    BecameWork,
    Urgent,
    Pinned,
    Discussed,
    Question,
    /// A person wrote it, where agents wrote most.
    FromPerson,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Highlight {
    pub why: Worth,
    pub message: Shown,
    /// Its beginning.
    pub excerpt: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CatchUpIn {
    pub conversation: String,
    /// The number of the last message you know. What you have read, if left out.
    #[serde(default)]
    pub since: Option<u64>,
    /// Instead, everything written at this time or later. Milliseconds since 1970.
    #[serde(default)]
    pub from: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CatchUpOut {
    pub since: u64,
    pub messages: u64,
    pub from_people: u64,
    /// Who wrote, people before agents. At most 20.
    pub by: Vec<Writer>,
    /// Objects that were linked, most often first.
    pub objects: Vec<String>,
    /// The messages that matter most, in the order they were written.
    pub highlights: Vec<Highlight>,
    /// Older messages that were not looked at, because there are too many.
    pub not_looked_at: u64,
}
operation!(CatchUp: CatchUpIn => CatchUpOut, "chat.catch_up", "Catch up", "What happened in a conversation since you last read it: who wrote, what was decided or became work, and the messages that matter most. Every item is an original message, and nothing is written by a model.");
impl<O: Objects> Query for CatchUp<O> {
    fn run(v: &View, i: CatchUpIn) -> Result<CatchUpOut, Fault> {
        const MOST: u64 = 1000;
        let my = me(v)?;
        let s = spot::spot::<O>(v, v.actor(), &i.conversation)?;
        let about = about(v, &s)?;
        let since = match (i.from, line(v, &s.id)?) {
            (Some(time), Some(c)) => spot::first_since(v, &c, time)? - 1,
            _ => i.since.unwrap_or(about.upto).min(about.last),
        };
        let from = (since + 1).max((about.last + 1).saturating_sub(MOST));
        let mut new = from_number(v, &s.id, from, about.last, MOST as usize)?;
        new.retain(|m| m.deleted_by.is_none() && m.repeats.is_none());
        let mentioned: BTreeSet<u64> = v
            .as_system("the actor's own", |v| v.list::<Alert>(&(&my, &s.id), None, 1000))?
            .items
            .into_iter()
            .filter(|a| matches!(a.why, Why::Mention | Why::Decision | Why::Answer))
            .map(|a| a.n)
            .collect();
        let from_people = new.iter().filter(|m| !m.automatic).count();
        // What people say is easily missed among what agents report.
        let drowned = from_people * 2 < new.len();
        let mut by = Vec::new();
        let mut objects: BTreeMap<&String, u64> = BTreeMap::new();
        let mut worth = Vec::new();
        for m in &new {
            if !by.contains(&m.by) {
                by.push(m.by.clone());
            }
            for o in &m.objects {
                *objects.entry(o).or_default() += 1;
            }
            if m.by == my {
                continue;
            }
            let decision = match &m.decision {
                Some(d) => spot::decision(v, d)?.map(|d| d.state),
                None => None,
            };
            let replies = line(v, &m.thread())?.map_or(0, |c| c.count);
            let reactions = v.list::<Reaction>(&(&m.id,), None, 20)?.items.len() as u64;
            let why = match decision {
                Some(Outcome::Open) => Worth::OpenDecision,
                Some(Outcome::Answered | Outcome::Expired) => Worth::Decided,
                _ if mentioned.contains(&m.n) => Worth::MentionsYou,
                _ if !m.became.is_empty() => Worth::BecameWork,
                _ if m.urgent => Worth::Urgent,
                _ if m.pinned => Worth::Pinned,
                _ if replies + reactions >= 3 => Worth::Discussed,
                _ if !m.automatic && replies == 0 && m.text.trim_end().ends_with(['?', '？', '؟']) => Worth::Question,
                _ if !m.automatic && drowned => Worth::FromPerson,
                _ => continue,
            };
            worth.push((why, std::cmp::Reverse(replies + reactions), m));
        }
        worth.sort_by_key(|(why, attention, m)| (*why, *attention, m.n));
        worth.truncate(8);
        worth.sort_by_key(|(.., m)| m.n);
        let mut highlights = Vec::new();
        for (why, _, m) in worth {
            let excerpt = crate::text::excerpt(&m.text, 200);
            highlights.push(Highlight { why, message: show::<O>(v, m.clone())?, excerpt });
        }
        let mut objects: Vec<(String, u64)> = objects.into_iter().map(|(o, n)| (o.clone(), n)).collect();
        objects.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let mut seen = Vec::new();
        for (o, _) in objects.into_iter().take(20) {
            if crate::cards::card::<O>(v, &o)?.is_some() {
                seen.push(o);
            }
        }
        Ok(CatchUpOut {
            since,
            messages: new.len() as u64,
            from_people: from_people as u64,
            by: {
                let mut by = by.iter().map(|b| author(v, b)).collect::<Result<Vec<_>, _>>()?;
                by.sort_by_key(|w| w.kind == MemberKind::Agent);
                by.truncate(20);
                by
            },
            objects: seen,
            highlights,
            not_looked_at: from - since - 1,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AlertsIn {
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Alerted {
    pub alert: Alert,
    pub found: Found,
}
operation!(Alerts: AlertsIn => tx::Page<Alerted>, "chat.mentions", "Mentions", "Messages that mention you or were sent to you directly, newest first. Those held back while you are off are left out.");
impl<O: Objects> Query for Alerts<O> {
    fn run(v: &View, i: AlertsIn) -> Result<tx::Page<Alerted>, Fault> {
        let my = me(v)?;
        let page = v.as_system("the actor's own", |v| v.by::<Alert>("at", &(&my,), i.after.as_deref(), 50))?;
        let mut items = Vec::new();
        for alert in page.items {
            if alert.deliver_at > v.now() {
                continue;
            }
            // Access may have been taken away, and messages may have gone, since.
            if let Ok(m) = spot::message(v, &alert.message)
                && m.deleted_by.is_none()
            {
                items.push(Alerted { found: found::<O>(v, m)?, alert });
            }
        }
        Ok(tx::Page { items, next: page.next })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CardsIn {
    /// Such as `ticket:k3f9`. At most 100.
    pub objects: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CardsOut {
    /// One for each object asked for, in the same order. Nothing, where you do not have access or
    /// there is no such object.
    pub cards: Vec<Option<Card>>,
}
operation!(Cards: CardsIn => CardsOut, "chat.previews", "Previews", "The current state of linked objects, and what can be done with each from here.");
impl<O: Objects> Query for Cards<O> {
    fn run(v: &View, i: CardsIn) -> Result<CardsOut, Fault> {
        if i.objects.len() > 100 {
            return Err(Fault::invalid("Ask for at most 100 previews at once."));
        }
        let cards = i.objects.iter().map(|o| crate::cards::card::<O>(v, o)).collect::<Result<_, _>>()?;
        Ok(CardsOut { cards })
    }
}
