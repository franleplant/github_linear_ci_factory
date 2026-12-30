//! What is said to a model and what it answers, the same for every provider. How it goes over the
//! wire is for whoever implements [`Models`].

use rules::agents::Used as Tokens;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
pub use workflows::hands::Picture;

/// The kind of service a model is reached through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ProviderKind")]
pub enum Kind {
    /// The Claude API.
    Anthropic,
    /// Anything that speaks the chat completions protocol, as most programs that serve a model of
    /// your own do.
    Compatible,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    Low,
    #[default]
    Medium,
    High,
    Xhigh,
    Max,
}
impl Effort {
    pub fn name(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Xhigh => "xhigh",
            Effort::Max => "max",
        }
    }
}

/// Something the model said.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ModelSaid")]
pub enum Block {
    Text(String),
    /// A summary of its reasoning.
    Thought(String),
    /// Something it wants done.
    Use(Use),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModelAsksFor")]
pub struct Use {
    pub id: String,
    pub name: String,
    pub input: Value,
}
/// An answer exactly as the provider gave it. It goes back unchanged in every later request, which
/// providers check, and which keeps what they have cached usable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModelRaw")]
pub struct Raw {
    pub kind: Kind,
    pub content: Value,
}
/// What came of something the model wanted done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ToolResult")]
pub struct Done {
    pub id: String,
    pub text: String,
    pub failed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
}
impl Done {
    /// About how much of a request it takes, and never less. A picture is worth a few thousand.
    pub fn size(&self) -> u64 {
        self.text.len() as u64 + 200 + if self.picture.is_some() { 6_000 } else { 0 }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    Told(String),
    Results(Vec<Done>),
    Model { blocks: Vec<Block>, raw: Raw },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    /// A JSON schema.
    pub input: Value,
}

/// A service with a model behind it, and how to be let in.
#[derive(Clone, PartialEq)]
pub struct Connection {
    pub kind: Kind,
    pub address: String,
    /// Empty for a service of your own that asks for none.
    pub key: String,
}

#[derive(Clone, PartialEq)]
pub struct Ask {
    pub to: Connection,
    pub model: String,
    /// Whether it can look at pictures.
    pub sees: bool,
    pub effort: Effort,
    pub system: String,
    pub tools: Vec<Tool>,
    pub turns: Vec<Turn>,
    /// The most tokens it may write, its reasoning included.
    pub most: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stop {
    /// It said what it wanted to say.
    End,
    /// It waits for what it asked for.
    Use,
    /// It was cut off. What it asked for last may be incomplete.
    Length,
    /// It will not do this.
    Refused,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModelTokens")]
pub struct Used {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}
impl From<Used> for Tokens {
    fn from(u: Used) -> Self {
        Tokens { input: u.input, output: u.output, cache_read: u.cache_read, cache_write: u.cache_write }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub blocks: Vec<Block>,
    pub raw: Raw,
    pub stop: Stop,
    pub used: Used,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    /// Too busy, or not there now. Asking again later can help.
    Busy,
    /// The key is wrong.
    Key,
    /// The key counts, but may not use this model, or there is no credit.
    Lacks,
    /// It does not accept what it was asked, and never will.
    Invalid,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub trouble: Trouble,
    /// In words, for people.
    pub why: String,
    /// It may have been answered, and so be paid for, without the answer arriving.
    pub may_cost: bool,
}

/// The way to the providers. Given to the engine as [`Minds`].
pub trait Models: Send + Sync {
    fn answer(&self, ask: &Ask) -> Result<Answer, Failure>;
    /// Hands on a request that an agent's own program made (FAC-39). Gives what it says, and the whole
    /// answer as the provider gave it.
    fn pass(&self, to: &Connection, _body: &Value) -> Result<(Answer, Value), Failure> {
        crate::program::no_way(to)
    }
}
#[derive(Clone)]
pub struct Minds(Arc<dyn Models>);
impl Minds {
    pub fn new(all: Arc<dyn Models>) -> Self {
        Minds(all)
    }
    /// Asks, unless `to` leads nowhere. Then nothing is sent.
    pub fn answer(&self, ask: &Ask) -> Result<Answer, Failure> {
        reachable(&ask.to)?;
        self.0.answer(ask)
    }
    /// Hands on what an agent's own program asks, unless `to` leads nowhere.
    pub fn pass(&self, to: &Connection, body: &Value) -> Result<(Answer, Value), Failure> {
        reachable(to)?;
        self.0.pass(to, body)
    }
}
fn reachable(to: &Connection) -> Result<(), Failure> {
    if !to.address.is_empty() {
        return Ok(());
    }
    let why = "Its provider was disconnected, or this may not use a model any more. Nothing was sent.";
    Err(Failure { trouble: Trouble::Invalid, why: why.into(), may_cost: false })
}
/// The longest one request may take, in milliseconds.
pub const PATIENCE: u64 = 10 * 60_000;
