//! Channels shared between two organizations (CHAT-13).
//!
//! The channel stays in the organization it was made in, the host. Members of the other
//! organization, its partner, take part as guests there. The partner decides who of its members
//! that is, and the host decides whether it is shared at all.
//!
//! Each organization has a log of its own and nothing commits in both. So each keeps what it
//! decided, and a worker compares the two: it tells the host what the partner wants now, and then
//! the partner how the channel is now. It always carries the whole of it and not a change, so
//! doing it twice, late, or in another order ends the same.

use crate::channels::{admit, expel, open_channel, operation};
use crate::model::*;
use crate::objects::Objects;
use crate::people::arm;
use crate::reading::{Nothing, Writer, author};
use crate::spot::{clear, days, me, setting, settings};
use kernel::op::ACCOUNTS;
use kernel::record::index;
use kernel::*;
use rules::chat::shortest;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const CARRY: &str = "chat.carry_share";
/// Longer than it takes.
const HOLD: u64 = rules::chat::MINUTE;
/// As many people of one partner as a channel can have.
const MOST: usize = 500;

/// One of the partner's members, and who they are here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Visiting {
    pub theirs: String,
    pub ours: String,
    /// They were in the channel by themselves before, and stay when the sharing ends.
    pub was_in: bool,
}
/// The host's side: that a channel is offered to, or shared with, another organization.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shared {
    pub id: String,
    pub channel: String,
    /// SHA-256 of the secret in the link that offers it.
    pub hash: String,
    pub by: String,
    pub at: u64,
    /// Nobody yet, while it is only offered.
    pub with: Option<String>,
    /// The partner's name for itself.
    pub name: String,
    /// The partner's own setting for a channel like this.
    pub keep_days: Option<u32>,
    pub members: Vec<Visiting>,
    /// Which of the partner's wishes this is. Older ones that arrive later are ignored.
    pub wish: u64,
    pub ended: bool,
}
impl Record for Shared {
    const TABLE: &'static str = "channel_shared";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::channel(&self.channel)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        if self.ended { Vec::new() } else { vec![index("channel", (&self.channel, self.at))] }
    }
}

/// That someone is a guest here only because their organization brought them into a channel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Visitor {
    member: String,
    from: String,
}
impl Record for Visitor {
    const TABLE: &'static str = "visitor";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    /// The other organization has not answered yet.
    Asking,
    Open,
    /// The offer was not good, or not any more.
    Refused,
    /// One of the two organizations stopped sharing it.
    Ended,
}
/// The partner's side: a channel of another organization that this one takes part in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Linked {
    pub id: String,
    pub host: String,
    pub hash: String,
    pub by: String,
    pub state: LinkState,
    /// Who of this organization is in it.
    pub members: BTreeSet<String>,
    /// Goes up with every change made here.
    pub wish: u64,
    /// What the host last said, and how far its log was then.
    pub now: Option<There>,
    pub seen: u64,
}
impl Record for Linked {
    const TABLE: &'static str = "channel_linked";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
/// The channel as its host has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct There {
    pub channel: String,
    pub name: String,
    pub purpose: String,
    pub archived: bool,
    /// The name of the organization it belongs to.
    pub organization: String,
    /// How long messages are kept: the shorter time of the two organizations.
    pub keep_days: Option<u32>,
}

/// A channel's sharing, as anyone in the channel may see it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ShareOut {
    pub id: String,
    pub channel: String,
    /// The address of the organization it is shared with. Absent while nobody took up the offer.
    pub with: Option<String>,
    pub name: String,
    /// Who of theirs is in the channel.
    pub members: Vec<Writer>,
    /// The other organization's own setting. The shortest one counts.
    pub their_days: Option<u32>,
    /// How long messages are kept now.
    pub keep_days: Option<u32>,
    pub by: Writer,
}
fn show(v: &View, c: &Channel, s: Shared) -> Result<ShareOut, Fault> {
    Ok(ShareOut {
        keep_days: days(v, c)?,
        members: s.members.iter().map(|m| author(v, &m.ours)).collect::<Result<_, _>>()?,
        by: author(v, &s.by)?,
        id: s.id,
        channel: s.channel,
        with: s.with,
        name: s.name,
        their_days: s.keep_days,
    })
}
/// Whom a channel is shared with, for everyone in it. Offers are only for those who manage it.
pub fn of_channel(v: &View, c: &Channel) -> Result<Vec<ShareOut>, Fault> {
    let manages = v.level(&c.place())? >= Level::Manage;
    let all = v.by::<Shared>("channel", &(&c.id,), None, 100)?.items;
    all.into_iter().filter(|s| manages || s.with.is_some()).map(|s| show(v, c, s)).collect()
}

