//! Writing: messages, edits, reactions, pins, and what a message sets off.

use crate::channels::{everyone, team_members};
use crate::model::*;
use crate::objects::Objects;
use crate::reading::{Nothing, Shown, line, operation, show};
use crate::spot::{self, Spot, drop, is_kept, may_write, me, own, save};
use crate::text::{self, References};
use kernel::op::RefusalCode;
use kernel::trust::{Origin, Untrusted};
use kernel::*;
use rules::chat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

/// Mentioning more people than this has to be confirmed.
pub const LARGE: usize = 20;
const LONGEST: usize = 20_000;

/// What to post. Everything but the text can be left at its default.
#[derive(Clone, Default)]
pub struct New {
    pub text: String,
    pub files: Vec<String>,
    /// A reply that is also shown in the channel.
    pub in_channel_too: bool,
    pub urgent: bool,
    /// How many people the writer agreed to reach.
    pub reaches: Option<usize>,
    pub shows: Option<String>,
    /// The part of an object it is about, such as `pull:12#line-3`, for the area that owns it.
    pub part: Option<String>,
    pub decision: Option<String>,
    pub progress: Option<MessageProgress>,
    /// Members to tell although the text does not name them, such as those asked to decide.
    pub tell: Vec<String>,
    /// Where the text came from, when it was not written just now.
    pub origin: Option<Origin>,
    /// Alerts nobody, because what they wait for comes later.
    pub quietly: bool,
}

/// Who a text is meant for, each for the strongest reason.
#[derive(Default)]
struct Reach {
    to: BTreeMap<String, Why>,
    /// Names that more than one member has.
    unclear: Vec<String>,
    /// Mentioned members who cannot read this conversation.
    cannot_read: Vec<String>,
}

/// Members, teams and groups by the name after the @, as `who` can see them.
fn reach(tx: &View, who: &Actor, s: &Spot, refs: &References, tell: &[String]) -> Result<Reach, Fault> {
    let mut out = Reach::default();
    let rank = |w: Why| match w {
        Why::Decision => 0,
        Why::Answer | Why::Mention => 1,
        Why::Direct => 2,
        Why::Group => 3,
        _ => 4,
    };
    let mut wanted: BTreeMap<String, Why> = BTreeMap::new();
    let mut want = |m: String, why: Why| {
        let w = wanted.entry(m).or_insert(why);
        if rank(why) < rank(*w) {
            *w = why;
        }
    };
    let sees_members = tx.level_for(who, &Scope::org())? >= Level::Read;
    let here = match &s.channel {
        Some(c) => everyone(tx, &c.id)?,
        None => BTreeSet::new(),
    };
    for name in &refs.mentions {
        if let Some(id) = name.strip_prefix("member:") {
            want(id.to_owned(), Why::Mention);
            continue;
        }
        if name == "channel" || name == "everyone" {
            here.iter().for_each(|m| want(m.clone(), Why::Everyone));
            continue;
        }
        let called = tx.as_system("what is shown is limited to members the writer can see", |v| {
            v.by::<Member>("handle", &(name,), None, 20)
        });
        let mut called: Vec<Member> = called?.items.into_iter().filter(|m| m.active).collect();
        called.retain(|m| sees_members || here.contains(&m.id));
        // Someone who is here is more likely to be meant than someone who is not.
        if called.len() > 1 && called.iter().filter(|m| here.contains(&m.id)).count() == 1 {
            called.retain(|m| here.contains(&m.id));
        }
        match called.as_slice() {
            [one] => {
                want(one.id.clone(), Why::Mention);
                continue;
            }
            [] => {}
            _ => {
                out.unclear.push(name.clone());
                continue;
            }
        }
        if tx.level_for(who, &Scope::team(name))? >= Level::Read {
            team_members(tx, name)?.into_iter().for_each(|m| want(m, Why::Group));
        } else if sees_members {
            let group = tx.as_system("the writer can see the organization", |v| v.get::<Group>(name))?;
            group.into_iter().flat_map(|g| g.members).for_each(|m| want(m, Why::Group));
        }
    }
    tell.iter().for_each(|m| want(m.clone(), Why::Decision));
    if s.channel.as_ref().is_some_and(|c| c.kind == ChannelKind::Direct) {
        here.into_iter().for_each(|m| want(m, Why::Direct));
    }
    // A run writes in the name of whoever answers for its workflow, who may be the one to ask.
    if who.run.is_none() || !tell.contains(&who.member) {
        wanted.remove(&who.member);
    }
    for (m, why) in wanted {
        if tx.level_for(&Actor::member(&m, "system"), &s.place)? >= Level::Read {
            out.to.insert(m, why);
        } else if matches!(why, Why::Mention | Why::Decision) {
            out.cannot_read.push(m);
        }
    }
    Ok(out)
}

