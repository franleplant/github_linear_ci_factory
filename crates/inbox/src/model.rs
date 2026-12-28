//! What is stored. No text that people wrote is copied here: an item names its object, and the
//! object's title is read again for whoever asks.

use kernel::record::index;
use kernel::*;
use rules::inbox as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            type In = $in;
            type Out = $out;
        }
    };
}
pub(crate) use operation;

macro_rules! same {
    ($(#[$about:meta])* $name:ident as $shown:literal = $rule:path { $($(#[$m:meta])* $v:ident),+ $(,)? }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        #[serde(rename_all = "snake_case")]
        #[schemars(rename = $shown)]
        pub enum $name { $($(#[$m])* $v),+ }
        impl From<$name> for $rule {
            fn from(s: $name) -> Self { use $rule as R; match s { $($name::$v => R::$v),+ } }
        }
        impl From<$rule> for $name {
            fn from(s: $rule) -> Self { use $rule as R; match s { $(R::$v => $name::$v),+ } }
        }
    };
}
same! {
    /// What it is to whoever is told.
    Kind as "NoticeKind" = rule::Kind {
        /// A decision they can make.
        Decision,
        /// Something else they were asked to do.
        Request,
        /// Someone wrote to them.
        Mention,
        /// Something of theirs went wrong, or was finished.
        Outcome,
        /// Something happened to what they follow.
        News,
    }
}
same! {
    /// Who caused it.
    Source as "NoticeSource" = rule::Source {
        Person,
        /// An agent, or a program acting for someone.
        Agent,
        /// Plumbline by itself: a check, a timer, a workflow.
        Plumbline,
    }
}
same! {
    Following as "Following" = rule::Following {
        On,
        /// Not followed, and taking part does not change that.
        Off,
        /// Nothing arrives but what is meant for exactly them.
        Muted,
    }
}

/// Why someone was told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "NoticeReason")]
pub enum Why {
    /// They were asked, by name.
    Asked,
    /// A team they are in was asked.
    Team(String),
    /// It is theirs: they made it, hold it, or answer for it.
    Yours,
    /// They manage the place it is in.
    Manages,
    /// They were mentioned.
    Mentioned,
    /// They asked to be reminded.
    Reminded,
    /// They follow this: the object itself, or what it is in.
    Follows(String),
}

/// One thing that happened to the object of an item. The same thing happening again is counted,
/// not added.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Line {
    /// One sentence, in Plumbline's words.
    pub what: String,
    pub kind: Kind,
    pub why: Why,
    /// Whoever did it. Nobody, if Plumbline did it by itself.
    pub by: Option<Author>,
    /// Whoever cannot read this place is not shown the line.
    pub place: Scope,
    /// The log position at which it last happened.
    pub seq: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    pub times: u64,
    /// It waits for something to be done, which an area names so that it can say when it is.
    pub waits_for: Option<String>,
    pub open: bool,
    /// When its member cleared it.
    pub cleared: Option<u64>,
    /// What it waited for is done, or it does not matter any more. It never opens again.
    pub settled: bool,
}

/// All that someone was told about one object (NAV-3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Item {
    pub member: String,
    /// The object, such as `pull:12`.
    pub about: String,
    /// Oldest first.
    pub lines: Vec<Line>,
    /// When it last came to the top.
    pub at: u64,
    /// Put off until then.
    pub until: Option<u64>,
    /// When the last open line was cleared, or cleared itself.
    pub done: Option<u64>,
    /// It was cleared by its member, and not because it was dealt with elsewhere.
    pub by_hand: bool,
}
impl Item {
    pub fn is_open(&self) -> bool {
        self.lines.iter().any(|l| l.open)
    }
    /// The log position of what happened last.
    fn last(&self) -> u64 {
        self.lines.iter().map(|l| l.seq).max().unwrap_or(0)
    }
    pub fn is_shown(&self, now: u64) -> bool {
        rule::is_shown(self.is_open(), self.until, now)
    }
}
impl Record for Item {
    const TABLE: &'static str = "inbox";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.about.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let place = match (self.is_open(), self.until) {
            (true, None) => index("open", (&self.member, u64::MAX - self.at, u64::MAX - self.last())),
            (true, Some(until)) => index("later", (&self.member, until)),
            (false, _) => index("done", (&self.member, u64::MAX - self.done.unwrap_or(0))),
        };
        vec![place, index("about", (&self.about, &self.member))]
    }
}
pub fn subject(member: &str) -> String {
    format!("inbox:{member}")
}

/// What someone follows, or chose not to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Follow {
    pub member: String,
    /// An object, a repository such as `repo:k3f9`, or a path in one, such as `repo:k3f9#src/api`.
    pub subject: String,
    pub following: Following,
    /// They chose it. Otherwise it came from taking part.
    pub chosen: bool,
    /// Milliseconds since 1970.
    pub at: u64,
}
impl Record for Follow {
    const TABLE: &'static str = "follow";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.subject.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all =
            vec![index("subject", (&self.subject, &self.member)), index("latest", (&self.member, u64::MAX - self.at))];
        if let Some((repo, _)) = self.path() {
            all.push(index("path", (repo, &self.member)));
        }
        all
    }
}
impl Follow {
    /// The repository and the path in it, if that is what is followed.
    pub fn path(&self) -> Option<(&str, &str)> {
        self.subject.split_once('#')
    }
}

/// When someone last looked at what needs them, so that they are shown what landed since.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    pub member: String,
    /// When they last looked before this visit.
    pub since: u64,
    pub last: u64,
    /// They had never looked before, so nothing happened since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first: bool,
    /// When they last looked before they were away for long. It stays when they come back again before they
    /// read what happened, so that a short look does not lose it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away: Option<u64>,
    /// They read what happened since then.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub caught_up: bool,
}
impl Record for Visit {
    const TABLE: &'static str = "visit";
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}

/// How far the log was sorted before the inbox was a follower. See `sort::hear`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sorted {
    pub seq: u64,
}
impl Record for Sorted {
    const TABLE: &'static str = "inbox_sorted";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {
        $(
            #[derive(Serialize, JsonSchema)]
            pub struct $name { $(pub $f: $t),* }
            impl EventType for $name {
                const KIND: &'static str = $kind;
                const ABOUT: &'static str = $about;
            }
        )+
        pub(crate) fn register_events(r: Registry) -> Registry {
            r$(.event::<$name>())+
        }
    };
}
events! {
    Changed "inbox.changed" "Something arrived in an inbox, came back, or was cleared." { member: String }
    FollowChanged "inbox.follow_changed" "Someone chose what they follow." { member: String }
    SettingsChanged "inbox.settings_changed" "Someone chose what reaches them, and how." { member: String }
    SavedChanged "inbox.saved_changed" "Someone saved something for later, or took it off again." { member: String }
    DevicesChanged "inbox.devices_changed" "A browser that alerts someone was added or taken off." { member: String, device: String }
}
