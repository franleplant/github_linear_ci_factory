//! Someone's own order of many channels: sections, favorites, several at once, and which ones they no
//! longer read (CHAT-19). Nobody else sees any of it.

use crate::channels::{self, everyone, operation};
use crate::model::*;
use crate::reading::{Nothing, line};
use crate::spot::{self, me, own, save};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DAY: u64 = 86_400_000;
/// Something is waiting unread for this long before leaving is suggested.
const UNREAD: u64 = 30 * DAY;
/// How long it is not suggested again to someone who wants to stay.
const KEPT: u64 = 90 * DAY;
const SECTIONS: usize = 50;
/// How many channels are changed at once.
const MOST: usize = 500;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChannelSection")]
pub struct Section {
    pub id: String,
    pub name: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChannelOrder")]
pub struct Order {
    pub member: String,
    pub sections: Vec<Section>,
    /// Which section a channel is in.
    pub placed: BTreeMap<String, String>,
    pub favorites: BTreeSet<String>,
    /// Channels they want to stay in although they do not read them, and when they said so.
    pub kept: BTreeMap<String, u64>,
}
impl Record for Order {
    const TABLE: &'static str = "channel_order";
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}
pub(crate) fn of(v: &View, my: &str) -> Result<Order, Fault> {
    Ok(own::<Order>(v, &my.to_owned())?.unwrap_or_else(|| Order { member: my.to_owned(), ..Order::default() }))
}
fn keep(tx: &mut Tx, o: &Order) -> Result<(), Fault> {
    save(tx, o)?;
    tx.emit(&o.scope(), &format!("member:{}", o.member), &OrderChanged {})
}
/// Someone is no longer in a channel, so it has no place in their order either.
pub(crate) fn forget(tx: &mut Tx, who: &str, channel: &str) -> Result<(), Fault> {
    let found = tx.as_system("their own order of channels", |tx| tx.get::<Order>(&who.to_owned()))?;
    let Some(mut o) = found else { return Ok(()) };
    let had = o.placed.remove(channel).is_some() | o.favorites.remove(channel) | o.kept.remove(channel).is_some();
    if had { save(tx, &o) } else { Ok(()) }
}

/// Since when the oldest message that they have not seen is waiting, if that is long ago and they
/// could leave.
pub(crate) fn unread_since(
    v: &View,
    o: &Order,
    c: &Channel,
    joined: Option<&Joined>,
    upto: u64,
) -> Result<Option<u64>, Fault> {
    // Whoever is there through a team cannot leave by themselves.
    if joined.is_none() || c.kind == ChannelKind::Direct || o.favorites.contains(&c.id) {
        return Ok(None);
    }
    if o.kept.get(&c.id).is_some_and(|at| v.now() < at + KEPT) {
        return Ok(None);
    }
    let Some(l) = line(v, &c.subject())?.filter(|l| l.last > upto) else { return Ok(None) };
    let n = (upto + 1).max(spot::first_kept(v, &l)?);
    let first = v.as_system("a channel that they are in", |v| v.get::<Message>(&(l.id.clone(), (n - 1) / BLOCK, n)))?;
    Ok(first.map(|m| m.at).filter(|at| at + UNREAD <= v.now()))
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ArrangeChannelsIn")]
pub struct ArrangeIn {
    /// Channels and direct conversations that you are in.
    pub channels: Vec<String>,
    /// Whether they are among your favorites, at the top.
    #[serde(default)]
    pub favorite: Option<bool>,
    /// The section to put them in, or an empty text for none.
    #[serde(default)]
    pub section: Option<String>,
}
/// The channels, each once, if the actor is in all of them.
fn mine(v: &View, my: &str, channels: &[String]) -> Result<Vec<Channel>, Fault> {
    let asked: BTreeSet<&String> = channels.iter().collect();
    if asked.is_empty() || asked.len() > MOST {
        return Err(Fault::invalid(format!("Name 1 to {MOST} channels.")));
    }
    let all = channels::mine(v, my)?;
    let find = |id: &String| {
        let c = all.iter().find(|(c, _)| c.id == *id).map(|(c, _)| c.clone());
        c.ok_or_else(|| Fault::not_found("such channel that you are in"))
    };
    asked.into_iter().map(find).collect()
}
operation!(Arrange: ArrangeIn => Nothing, "chat.arrange_channels", "Arrange channels", "Marks channels you are in as favorites, or puts them in one of your sections, several at once. Only you see this order.");
impl Command for Arrange {
    fn run(tx: &mut Tx, i: ArrangeIn) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let mut o = of(tx, &my)?;
        if let Some(s) = i.section.as_ref().filter(|s| !s.is_empty())
            && !o.sections.iter().any(|x| x.id == *s)
        {
            return Err(Fault::not_found("such section"));
        }
        for c in mine(tx, &my, &i.channels)? {
            match i.favorite {
                Some(true) => drop(o.favorites.insert(c.id.clone())),
                Some(false) => drop(o.favorites.remove(&c.id)),
                None => {}
            }
            match i.section.as_deref() {
                Some("") => drop(o.placed.remove(&c.id)),
                Some(s) => drop(o.placed.insert(c.id.clone(), s.to_owned())),
                None => {}
            }
        }
        keep(tx, &o)?;
        Ok(Nothing {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SaveSectionIn")]
pub struct SaveSectionIn {
    pub name: String,
    /// The section to rename. A new one, if left out.
    #[serde(default)]
    pub section: Option<String>,
    /// Where it comes among your sections, counted from 0. At the end, if left out.
    #[serde(default)]
    pub at: Option<usize>,
    /// Channels to put in it.
    #[serde(default)]
    pub channels: Vec<String>,
}
operation!(SaveSection: SaveSectionIn => Section, "chat.save_section", "Save section", "Makes a section for some of your channels, or renames or moves one. Only you see it.");
impl Command for SaveSection {
    fn run(tx: &mut Tx, i: SaveSectionIn) -> Result<Section, Fault> {
        let my = me(tx)?;
        let name = i.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(Fault::invalid("A section has a name of 1 to 80 characters."));
        }
        let mut o = of(tx, &my)?;
        let was = match &i.section {
            Some(s) => {
                let at = o.sections.iter().position(|x| x.id == *s);
                Some(at.ok_or_else(|| Fault::not_found("such section"))?)
            }
            None => None,
        };
        let same = |x: &Section| x.name.to_lowercase() == name.to_lowercase() && Some(&x.id) != i.section.as_ref();
        if o.sections.iter().any(same) {
            return Err(Fault::conflict(format!("You already have a section called {name}. Choose another name.")));
        }
        if was.is_none() && o.sections.len() >= SECTIONS {
            return Err(Fault::conflict(format!("You can have {SECTIONS} sections. Delete one first.")));
        }
        let s = Section { id: i.section.clone().unwrap_or_else(|| tx.new_id()), name };
        if let Some(n) = was {
            o.sections.remove(n);
        }
        let at = i.at.or(was).unwrap_or(o.sections.len()).min(o.sections.len());
        o.sections.insert(at, s.clone());
        if !i.channels.is_empty() {
            for c in mine(tx, &my, &i.channels)? {
                o.placed.insert(c.id, s.id.clone());
            }
        }
        keep(tx, &o)?;
        Ok(s)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichSection {
    pub section: String,
}
operation!(DeleteSection: WhichSection => Nothing, "chat.delete_section", "Delete section", "Removes one of your sections. You stay in its channels, which go back to the others.", DESTRUCTIVE);
impl Command for DeleteSection {
    fn run(tx: &mut Tx, i: WhichSection) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let mut o = of(tx, &my)?;
        let n = o.sections.iter().position(|x| x.id == i.section).ok_or_else(|| Fault::not_found("such section"))?;
        o.sections.remove(n);
        o.placed.retain(|_, s| *s != i.section);
        keep(tx, &o)?;
        Ok(Nothing {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MuteChannelsIn {
    pub channels: Vec<String>,
    /// False to hear everything from them again.
    pub muted: bool,
}
operation!(MuteChannels: MuteChannelsIn => Nothing, "chat.mute_channels", "Mute channels", "Mutes several channels you are in at once, or none of them any more. Messages that mention you by name still reach you.");
impl Command for MuteChannels {
    fn run(tx: &mut Tx, i: MuteChannelsIn) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        for c in mine(tx, &my, &i.channels)? {
            let found = tx.get::<Joined>(&(c.id.clone(), my.clone()))?;
            let bots_muted = found.as_ref().is_some_and(|j| j.bots_muted) && i.muted;
            let at = found.map_or(tx.now(), |j| j.at);
            save(tx, &Joined { channel: c.id.clone(), member: my.clone(), at, muted: i.muted, bots_muted })?;
            tx.emit(&Scope::member(&my), &format!("member:{my}"), &ReadingChanged { conversation: c.subject() })?;
        }
        Ok(Nothing {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SeveralChannels {
    pub channels: Vec<String>,
}
/// What came of leaving one of several channels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LeftChannel {
    pub channel: String,
    pub name: String,
    /// Why you are still in it. Absent if you left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still_in: Option<String>,
}
operation!(LeaveChannels: SeveralChannels => Vec<LeftChannel>, "chat.leave_channels", "Leave channels", "Leaves several channels at once, and says for each that you are still in why that is. You can join public ones again, but have to be invited to private ones.");
impl Command for LeaveChannels {
    fn run(tx: &mut Tx, i: SeveralChannels) -> Result<Vec<LeftChannel>, Fault> {
        let my = me(tx)?;
        let mut all = Vec::new();
        for c in mine(tx, &my, &i.channels)? {
            let name = channels::name_for(tx, &c)?;
            let still_in = if c.kind == ChannelKind::Direct {
                Some("A direct conversation always has the same members. You can mute it.".to_owned())
            } else {
                match channels::expel(tx, &c, &my) {
                    Ok(()) => None,
                    Err(Fault::Refused(r)) => Some(r.message),
                    Err(e) => return Err(e),
                }
            };
            // A team that they are in can still bring them there.
            let through_team = still_in.is_none() && everyone(tx, &c.id)?.contains(&my);
            let still_in = still_in.or_else(|| {
                through_team
                    .then(|| "You are also in this channel through a team, so you still are. Mute it instead.".into())
            });
            all.push(LeftChannel { channel: c.id, name, still_in });
        }
        Ok(all)
    }
}
operation!(KeepChannels: SeveralChannels => Nothing, "chat.keep_channels", "Stay in channels", "Says that you want to stay in channels that you have not read for a while. Leaving them is not suggested again for three months.");
impl Command for KeepChannels {
    fn run(tx: &mut Tx, i: SeveralChannels) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let mut o = of(tx, &my)?;
        for c in mine(tx, &my, &i.channels)? {
            o.kept.insert(c.id, tx.now());
        }
        keep(tx, &o)?;
        Ok(Nothing {})
    }
}
