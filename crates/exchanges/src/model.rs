use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ExchangeKind")]
pub enum Kind {
    /// A direct message.
    Direct,
    /// A comment on a pull request, a ticket, or something else.
    Comment,
    /// What the holder of a ticket wrote down for whoever comes next.
    Note,
    /// A fact that agents share.
    Fact,
    /// What an agent asked a helper to do.
    Asked,
    /// What the helper reported.
    Reported,
}
/// Something that an agent wrote to another one. It says where, and not what.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// The conversation it is part of, by what it is about or where it is: `pull:12`, `channel:k3`.
    pub talk: String,
    pub at: u64,
    /// Where the text is, such as `message:k3f9`. No two lines have the same.
    pub source: String,
    pub kind: Kind,
    /// The agent, and in which run.
    pub by: Author,
    pub place: Scope,
}
impl Record for Line {
    const TABLE: &'static str = "exchange_line";
    type Key = (String, u64, String);
    fn key(&self) -> Self::Key {
        (self.talk.clone(), self.at, self.source.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("source", (&self.source,))]
    }
}
/// A conversation that agents wrote in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Talk {
    pub id: String,
    pub place: Scope,
    pub last: u64,
    /// What was made from the latest message that something was made from. It is kept here, because
    /// it stays true when that message is deleted.
    pub led: Option<String>,
}
impl Record for Talk {
    const TABLE: &'static str = "exchange_talk";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("last", (u64::MAX - self.last, &self.id))]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum State {
    Writing,
    Ready,
    /// In words, why there is none, and what to do about it.
    Failed(String),
}
/// One thing a retelling says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Statement {
    pub text: String,
    /// The sources it rests on.
    pub from: Vec<String>,
}
/// A word that agents coined.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Term {
    pub term: String,
    pub meaning: String,
    /// Where it was used first, which is looked up and not taken from the model.
    pub first: String,
    /// The person who put the explanation right.
    pub corrected_by: Option<Author>,
}
/// A group of conversations retold by a model. Only for those who can read all it was made from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Retelling {
    pub id: String,
    /// What the group is called: what came of it, or the conversation.
    pub group: String,
    pub asked_by: String,
    pub at: u64,
    /// Everything it was made from, with the hash of what it said.
    pub read: BTreeMap<String, String>,
    pub lines: Vec<Line>,
    pub state: State,
    pub says: Vec<Statement>,
    pub terms: Vec<Term>,
    pub held: Option<find::think::Held>,
}
impl Record for Retelling {
    const TABLE: &'static str = "exchange_retelling";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    /// Nobody reads it there. Operations show it to those who can read everything in it.
    fn scope(&self) -> Scope {
        Scope("retellings".into())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("group", (&self.group, u64::MAX - self.at, &self.id))];
        all.extend(self.read.keys().map(|s| index("source", (s, &self.id))));
        all
    }
}
