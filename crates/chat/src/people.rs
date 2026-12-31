//! What people set for themselves, for a group, or for everyone: status and quiet, drafts,
//! scheduled messages, groups, emoji, and how long messages are kept.

use crate::channels::operation as plain;
use crate::messages::{New, forget, post};
use crate::model::*;
use crate::objects::Objects;
use crate::reading::{Nothing, line, operation};
use crate::spot::{self, drop, me, own, save};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use files::File;
use kernel::op::RefusalCode;
use kernel::tx::Page;
use kernel::*;
use rules::chat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::marker::PhantomData;

/// The timers this area has.
pub const SEND: &str = "chat.send";
pub const EXPIRE: &str = "chat.expire";

/// Moves a file that `who` uploaded to where the message is. When a scheduled message is sent, the
/// one acting is Plumbline and not them, so this does not ask who acts.
pub fn place_file(tx: &mut Tx, who: &Actor, id: &str, to: &Scope) -> Result<(), Fault> {
    let mine = Scope::member(&who.member);
    let found = tx.as_system("only the writer's own, checked here", |tx| tx.get::<File>(&id.to_owned()))?;
    let mut f = found
        .filter(|f| f.place == mine)
        .ok_or_else(|| Fault::not_found("unused file of yours with this identifier"))?;
    f.place = to.clone();
    save(tx, &f)
}
pub fn remove_file(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    files::remove(tx, id)
}

