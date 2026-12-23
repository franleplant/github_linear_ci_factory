//! Messages that come from another service, with who wrote them there and when (ADM-4).
//!
//! Nobody is told about them and nobody starts to follow anything because of them. Call all of
//! this as the system.

use crate::model::*;
use crate::objects::Objects;
use crate::reading::line;
use crate::{messages, spot, text};
use kernel::*;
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
            let n = rules::chat::next(c.last).ok_or_else(|| Fault::conflict("This conversation is full."))?;
            let m = Message {
                workflow: false,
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
