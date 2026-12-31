//! An agent that was mentioned works, and answers with one message that changes as it goes on
//! (CHAT-8). What an agent is, and how it works, chat does not know.

use crate::messages::{self, Change, New};
use crate::model::*;
use crate::objects::Objects;
use crate::spot::{all_here_since, drop, first_kept, is_kept, message_by_id, save};
use crate::{channels, reading};
use kernel::record::index;
use kernel::*;
use serde::{Deserialize, Serialize};

/// The message in which a run says how far it is, while it works.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answering {
    pub run: String,
    pub agent: String,
    /// Whom it answers.
    pub asked_by: String,
    pub conversation: String,
    pub message: String,
    pub place: Scope,
}
impl Record for Answering {
    const TABLE: &'static str = "chat_answering";
    type Key = String;
    fn key(&self) -> String {
        self.run.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("asked", (&self.conversation, &self.agent, &self.asked_by))]
    }
}

/// What an agent was asked in a message, and what it needs to know to do it.
pub struct Asked {
    pub message: Message,
    /// Where it answers: in the thread under the message, or in the same direct conversation.
    pub conversation: String,
    /// Whose access limits what it does: whoever wrote, or whoever is behind a run that did.
    pub by: String,
    /// What was said before, oldest first, as far as everyone who reads the answer can read it.
    pub before: Vec<String>,
    /// Some of this came from someone or something nobody here vouches for.
    pub untrusted: bool,
}

/// How many earlier messages an agent is given. It can read more by itself.
const BEFORE: usize = 30;

/// What this message asks, if it is still there.
pub fn asked(v: &View, id: &str) -> Result<Option<Asked>, Fault> {
    let Some(m) = message_by_id(v, id)?.filter(|m| m.deleted_by.is_none()) else { return Ok(None) };
    if !is_kept(v, &m)? {
        return Ok(None);
    }
    let channel = m.channel.as_ref().map(|c| v.get::<Channel>(c)).transpose()?.flatten();
    let direct = channel.as_ref().is_some_and(|c| c.kind == ChannelKind::Direct);
    let since = channel.as_ref().map_or(Ok(0), |c| all_here_since(v, c))?;
    let mut before = Vec::new();
    if let Some(l) = reading::line(v, &m.conversation)? {
        let first = first_kept(v, &l)?;
        let mut n = m.n;
        while n > first && before.len() < BEFORE {
            n -= 1;
            before.extend(v.get::<Message>(&(l.id.clone(), (n - 1) / BLOCK, n))?);
        }
    }
    if let Some(root) = m.conversation.strip_prefix("thread:")
        && let Some(root) = message_by_id(v, root)?
        && is_kept(v, &root)?
    {
        before.push(root);
    }
    before.retain(|b| b.at > since && b.deleted_by.is_none() && b.repeats.is_none());
    before.reverse();
    let untrusted = before.iter().chain([&m]).any(|m| m.origin.untrusted.is_some());
    let before = before.iter().map(|b| said(v, b)).collect::<Result<_, _>>()?;
    let conversation = if m.is_in_thread() || direct { m.conversation.clone() } else { format!("thread:{}", m.id) };
    Ok(Some(Asked {
        conversation,
        by: m.asked_by.clone().unwrap_or_else(|| m.by.clone()),
        before,
        untrusted,
        message: m,
    }))
}
/// Keeps the limits with which a message was written, for whatever happens because of it.
pub(crate) fn written_with(tx: &mut Tx, m: &Message, caps: &[Caps]) -> Result<(), Fault> {
    let old = tx.as_system("not shown", |v| v.get::<WrittenWith>(&m.id))?;
    match (old, caps) {
        (Some(old), []) => drop(tx, &old),
        (None, []) => Ok(()),
        _ => save(tx, &WrittenWith { message: m.id.clone(), place: m.place.clone(), caps: caps.to_vec() }),
    }
}
/// Whoever wrote a message, with the limits they had then. What they may do is looked up now.
pub fn writer(v: &View, m: &Message) -> Result<Actor, Fault> {
    let with = v.as_system("not shown", |v| v.get::<WrittenWith>(&m.id))?;
    Ok(Actor { caps: with.map(|w| w.caps).unwrap_or_default(), ..Actor::member(&m.by, "system") })
}
/// A message as an agent reads it.
pub fn said(v: &View, m: &Message) -> Result<String, Fault> {
    let name = v.get::<Member>(&m.by)?.map_or_else(|| "Plumbline".into(), |m| m.name);
    let mut text = format!("{name} (message {}): {}", m.id, m.text);
    for f in &m.files {
        text += &format!("\n(with file:{f})");
    }
    Ok(text)
}