fn is_hash(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn check(hash: &str) -> Result<(), Fault> {
    if is_hash(hash) { Ok(()) } else { Err(Fault::invalid("Give the hash as a SHA-256 in lower-case hexadecimal.")) }
}
/// Asks for the two sides to be compared, in the same commit as what changed.
fn carry_soon(tx: &mut Tx, host: &str, partner: &str, share: &str) -> Result<(), Fault> {
    let now = tx.now();
    tx.effect(CARRY, &Scope::org(), json!({ "host": host, "partner": partner, "share": share }), now)?;
    Ok(())
}

operation!(Share: ShareIn => ShareOut, "chat.share_channel", "Share with another organization", "Offers a channel to another organization, through a link that works once. Its administrators choose who of their members joins. They see everything in the channel, also what was written before, and messages are kept for the shorter time of the two organizations.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ShareIn {
    pub channel: String,
    /// SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that goes into
    /// the link. Plumbline never sees the secret.
    pub hash: String,
}
impl Command for Share {
    fn run(tx: &mut Tx, i: ShareIn) -> Result<ShareOut, Fault> {
        let my = me(tx)?;
        let c = open_channel(tx, &i.channel)?;
        tx.require(&c.place(), Level::Manage)?;
        check(&i.hash)?;
        if tx.by::<Shared>("channel", &(&c.id,), None, 100)?.items.len() >= 20 {
            return Err(Fault::conflict("A channel can be shared with at most 20 organizations."));
        }
        let s = Shared {
            id: tx.new_id(),
            channel: c.id.clone(),
            hash: i.hash,
            by: my,
            at: tx.now(),
            with: None,
            name: String::new(),
            keep_days: None,
            members: Vec::new(),
            wish: 0,
            ended: false,
        };
        tx.put(&s)?;
        tx.emit(&c.place(), &c.subject(), &ChannelShared { share: s.id.clone(), channel: c.id.clone() })?;
        show(tx, &c, s)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichShare {
    pub share: String,
}
operation!(StopSharing: WhichShare => Nothing, "chat.stop_sharing", "Stop sharing", "Ends the sharing of a channel with another organization, or takes back the offer. Its members lose access at once. What they wrote stays.", DESTRUCTIVE);
impl Command for StopSharing {
    fn run(tx: &mut Tx, i: WhichShare) -> Result<Nothing, Fault> {
        let s = tx.get::<Shared>(&i.share)?.filter(|s| !s.ended).ok_or_else(|| Fault::not_found("such share"))?;
        tx.require(&s.scope(), Level::Manage)?;
        // Here and now. Whoever they are outside this channel is settled by the worker.
        end(tx, s)?;
        Ok(Nothing {})
    }
}
fn end(tx: &mut Tx, mut s: Shared) -> Result<(), Fault> {
    let host = tx.realm().to_owned();
    tx.as_system("decided by whoever may end it", |tx| {
        let c = tx.get::<Channel>(&s.channel)?.ok_or_else(|| Fault::not_found("such channel"))?;
        for m in std::mem::take(&mut s.members) {
            leave(tx, &c, &m)?;
        }
        s.ended = true;
        tx.put(&s)?;
        settle_days(tx, c.clone())?;
        if let Some(partner) = &s.with {
            carry_soon(tx, &host, partner, &s.id)?;
        }
        tx.emit(&c.place(), &c.subject(), &ChannelShared { share: s.id.clone(), channel: c.id.clone() })
    })
}

fn leave(tx: &mut Tx, c: &Channel, m: &Visiting) -> Result<(), Fault> {
    let key = (c.id.clone(), m.ours.clone());
    // They may have left by themselves, or been removed.
    if !m.was_in && tx.is_taken::<Joined>(&key)? {
        expel(tx, c, &m.ours)?;
    }
    Ok(())
}

/// Works out again how long the channel's partners want messages kept.
fn settle_days(tx: &mut Tx, mut c: Channel) -> Result<(), Fault> {
    let all = tx.by::<Shared>("channel", &(&c.id,), None, usize::MAX)?.items;
    let theirs: Vec<Option<u32>> = all.iter().filter(|s| s.with.is_some()).map(|s| s.keep_days).collect();
    let new = shortest(&theirs);
    if new != c.partner_days {
        // What the old time removed stays gone.
        clear(tx, &c.id, c.partner_days)?;
        c.partner_days = new;
        tx.put(&c)?;
        arm(tx)?;
        tx.emit(&c.place(), &c.subject(), &RetentionChanged { channel: Some(c.id.clone()) })?;
    }
    Ok(())
}

// The partner's side.

/// A channel of another organization, for the members who are in it and those who decide that.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LinkOut {
    pub id: String,
    /// The address of the organization the channel belongs to.
    pub host: String,
    pub state: LinkState,
    /// Absent until the other organization answered.
    pub now: Option<There>,
    /// Who of this organization is in it.
    pub members: Vec<Writer>,
    /// Where it opens, if you are in it.
    pub path: Option<String>,
}
fn out(v: &View, l: Linked) -> Result<LinkOut, Fault> {
    let open = l.state == LinkState::Open && l.members.contains(&v.actor().member);
    Ok(LinkOut {
        path: l.now.as_ref().filter(|_| open).map(|n| format!("/{}/chat/c/{}", l.host, n.channel)),
        members: l.members.iter().map(|m| author(v, m)).collect::<Result<_, _>>()?,
        id: l.id,
        host: l.host,
        state: l.state,
        now: l.now,
    })
}

operation!(ListShared: Nothing => Vec<LinkOut>, "chat.shared", "Channels of other organizations", "Channels that other organizations share with this one: those you are in, or all of them if you manage the organization.");
impl Query for ListShared {
    fn run(v: &View, _: Nothing) -> Result<Vec<LinkOut>, Fault> {
        let my = me(v)?;
        let manages = v.level(&Scope::org())? >= Level::Manage;
        let all = v.as_system("filtered below", |v| v.list::<Linked>(&(), None, 1000))?.items;
        all.into_iter()
            .filter(|l| manages || (l.state == LinkState::Open && l.members.contains(&my)))
            .map(|l| out(v, l))
            .collect()
    }
}

operation!(Connect: ConnectIn => LinkOut, "chat.connect_channel", "Connect a shared channel", "Takes up another organization's offer to share a channel, from the link they sent. Then choose who of this organization is in it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ConnectIn {
    /// The address of the organization that offers it, from the link.
    pub host: String,
    pub share: String,
    /// SHA-256, in lower-case hexadecimal, of the secret in the link.
    pub hash: String,
    /// Who of this organization is in it.
    #[serde(default)]
    pub members: BTreeSet<String>,
}
impl Command for Connect {
    fn run(tx: &mut Tx, i: ConnectIn) -> Result<LinkOut, Fault> {
        let my = me(tx)?;
        tx.require(&Scope::org(), Level::Manage)?;
        check(&i.hash)?;
        if i.host == tx.realm() {
            return Err(Fault::conflict("This channel is your own organization's. Send the link to the other one."));
        }
        let before = tx.get::<Linked>(&i.share)?;
        if before.as_ref().is_some_and(|l| l.state != LinkState::Refused) {
            return Err(Fault::conflict("This channel is already connected."));
        }
        may_join(tx, &i.members)?;
        let l = Linked {
            id: i.share,
            host: i.host,
            hash: i.hash,
            by: my,
            state: LinkState::Asking,
            members: i.members,
            wish: before.map_or(1, |l| l.wish + 1),
            now: None,
            seen: 0,
        };
        changed(tx, &l)?;
        out(tx, l)
    }
}
/// Refuses members that another organization could not recognise.
fn may_join(tx: &Tx, all: &BTreeSet<String>) -> Result<(), Fault> {
    if all.len() > MOST {
        return Err(Fault::invalid(format!("At most {MOST} members of one organization can be in a shared channel.")));
    }
    for id in all {
        let m = tx.get::<Member>(id)?.filter(|m| m.active).ok_or_else(|| Fault::not_found("such member"))?;
        if m.is_agent() {
            return Err(Fault::conflict(format!(
                "{} is an agent. Only people can take part in another organization's channel.",
                m.name
            )));
        }
        if m.role == Role::Guest {
            return Err(Fault::conflict(format!(
                "{} is a guest here, and does not speak for this organization. Choose a member.",
                m.name
            )));
        }
        if m.account.is_none() {
            return Err(Fault::conflict(format!(
                "{} has not signed in with an account yet, so another organization cannot recognise them. Ask them to sign in first.",
                m.name
            )));
        }
    }
    Ok(())
}
fn changed(tx: &mut Tx, l: &Linked) -> Result<(), Fault> {
    tx.put(l)?;
    let partner = tx.realm().to_owned();
    carry_soon(tx, &l.host, &partner, &l.id)?;
    tx.emit(&Scope::org(), &format!("share:{}", l.id), &ChannelConnected { share: l.id.clone() })
}
fn linked(tx: &Tx, id: &str) -> Result<Linked, Fault> {
    tx.require(&Scope::org(), Level::Manage)?;
    let open = |l: &Linked| matches!(l.state, LinkState::Asking | LinkState::Open);
    tx.get::<Linked>(&id.to_owned())?.filter(open).ok_or_else(|| Fault::not_found("such shared channel"))
}

operation!(SetShared: SetSharedIn => LinkOut, "chat.set_shared_members", "Choose who is in a shared channel", "Sets who of this organization is in a channel that another organization shares. Those left out lose access.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetSharedIn {
    pub share: String,
    /// All of them.
    pub members: BTreeSet<String>,
}
impl Command for SetShared {
    fn run(tx: &mut Tx, i: SetSharedIn) -> Result<LinkOut, Fault> {
        let l = linked(tx, &i.share)?;
        may_join(tx, &i.members.difference(&l.members).cloned().collect())?;
        if i.members.len() > MOST {
            return Err(Fault::invalid(format!(
                "At most {MOST} members of one organization can be in a shared channel."
            )));
        }
        let l = Linked { members: i.members, wish: l.wish + 1, ..l };
        changed(tx, &l)?;
        out(tx, l)
    }
}

operation!(Disconnect: WhichShare => Nothing, "chat.disconnect_channel", "Leave a shared channel", "Ends this organization's part in a channel that another one shares. Its members lose access to it. What they wrote stays there.", DESTRUCTIVE);
impl Command for Disconnect {
    fn run(tx: &mut Tx, i: WhichShare) -> Result<Nothing, Fault> {
        let l = linked(tx, &i.share)?;
        let l = Linked { state: LinkState::Ended, members: BTreeSet::new(), wish: l.wish + 1, ..l };
        changed(tx, &l)?;
        Ok(Nothing {})
    }
}

/// Keeps both sides in step with what happens around them: someone leaves the partner, either
/// organization changes how long messages are kept, or the channel gets another name.
pub fn on_change(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    match e.kind.as_str() {
        "member.removed" => {
            let gone = e.data["member"].as_str().unwrap_or_default();
            for mut l in tx.list::<Linked>(&(), None, usize::MAX)?.items {
                if l.members.remove(gone) {
                    l.wish += 1;
                    changed(tx, &l)?;
                }
            }
        }
        "chat.retention" if e.data["channel"].is_null() => {
            for mut l in tx.list::<Linked>(&(), None, usize::MAX)?.items {
                if l.state == LinkState::Open {
                    l.wish += 1;
                    changed(tx, &l)?;
                }
            }
            for s in tx.list::<Shared>(&(), None, usize::MAX)?.items {
                tell(tx, &s)?;
            }
        }
        "chat.retention" | "channel.changed" | "channel.archived" => {
            let channel = e.data["channel"].as_str().unwrap_or_default().to_owned();
            for s in tx.by::<Shared>("channel", &(channel,), None, usize::MAX)?.items {
                tell(tx, &s)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn tell(tx: &mut Tx, s: &Shared) -> Result<(), Fault> {
    let host = tx.realm().to_owned();
    match &s.with {
        Some(partner) if !s.ended => carry_soon(tx, &host, partner, &s.id),
        _ => Ok(()),
    }
}

// Between the two.

/// What the partner wants, as it is told to the host.
#[derive(Clone, Debug)]
pub struct Wish {
    n: u64,
    hash: String,
    over: bool,
    partner: String,
    name: String,
    keep: Retention,
    /// Their identifier there, their account, and their name.
    members: Vec<(String, String, String)>,
}

fn name_of(v: &View, realm: &str) -> Result<String, Fault> {
    let found = v.list::<Organization>(&(), None, 1)?.items.into_iter().next();
    Ok(found.map_or_else(|| realm.to_owned(), |o| o.name))
}

/// Compares the two sides of one shared channel, if any waits for it.
pub fn work<O: Objects>(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(e) = engine.take_effect(realm, CARRY, "shared channels", HOLD, now)? else { return Ok(false) };
    let word = |k: &str| e.payload[k].as_str().unwrap_or_default().to_owned();
    carry::<O>(engine, &word("host"), &word("partner"), &word("share"), now)?;
    engine.finish_effect(realm, &e, Value::Null, now).map(|_| true)
}
fn carry<O: Objects>(engine: &Engine, host: &str, partner: &str, share: &str, now: u64) -> Result<(), Fault> {
    let Some(wish) = ask(engine, partner, share, now)? else { return Ok(()) };
    let answer = tell_host::<O>(engine, host, share, wish, now)?;
    tell_partner(engine, partner, share, answer, now)
}
// The three steps of it. A worker can stop between any two of them, and go on after another did
// the same with something newer.

pub fn ask(engine: &Engine, partner: &str, share: &str, now: u64) -> Result<Option<Wish>, Fault> {
    let look = |v: &View| v.as_system("told only to the host", |v| wish(v, partner, share));
    Ok(engine.look(partner, Actor::nobody("system"), now, look)?.0)
}
/// What the host answers: nothing if there is no such offer, and otherwise how the channel is, if
/// it is still shared, and how far its log was.
pub type Answered = Option<(Option<There>, u64)>;
pub fn tell_host<O: Objects>(
    engine: &Engine,
    host: &str,
    share: &str,
    wish: Wish,
    now: u64,
) -> Result<Answered, Fault> {
    // Asking a log that does not exist would begin it.
    // The log of the accounts is no organization.
    if host == ACCOUNTS || !engine.realms()?.iter().any(|r| r == host) {
        return Ok(None);
    }
    let id = share.to_owned();
    let r = engine.system(host, "chat.share_wished", now, move |tx| Ok(grant_wish::<O>(tx, &id, &wish)?.into()))?;
    if r.output == Value::Bool(false) {
        return Ok(None);
    }
    let look = |v: &View| v.as_system("told only to the partner", |v| there(v, host, share));
    engine.look(host, Actor::nobody("system"), now, look).map(Some)
}
pub fn tell_partner(engine: &Engine, partner: &str, share: &str, answer: Answered, now: u64) -> Result<(), Fault> {
    let id = share.to_owned();
    engine.system(partner, "chat.share_answered", now, move |tx| {
        let Some(mut l) = tx.get::<Linked>(&id)? else { return Ok(Value::Null) };
        let before = l.clone();
        match answer {
            // Only what was never open can be refused.
            None if l.state == LinkState::Asking => l.state = LinkState::Refused,
            None => {}
            // Something newer is known already.
            Some((_, at)) if l.seen > at => {}
            Some((None, at)) => {
                (l.state, l.seen) = (LinkState::Ended, at);
                l.members.clear();
            }
            Some((Some(_), _)) if l.state == LinkState::Ended => {}
            Some((Some(there), at)) => {
                (l.state, l.seen) = (LinkState::Open, at);
                l.now = Some(there);
            }
        }
        if l != before {
            tx.put(&l)?;
        }
        if (l.state, &l.now) != (before.state, &before.now) {
            tx.emit(&Scope::org(), &format!("share:{id}"), &ChannelConnected { share: id.clone() })?;
        }
        Ok(Value::Null)
    })?;
    Ok(())
}
fn wish(v: &View, partner: &str, share: &str) -> Result<Option<Wish>, Fault> {
    let Some(l) = v.get::<Linked>(&share.to_owned())? else { return Ok(None) };
    let mut members = Vec::new();
    for id in &l.members {
        if let Some(m) = v.get::<Member>(id)?.filter(|m| m.active)
            && let Some(account) = m.account
        {
            members.push((id.clone(), account, m.name));
        }
    }
    Ok(Some(Wish {
        n: l.wish,
        hash: l.hash,
        over: !matches!(l.state, LinkState::Asking | LinkState::Open),
        partner: partner.to_owned(),
        name: name_of(v, partner)?,
        keep: settings(v)?,
        members,
    }))
}
/// How the channel is now. `None` if it is not shared any more.
fn there(v: &View, host: &str, share: &str) -> Result<Option<There>, Fault> {
    let Some(s) = v.get::<Shared>(&share.to_owned())?.filter(|s| !s.ended) else { return Ok(None) };
    let Some(c) = v.get::<Channel>(&s.channel)? else { return Ok(None) };
    Ok(Some(There {
        keep_days: days(v, &c)?,
        organization: name_of(v, host)?,
        channel: c.id,
        name: c.name,
        purpose: c.purpose,
        archived: c.archived,
    }))
}
/// Brings the host in line with what the partner wants. False if there is no such offer.
fn grant_wish<O: Objects>(tx: &mut Tx, share: &str, w: &Wish) -> Result<bool, Fault> {
    let Some(mut s) = tx.get::<Shared>(&share.to_owned())?.filter(|s| s.hash == w.hash) else { return Ok(false) };
    if s.with.as_ref().is_some_and(|p| *p != w.partner) || (s.with.is_none() && s.ended) {
        return Ok(false);
    }
    let first = s.with.is_none();
    let Some(c) = tx.get::<Channel>(&s.channel)? else { return Ok(false) };
    if s.ended || w.n < s.wish {
        return part_with_strangers::<O>(tx, &w.partner).map(|()| true);
    }
    if w.over {
        // Also if they took it up and left before this was heard of. Forgetting it would let their older
        // wish in, should that still be on its way, and nothing would ever end it.
        end(tx, Shared { with: Some(w.partner.clone()), name: w.name.clone(), wish: w.n, ..s })?;
        return part_with_strangers::<O>(tx, &w.partner).map(|()| true);
    }
    let before = s.clone();
    (s.with, s.name, s.wish) = (Some(w.partner.clone()), w.name.clone(), w.n);
    s.keep_days = setting(&w.keep, c.kind);
    let (stay, go): (Vec<_>, Vec<_>) =
        s.members.into_iter().partition(|m| w.members.iter().any(|(id, ..)| *id == m.theirs));
    s.members = stay;
    for m in &go {
        leave(tx, &c, m)?;
    }
    for (theirs, account, name) in &w.members {
        if s.members.iter().any(|m| m.theirs == *theirs) {
            continue;
        }
        let known = tx.by::<Member>("account", &(account,), None, 1)?.items.into_iter().next();
        let m = O::welcome(tx, account, name)?;
        if known.is_none_or(|k| !k.active || k.role == Role::Outsider) {
            tx.put(&Visitor { member: m.id.clone(), from: w.partner.clone() })?;
        }
        let was_in = tx.is_taken::<Joined>(&(c.id.clone(), m.id.clone()))?;
        admit(tx, &c, &m, Level::Write)?;
        s.members.push(Visiting { theirs: theirs.clone(), ours: m.id, was_in });
    }
    if s != before {
        tx.put(&s)?;
        settle_days(tx, c.clone())?;
    }
    if first || s.members != before.members {
        tx.emit(&c.place(), &c.subject(), &ChannelShared { share: s.id.clone(), channel: c.id.clone() })?;
    }
    part_with_strangers::<O>(tx, &w.partner)?;
    Ok(true)
}
/// Ends the membership of guests who were only here for shared channels and are in none now.
fn part_with_strangers<O: Objects>(tx: &mut Tx, partner: &str) -> Result<(), Fault> {
    let here: BTreeSet<String> = tx
        .list::<Shared>(&(), None, usize::MAX)?
        .items
        .into_iter()
        .filter(|s| !s.ended)
        .flat_map(|s| s.members.into_iter().map(|m| m.ours))
        .collect();
    for v in tx.list::<Visitor>(&(), None, usize::MAX)?.items {
        if v.from != partner || here.contains(&v.member) {
            continue;
        }
        tx.remove(&v)?;
        // Someone who was made a member since then stays.
        if let Some(m) = tx.get::<Member>(&v.member)?.filter(|m| m.active && m.role == Role::Guest) {
            O::part(tx, m)?;
        }
    }
    Ok(())
}
