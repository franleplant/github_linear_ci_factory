//! What chat needs from the rest of the product. `crates/app` fills it in, so that chat knows
//! nothing about tickets, pull requests or runs.

use crate::model::Decision;
use kernel::{Fault, Member, Scope, Tx, View};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How a state is shown, next to its word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Waiting,
    Active,
    Done,
    /// It went wrong, or shows that something is.
    Failed,
    Off,
}

/// Something to do to an object from wherever it is shown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CardAction {
    /// The operation, such as `tickets.claim`, and what to give it.
    pub op: String,
    pub label: String,
    pub input: Value,
}

/// An object as it is now, small enough to show inside a message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Card {
    /// Such as `ticket:k3f9`.
    pub object: String,
    /// What it is, in the product's words, such as `Ticket`.
    pub kind: String,
    pub title: String,
    pub state: String,
    pub tone: Tone,
    /// Its address in the web app.
    pub path: String,
    pub actions: Vec<CardAction>,
}

/// What a question is for, as far as the reader may see it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AskedFor")]
pub struct Serves {
    /// The ticket that it was asked for, such as `ticket:k3f9`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    /// The project or initiative that this is part of, such as `project:p2x1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
    /// What that is meant to achieve, in the words someone wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// What cannot go on without an answer: tickets, and the run that asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<String>,
}

pub trait Objects: 'static {
    /// Kinds that are recognised in text by their plain name, such as `ticket` in `ticket:k3f9`.
    const KINDS: &'static [&'static str];
    /// The operations that a standing answer can be about (NAV-14): everyday work that can be put
    /// right afterwards. Anything that is not named here is always asked.
    const MAY_STAND: &'static [&'static str];
    /// Where the object lives, which decides who can read its conversation. Called without access
    /// checks, and nothing about the answer is shown. `None` when there is no such object.
    fn place(v: &View, object: &str) -> Result<Option<Scope>, Fault>;
    /// The object as the reader may see it. `None` when they may not, or when it is not there.
    fn card(v: &View, object: &str) -> Result<Option<Card>, Fault>;
    /// What a decision is for, as the reader may see it (FAC-8).
    fn serves(v: &View, d: &Decision) -> Result<Serves, Fault>;
    /// The repository with this name or identifier, if the reader may see it.
    fn repository(v: &View, which: &str) -> Result<Scope, Fault>;
    /// Which object a word refers to that is not its plain name: `#k3f9` or `/acme/at/ticket:k3f9`.
    fn written(word: &str) -> Option<String>;
    /// Brings in someone from another organization as a guest, or finds who they already are here.
    /// Called as the system.
    fn welcome(tx: &mut Tx, account: &str, name: &str) -> Result<Member, Fault>;
    /// Ends the membership of a guest who was brought in like that. Called as the system.
    fn part(tx: &mut Tx, guest: Member) -> Result<(), Fault>;
    /// The agents at work on what a conversation is about, and whether they read what the actor writes there. The
    /// actor may read the conversation.
    fn hears(v: &View, conversation: &str, place: &Scope) -> Result<Vec<crate::hears::Hears>, Fault>;
    /// What agents handed in or finished after a question had an answer, as far as the reader may send it back.
    fn built_on(v: &View, d: &Decision) -> Result<Vec<crate::decisions::BuiltOn>, Fault>;
    /// Gives that to the same agents again as the actor, with the answer that `new` has.
    fn send_back(tx: &mut Tx, new: &Decision, all: Vec<crate::decisions::BuiltOn>) -> Result<(), Fault>;
    /// Whom to ask what an agent wants to know that works elsewhere and names nobody, and whom if none of those
    /// answers. `about` is what it is about, and `means` says that no answer approves or does anything. Called without
    /// access checks, and only those who may answer are asked.
    fn whom(v: &View, agent: &str, about: &[String], means: bool) -> Result<(Vec<String>, Vec<String>), Fault>;
    /// The run that led to this one, over however many helpers and runs that started others. It is the
    /// run itself if nothing did. Called without access checks, and nothing about it is shown.
    fn first_run(v: &View, run: &str) -> Result<String, Fault>;
    /// The workflow that a run is of. Called without access checks.
    fn workflow(v: &View, run: &str) -> Result<Option<String>, Fault>;
    /// Creates a ticket as the actor, and returns the object.
    fn make_ticket(tx: &mut Tx, team: &str, title: &str, description: &str) -> Result<String, Fault>;
    /// Creates a document as the actor, and returns the object.
    fn make_document(tx: &mut Tx, team: &str, title: &str, text: &str) -> Result<String, Fault>;
}
