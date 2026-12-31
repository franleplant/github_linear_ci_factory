use kernel::record::index;
use kernel::trust::Origin;
use kernel::{Actor, EventType, Level, Record, Scope, Subject};
use rules::chat::Hours;
use rules::decision;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// Messages are stored and read in blocks of this many, so a page of a conversation is always the
/// same messages, whatever is added after it.
pub const BLOCK: u64 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    /// Every member of the organization can read it and join.
    Public,
    /// Only for those invited. Not even owners see that it exists.
    Private,
    /// Between a few members, who stay the same.
    Direct,
}
impl ChannelKind {
    /// The name of the organization's setting for it, in [`Retention`].
    pub fn setting(self) -> &'static str {
        match self {
            ChannelKind::Public => "public",
            ChannelKind::Private => "private",
            ChannelKind::Direct => "direct",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Channel {
    pub id: String,
    pub kind: ChannelKind,
    /// Empty for direct messages, which are called after who is in them.
    pub name: String,
    /// What it is for.
    pub purpose: String,
    /// What is going on now.
    pub topic: String,
    pub created_by: kernel::Author,
    pub created_at: u64,
    /// Nothing can be added while it is archived.
    pub archived: bool,
    /// Messages go after this many days. The organization's own setting applies too, and the
    /// shorter of the two counts.
    pub keep_days: Option<u32>,
    /// The shortest time of the organizations it is shared with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner_days: Option<u32>,
    /// For direct messages: whom it was opened for, with whoever opened it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub between: Vec<String>,
    /// For direct messages: who answers for the agents in it, and so reads it too (CHAT-17).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sponsors: Vec<Sponsoring>,
    /// An agent in it got another sponsor, so it goes on in a new conversation. This one can only
    /// be read, and not by the agent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub over: bool,
}
/// Who answered for an agent when a direct conversation began.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SponsorHere")]
pub struct Sponsoring {
    pub agent: String,
    pub sponsor: Subject,
}
impl Channel {
    pub fn place(&self) -> Scope {
        Scope::channel(&self.id)
    }
    pub fn subject(&self) -> String {
        format!("channel:{}", self.id)
    }
}
/// What makes a direct conversation the same one: who reads it, whether or not they were chosen.
pub fn direct_key(between: &[String], sponsors: &[Sponsoring]) -> String {
    let mut readers: std::collections::BTreeSet<&str> = between.iter().map(String::as_str).collect();
    readers.extend(sponsors.iter().filter_map(|s| match &s.sponsor {
        Subject::Member(m) => Some(m.as_str()),
        Subject::Team(_) => None,
    }));
    readers.into_iter().collect::<Vec<_>>().join(" ")
}
impl Record for Channel {
    const TABLE: &'static str = "channel";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        match self.kind {
            ChannelKind::Direct if self.over => Vec::new(),
            ChannelKind::Direct => vec![index("between", (direct_key(&self.between, &self.sponsors),))],
            _ => vec![index("name", (self.archived, self.name.to_lowercase()))],
        }
    }
}

/// That someone is in a channel, and how much of it they want to hear. Access itself is a grant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Joined {
    pub channel: String,
    pub member: String,
    pub at: u64,
    /// Only mentions by name reach them.
    #[serde(default)]
    pub muted: bool,
    /// The same, for what agents, workflows and connected programs post.
    #[serde(default)]
    pub bots_muted: bool,
}
/// Whether someone is not told about each message: they chose that, or only answer for an agent in a
/// direct conversation through a team, and did not ask to be told.
pub fn is_quiet(c: &Channel, j: Option<&Joined>) -> bool {
    j.map_or(c.kind == ChannelKind::Direct, |j| j.muted)
}
impl Record for Joined {
    const TABLE: &'static str = "channel_member";
    const WRITE: Level = Level::Read;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.channel.clone(), self.member.clone())
    }
    fn scope(&self) -> Scope {
        Scope::channel(&self.channel)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("member", (&self.member, self.at))]
    }
}

