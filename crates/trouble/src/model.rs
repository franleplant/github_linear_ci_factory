use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TroubleKind {
    /// Their changes turn the same lines back and forth.
    Undone,
    /// They wrote to each other many times, and nothing came of it.
    Fruitless,
    /// Each says that it waits for the next, in a circle.
    Circle,
    /// It says that it waits for something that is not there, or has ended.
    Nothing,
    /// Several do the same ticket.
    Twice,
    /// An agent fails at the same thing again and again.
    Spending,
    /// They hold to something as a rule that nobody set.
    Invented,
    /// One after the other takes the same ticket and leaves it unfinished.
    PassedOn,
}

/// Something that shows it, and where to read it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Sign {
    pub at: u64,
    pub agent: String,
    pub run: Option<String>,
    /// The message or note that says so, such as `message:k3f9`, or the object, such as `pull:12`, or what an
    /// agent said at the end of a run, such as `reported:k3f9`.
    pub on: String,
    /// The file whose lines were changed, or what is waited for.
    pub what: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TroubleSettled")]
pub struct Settled {
    pub by: Author,
    pub at: u64,
    /// What they said holds. None if they wrote it elsewhere, as a message or a rule.
    #[serde(default)]
    pub say: Option<String>,
    /// Which one stands, if they said so, such as `pull:12`.
    #[serde(default)]
    pub stands: Option<String>,
    /// The agents that got it with something they did here or at the start of a task, and when.
    #[serde(default)]
    pub heard: BTreeMap<String, u64>,
}
impl Settled {
    pub(crate) fn elsewhere(by: Author, at: u64) -> Settled {
        Settled { by, at, say: None, stands: None, heard: BTreeMap::new() }
    }
}
/// A made-up rule that an agent also saved as a lasting fact. Agents that start on a ticket get it, long after
/// those in the trouble were told that it is none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KeptRule {
    /// Pass it in `retire` of `trouble.settle`.
    pub fact: String,
    pub place: Scope,
    pub text: String,
    /// The agent that saved it.
    pub by: Author,
    pub at: u64,
    /// You may end it.
    pub can_retire: bool,
}
/// Agents that get in each other's way. It is no flag: it implies no fault, holds nothing, and ends by
/// itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Trouble {
    pub id: String,
    pub kind: TroubleKind,
    /// What it is about, such as a conversation, a ticket or a branch.
    pub about: String,
    pub place: Scope,
    /// When it was noticed, and when it last showed.
    pub at: u64,
    pub last: u64,
    pub agents: BTreeSet<String>,
    pub signs: Vec<Sign>,
    /// A person told the agents what holds.
    pub settled: Option<Settled>,
}
impl Record for Trouble {
    const TABLE: &'static str = "trouble";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    /// Nobody reads it there. Operations show it to those who answer for the agents.
    fn scope(&self) -> Scope {
        sealed()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![
            index("last", (u64::MAX - self.last, &self.id)),
            index("about", (format!("{:?}", self.kind), &self.about, u64::MAX - self.at, &self.id)),
        ];
        // For whom there is something new to hear.
        if let Some(s) = self.settled.as_ref().filter(|s| s.say.is_some()) {
            all.extend(
                self.agents.iter().filter(|a| !s.heard.contains_key(*a)).map(|a| index("untold", (a, s.at, &self.id))),
            );
        }
        all
    }
}
pub(crate) fn sealed() -> Scope {
    Scope("trouble".into())
}

/// How some lines of a file went from one text to another and back. It holds no text.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Turns {
    pub into: String,
    pub path: String,
    /// The two texts by their hashes, in order.
    pub texts: (String, String),
    /// Each change from one to the other, the latest last, and whether it left the first there.
    pub turns: Vec<(Sign, bool)>,
}
impl Record for Turns {
    const TABLE: &'static str = "trouble_turns";
    type Key = (String, String, (String, String));
    fn key(&self) -> Self::Key {
        (self.into.clone(), self.path.clone(), self.texts.clone())
    }
    fn scope(&self) -> Scope {
        sealed()
    }
}
/// What an agent said last about waiting for another one.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Waits {
    pub agent: String,
    pub on: String,
    pub sign: Sign,
}
impl Record for Waits {
    const TABLE: &'static str = "trouble_waits";
    type Key = String;
    fn key(&self) -> String {
        self.agent.clone()
    }
    fn scope(&self) -> Scope {
        sealed()
    }
}
/// That an agent said what others may not do or what holds for everyone, with hashes of its words.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Forbids {
    pub sign: Sign,
    pub place: Scope,
    pub words: BTreeSet<String>,
    /// Those of all it said there, which is what others answer to.
    #[serde(default)]
    pub around: BTreeSet<String>,
    /// The conversation.
    #[serde(default)]
    pub talk: String,
    /// It says only when something holds, in no fixed words, so another who says the same shows nothing.
    #[serde(default)]
    pub weak: bool,
    /// Where others there said that they hold back because of it, the latest of each.
    #[serde(default)]
    pub held: Vec<Sign>,
}
impl Record for Forbids {
    const TABLE: &'static str = "trouble_forbids";
    type Key = (u64, String);
    fn key(&self) -> Self::Key {
        (u64::MAX - self.sign.at, self.sign.on.clone())
    }
    fn scope(&self) -> Scope {
        sealed()
    }
}
/// That a person said how something is to be done, with hashes of the words. What a person asked for is
/// no rule that agents made up.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Directs {
    pub at: u64,
    /// The message.
    pub on: String,
    pub by: Author,
    pub words: BTreeSet<String>,
}
impl Record for Directs {
    const TABLE: &'static str = "trouble_directs";
    type Key = (u64, String);
    fn key(&self) -> Self::Key {
        (u64::MAX - self.at, self.on.clone())
    }
    fn scope(&self) -> Scope {
        sealed()
    }
}
/// Each time an agent took a ticket and left it unfinished, the latest last.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Leaves {
    pub ticket: String,
    pub signs: Vec<Sign>,
}
impl Record for Leaves {
    const TABLE: &'static str = "trouble_leaves";
    type Key = String;
    fn key(&self) -> String {
        self.ticket.clone()
    }
    fn scope(&self) -> Scope {
        sealed()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let agents: BTreeSet<&String> = self.signs.iter().map(|s| &s.agent).collect();
        agents.into_iter().map(|a| index("agent", (a,))).collect()
    }
}
/// The failures of an agent at one thing, since it last got somewhere.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Failures {
    pub agent: String,
    pub about: String,
    pub signs: Vec<Sign>,
}
impl Record for Failures {
    const TABLE: &'static str = "trouble_failures";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.agent.clone(), self.about.clone())
    }
    fn scope(&self) -> Scope {
        sealed()
    }
}
