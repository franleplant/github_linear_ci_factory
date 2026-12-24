//! The way to a model, for what Plumbline itself asks one: answers (`ask`) and suggestions
//! (`suggest`). A model can only use the tools it is given here, and nothing it does with them
//! changes anything by itself.

use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What a model is asked for. An organization turns each on by itself (QUAL-14).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum For {
    #[default]
    Answers,
    Suggestions,
    Retellings,
    Descriptions,
}
/// Money and a model for one request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Held {
    #[serde(default)]
    pub what: For,
    pub provider: String,
    pub model: String,
    /// The most it may write.
    pub output: u64,
    /// In millionths of a dollar, and from which budgets.
    pub aside: u64,
    pub draws: Vec<String>,
    /// Whoever asks.
    #[serde(default)]
    pub by: String,
}
/// Something a model may use.
pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    /// The JSON schema of what it takes.
    pub input: Value,
}
/// What a model is told, and what it may use.
pub struct Prompt {
    pub system: String,
    pub text: String,
    pub tools: Vec<Tool>,
}
/// One use of a tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    pub name: String,
    pub input: Value,
}
/// What came of a request, and what it cost in millionths of a dollar.
pub struct Thought {
    /// Or in words, why nothing came of it.
    pub did: Result<Vec<Use>, String>,
    pub cost: u64,
}
/// Finds a model and sets money aside for a request of this many letters, or says why not.
pub type Reserve = fn(&mut Tx, For, usize) -> Result<Result<Held, String>, Fault>;
/// `crates/app` fills it in.
pub struct Thinker {
    pub reserve: Reserve,
    pub think: fn(&Engine, &str, &Held, &Prompt, u64) -> Result<Thought, Fault>,
    /// Gives back what was set aside, less what it cost.
    pub settle: fn(&mut Tx, &Held, u64) -> Result<(), Fault>,
}
/// Why there is no model for this, or nothing if there is one. `crates/app` fills it in.
pub struct Ready(pub fn(&View, For) -> Result<Option<String>, Fault>);

/// Every text in a list that it gave to a tool, over all the times it used it.
pub(crate) fn listed(did: &[Use], tool: &str, field: &str) -> Vec<String> {
    let lists = did.iter().filter(|u| u.name == tool).filter_map(|u| u.input[field].as_array());
    lists.flatten().filter_map(|s| s.as_str().map(Into::into)).collect()
}