/// Where messages are in one order: `channel:…`, `thread:…` under a message, or the discussion of
/// an object, which has the object's own name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Conversation {
    pub id: String,
    pub place: Scope,
    /// The channel whose settings apply, unless it is about an object.
    pub channel: Option<String>,
    /// The number of the newest message. They go from 1 without gaps, so a reader can tell whether
    /// one is missing.
    pub last: u64,
    /// The number of the newest message that a person wrote.
    pub last_by_person: u64,
    /// The first number that has not been removed yet. What is past its time is not shown before
    /// that either: see `spot::first_kept`.
    pub first: u64,
    /// Those up to this one came from another service together with the conversation. They are old
    /// news, and unread to nobody.
    #[serde(default)]
    pub imported: u64,
    /// Messages that have not been deleted.
    pub count: u64,
    pub last_at: u64,
    /// The log position of the newest change to any message in it.
    pub changed: u64,
    /// Who wrote here most recently, newest first. Up to 5.
    pub lately: Vec<String>,
}
impl Record for Conversation {
    const TABLE: &'static str = "conversation";
    const WRITE: Level = Level::Read;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Working,
    Done,
    Failed,
}
/// A lengthy task told in one message that changes, instead of many (CHAT-8).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MessageProgress {
    pub state: TaskState,
    /// What is going on now, in a few words.
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Message {
    pub id: String,
    /// `channel:…`, `thread:…`, or the object it is about.
    pub conversation: String,
    /// Its place in the conversation, from 1.
    pub n: u64,
    pub place: Scope,
    pub channel: Option<String>,
    pub by: String,
    pub at: u64,
    /// Markdown. `@ada` mentions, and `ticket:k3f9` links.
    pub text: String,
    /// It was written by an agent, a workflow or a connected program, not by a person on screen.
    pub automatic: bool,
    /// A step of a workflow posted it, in the name of whoever owns the workflow.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub workflow: bool,
    /// How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// The program that wrote it for them. It is shown as posted by that program (ACC-11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// The run it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The person an agent wrote it for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    /// Where the text came from, and whether agents may rely on it (ACC-14).
    pub origin: Origin,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_at: Option<u64>,
    /// Who deleted it. Its text and files are gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_by: Option<String>,
    /// The log position of its newest change, counting reactions and replies.
    pub changed: u64,
    /// Identifiers of files. Read them with `files.get`.
    #[serde(default)]
    pub files: Vec<String>,
    /// Objects the text links to.
    #[serde(default)]
    pub objects: Vec<String>,
    /// It is here because this object's discussion is followed here. Its thread is that discussion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shows: Option<String>,
    /// The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// This only repeats a reply from a thread, which has this identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats: Option<String>,
    /// For a reply that was also sent to the channel: the message that repeats it there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeated_in: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    /// What was made from it, such as a ticket.
    #[serde(default)]
    pub became: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<MessageProgress>,
    #[serde(default)]
    pub pinned: bool,
    /// Someone who manages the place hid what it says (ADM-13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<kernel::moderation::Hidden>,
}
impl Message {
    pub fn author(&self) -> kernel::Author {
        kernel::Author { member: self.by.clone(), client: self.client.clone(), run: self.run.clone() }
    }
    pub fn subject(&self) -> String {
        format!("message:{}", self.id)
    }
    /// The conversation of its replies.
    pub fn thread(&self) -> String {
        self.shows.clone().unwrap_or_else(|| format!("thread:{}", self.id))
    }
    pub fn is_in_thread(&self) -> bool {
        self.conversation.starts_with("thread:")
    }
}
/// For an order from newest to oldest.
pub(crate) fn newest(at: u64) -> u64 {
    u64::MAX - at
}
impl Record for Message {
    const TABLE: &'static str = "message";
    const WRITE: Level = Level::Read;
    /// In blocks, so that one is read in one go.
    type Key = (String, u64, u64);
    fn key(&self) -> Self::Key {
        (self.conversation.clone(), (self.n - 1) / BLOCK, self.n)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
    fn veiled(&self) -> Option<(String, Self)> {
        self.hidden.as_ref()?;
        let gone = Message {
            text: String::new(),
            files: vec![],
            objects: vec![],
            became: vec![],
            progress: None,
            pinned: false,
            ..self.clone()
        };
        Some((self.by.clone(), gone))
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("id", (&self.id,)), index("changed", (&self.conversation, self.changed))];
        if self.deleted_by.is_some() || self.repeats.is_some() {
            return all;
        }
        let at = newest(self.at);
        all.push(index("by", (&self.by, at)));
        all.push(index("in", (&self.place.0, at)));
        for w in crate::text::words(&self.text) {
            all.push(index("word", (w, at)));
        }
        if !self.files.is_empty() {
            all.push(index("files", (at,)));
        }
        if self.pinned {
            all.push(index("pinned", (&self.conversation, at)));
        }
        for o in self.objects.iter().chain(&self.shows).chain(&self.became) {
            all.push(index("object", (o, at)));
        }
        all
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Reaction {
    pub message: String,
    /// An emoji, or the name of one of the organization's own, such as `:shipit:`.
    pub emoji: String,
    pub member: String,
    pub place: Scope,
}
impl Record for Reaction {
    const TABLE: &'static str = "reaction";
    const WRITE: Level = Level::Read;
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.message.clone(), self.emoji.clone(), self.member.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// Someone's own, which nobody else sees: how far they read, and whether they follow it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Reading {
    pub member: String,
    pub conversation: String,
    /// The newest message they have seen.
    pub upto: u64,
    /// For threads and discussions. `None` until they take part or decide.
    pub follows: Option<bool>,
}
impl Record for Reading {
    const TABLE: &'static str = "reading";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.conversation.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = Vec::new();
        if self.follows == Some(true) {
            all.push(index("follows", (&self.member, &self.conversation)));
        }
        all
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Someone wrote your name.
    Mention,
    /// A team or group you are in was mentioned.
    Group,
    /// Everyone in the channel was mentioned.
    Everyone,
    /// It is a direct message.
    Direct,
    /// You were asked to decide something.
    Decision,
    /// An agent is done with what you asked.
    Answer,
    /// A message you scheduled could not be sent.
    NotSent,
}
/// A message that is meant for someone in particular (CHAT-4, CHAT-11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Alert {
    pub member: String,
    pub conversation: String,
    pub n: u64,
    pub message: String,
    pub by: String,
    pub why: Why,
    pub at: u64,
    /// Not before this time, because they are off or do not want to be disturbed.
    pub deliver_at: u64,
    pub read: bool,
}
impl Record for Alert {
    const TABLE: &'static str = "alert";
    type Key = (String, String, u64);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.conversation.clone(), self.n)
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("at", (&self.member, newest(self.at)))];
        if !self.read {
            all.push(index("unread", (&self.member, &self.conversation, self.n)));
        }
        all
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UrgentFrom {
    #[default]
    People,
    /// Agents and workflows too.
    Anyone,
    Nobody,
}
/// When someone works. Minutes are after midnight in their own time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WorkingHours {
    /// 1 is Monday and 7 is Sunday.
    pub days: Vec<u8>,
    pub from: u16,
    /// Earlier than `from` when they work past midnight.
    pub to: u16,
    /// Minutes to add to UTC to get their time: -180 in Buenos Aires.
    pub utc_offset: i16,
}
impl WorkingHours {
    pub fn rule(&self) -> Hours {
        let days = self.days.iter().fold(0, |all, d| all | (1 << ((d.saturating_sub(1)) % 7)));
        Hours { days, from: self.from, to: self.to, offset: self.utc_offset }
    }
}
/// What someone says about themselves, and when they want to be left in peace (CHAT-11).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Presence {
    pub member: String,
    #[serde(default)]
    pub emoji: String,
    #[serde(default)]
    pub text: String,
    /// When the status ends. Milliseconds since 1970.
    #[serde(default)]
    pub until: Option<u64>,
    #[serde(default)]
    pub hours: Option<WorkingHours>,
    /// Hold everything back until then.
    #[serde(default)]
    pub do_not_disturb_until: Option<u64>,
    /// Whose urgent messages reach them all the same.
    #[serde(default)]
    pub urgent_from: UrgentFrom,
}
impl Record for Presence {
    const TABLE: &'static str = "presence";
    const WRITE: Level = Level::Read;
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// Something not sent yet, on every device of whoever wrote it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Draft {
    pub member: String,
    pub conversation: String,
    pub text: String,
    pub at: u64,
}
impl Record for Draft {
    const TABLE: &'static str = "draft";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.conversation.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Scheduled {
    pub id: String,
    /// Whoever scheduled it, with the limits they had. What they may do is looked up again when it
    /// is sent.
    pub actor: Actor,
    pub conversation: String,
    pub text: String,
    pub origin: Origin,
    pub files: Vec<String>,
    pub at: u64,
    /// Why it could not be sent. It waits for whoever wrote it to decide.
    pub refused: Option<String>,
}
impl Record for Scheduled {
    const TABLE: &'static str = "scheduled_message";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.actor.member.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.actor.member)
    }
}