/// Tells people about a message, now or once they want to hear from others again (CHAT-11).
fn alert(tx: &mut Tx, s: &Spot, m: &Message, to: &BTreeMap<String, Why>) -> Result<Vec<String>, Fault> {
    let mut told = Vec::new();
    for (member, why) in to {
        let key = (member.clone(), m.conversation.clone(), m.n);
        if tx.is_taken::<Alert>(&key)? {
            continue;
        }
        if let Some(c) = &s.channel
            && matches!(why, Why::Group | Why::Everyone | Why::Direct)
        {
            let j = tx.as_system("what they chose to hear", |tx| tx.get::<Joined>(&(c.id.clone(), member.clone())))?;
            if is_quiet(c, j.as_ref()) || j.is_some_and(|j| j.bots_muted && m.automatic) {
                continue;
            }
        }
        let p =
            tx.as_system("when they want to be left in peace", |tx| tx.get::<Presence>(member))?.unwrap_or_default();
        let breaks_through = m.urgent
            && match p.urgent_from {
                UrgentFrom::Anyone => true,
                UrgentFrom::People => !m.automatic,
                UrgentFrom::Nobody => false,
            };
        let deliver_at = if breaks_through {
            tx.now()
        } else {
            let hours = p.hours.as_ref().map(WorkingHours::rule);
            chat::deliver_at(tx.now(), hours, p.do_not_disturb_until.unwrap_or(0))
        };
        let a = Alert {
            member: member.clone(),
            conversation: m.conversation.clone(),
            n: m.n,
            message: m.id.clone(),
            by: m.by.clone(),
            why: *why,
            at: tx.now(),
            deliver_at,
            read: false,
        };
        save(tx, &a)?;
        told.push(member.clone());
    }
    Ok(told)
}

fn checked(text: &str, may_be_empty: bool) -> Result<String, Fault> {
    let text = text.trim_end();
    if text.trim().is_empty() && !may_be_empty {
        return Err(Fault::invalid("Write something first."));
    }
    if text.chars().count() > LONGEST {
        return Err(Fault::invalid(format!(
            "A message has at most {LONGEST} characters. Put longer text in a document or a file, and link to it."
        )));
    }
    Ok(text.to_owned())
}

fn enough_said(r: &Reach, agreed: Option<usize>) -> Result<(), Fault> {
    let n = r.to.values().filter(|w| !matches!(w, Why::Direct | Why::Decision)).count();
    if n > LARGE && agreed.is_none_or(|a| a < n) {
        return Err(Fault::conflict(format!(
            "This reaches {n} people. Send it again with `reaches` set to {n} if you mean to."
        ))
        .with(json!({ "reaches": n })));
    }
    Ok(())
}

fn follow(tx: &mut Tx, member: &str, conversation: &str, seen: Option<u64>) -> Result<(), Fault> {
    let key = (member.to_owned(), conversation.to_owned());
    let old = tx.as_system("following is part of taking part", |tx| tx.get::<Reading>(&key))?;
    let mut r = old.clone().unwrap_or(Reading { member: key.0, conversation: key.1, upto: 0, follows: None });
    r.follows = r.follows.or(Some(true));
    if let Some(n) = seen {
        r.upto = r.upto.max(n);
    }
    if old.as_ref() != Some(&r) {
        save(tx, &r)?;
    }
    Ok(())
}

/// Notes that a message is not as it was, for readers who ask what changed.
pub fn touch(tx: &mut Tx, m: &mut Message) -> Result<(), Fault> {
    m.changed = tx.seq();
    save(tx, m)?;
    if let Some(mut c) = line(tx, &m.conversation)?
        && c.changed != m.changed
    {
        c.changed = m.changed;
        save(tx, &c)?;
    }
    if let Some(id) = &m.repeated_in
        && let Some(mut copy) = tx.as_system("its copy", |tx| spot::message_by_id(tx, id))?
    {
        touch(tx, &mut copy)?;
    }
    Ok(())
}

/// A conversation in which nobody has written yet.
pub(crate) fn begin(s: &Spot) -> Conversation {
    Conversation {
        id: s.id.clone(),
        place: s.place.clone(),
        channel: s.channel.as_ref().map(|c| c.id.clone()),
        last: 0,
        last_by_person: 0,
        first: 1,
        imported: 0,
        count: 0,
        last_at: 0,
        changed: 0,
        lately: vec![],
    }
}