/// What others see about someone now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PresenceNow {
    pub emoji: String,
    pub text: String,
    /// They are off, or do not want to be disturbed.
    pub quiet: bool,
    /// When messages reach them again, if they are quiet.
    pub back_at: Option<u64>,
}
pub fn presence(v: &View, member: &str) -> Result<Option<PresenceNow>, Fault> {
    let found = v.as_system("shown to those who share a place with them", |v| v.get::<Presence>(&member.to_owned()))?;
    let Some(p) = found else { return Ok(None) };
    let now = v.now();
    let (hours, dnd) = (p.hours.as_ref().map(WorkingHours::rule), p.do_not_disturb_until.unwrap_or(0));
    let quiet = chat::is_quiet(now, hours, dnd);
    let over = p.until.is_some_and(|u| u <= now);
    Ok(Some(PresenceNow {
        emoji: if over { String::new() } else { p.emoji },
        text: if over { String::new() } else { p.text },
        quiet,
        back_at: quiet.then(|| chat::deliver_at(now, hours, dnd)),
    }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetStatusIn {
    /// Empty to clear the status.
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub emoji: String,
    /// When it ends. Milliseconds since 1970.
    #[serde(default)]
    pub until: Option<u64>,
}
plain!(SetStatus: SetStatusIn => Presence, "chat.set_status", "Set status", "Tells others what you are doing, until a time you choose.");
impl Command for SetStatus {
    fn run(tx: &mut Tx, i: SetStatusIn) -> Result<Presence, Fault> {
        if i.text.chars().count() > 100 || i.emoji.len() > 40 {
            return Err(Fault::invalid("A status has at most 100 characters and one emoji."));
        }
        change_presence(tx, |p| (p.text, p.emoji, p.until) = (i.text.trim().to_owned(), i.emoji, i.until))
    }
}
fn change_presence(tx: &mut Tx, f: impl FnOnce(&mut Presence)) -> Result<Presence, Fault> {
    let my = me(tx)?;
    let mut p = my_presence(tx)?;
    f(&mut p);
    save(tx, &p)?;
    tx.emit(&Scope::org(), &format!("member:{my}"), &PresenceChanged { member: my })?;
    Ok(p)
}
fn my_presence(v: &View) -> Result<Presence, Fault> {
    let my = me(v)?;
    let found = v.as_system("the actor's own", |v| v.get::<Presence>(&my))?;
    Ok(found.unwrap_or(Presence { member: my, ..Presence::default() }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetQuietIn {
    /// When you work. Outside these hours, messages wait until you are back. Leave it out to be reached at any time.
    #[serde(default)]
    pub hours: Option<WorkingHours>,
    /// Hold everything back until then. Milliseconds since 1970.
    #[serde(default)]
    pub do_not_disturb_until: Option<u64>,
    #[serde(default)]
    pub urgent_from: UrgentFrom,
}
plain!(SetQuiet: SetQuietIn => Presence, "chat.set_quiet", "Set quiet times", "Sets your working hours, do not disturb, and whose urgent messages reach you all the same. What is held back arrives when you are back.");
impl Command for SetQuiet {
    fn run(tx: &mut Tx, i: SetQuietIn) -> Result<Presence, Fault> {
        if let Some(h) = &i.hours {
            let fits = h.from < 1440 && h.to < 1440 && h.utc_offset.abs() <= 14 * 60;
            if !fits || h.days.is_empty() || h.days.iter().any(|d| !(1..=7).contains(d)) {
                return Err(Fault::invalid(
                    "Working hours need at least one day from 1, Monday, to 7, Sunday, and times in minutes after midnight.",
                ));
            }
        }
        let p = change_presence(tx, |p| {
            (p.hours, p.do_not_disturb_until, p.urgent_from) = (i.hours, i.do_not_disturb_until, i.urgent_from);
        })?;
        // What was already waiting follows the new times.
        let (hours, dnd) = (p.hours.as_ref().map(WorkingHours::rule), p.do_not_disturb_until.unwrap_or(0));
        let now = tx.now();
        let waiting =
            tx.as_system("the actor's own", |tx| tx.by::<Alert>("unread", &(&p.member,), None, usize::MAX))?;
        for mut a in waiting.items.into_iter().filter(|a| a.deliver_at > now) {
            a.deliver_at = chat::deliver_at(now, hours, dnd);
            save(tx, &a)?;
        }
        Ok(p)
    }
}

plain!(Status: Nothing => Presence, "chat.status", "Your status", "Your own status, working hours, and do not disturb.");
impl Query for Status {
    fn run(v: &View, _: Nothing) -> Result<Presence, Fault> {
        my_presence(v)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SaveDraftIn {
    pub conversation: String,
    /// Empty to throw the draft away.
    pub text: String,
}
operation!(SaveDraft: SaveDraftIn => Nothing, "chat.save_draft", "Save draft", "Keeps what you are writing in a conversation, on all your devices. Nobody else sees it.");
impl<O: Objects> Command for SaveDraft<O> {
    fn run(tx: &mut Tx, i: SaveDraftIn) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let s = spot::spot::<O>(tx, tx.actor(), &i.conversation)?;
        if i.text.len() > 100_000 {
            return Err(Fault::invalid(
                "This draft is too long to be sent as a message. Shorten it, or send it in parts.",
            ));
        }
        let old = own::<Draft>(tx, &(my.clone(), i.conversation.clone()))?;
        match old {
            Some(d) if i.text.trim().is_empty() => drop(tx, &d)?,
            None if i.text.trim().is_empty() => return Ok(Nothing {}),
            _ => {
                let d = Draft { member: my.clone(), conversation: i.conversation, text: i.text, at: tx.now() };
                save(tx, &d)?;
            }
        }
        tx.emit(&Scope::member(&my), &format!("member:{my}"), &DraftChanged { conversation: s.id })?;
        Ok(Nothing {})
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DraftsOut {
    pub drafts: Vec<Draft>,
}
plain!(Drafts: Nothing => DraftsOut, "chat.drafts", "Drafts", "Messages you began and have not sent.");
impl Query for Drafts {
    fn run(v: &View, _: Nothing) -> Result<DraftsOut, Fault> {
        let my = me(v)?;
        let mut drafts = v.as_system("the actor's own", |v| v.list::<Draft>(&(my,), None, 200))?.items;
        drafts.sort_by_key(|d| std::cmp::Reverse(d.at));
        Ok(DraftsOut { drafts })
    }
}

/// A message that waits for its time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Later {
    pub id: String,
    pub conversation: String,
    pub text: String,
    pub files: Vec<String>,
    /// Milliseconds since 1970.
    pub at: u64,
    /// Why it could not be sent at that time. Schedule it again or cancel it.
    pub refused: Option<String>,
}
impl From<Scheduled> for Later {
    fn from(s: Scheduled) -> Self {
        Later { id: s.id, conversation: s.conversation, text: s.text, files: s.files, at: s.at, refused: s.refused }
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ScheduleIn {
    pub conversation: String,
    pub text: String,
    #[serde(default)]
    pub files: Vec<String>,
    /// Milliseconds since 1970, up to a year from now.
    pub at: u64,
}
operation!(Schedule: ScheduleIn => Later, "chat.schedule", "Send later", "Sends a message at a time you choose. Whether you may write there is checked again then, and you are told if it could not be sent.");
impl<O: Objects> Command for Schedule<O> {
    fn run(tx: &mut Tx, i: ScheduleIn) -> Result<Later, Fault> {
        let my = me(tx)?;
        let who = tx.actor().clone();
        if who.run.is_some() {
            return Err(Fault::invalid("A run ends before then. Use a step of its workflow that waits."));
        }
        let s = spot::spot::<O>(tx, &who, &i.conversation)?;
        spot::may_write(tx, &who, &s)?;
        if i.text.trim().is_empty() && i.files.is_empty() {
            return Err(Fault::invalid("Write something first."));
        }
        if i.at <= tx.now() || i.at > tx.now() + 366 * chat::DAY {
            return Err(Fault::invalid("Choose a time in the future, within a year."));
        }
        let actor = Actor { in_person: false, ..who };
        let s = Scheduled {
            id: tx.new_id(),
            actor,
            conversation: s.id,
            origin: tx.origin(&s.place, &[i.text.trim_end()], None)?,
            text: i.text,
            files: i.files,
            at: i.at,
            refused: None,
        };
        save(tx, &s)?;
        tx.at(SEND, &Scope::member(&my), json!({ "member": my, "id": s.id }), s.at)?;
        if let Some(d) = own::<Draft>(tx, &(my.clone(), i.conversation))? {
            drop(tx, &d)?;
        }
        tx.emit(&Scope::member(&my), &format!("member:{my}"), &DraftChanged { conversation: s.conversation.clone() })?;
        Ok(s.into())
    }
}
/// Sends a scheduled message as whoever wrote it, or keeps it with the reason.
pub fn on_send<O: Objects>(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let part = |k: &str| payload[k].as_str().unwrap_or_default().to_owned();
    let Some(mut s) = tx.get::<Scheduled>(&(part("member"), part("id")))? else { return Ok(()) };
    if s.refused.is_some() {
        return Ok(());
    }
    // Checked before anything is written, because what a refusal leaves behind here is kept.
    let ready = may_send::<O>(tx, &s);
    let new = New {
        text: s.text.clone(),
        files: s.files.clone(),
        reaches: Some(usize::MAX),
        origin: Some(s.origin.clone()),
        ..New::default()
    };
    let my = s.actor.member.clone();
    let conversation = s.conversation.clone();
    match ready.and_then(|()| post::<O>(tx, &s.actor.clone(), &conversation, new).map(|_| ())) {
        Ok(()) => tx.remove(&s)?,
        Err(Fault::Refused(r)) => {
            s.refused = Some(r.message);
            tx.put(&s)?;
        }
        Err(other) => return Err(other),
    }
    tx.emit(&Scope::member(&my), &format!("member:{my}"), &DraftChanged { conversation })
}
fn may_send<O: Objects>(v: &View, s: &Scheduled) -> Result<(), Fault> {
    let to = spot::spot::<O>(v, &s.actor, &s.conversation)?;
    spot::may_write(v, &s.actor, &to)?;
    for f in &s.files {
        if v.get::<File>(f)?.is_none_or(|f| f.place != Scope::member(&s.actor.member)) {
            return Err(Fault::not_found("file that belongs to this message"));
        }
    }
    Ok(())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ScheduledOut {
    pub messages: Vec<Later>,
}
plain!(ListScheduled: Nothing => ScheduledOut, "chat.scheduled", "Scheduled", "Your messages that wait for their time, and those that could not be sent.");
impl Query for ListScheduled {
    fn run(v: &View, _: Nothing) -> Result<ScheduledOut, Fault> {
        let my = me(v)?;
        let mut all = v.as_system("the actor's own", |v| v.list::<Scheduled>(&(my,), None, 200))?.items;
        all.sort_by_key(|s| s.at);
        Ok(ScheduledOut { messages: all.into_iter().map(Later::from).collect() })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UnscheduleIn {
    pub id: String,
}
plain!(Unschedule: UnscheduleIn => Later, "chat.unschedule", "Do not send", "Takes back a message that waits for its time. You get its text back.");
impl Command for Unschedule {
    fn run(tx: &mut Tx, i: UnscheduleIn) -> Result<Later, Fault> {
        let my = me(tx)?;
        let s = own::<Scheduled>(tx, &(my.clone(), i.id))?
            .ok_or_else(|| Fault::not_found("such scheduled message. It may have been sent already"))?;
        drop(tx, &s)?;
        tx.emit(&Scope::member(&my), &format!("member:{my}"), &DraftChanged { conversation: s.conversation.clone() })?;
        Ok(s.into())
    }
}

/// Whether someone may add things for the whole organization. Guests may not.
fn is_member(tx: &Tx) -> Result<String, Fault> {
    let my = me(tx)?;
    tx.require(&Scope::org(), Level::Read)?;
    Ok(my)
}
fn may_change(tx: &Tx, made_by: &str) -> Result<(), Fault> {
    if made_by == tx.actor().member || tx.level(&Scope::org())? >= Level::Manage {
        return Ok(());
    }
    Err(Fault::refuse(RefusalCode::Forbidden, "Whoever created this can change it, and so can administrators."))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SaveGroupIn {
    /// What to write after the @: lower-case letters, digits and dashes.
    pub handle: String,
    pub name: String,
    pub members: Vec<String>,
}
plain!(SaveGroup: SaveGroupIn => Group, "chat.save_group", "Save group", "Creates a group of members to mention under one name, or changes who is in it.");
impl Command for SaveGroup {
    fn run(tx: &mut Tx, i: SaveGroupIn) -> Result<Group, Fault> {
        is_member(tx)?;
        let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        let reserved = ["channel", "everyone", "here"].contains(&i.handle.as_str());
        if i.handle.is_empty() || i.handle.len() > 40 || !i.handle.chars().all(fits) || reserved {
            return Err(Fault::invalid(
                "A handle has 1 to 40 lower-case letters, digits or dashes, and is not channel, everyone or here.",
            ));
        }
        if i.name.trim().is_empty() || i.name.chars().count() > 80 || i.members.len() > 1000 {
            return Err(Fault::invalid("A group has a name of up to 80 characters and at most 1000 members."));
        }
        for m in &i.members {
            tx.get::<Member>(m)?.ok_or_else(|| Fault::not_found("such member"))?;
        }
        let old = tx.get::<Group>(&i.handle)?;
        match &old {
            Some(g) => may_change(tx, &g.created_by.member)?,
            None => {
                let called = tx.by::<Member>("handle", &(&i.handle,), None, 1)?;
                // Whether a hidden team has it is not said: then the team wins, for those who see it.
                if tx.level(&Scope::team(&i.handle))? >= Level::Read || !called.items.is_empty() {
                    return Err(Fault::conflict(
                        "A member or team is already mentioned by this name. Choose another handle.",
                    ));
                }
            }
        }
        let created_by = old.map_or_else(|| tx.actor().author(), |g| g.created_by);
        let g = Group { handle: i.handle, name: i.name.trim().into(), members: i.members, created_by };
        save(tx, &g)?;
        tx.emit(&Scope::org(), &format!("group:{}", g.handle), &GroupChanged { group: g.handle.clone() })?;
        Ok(g)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichGroup {
    pub handle: String,
}
plain!(DeleteGroup: WhichGroup => Nothing, "chat.delete_group", "Delete group", "Deletes a group. Messages that mentioned it stay as they are.", DESTRUCTIVE);
impl Command for DeleteGroup {
    fn run(tx: &mut Tx, i: WhichGroup) -> Result<Nothing, Fault> {
        is_member(tx)?;
        let g = tx.get::<Group>(&i.handle)?.ok_or_else(|| Fault::not_found("such group"))?;
        may_change(tx, &g.created_by.member)?;
        drop(tx, &g)?;
        tx.emit(&Scope::org(), &format!("group:{}", g.handle), &GroupChanged { group: g.handle })?;
        Ok(Nothing {})
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Paging {
    #[serde(default)]
    pub after: Option<String>,
}
plain!(Groups: Paging => Page<Group>, "chat.groups", "Groups", "Groups of members that can be mentioned under one name.");
impl Query for Groups {
    fn run(v: &View, i: Paging) -> Result<Page<Group>, Fault> {
        v.list(&(), i.after.as_deref(), 200)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddEmojiIn {
    /// Written between colons: `shipit` for `:shipit:`.
    pub name: String,
    /// A PNG, GIF, JPEG or WebP picture of up to 64 KB, in base64.
    #[schemars(extend("contentEncoding" = "base64"))]
    pub base64: String,
}
plain!(AddEmoji: AddEmojiIn => Emoji, "chat.add_emoji", "Add emoji", "Adds a picture that everyone in the organization can use as an emoji.");
impl Command for AddEmoji {
    fn run(tx: &mut Tx, i: AddEmojiIn) -> Result<Emoji, Fault> {
        is_member(tx)?;
        let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
        if i.name.is_empty() || i.name.len() > 32 || !i.name.chars().all(fits) {
            return Err(Fault::invalid(
                "An emoji's name has 1 to 32 lower-case letters, digits, dashes or underscores.",
            ));
        }
        if tx.get::<Emoji>(&i.name)?.is_some() {
            return Err(Fault::conflict(
                "There is already an emoji with this name. Remove it first, or choose another name.",
            ));
        }
        let bytes = STANDARD.decode(i.base64.as_bytes()).map_err(|_| Fault::invalid("The picture is not base64."))?;
        // From the contents, so that nothing but a picture is ever shown as one.
        let media = match bytes.as_slice() {
            [0x89, b'P', b'N', b'G', ..] => "image/png",
            [b'G', b'I', b'F', b'8', ..] => "image/gif",
            [0xff, 0xd8, 0xff, ..] => "image/jpeg",
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
            _ => return Err(Fault::invalid("Use a PNG, GIF, JPEG or WebP picture.")),
        };
        if bytes.len() > 64 << 10 {
            return Err(Fault::invalid("This picture is over 64 KB. Make it smaller: 128 by 128 pixels is enough."));
        }
        let image = format!("data:{media};base64,{}", STANDARD.encode(&bytes));
        let e = Emoji { name: i.name, image, by: tx.actor().author() };
        save(tx, &e)?;
        tx.emit(&Scope::org(), &format!("emoji:{}", e.name), &EmojiChanged { emoji: e.name.clone() })?;
        Ok(e)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichEmoji {
    pub name: String,
}
plain!(RemoveEmoji: WhichEmoji => Nothing, "chat.remove_emoji", "Remove emoji", "Removes one of the organization's own emoji. Where it was used, its name shows instead.", DESTRUCTIVE);
impl Command for RemoveEmoji {
    fn run(tx: &mut Tx, i: WhichEmoji) -> Result<Nothing, Fault> {
        is_member(tx)?;
        let e = tx.get::<Emoji>(&i.name)?.ok_or_else(|| Fault::not_found("such emoji"))?;
        may_change(tx, &e.by.member)?;
        drop(tx, &e)?;
        tx.emit(&Scope::org(), &format!("emoji:{}", e.name), &EmojiChanged { emoji: e.name })?;
        Ok(Nothing {})
    }
}
plain!(ListEmoji: Paging => Page<Emoji>, "chat.emoji", "Emoji", "The organization's own emoji.");
impl Query for ListEmoji {
    fn run(v: &View, i: Paging) -> Result<Page<Emoji>, Fault> {
        me(v)?;
        v.as_system("guests see them in messages too", |v| v.list(&(), i.after.as_deref(), 200))
    }
}

plain!(SetRetention: Retention => Retention, "chat.set_retention", "Set how long messages are kept", "Sets how many days messages are kept in public channels, private channels and direct messages. Older ones are removed for good. Discussions of tickets, pull requests and runs are kept as long as those are.", DESTRUCTIVE);
impl Command for SetRetention {
    fn run(tx: &mut Tx, i: Retention) -> Result<Retention, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        if [i.public, i.private, i.direct].contains(&Some(0)) {
            return Err(Fault::invalid("Messages are kept for at least 1 day. Leave one out to keep them for ever."));
        }
        let old = tx.get::<Retention>(&())?.unwrap_or_default();
        for (name, days) in [("public", old.public), ("private", old.private), ("direct", old.direct)] {
            spot::clear(tx, name, days)?;
        }
        tx.put(&i)?;
        arm(tx)?;
        tx.emit(&Scope::org(), "org", &RetentionChanged { channel: None })?;
        Ok(i)
    }
}
plain!(GetRetention: Nothing => Retention, "chat.retention", "How long messages are kept", "How many days messages are kept in each kind of channel. A channel can have a shorter time of its own.");
impl Query for GetRetention {
    fn run(v: &View, _: Nothing) -> Result<Retention, Fault> {
        me(v)?;
        Ok(v.as_system("everyone may know", |v| v.get::<Retention>(&()))?.unwrap_or_default())
    }
}

/// That the timer that removes old messages is set.
#[derive(Clone, Serialize, Deserialize)]
struct Armed {}
impl Record for Armed {
    const TABLE: &'static str = "chat_expiry_armed";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
/// Makes sure that old messages are looked for. They stop being shown at once, by the clock. This
/// only removes them from storage.
pub fn arm(tx: &mut Tx) -> Result<(), Fault> {
    if !tx.is_taken::<Armed>(&())? {
        save(tx, &Armed {})?;
        tx.at(EXPIRE, &Scope::org(), json!({}), tx.now())?;
    }
    Ok(())
}
/// Removes messages past their time, some in each commit, and looks again an hour later.
pub fn on_expire(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    const MOST: usize = 200;
    let mut left = MOST;
    let mut after = payload["after"].as_str().map(str::to_owned);
    loop {
        let page = tx.list::<Conversation>(&(), after.as_deref(), 20)?;
        for c in page.items {
            while left > 0 {
                let removed = expire(tx, &c.id, left)?;
                left -= removed;
                if removed == 0 {
                    break;
                }
            }
        }
        if left == 0 {
            // More of the same, in a commit of its own, so that others get their turn.
            tx.at(EXPIRE, &Scope::org(), json!({ "after": after }), tx.now())?;
            return Ok(());
        }
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    tx.at(EXPIRE, &Scope::org(), json!({}), tx.now() + 60 * chat::MINUTE)?;
    Ok(())
}
/// Removes the oldest messages of one conversation that are past their time. They are always at
/// its beginning (`rules::chat::is_kept`).
fn expire(tx: &mut Tx, conversation: &str, most: usize) -> Result<usize, Fault> {
    let Some(mut c) = line(tx, conversation)?.filter(|c| c.channel.is_some()) else { return Ok(0) };
    let mut removed = 0;
    while c.first <= c.last && removed < most {
        let key = (c.id.clone(), (c.first - 1) / BLOCK, c.first);
        if let Some(m) = tx.get::<Message>(&key)? {
            if spot::is_kept(tx, &m)? {
                break;
            }
            for f in &m.files {
                remove_file(tx, f)?;
            }
            forget(tx, &m)?;
            crate::answers::written_with(tx, &m, &[])?;
            tx.remove(&m)?;
            if m.deleted_by.is_none() {
                c.count = c.count.saturating_sub(1);
            }
            removed += 1;
        }
        c.first += 1;
    }
    if removed > 0 {
        c.changed = tx.seq();
        tx.put(&c)?;
        let e = MessagesExpired { conversation: c.id.clone(), upto: c.first - 1 };
        tx.emit(&c.place, &c.id, &e)?;
    }
    Ok(removed)
}
