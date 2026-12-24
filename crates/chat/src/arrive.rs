//! Messages that come from another service, with who wrote them there and when (ADM-4).
//!
//! Nobody is told about them and nobody starts to follow anything because of them. Call all of
//! this as the system.

use crate::model::*;
use crate::objects::Objects;
use crate::reading::line;
use crate::{channels, messages, spot, text};
use kernel::access::Place;
use kernel::*;
use rules::access::Visibility;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MessageImported {
    pub message: String,
    pub conversation: String,
    pub import: String,
}
impl EventType for MessageImported {
    const KIND: &'static str = "message.imported";
    const ABOUT: &'static str = "An import brought a message from another service, or a change to it.";
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arriving {
    pub conversation: String,
    pub text: String,
    /// The member who wrote it, or who stands for them.
    pub by: String,
}

/// The message as an import would describe it now. Nothing if it was deleted.
pub fn now(v: &View, id: &str) -> Result<Option<Arriving>, Fault> {
    let m = spot::message_by_id(v, id)?.filter(|m| m.deleted_by.is_none());
    Ok(m.map(|m| Arriving { conversation: m.conversation, text: m.text, by: m.by }))
}

/// Adds a message at the end of a conversation, or changes one that arrived before. Gives its
/// identifier. It keeps the date it had, while its number is that of its arrival.
pub fn save<O: Objects>(
    tx: &mut Tx,
    id: Option<&str>,
    import: &str,
    by: Author,
    at: u64,
    a: Arriving,
) -> Result<String, Fault> {
    // Whoever is called by name in it was called there, and is not called again.
    let refs = text::references::<O>(&a.text);
    let m = match id {
        Some(id) => {
            let mut m = spot::message(tx, id)?;
            if m.text != a.text {
                m.edited_at = Some(tx.now());
            }
            m.origin = tx.origin(&m.place, &[&a.text], Some(&m.origin))?;
            (m.text, m.objects, m.by, m.client) = (a.text, refs.objects, by.member, by.client);
            messages::touch(tx, &mut m)?;
            m
        }
        None => {
            let s = spot::find::<O>(tx, &a.conversation)?.ok_or_else(|| Fault::not_found("such conversation"))?;
            let mut c = line(tx, &s.id)?.unwrap_or_else(|| messages::begin(&s));
            let n = rules::chat::next(c.last)
                .ok_or_else(|| Fault::conflict("This conversation is full. Begin a new one."))?;
            let m = Message {
                workflow: false,
                hidden: None,
                id: tx.new_id(),
                conversation: s.id.clone(),
                n,
                place: s.place.clone(),
                channel: s.channel.as_ref().map(|c| c.id.clone()),
                by: by.member,
                at,
                origin: tx.origin(&s.place, &[&a.text], None)?,
                text: a.text,
                automatic: true,
                route: None,
                client: by.client,
                run: None,
                asked_by: None,
                urgent: false,
                edited_at: None,
                deleted_by: None,
                changed: tx.seq(),
                files: vec![],
                objects: refs.objects,
                shows: None,
                part: None,
                repeats: None,
                repeated_in: None,
                decision: None,
                became: vec![],
                progress: None,
                pinned: false,
            };
            if c.imported == c.last {
                c.imported = n;
            }
            (c.last, c.changed) = (n, tx.seq());
            c.count += 1;
            c.last_at = c.last_at.max(at);
            c.lately.retain(|x| *x != m.by);
            c.lately.insert(0, m.by.clone());
            c.lately.truncate(5);
            tx.put(&c)?;
            tx.put(&m)?;
            m
        }
    };
    let e = MessageImported { message: m.id.clone(), conversation: m.conversation.clone(), import: import.into() };
    tx.emit(&m.place, &m.subject(), &e)?;
    Ok(m.id)
}

/// Files and reactions, which arrive with a message and not later.
pub fn with(
    tx: &mut Tx,
    id: &str,
    files: &[(String, ::files::store::Kept)],
    reactions: &[(String, String)],
) -> Result<(), Fault> {
    let mut m = spot::message(tx, id)?;
    for (name, kept) in files {
        m.files.push(::files::arrive(tx, name, kept, &m.place, &m.by, m.at)?.id);
    }
    if !files.is_empty() {
        tx.put(&m)?;
    }
    for (emoji, member) in reactions {
        let r =
            Reaction { message: m.id.clone(), emoji: emoji.clone(), member: member.clone(), place: m.place.clone() };
        tx.put(&r)?;
    }
    Ok(())
}

/// A channel in the words of this product.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrivingChannel {
    /// Who made it, or who stands for them.
    pub by: String,
    pub name: String,
    pub purpose: String,
    pub topic: String,
    pub archived: bool,
}
/// Who sees a channel that arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    ByEveryone,
    ByThoseIn,
    /// The same, without a name, and with nobody added later.
    Direct,
}
pub fn channel(v: &View, id: &str) -> Result<Option<ArrivingChannel>, Fault> {
    let c = v.get::<Channel>(&id.to_owned())?;
    Ok(c.map(|c| ArrivingChannel {
        by: c.created_by.member,
        name: c.name,
        purpose: c.purpose,
        topic: c.topic,
        archived: c.archived,
    }))
}
/// Makes a channel with `members` in it, or changes one that arrived before.
pub fn save_channel(
    tx: &mut Tx,
    id: Option<&str>,
    at: u64,
    seen: Seen,
    members: &[String],
    a: ArrivingChannel,
) -> Result<String, Fault> {
    let fits = |text: &str, most: usize| text.chars().take(most).collect::<String>();
    let (purpose, topic) = (fits(&a.purpose, 500), fits(&a.topic, 250));
    if let Some(id) = id {
        let mut c = channels::open_channel(tx, id)?;
        if c.name != a.name {
            c.name = free(tx, &a.name)?;
        }
        (c.purpose, c.topic, c.archived) = (purpose, topic, a.archived);
        tx.put(&Place { name: c.name.clone(), ..place(&c) })?;
        tx.put(&c)?;
        return Ok(c.id);
    }
    if seen != Seen::ByEveryone && members.is_empty() {
        return Err(Fault::conflict("Nobody who was in it is a member here, so nobody could read it."));
    }
    if seen == Seen::Direct {
        return channels::direct(tx, &a.by, at, members);
    }
    let c = Channel {
        id: tx.new_id(),
        kind: if seen == Seen::ByEveryone { ChannelKind::Public } else { ChannelKind::Private },
        name: free(tx, &a.name)?,
        purpose,
        topic,
        created_by: Actor::member(&a.by, "import").author(),
        created_at: at,
        archived: a.archived,
        keep_days: None,
        partner_days: None,
        between: vec![],
        sponsors: vec![],
        over: false,
    };
    tx.put(&place(&c))?;
    tx.put(&c)?;
    for (n, id) in members.iter().enumerate() {
        let Some(m) = tx.get::<Member>(id)?.filter(|m| m.active) else { continue };
        // Someone has to be able to change it, and who made it there may not be here.
        let level = if *id == a.by || (n == 0 && !members.contains(&a.by)) { Level::Manage } else { Level::Write };
        channels::admit(tx, &c, &m, level)?;
    }
    Ok(c.id)
}
fn place(c: &Channel) -> Place {
    let visibility = if c.kind == ChannelKind::Public { Visibility::Organization } else { Visibility::Sealed };
    Place { scope: c.place(), name: c.name.clone(), visibility }
}
/// The name, or one like it if there is such a channel already.
fn free(tx: &Tx, name: &str) -> Result<String, Fault> {
    let name: String = name.trim().trim_start_matches('#').chars().take(70).collect();
    let name = if name.is_empty() { "channel".to_owned() } else { name };
    let mut one = name.clone();
    for n in 2..1000 {
        let taken = |archived: bool| tx.by::<Channel>("name", &(archived, one.to_lowercase()), None, 1);
        // Only names that everyone can see count, so that a private one is not given away.
        if !taken(false)?.items.iter().any(|c| c.kind == ChannelKind::Public) {
            break;
        }
        one = format!("{name}-{n}");
    }
    Ok(one)
}
