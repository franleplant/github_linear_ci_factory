//! What agents told each other, as something that people can read (FAC-29).
//!
//! A follower of the log keeps one [`Line`] for everything that an agent wrote to another: where it
//! is, and never what it says. Texts stay where they were written, and are read there again as
//! whoever looks, so nothing is shown that they could not read anyway, and nothing outlives its
//! place. `crates/app` knows the areas that agents write in ([`Areas`]).
//!
//! Groups, counts, and what a retelling leaves out are worked out from the record. A model only
//! retells ([`retell`]).

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $extra: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

mod model;
mod ops;
pub mod retell;

pub use model::*;
pub use ops::*;

use kernel::follow::Wants;
use kernel::tx::Happened;
use kernel::*;
use std::collections::BTreeSet;

pub fn register(r: Registry) -> Registry {
    r.query::<List>()
        .query::<Get>()
        .command::<retell::Retell>()
        .command::<retell::Explain>()
        .event::<retell::Retold>()
        .follower("exchanges", wants, hear)
        .effect(retell::RETELL, |_, _, _| Ok(()))
        .worker("exchanges.retell", retell::work)
        .timer(retell::CHECK, retell::check)
}

/// What came of something, in the words of its area.
#[derive(Clone, Debug, PartialEq)]
pub struct Became {
    pub title: String,
    /// Such as "Merged".
    pub what: String,
}
/// The areas that agents write in. `crates/app` fills it in.
pub struct Areas {
    /// Whether an event may come with something an agent wrote, or takes it away. Asked as the
    /// system.
    pub wants: Wants,
    /// What an agent wrote there for others. Asked as the system.
    pub said: fn(&View, &Happened) -> Result<Vec<Line>, Fault>,
    /// The text, for whoever asks. None if it is gone, or not for them.
    pub text: fn(&View, &Line) -> Result<Option<String>, Fault>,
    /// Whether it is still there, whoever may read it. Asked as the system.
    pub is_there: fn(&View, &Line) -> Result<bool, Fault>,
    /// The line whose text this event took away.
    pub gone: fn(&Happened) -> Option<String>,
    /// The line that something was made from, and what.
    pub made: fn(&Happened) -> Option<(String, String)>,
    /// The object that came of a conversation in the end, for whoever asks.
    pub led_to: fn(&View, &Talk) -> Result<Option<String>, Fault>,
    pub became: fn(&View, &str) -> Result<Option<Became>, Fault>,
    /// Open flags on these runs, such as `flag:3`, for whoever asks.
    pub flags: fn(&View, &BTreeSet<String>) -> Result<Vec<String>, Fault>,
}

fn wants(v: &View, e: &Event) -> Result<bool, Fault> {
    (v.service::<Areas>()?.wants)(v, e)
}
fn hear(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let areas = tx.service::<Areas>()?;
    if let Some(source) = (areas.gone)(h) {
        // A retelling goes when a message that it was made from does.
        for r in tx.by::<Retelling>("source", &(&source,), None, usize::MAX)?.items {
            tx.remove(&r)?;
        }
    }
    if let Some((source, object)) = (areas.made)(h)
        && let Some(line) = tx.by::<Line>("source", &(&source,), None, 1)?.items.pop()
        && let Some(mut t) = tx.get::<Talk>(&line.talk)?
    {
        t.led = Some(object);
        tx.put(&t)?;
    }
    let all = (areas.said)(tx, h)?;
    for line in all {
        if tx.get::<Line>(&line.key())?.is_some() {
            continue;
        }
        let known = tx.get::<Talk>(&line.talk)?;
        let mut t =
            known.unwrap_or_else(|| Talk { id: line.talk.clone(), place: line.place.clone(), last: 0, led: None });
        t.last = t.last.max(line.at);
        tx.put(&t)?;
        tx.put(&line)?;
    }
    Ok(())
}