/// Adds a message at the end of a conversation.
fn append(tx: &mut Tx, s: &Spot, who: &Actor, new: Message) -> Result<Message, Fault> {
    let mut c = line(tx, &s.id)?.unwrap_or_else(|| begin(s));
    let n = chat::next(c.last).ok_or_else(|| Fault::conflict("This conversation is full. Begin a new one."))?;
    let m = Message { n, conversation: s.id.clone(), ..new };
    c.last = n;
    c.count += 1;
    c.last_at = tx.now();
    c.changed = tx.seq();
    if !m.automatic {
        c.last_by_person = n;
    }
    c.lately.retain(|x| *x != who.member);
    c.lately.insert(0, who.member.clone());
    c.lately.truncate(5);
    save(tx, &c)?;
    tx.is_free::<Message>(&m.key());
    save(tx, &m)?;
    let e = MessagePosted {
        message: m.id.clone(),
        conversation: m.conversation.clone(),
        n,
        by: m.by.clone(),
        automatic: m.automatic,
    };
    tx.emit(&m.place, &m.subject(), &e)?;
    // Writing at the end means having seen what was there.
    if !who.member.is_empty() {
        let key = (who.member.clone(), s.id.clone());
        let old = tx.as_system("how far the writer has read", |tx| tx.get::<Reading>(&key))?;
        let mut r = old.unwrap_or(Reading { member: key.0, conversation: key.1, upto: 0, follows: None });
        if r.upto + 1 >= n {
            r.upto = n;
            save(tx, &r)?;
        }
    }
    Ok(m)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Posted {
    pub message: Message,
    /// Members that the text mentions but who cannot read this conversation. They were not told.
    pub cannot_read: Vec<String>,
    /// Names in the text that several members have. Nobody was told. Write `@member:` and the
    /// identifier.
    pub unclear: Vec<String>,
}

/// Posts as `who`, who has to be able to write there. Every message goes through here.
pub fn post<O: Objects>(tx: &mut Tx, who: &Actor, conversation: &str, new: New) -> Result<Posted, Fault> {
    let s = spot::spot::<O>(tx, who, conversation)?;
    may_write(tx, who, &s)?;
    let empty = !new.files.is_empty() || new.shows.is_some();
    let text = checked(&new.text, empty)?;
    if new.files.len() > 20 {
        return Err(Fault::invalid("A message has at most 20 files."));
    }
    let writer = tx.as_system("who is writing", |tx| tx.get::<Member>(&who.member))?;
    let automatic = writer.as_ref().is_none_or(Member::is_agent) || who.route != "web" || who.client.is_some();
    if new.progress.is_some() && !automatic {
        return Err(Fault::invalid("Only agents and programs report progress on a task."));
    }
    let refs = text::references::<O>(&text);
    let r = reach(tx, who, &s, &refs, &new.tell)?;
    enough_said(&r, new.reaches)?;
    for f in &new.files {
        crate::people::place_file(tx, who, f, &s.place)?;
    }
    let mut origin = match new.origin {
        Some(o) => o,
        None => tx.origin(&s.place, &[&text], None)?,
    };
    // Someone else may be writing for a run, as a step of a workflow does.
    let bad_run = who.run.as_ref().map(|r| tx.is_untrusted_run(r)).transpose()?.unwrap_or(false);
    if who.untrusted || bad_run {
        origin.untrusted = origin.untrusted.or(Some(Untrusted::Run));
    }
    let m = Message {
        id: tx.new_id(),
        conversation: String::new(),
        n: 0,
        place: s.place.clone(),
        channel: s.channel.as_ref().map(|c| c.id.clone()),
        by: who.member.clone(),
        at: tx.now(),
        text,
        automatic,
        // An agent at work in a run has the owner of the workflow behind it. A step that acts has nobody.
        workflow: who.run.is_some() && who.owner.is_none(),
        route: (who.route != "web").then(|| who.route.clone()),
        client: who.client.clone(),
        run: who.run.clone(),
        asked_by: who.asked_by.clone(),
        origin,
        urgent: new.urgent,
        edited_at: None,
        deleted_by: None,
        hidden: None,
        changed: tx.seq(),
        files: new.files,
        objects: refs.objects,
        shows: new.shows,
        part: new.part,
        repeats: None,
        repeated_in: None,
        decision: new.decision,
        became: vec![],
        progress: new.progress,
        pinned: false,
    };
    let mut m = append(tx, &s, who, m)?;
    if who.run.is_none() && !who.caps.is_empty() {
        crate::answers::written_with(tx, &m, &who.caps)?;
    }

    if s.is_thread() || s.channel.is_none() {
        let read = own_place(tx, who, &s.id)?;
        if !who.member.is_empty() {
            follow(tx, &who.member, &s.id, read)?;
        }
        for (member, why) in &r.to {
            if matches!(why, Why::Mention | Why::Decision) {
                follow(tx, member, &s.id, None)?;
            }
        }
    }
    if let Some(mut root) = s.root.clone() {
        if !root.by.is_empty() && root.by != who.member {
            follow(tx, &root.by, &s.id, None)?;
        }
        // Whoever answers under what was said to them has read it.
        settle(tx, &who.member, &root)?;
        if new.in_channel_too {
            let above = spot::spot::<O>(tx, who, &root.conversation)?;
            let copy = Message {
                id: tx.new_id(),
                text: String::new(),
                files: vec![],
                objects: vec![],
                decision: None,
                progress: None,
                repeats: Some(m.id.clone()),
                ..m.clone()
            };
            let copy = append(tx, &above, who, copy)?;
            m.repeated_in = Some(copy.id);
            save(tx, &m)?;
        }
        // The message above shows how many replies it has.
        touch(tx, &mut root)?;
    } else if new.in_channel_too {
        return Err(Fault::invalid("Only a reply in a thread can also be sent to the channel."));
    }
    if s.channel.is_none() {
        touch_shown(tx, &s.id)?;
    }

    let told = if new.quietly { Vec::new() } else { alert(tx, &s, &m, &r.to)? };
    if !told.is_empty() {
        let meant = |to: &&String| match r.to[*to] {
            Why::Mention => true,
            // With several people in it, they may be talking to each other.
            Why::Direct => s.channel.as_ref().is_some_and(|c| c.between.len() <= 2),
            _ => false,
        };
        let by_name = told.iter().filter(meant).cloned().collect();
        let e =
            MessageMentioned { message: m.id.clone(), conversation: m.conversation.clone(), members: told, by_name };
        tx.emit(&m.place, &m.subject(), &e)?;
    }
    Ok(Posted { message: m, cannot_read: r.cannot_read, unclear: r.unclear })
}

/// How far the writer has read, now that they wrote.
fn own_place(tx: &View, who: &Actor, conversation: &str) -> Result<Option<u64>, Fault> {
    let key = (who.member.clone(), conversation.to_owned());
    Ok(tx.as_system("the writer's own", |v| v.get::<Reading>(&key))?.map(|r| r.upto))
}

/// Tells channels that show an object's discussion that it went on.
fn touch_shown(tx: &mut Tx, object: &str) -> Result<(), Fault> {
    let shown = tx.as_system("channels that follow it, seen by the writer or not", |tx| {
        tx.by::<Message>("object", &(object,), None, 1000)
    })?;
    for mut m in shown.items {
        if m.shows.as_deref() == Some(object) {
            touch(tx, &mut m)?;
        }
    }
    Ok(())
}

operation!(Post: PostIn => Posted, "chat.post", "Send", "Posts a message to a channel, a thread, or the discussion of an object. Markdown works, @name mentions someone, and ticket:k3f9 links to an object.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PostIn {
    /// `channel:…`, `thread:…` with the identifier of the message to reply to, or an object such as `ticket:k3f9`.
    pub conversation: String,
    #[serde(default)]
    pub text: String,
    /// Identifiers of files you uploaded.
    #[serde(default)]
    pub files: Vec<String>,
    /// For a reply: show it in the channel as well.
    #[serde(default)]
    pub in_channel_too: bool,
    /// Reaches people who are off or do not want to be disturbed, if they allow it.
    #[serde(default)]
    pub urgent: bool,
    /// Needed to mention more than 20 people: how many you agree to reach.
    #[serde(default)]
    pub reaches: Option<usize>,
    /// For a lengthy task: post one message, and change it with `chat.edit` as the task goes on.
    #[serde(default)]
    pub progress: Option<MessageProgress>,
}
impl<O: Objects> Command for Post<O> {
    fn run(tx: &mut Tx, i: PostIn) -> Result<Posted, Fault> {
        let my = me(tx)?;
        let who = tx.actor().clone();
        let new = New {
            text: i.text,
            files: i.files,
            in_channel_too: i.in_channel_too,
            urgent: i.urgent,
            reaches: i.reaches,
            progress: i.progress,
            ..New::default()
        };
        let posted = post::<O>(tx, &who, &i.conversation, new)?;
        // What was a draft is now sent.
        if let Some(d) = own::<Draft>(tx, &(my, i.conversation))? {
            drop(tx, &d)?;
        }
        Ok(posted)
    }
}

/// A message that `who` wrote and can still change.
fn message_of<O: Objects>(tx: &Tx, who: &Actor, id: &str) -> Result<(Message, Spot), Fault> {
    let m = spot::message(tx, id)?;
    let s = spot::spot::<O>(tx, who, &m.conversation)?;
    if m.by != who.member || m.repeats.is_some() {
        return Err(Fault::refuse(RefusalCode::Forbidden, "Only whoever wrote a message can change it."));
    }
    if m.deleted_by.is_some() {
        return Err(Fault::conflict("This message was deleted."));
    }
    may_write(tx, who, &s)?;
    Ok((m, s))
}

/// What becomes of a message. Whatever is left out stays as it is.
#[derive(Default)]
pub struct Change {
    pub text: Option<String>,
    pub progress: Option<MessageProgress>,
    pub reaches: Option<usize>,
    /// The member who waited for this. It is new to them again.
    pub answers: Option<String>,
}
/// Changes a message as `who`, who has to have written it.
pub fn change<O: Objects>(tx: &mut Tx, who: &Actor, id: &str, i: Change) -> Result<Posted, Fault> {
    let (mut m, s) = message_of::<O>(tx, who, id)?;
    let mut told = Reach::default();
    if m.progress.is_none() && i.progress.is_some() {
        return Err(Fault::invalid("This message does not report on a task. Post one with `progress` for that."));
    }
    if let Some(text) = i.text {
        if m.decision.is_some() {
            return Err(Fault::conflict("People may have answered this question. Withdraw it and ask a new one."));
        }
        let text = checked(&text, !m.files.is_empty())?;
        let refs = text::references::<O>(&text);
        told = reach(tx, who, &s, &refs, &[])?;
        enough_said(&told, i.reaches)?;
        if text != m.text && m.progress.is_none() {
            m.edited_at = Some(tx.now());
        }
        m.origin = tx.origin(&m.place, &[&text], Some(&m.origin))?;
        if who.run.as_ref().map(|r| tx.is_untrusted_run(r)).transpose()?.unwrap_or(false) {
            m.origin.untrusted = m.origin.untrusted.or(Some(Untrusted::Run));
        }
        (m.text, m.objects) = (text, refs.objects);
        if who.run.is_none() {
            crate::answers::written_with(tx, &m, &who.caps)?;
        }
    }
    if i.progress.is_some() {
        m.progress = i.progress;
    }
    touch(tx, &mut m)?;
    let e = MessageEdited { message: m.id.clone(), conversation: m.conversation.clone() };
    tx.emit(&m.place, &m.subject(), &e)?;
    if let Some(a) = i.answers
        && tx.level_for(&Actor::member(&a, "system"), &m.place)? >= Level::Read
    {
        // They may have seen it while it only said that work was under way.
        let seen = tx.get::<Reading>(&(a.clone(), s.id.clone()))?;
        if seen.is_some_and(|r| r.upto >= m.n) {
            mark(tx, &a, &s, m.n - 1)?;
        }
        told.to.insert(a, Why::Answer);
    }
    let new = alert(tx, &s, &m, &told.to)?;
    if !new.is_empty() {
        let by_name = new.iter().filter(|t| told.to[*t] == Why::Mention).cloned().collect();
        let e = MessageMentioned { message: m.id.clone(), conversation: m.conversation.clone(), members: new, by_name };
        tx.emit(&m.place, &m.subject(), &e)?;
    }
    Ok(Posted { message: m, cannot_read: told.cannot_read, unclear: told.unclear })
}

operation!(Edit: EditIn => Posted, "chat.edit", "Edit message", "Changes a message you wrote. It is marked as edited. An agent also uses this to move its progress on, which is not marked.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditIn {
    pub message: String,
    /// Stays as it is, if left out.
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub progress: Option<MessageProgress>,
    #[serde(default)]
    pub reaches: Option<usize>,
}
impl<O: Objects> Command for Edit<O> {
    fn run(tx: &mut Tx, i: EditIn) -> Result<Posted, Fault> {
        me(tx)?;
        let who = tx.actor().clone();
        let what = Change { text: i.text, progress: i.progress, reaches: i.reaches, answers: None };
        change::<O>(tx, &who, &i.message, what)
    }
}

operation!(Delete: WhichMessage => Nothing, "chat.delete", "Delete message", "Deletes a message you wrote, or any message in a place you manage. Its text and files are gone for good, and a mark says that it was there.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichMessage {
    pub message: String,
}
impl<O: Objects> Command for Delete<O> {
    fn run(tx: &mut Tx, i: WhichMessage) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let m = spot::message(tx, &i.message)?;
        // Deleting the copy in the channel means deleting the reply.
        let mut m = match &m.repeats {
            Some(id) => spot::message(tx, id)?,
            None => m,
        };
        if m.by != my {
            spot::needs(tx, tx.actor(), &m.place, Level::Manage)?;
        }
        if m.deleted_by.is_some() {
            return Ok(Nothing {});
        }
        if let Some(id) = &m.decision
            && tx.get::<Decision>(id)?.is_some_and(|d| d.at(tx.now()).state == Outcome::Open)
        {
            return Err(Fault::conflict("Work may be waiting for this decision. Withdraw it first."));
        }
        wipe(tx, &mut m, &my)?;
        let e = MessageDeleted { message: m.id.clone(), conversation: m.conversation.clone(), moderated: m.by != my };
        tx.emit(&m.place, &m.subject(), &e)?;
        Ok(Nothing {})
    }
}