/// Lets an agent take part in a public channel, as anyone can by themselves.
pub fn let_in(tx: &mut Tx, agent: &Member, place: &Scope) -> Result<(), Fault> {
    let Some(id) = place.0.strip_prefix("channel:") else { return Ok(()) };
    let Some(c) = tx.get::<Channel>(&id.to_owned())? else { return Ok(()) };
    if c.kind == ChannelKind::Public && tx.level_for(&Actor::member(&agent.id, "system"), place)? < Level::Write {
        channels::admit(tx, &c, agent, Level::Write)?;
    }
    Ok(())
}

/// The run in which an agent works on what this member asked it in this conversation.
pub fn under_way(v: &View, conversation: &str, agent: &str, by: &str) -> Result<Option<Answering>, Fault> {
    // The newest is the one they mean.
    Ok(v.by::<Answering>("asked", &(conversation, agent, by), None, usize::MAX)?.items.pop())
}

/// Whether a member wrote exactly this as a message of their own, among the last ones of a conversation.
pub fn wrote(v: &View, conversation: &str, member: &str, text: &str) -> Result<bool, Fault> {
    let fits = |m: &Message| m.by == member && m.author().run.is_none() && m.text.trim() == text;
    Ok(lately(v, conversation)?.iter().any(fits))
}
/// Whether a run wrote something in a conversation lately.
pub fn wrote_in(v: &View, conversation: &str, run: &str) -> Result<bool, Fault> {
    Ok(lately(v, conversation)?.iter().any(|m| m.run.as_deref() == Some(run)))
}
fn lately(v: &View, conversation: &str) -> Result<Vec<Message>, Fault> {
    const LAST: u64 = 200;
    let Some(l) = reading::line(v, conversation)? else { return Ok(vec![]) };
    let first = first_kept(v, &l)?.max(l.last.saturating_sub(LAST));
    let mut all = Vec::new();
    for n in first.max(1)..=l.last {
        all.extend(v.get::<Message>(&(l.id.clone(), (n - 1) / BLOCK, n))?.filter(|m| m.deleted_by.is_none()));
    }
    Ok(all)
}

/// Says that the work began. `who` acts for the run, if one was started.
pub fn begin<O: Objects>(tx: &mut Tx, who: &Actor, a: &Asked, text: String, p: MessageProgress) -> Result<(), Fault> {
    begin_in::<O>(tx, who, &a.conversation, &a.by, text, p)
}
/// The same where no message asked for it. `by` is whom it answers.
pub fn begin_in<O: Objects>(
    tx: &mut Tx,
    who: &Actor,
    conversation: &str,
    by: &str,
    text: String,
    p: MessageProgress,
) -> Result<(), Fault> {
    let new = New { text, progress: Some(p), quietly: who.run.is_some(), ..New::default() };
    let m = messages::post::<O>(tx, who, conversation, new)?.message;
    if let Some(run) = who.run.clone() {
        tx.put(&Answering {
            run,
            agent: who.member.clone(),
            asked_by: by.to_owned(),
            conversation: conversation.to_owned(),
            message: m.id,
            place: m.place,
        })?;
    }
    Ok(())
}

/// Says how far a run is, or with `text` how it ended. Nothing is said where nothing is new, and
/// nothing can be said any more once the message is gone or its conversation is closed.
pub fn go_on<O: Objects>(
    tx: &mut Tx,
    who: &Actor,
    a: &Answering,
    text: Option<String>,
    p: MessageProgress,
) -> Result<(), Fault> {
    let over = text.is_some();
    if over {
        tx.remove(a)?;
    } else if message_by_id(tx, &a.message)?.is_none_or(|m| m.progress.as_ref() == Some(&p)) {
        return Ok(());
    }
    let answers = over.then(|| a.asked_by.clone());
    let what = Change { text, progress: Some(p), reaches: Some(usize::MAX), answers };
    match messages::change::<O>(tx, who, &a.message, what) {
        Err(Fault::Refused(_)) => Ok(()),
        done => done.map(|_| ()),
    }
}
