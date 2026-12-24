//! Content that can be reported, hidden and locked, for `admin::moderation` (ADM-13).

use ::pulls::Pull;
use admin::moderation::Contents;
use chat::spot::{self, message_by_id};
use kernel::moderation::Hidden;
use kernel::*;
use tickets::model::Ticket;

pub fn contents() -> Contents {
    Contents { place, hide }
}
fn place(v: &View, on: &str) -> Result<Option<Scope>, Fault> {
    if let Some(("message", id)) = on.split_once(':') {
        let Some(m) = message_by_id(v, id)? else { return Ok(None) };
        return Ok(spot::is_kept(v, &m)?.then_some(m.place));
    }
    let who = v.actor().clone();
    Ok(spot::find::<crate::objects::Product>(v, on)?
        .map(|s| s.place)
        .filter(|p| v.level_for(&who, p).is_ok_and(|l| l >= Level::Read)))
}
/// It was decided that they may. Whether a kind of thing can be hidden is what is left to say.
fn hide(tx: &mut Tx, on: &str, h: Option<Hidden>) -> Result<Option<()>, Fault> {
    let (kind, id) = on.split_once(':').unwrap_or_default();
    match kind {
        "message" => {
            let Some(mut m) = message_by_id(tx, id)?.filter(|m| m.deleted_by.is_none()) else { return Ok(None) };
            // What was copied into the channel is the same message to whoever reads it.
            for id in m.repeats.iter().chain(&m.repeated_in).cloned().collect::<Vec<_>>() {
                if let Some(mut other) = message_by_id(tx, &id)? {
                    other.hidden.clone_from(&h);
                    // Open pages ask only for what was touched.
                    chat::messages::touch(tx, &mut other)?;
                }
            }
            m.hidden = h;
            chat::messages::touch(tx, &mut m).map(Some)
        }
        "ticket" => match tx.get::<Ticket>(&id.to_owned())? {
            Some(t) => tx.put(&Ticket { hidden: h, ..t }).map(Some),
            None => Ok(None),
        },
        "pull" => match tx.get::<Pull>(&id.parse().unwrap_or_default())? {
            Some(p) => tx.put(&Pull { hidden: h, ..p }).map(Some),
            None => Ok(None),
        },
        // Its title, and the message that says the rest.
        "topic" => match chat::questions::hide(tx, id, h.clone())? {
            Some(first) => hide(tx, &format!("message:{first}"), h).map(|_| Some(())),
            None => Ok(None),
        },
        _ => Ok(None),
    }
}