/// Takes everything out of a message but the fact that it was there.
fn wipe(tx: &mut Tx, m: &mut Message, by: &str) -> Result<(), Fault> {
    m.deleted_by = Some(by.to_owned());
    m.text.clear();
    m.objects.clear();
    m.became.clear();
    (m.shows, m.progress, m.decision, m.pinned) = (None, None, None, false);
    for f in std::mem::take(&mut m.files) {
        crate::people::remove_file(tx, &f)?;
    }
    forget(tx, m)?;
    let copy = m.repeated_in.clone();
    touch(tx, m)?;
    if let Some(mut c) = line(tx, &m.conversation)? {
        c.count = c.count.saturating_sub(1);
        save(tx, &c)?;
    }
    if let Some(id) = copy
        && let Some(mut copy) = tx.as_system("its copy", |tx| spot::message_by_id(tx, &id))?
        && copy.deleted_by.is_none()
    {
        wipe(tx, &mut copy, by)?;
    }
    if let Some(root) = m.conversation.strip_prefix("thread:")
        && let Some(mut root) = tx.as_system("it shows how many replies it has", |tx| spot::message_by_id(tx, root))?
    {
        touch(tx, &mut root)?;
    }
    Ok(())
}

/// Removes what hangs on a message that goes.
pub fn forget(tx: &mut Tx, m: &Message) -> Result<(), Fault> {
    tx.as_system("they go with the message", |tx| {
        for r in tx.list::<Reaction>(&(&m.id,), None, usize::MAX)?.items {
            tx.remove(&r)?;
        }
        Ok(())
    })
}