/// Several members under one name to mention, across teams.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Group {
    /// What to write after the @.
    pub handle: String,
    pub name: String,
    pub members: Vec<String>,
    pub created_by: kernel::Author,
}
impl Record for Group {
    const TABLE: &'static str = "group";
    const WRITE: Level = Level::Read;
    type Key = String;
    fn key(&self) -> String {
        self.handle.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Emoji {
    /// Written between colons, as in `:shipit:`.
    pub name: String,
    /// The picture as a data address: `data:image/png;base64,…`.
    pub image: String,
    pub by: kernel::Author,
}
impl Record for Emoji {
    const TABLE: &'static str = "emoji";
    const WRITE: Level = Level::Read;
    type Key = String;
    fn key(&self) -> String {
        self.name.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// How many days messages are kept. For ever, where it is left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Retention {
    #[serde(default)]
    pub public: Option<u32>,
    #[serde(default)]
    pub private: Option<u32>,
    #[serde(default)]
    pub direct: Option<u32>,
}
impl Record for Retention {
    const TABLE: &'static str = "chat_retention";
    const WRITE: Level = Level::Manage;
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// Since when someone reads a direct conversation because they joined the team that answers for an
/// agent in it. They see nothing from before (CHAT-17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arrived {
    pub channel: String,
    pub member: String,
    pub at: u64,
}
impl Record for Arrived {
    const TABLE: &'static str = "chat_arrived";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.channel.clone(), self.member.clone())
    }
    fn scope(&self) -> Scope {
        Scope::channel(&self.channel)
    }
}

/// The limits of the token or program with which someone wrote a message, if it had any. What an agent does because
/// of the message stays within them (ACC-6). Not shown to anybody.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WrittenWith {
    pub message: String,
    pub place: Scope,
    pub caps: Vec<kernel::Caps>,
}
impl Record for WrittenWith {
    const TABLE: &'static str = "chat_written_with";
    type Key = String;
    fn key(&self) -> String {
        self.message.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// Up to when everything is gone because of an earlier setting, so that a longer one does not
/// bring anything back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cleared {
    /// `public`, `private` or `direct`, or the identifier of a channel with its own setting.
    pub setting: String,
    pub upto: u64,
}
impl Record for Cleared {
    const TABLE: &'static str = "chat_cleared";
    type Key = String;
    fn key(&self) -> String {
        self.setting.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// What a step of a workflow found out before a person is asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DecisionFinding")]
pub struct Finding {
    /// What the step is called.
    pub step: String,
    /// The agent that did the step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<kernel::Author>,
    /// In its words, at most 1,500 characters. The rest is in the run.
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PollChoice {
    pub label: String,
    /// What happens if it is chosen.
    #[serde(default)]
    pub consequence: String,
    /// Choosing it approves something. It then cannot be what happens when nobody answers.
    #[serde(default)]
    pub approves: bool,
    /// Whoever answered said this in their own words, because none of the others fit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_words: bool,
    /// What would be done if it is chosen, exactly. Plumbline tries it without keeping anything, and
    /// shows whoever decides what it touches. Only a question that says this can be settled by a
    /// standing answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<Does>,
}
/// One operation, done once with each of these inputs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DecisionDoes")]
pub struct Does {
    /// Such as `tickets.cancel`.
    pub operation: String,
    /// What it is given each time. 1 to 100.
    pub inputs: Vec<Value>,
}
/// What came of trying what an option would do. This is Plumbline's own finding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DecisionWould")]
pub struct Would {
    /// The option, counted from 0.
    pub option: usize,
    pub operation: String,
    /// What it would change or make. None if it could not be worked out, because whoever asks may
    /// not do it now.
    pub touches: Option<Vec<Touch>>,
    /// It would accept something from outside.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub accepts: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DecisionTouch")]
pub struct Touch {
    /// Such as `ticket:k3f9`.
    pub about: String,
    pub place: Scope,
    /// It is not there yet, so `about` only says what kind of thing it would be.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_new: bool,
}
/// The standing answer that settled a question.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DecisionSettled")]
pub struct Settled {
    pub answer: String,
    pub version: u64,
    /// The person whose answer it is.
    pub set_by: String,
}
/// A question went from one person to another (NAV-14).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DecisionHanded")]
pub struct Handed {
    /// Whose it was. Absent if it was a team's and nobody took it in time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub to: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// Whoever had it is no longer here, so it went on by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    pub at: u64,
}
/// What happens when the deadline passes without an answer. Silence never approves anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Silence {
    /// Whatever asked goes on waiting, and has to ask again.
    #[default]
    Wait,
    Stop,
    /// Take this option, counted from 0.
    Take(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Open,
    Answered,
    /// The deadline passed.
    Expired,
    Withdrawn,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Decision {
    pub id: String,
    pub question: String,
    pub options: Vec<PollChoice>,
    /// The option that whoever asks would take, counted from 0.
    pub recommended: Option<usize>,
    /// What whoever asks looked at first, in their words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looked_up: Vec<String>,
    /// Who should answer. With nobody named, anyone with write access.
    pub ask: Vec<String>,
    /// Whom it waits on although anyone who can write may answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<String>,
    /// Only a person can answer it, with their own sign-in.
    pub needs_person: bool,
    pub deadline: Option<u64>,
    pub on_silence: Silence,
    pub asked_by: kernel::Author,
    pub asked_at: u64,
    pub conversation: String,
    pub message: String,
    pub place: Scope,
    /// What the answer affects: a ticket, a pull request, a run.
    pub about: Vec<String>,
    /// The run and step that wait for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// The workflow of the run that asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// What that run is about, such as `ticket:k3f9`. Questions about different things are answered one by one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case: Option<String>,
    /// What the steps before it found out, to be read before answering.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub found: Vec<Finding>,
    /// An earlier decision that this one replaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead_of: Option<String>,
    /// A person asked again what was settled before, so only a person settles it now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_again: bool,
    /// What the options would do, for those that say so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub would: Vec<Would>,
    /// It was settled by a standing answer, and nobody was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<Settled>,
    /// Who said that they will answer it. The others are not reminded of it any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<String>,
    /// Who is asked too if none of those named answered or took it in time. Empty once they were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub or_else: Vec<String>,
    /// How it came to whoever has it now, if not by being asked. Oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handed: Vec<Handed>,
    pub state: Outcome,
    /// The option that was chosen, or taken when nobody answered.
    pub chosen: Option<usize>,
    pub closed_by: Option<kernel::Author>,
    pub closed_at: Option<u64>,
    #[serde(default)]
    pub comment: String,
    /// The decision that replaces this one, because someone asked again or changed the answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
    /// The member who waits to be told how it ended: an agent that works elsewhere, or whoever asked first
    /// if this changes an answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hears: Option<String>,
    /// When they were told, in milliseconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard_at: Option<u64>,
}
impl Decision {
    pub fn subject(&self) -> String {
        format!("decision:{}", self.id)
    }
    pub fn rule(&self) -> decision::State {
        match self.state {
            Outcome::Open => decision::State::Open,
            Outcome::Answered => decision::State::Answered(self.chosen.unwrap_or_default()),
            Outcome::Expired => decision::State::Expired,
            Outcome::Withdrawn => decision::State::Withdrawn,
        }
    }
    /// As it is at `now`. A deadline counts at once, without waiting for anything to notice.
    pub fn at(mut self, now: u64) -> Self {
        if self.state == Outcome::Open && decision::at(self.rule(), self.deadline, now) == decision::State::Expired {
            self.state = Outcome::Expired;
            self.closed_at = self.deadline;
            if let Silence::Take(option) = self.on_silence {
                self.chosen = Some(option);
            }
        }
        self
    }
}
impl Record for Decision {
    const TABLE: &'static str = "decision";
    const WRITE: Level = Level::Read;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let open = self.state == Outcome::Open;
        let mut all = vec![index("state", (!open, newest(self.asked_at)))];
        for a in &self.about {
            all.push(index("about", (a, newest(self.asked_at))));
        }
        let askers =
            [Some(format!("member:{}", self.asked_by.member)), self.workflow.as_ref().map(|w| format!("workflow:{w}"))];
        all.extend(askers.iter().flatten().map(|a| index("asker", (a, newest(self.asked_at)))));
        if let Some(s) = &self.settled {
            all.push(index("settled", (&s.answer, newest(self.asked_at))));
        }
        if let (Outcome::Answered, Some(by), None) = (self.state, &self.closed_by, &self.settled) {
            let when = newest(self.closed_at.unwrap_or_default());
            all.extend(self.would.iter().map(|w| index("like", (&by.member, &w.operation, when))));
        }
        let ended = matches!(self.state, Outcome::Answered | Outcome::Expired);
        if let (true, Some(m), None) = (ended, &self.hears, self.heard_at) {
            all.push(index("untold", (m, self.closed_at.unwrap_or_default())));
        }
        if open {
            if let Some(run) = &self.run {
                all.push(index("run", (run,)));
            }
            let who: BTreeSet<&String> = self.ask.iter().chain(&self.told).chain(&self.taken).collect();
            all.extend(who.into_iter().map(|m| index("asked", (m, newest(self.asked_at)))));
        }
        all
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal $($audited:ident)? { $($f:ident: $t:ty),* })+) => {$(
        #[derive(Serialize, JsonSchema)]
        pub struct $name { $(pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
            $(const $audited: bool = true;)?
        }
    )+
    pub(crate) fn events(r: kernel::Registry) -> kernel::Registry {
        r$(.event::<$name>())+
    }};
}
events! {
    ChannelCreated "channel.created" "A channel or direct conversation was created." { channel: String }
    ChannelChanged "channel.changed" "A channel's name, topic, purpose or settings changed." { channel: String }
    ChannelArchived "channel.archived" "A channel was archived, or opened again." { channel: String, archived: bool }
    ChannelJoined "channel.joined" "Someone joined a channel or was added to it." { channel: String, member: String }
    ChannelLeft "channel.left" "Someone left a channel or was removed from it." { channel: String, member: String }
    ChannelShared "channel.shared" "A channel was offered to another organization, or how it is shared changed." AUDITED { share: String, channel: String }
    ChannelConnected "channel.connected" "A channel of another organization was connected, or something about it changed." AUDITED { share: String }
    MessagePosted "message.posted" "A message, reply or comment was posted." { message: String, conversation: String, n: u64, by: String, automatic: bool }
    MessageMentioned "message.mentioned" "A message mentioned members, by name or as part of a team, group or channel." { message: String, conversation: String, members: Vec<String>, by_name: Vec<String> }
    MessageEdited "message.edited" "A message was edited, or a task it reports on moved on." { message: String, conversation: String }
    MessageDeleted "message.deleted" "A message was deleted." AUDITED { message: String, conversation: String, moderated: bool }
    MessageReacted "message.reacted" "Someone reacted to a message, or took a reaction back." { message: String, conversation: String, emoji: String, added: bool }
    MessagePinned "message.pinned" "A message was pinned or unpinned." { message: String, conversation: String, pinned: bool }
    MessageBecame "message.became" "Something was made from a message, such as a ticket." { message: String, conversation: String, object: String }
    DiscussionShown "message.discussion_shown" "The discussion of an object is now followed in a channel." { message: String, conversation: String, object: String }
    QuestionAsked "question.asked" "Someone asked a question about a repository, or started a discussion." { question: String, repo: String }
    QuestionAnswered "question.answered" "A reply was marked as the answer to a question, or no longer is." { question: String, repo: String, message: Option<String> }
    QuestionChanged "question.changed" "A question was renamed, closed, opened again, or became a ticket." { question: String, repo: String }
    QuestionPlaceChanged "question.place_changed" "A repository began or stopped taking questions." AUDITED { repo: String, open: bool }
    OrderChanged "chat.order" "You changed how your channels are arranged. Only you see this." { }
    ReadingChanged "chat.read" "You read a conversation, or changed whether you follow it. Only you see this." { conversation: String }
    DraftChanged "chat.draft" "A draft or scheduled message of yours changed. Only you see this." { conversation: String }
    PresenceChanged "member.presence" "Someone changed their status, working hours, or do not disturb." { member: String }
    GroupChanged "group.changed" "A group that can be mentioned was changed or deleted." { group: String }
    EmojiChanged "emoji.changed" "One of the organization's own emoji was added or removed." { emoji: String }
    RetentionChanged "chat.retention" "How long messages are kept changed." AUDITED { channel: Option<String> }
    MessagesExpired "message.expired" "Messages reached the end of the time they are kept, and were removed." { conversation: String, upto: u64 }
    DecisionAsked "decision.asked" "A decision was asked for." { decision: String, about: Vec<String>, ask: Vec<String>, run: Option<String> }
    DecisionAnswered "decision.answered" "A decision was made by choosing an option." { decision: String, about: Vec<String>, option: usize, run: Option<String>, step: Option<String>, standing: Option<String> }
    DecisionHeard "decision.heard" "Whoever asked was told how a decision ended." { decision: String }
    DecisionTaken "decision.taken" "Someone said that they will answer a decision, or gave it back." { decision: String, by: Option<String> }
    DecisionHanded "decision.handed" "A decision was handed to someone else to answer, or moved on to them because nobody took it." { decision: String, from: Option<String>, to: String }
    StandInChanged "decision.stand_in" "Someone chose who answers what they are asked for a while, or ended that." { member: String, to: Option<String> }
    DecisionExpired "decision.expired" "Nobody answered a decision in time, and what was announced for that case applies." { decision: String, about: Vec<String>, option: Option<usize>, stop: bool, run: Option<String>, step: Option<String> }
    DecisionWithdrawn "decision.withdrawn" "A decision is no longer needed." { decision: String, about: Vec<String>, run: Option<String>, step: Option<String> }
}