operation!(React: ReactIn => Nothing, "chat.react", "React", "Adds your reaction to a message, or takes it back.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReactIn {
    pub message: String,
    /// An emoji, or one of the organization's own as `:shipit:`.
    pub emoji: String,
    /// False to take it back.
    #[serde(default = "yes")]
    pub on: bool,
}
fn yes() -> bool {
    true
}
impl<O: Objects> Command for React<O> {
    fn run(tx: &mut Tx, i: ReactIn) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let mut m = spot::message(tx, &i.message)?;
        if m.deleted_by.is_some() || m.repeats.is_some() {
            return Err(Fault::conflict(
                "There is nothing here to react to. The message was deleted, or this is a copy of a reply.",
            ));
        }
        let s = spot::spot::<O>(tx, tx.actor(), &m.conversation)?;
        if s.channel.is_some_and(|c| c.archived) {
            return Err(Fault::conflict("This channel is archived, so nothing can be added to it."));
        }
        let ours = i.emoji.strip_prefix(':').and_then(|e| e.strip_suffix(':'));
        let known = match ours {
            Some(name) => tx.as_system("guests see them too", |tx| tx.get::<Emoji>(&name.to_owned()))?.is_some(),
            None => {
                i.emoji.len() <= 40
                    && i.emoji.chars().any(|c| !c.is_ascii() && !c.is_alphanumeric())
                    && !i.emoji.chars().any(|c| c.is_whitespace() || c.is_control() || c.is_alphabetic())
            }
        };
        if !known && i.on {
            return Err(Fault::invalid("That is not an emoji, or not one that this organization has."));
        }
        let r = Reaction { message: m.id.clone(), emoji: i.emoji.clone(), member: my, place: m.place.clone() };
        let there = tx.is_taken::<Reaction>(&r.key())?;
        if there == i.on {
            return Ok(Nothing {});
        }
        if i.on {
            let all = tx.list::<Reaction>(&(&m.id,), None, usize::MAX)?.items;
            let kinds: BTreeSet<&String> = all.iter().map(|r| &r.emoji).collect();
            if kinds.len() >= 50 && !kinds.contains(&i.emoji) {
                return Err(Fault::conflict("This message already has 50 different reactions. Use one of those."));
            }
            save(tx, &r)?;
        } else {
            drop(tx, &r)?;
        }
        touch(tx, &mut m)?;
        let e =
            MessageReacted { message: m.id.clone(), conversation: m.conversation.clone(), emoji: i.emoji, added: i.on };
        tx.emit(&m.place, &m.subject(), &e)?;
        Ok(Nothing {})
    }
}

operation!(Pin: PinIn => Nothing, "chat.pin", "Pin", "Keeps a message at hand for everyone in the conversation, or stops that.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PinIn {
    pub message: String,
    #[serde(default = "yes")]
    pub pinned: bool,
}
impl<O: Objects> Command for Pin<O> {
    fn run(tx: &mut Tx, i: PinIn) -> Result<Nothing, Fault> {
        me(tx)?;
        let mut m = spot::message(tx, &i.message)?;
        let s = spot::spot::<O>(tx, tx.actor(), &m.conversation)?;
        may_write(tx, tx.actor(), &s)?;
        spot::needs(tx, tx.actor(), &s.place, Level::Write)?;
        if m.deleted_by.is_some() || m.repeats.is_some() {
            return Err(Fault::conflict(
                "Only a message that is still there can be pinned. Pin the original of a copied reply.",
            ));
        }
        if m.pinned != i.pinned {
            m.pinned = i.pinned;
            touch(tx, &mut m)?;
            let e = MessagePinned { message: m.id.clone(), conversation: m.conversation.clone(), pinned: m.pinned };
            tx.emit(&m.place, &m.subject(), &e)?;
        }
        Ok(Nothing {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichConversation {
    pub conversation: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Messages {
    pub messages: Vec<Shown>,
}
operation!(Pinned: WhichConversation => Messages, "chat.pinned", "Pinned", "The messages pinned in a conversation, newest first.");
impl<O: Objects> Query for Pinned<O> {
    fn run(v: &View, i: WhichConversation) -> Result<Messages, Fault> {
        let s = spot::spot::<O>(v, v.actor(), &i.conversation)?;
        let mut messages = Vec::new();
        for m in v.by::<Message>("pinned", &(&s.id,), None, 100)?.items {
            if is_kept(v, &m)? {
                messages.push(show::<O>(v, m)?);
            }
        }
        Ok(Messages { messages })
    }
}

/// Something that was said to them is settled, whatever else is new there.
fn settle(tx: &mut Tx, my: &str, m: &Message) -> Result<(), Fault> {
    let key = (my.to_owned(), m.conversation.clone(), m.n);
    if let Some(mut a) = tx.as_system("their own", |tx| tx.get::<Alert>(&key))?.filter(|a| !a.read) {
        a.read = true;
        save(tx, &a)?;
        let e = ReadingChanged { conversation: m.conversation.clone() };
        tx.emit(&Scope::member(my), &format!("member:{my}"), &e)?;
    }
    Ok(())
}

fn mark(tx: &mut Tx, my: &str, s: &Spot, upto: u64) -> Result<(), Fault> {
    let key = (my.to_owned(), s.id.clone());
    let mut r = tx.as_system("their own", |tx| tx.get::<Reading>(&key))?.unwrap_or(Reading {
        member: key.0,
        conversation: key.1,
        upto: 0,
        follows: None,
    });
    // What was answered before all of it was read stays settled, unless they take that back.
    let back = upto < r.upto;
    r.upto = upto;
    save(tx, &r)?;
    let all = tx.as_system("the actor's own", |tx| tx.list::<Alert>(&(my, &s.id), None, usize::MAX))?;
    for mut a in all.items {
        let read = a.n <= upto || (a.read && !back);
        if a.read != read {
            a.read = read;
            save(tx, &a)?;
        }
    }
    let e = ReadingChanged { conversation: s.id.clone() };
    tx.emit(&Scope::member(my), &format!("member:{my}"), &e)
}

operation!(MarkRead: MarkReadIn => Nothing, "chat.mark_read", "Mark as read", "Says that you have read a conversation up to a message. It never goes backwards, so several devices can say it in any order.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MarkReadIn {
    pub conversation: String,
    /// The number of the message. The newest, if left out.
    #[serde(default)]
    pub upto: Option<u64>,
    /// Instead, the identifier of one message in it that was said to you. What else is new stays unread.
    #[serde(default)]
    pub message: Option<String>,
}
impl<O: Objects> Command for MarkRead<O> {
    fn run(tx: &mut Tx, i: MarkReadIn) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let s = spot::spot::<O>(tx, tx.actor(), &i.conversation)?;
        if let Some(id) = i.message {
            let m = spot::message(tx, &id)?;
            if m.conversation != s.id {
                return Err(Fault::invalid("This message is in another conversation. Name the one that it is in."));
            }
            settle(tx, &my, &m)?;
            return Ok(Nothing {});
        }
        let last = line(tx, &s.id)?.map_or(0, |c| c.last);
        let upto = i.upto.unwrap_or(last).min(last);
        let before = own::<Reading>(tx, &(my.clone(), s.id.clone()))?.map_or(0, |r| r.upto);
        if upto > before {
            mark(tx, &my, &s, upto)?;
        }
        Ok(Nothing {})
    }
}

operation!(MarkUnread: WhichMessage => Nothing, "chat.mark_unread", "Mark as unread", "Makes a message, and everything after it, unread for you again.");
impl<O: Objects> Command for MarkUnread<O> {
    fn run(tx: &mut Tx, i: WhichMessage) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let m = spot::message(tx, &i.message)?;
        let s = spot::spot::<O>(tx, tx.actor(), &m.conversation)?;
        mark(tx, &my, &s, m.n - 1)?;
        Ok(Nothing {})
    }
}

operation!(Follow: FollowIn => Nothing, "chat.follow", "Follow", "Follows a thread or an object's discussion, so that new replies show as unread, or stops that. Taking part follows by itself.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FollowIn {
    pub conversation: String,
    pub follow: bool,
}
impl<O: Objects> Command for Follow<O> {
    fn run(tx: &mut Tx, i: FollowIn) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let s = spot::spot::<O>(tx, tx.actor(), &i.conversation)?;
        if !s.is_thread() && s.channel.is_some() {
            return Err(Fault::invalid("Threads and discussions can be followed. Join a channel instead, or mute it."));
        }
        let last = line(tx, &s.id)?.map_or(0, |c| c.last);
        let key = (my.clone(), s.id.clone());
        let old = own::<Reading>(tx, &key)?;
        let upto = old.map_or(last, |r| r.upto);
        save(tx, &Reading { member: key.0, conversation: key.1, upto, follows: Some(i.follow) })?;
        tx.emit(&Scope::member(&my), &format!("member:{my}"), &ReadingChanged { conversation: s.id })?;
        Ok(Nothing {})
    }
}

operation!(ShowDiscussion: ShowDiscussionIn => Message, "chat.show_discussion", "Follow in channel", "Shows the discussion of a ticket, pull request or run as a thread in a channel. Replies in either place are the same messages. Only those with access to the object can read them.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ShowDiscussionIn {
    pub channel: String,
    /// Such as `ticket:k3f9`.
    pub object: String,
}
impl<O: Objects> Command for ShowDiscussion<O> {
    fn run(tx: &mut Tx, i: ShowDiscussionIn) -> Result<Message, Fault> {
        me(tx)?;
        let own_kind = ["channel:", "thread:", "message:", "decision:"].iter().any(|k| i.object.starts_with(k));
        if own_kind || O::card(tx, &i.object)?.is_none() {
            return Err(Fault::not_found("such object"));
        }
        let conversation = format!("channel:{}", i.channel);
        for m in tx.by::<Message>("object", &(&i.object,), None, 1000)?.items {
            if m.shows.as_ref() == Some(&i.object) && m.conversation == conversation && is_kept(tx, &m)? {
                return Ok(m);
            }
        }
        let who = tx.actor().clone();
        let new = New { shows: Some(i.object.clone()), ..New::default() };
        let m = post::<O>(tx, &who, &conversation, new)?.message;
        let e = DiscussionShown { message: m.id.clone(), conversation, object: i.object };
        tx.emit(&m.place, &m.subject(), &e)?;
        Ok(m)
    }
}

operation!(MakeTicket: MakeTicketIn => Message, "chat.make_ticket", "Make a ticket", "Creates a ticket from a message, or from its whole thread. The ticket links back, and the message shows how the ticket is doing. What was written is copied, so everyone who can see the team can then read it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MakeTicketIn {
    pub message: String,
    pub team: String,
    /// The beginning of the message, if left out.
    #[serde(default)]
    pub title: Option<String>,
    /// Include the replies.
    #[serde(default)]
    pub with_thread: bool,
}
impl<O: Objects> Command for MakeTicket<O> {
    fn run(tx: &mut Tx, i: MakeTicketIn) -> Result<Message, Fault> {
        make::<O>(tx, i, O::make_ticket)
    }
}

operation!(MakeDocument: MakeTicketIn => Message, "chat.make_document", "Make a document", "Creates a document from a message, or from its whole thread, for a team to go on writing in. The document links back, and the message links to it. What was written is copied, so everyone who can see the team can then read it.");
impl<O: Objects> Command for MakeDocument<O> {
    fn run(tx: &mut Tx, i: MakeTicketIn) -> Result<Message, Fault> {
        make::<O>(tx, i, O::make_document)
    }
}

/// Copies what was said into something new in a team. `create` gets the team, a title and the text.
fn make<O: Objects>(
    tx: &mut Tx,
    i: MakeTicketIn,
    create: fn(&mut Tx, &str, &str, &str) -> Result<String, Fault>,
) -> Result<Message, Fault> {
    me(tx)?;
    let mut m = spot::message(tx, &i.message)?;
    if m.deleted_by.is_some() || m.repeats.is_some() || m.shows.is_some() {
        return Err(Fault::conflict(
            "This message has no text of its own. Choose one in which someone wrote something.",
        ));
    }
    let s = spot::spot::<O>(tx, tx.actor(), &m.conversation)?;
    may_write(tx, tx.actor(), &s)?;
    let title = match i.title.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()) {
        Some(t) => t,
        None => text::excerpt(&m.text, 120),
    };
    let team = Scope::team(&i.team);
    let mut said = vec![m.clone()];
    if i.with_thread {
        let thread = m.thread();
        let last = line(tx, &thread)?.map_or(0, |c| c.last);
        said.extend(crate::reading::from_number(tx, &thread, 1, last, 200)?);
    }
    let (mut copied, trusted) = copied(tx, &said, &team)?;
    copied.push_str(&format!("From message:{}", m.id));
    // Copying what someone wrote does not make it trusted, whoever copies it (ACC-14).
    let create = |tx: &mut Tx| create(tx, &i.team, &title, &copied);
    let object = if trusted { create(tx)? } else { tx.from_outside(create)? };
    became(tx, &mut m, object)?;
    Ok(m)
}
/// What messages say, to copy into a team, and whether all of it may be relied on there.
pub(crate) fn copied(v: &View, said: &[Message], team: &Scope) -> Result<(String, bool), Fault> {
    let (mut text, mut trusted) = (String::new(), true);
    for m in said.iter().filter(|m| m.deleted_by.is_none()) {
        trusted &= is_trusted_at(v, m, team)?;
        text.push_str(&quoted(v, m)?);
    }
    Ok((text, trusted))
}
/// Whether what a message says may be relied on in a team: it may where it was said, and whoever
/// wrote it could have written it in the team too.
fn is_trusted_at(v: &View, m: &Message, team: &Scope) -> Result<bool, Fault> {
    if !v.is_trusted(&m.place, &m.origin)? {
        return Ok(false);
    }
    if v.level_for(&Actor::member(&m.by, "system"), team)? >= Level::Write {
        return Ok(true);
    }
    v.as_system("whether members are trusted everywhere", |v| {
        let all = v.get::<Organization>(&())?.is_some_and(|o| o.trusts_members);
        let member = v.get::<Member>(&m.by)?;
        Ok(all && member.is_some_and(|w| w.active && !matches!(w.role, Role::Guest | Role::Outsider)))
    })
}
fn quoted(v: &View, m: &Message) -> Result<String, Fault> {
    let name = crate::reading::author(v, &m.by)?.name;
    let lines: String = m.text.lines().map(|l| format!("> {l}\n")).collect();
    Ok(format!("{name} wrote:\n\n{lines}\n"))
}
/// Links a message to what was made from it.
pub fn became(tx: &mut Tx, m: &mut Message, object: String) -> Result<(), Fault> {
    if !m.became.contains(&object) {
        m.became.push(object.clone());
        touch(tx, m)?;
        let e = MessageBecame { message: m.id.clone(), conversation: m.conversation.clone(), object };
        tx.emit(&m.place, &m.subject(), &e)?;
    }
    Ok(())
}
