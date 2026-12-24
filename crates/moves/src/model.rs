use kernel::log::sha256_hex;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The most of a conversation that moves, in bytes. The newest part is kept.
pub const LONGEST: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MovedBy {
    Person,
    Agent,
    /// What a tool answered.
    Tool,
}
/// Something that was said while the work was done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MovedWords {
    pub by: MovedBy,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MovedPlan {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}
/// Where the changes are. They are pushed like any others, so only their place moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MovedChanges {
    /// The identifier or name of the repository.
    pub repo: String,
    pub branch: String,
    pub commit: String,
}
/// Everything that moves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MovedWork {
    /// What is to be done next, in the person's words.
    #[serde(default)]
    pub next: String,
    #[serde(default)]
    pub conversation: Vec<MovedWords>,
    #[serde(default)]
    pub plan: Vec<MovedPlan>,
    #[serde(default)]
    pub changes: Vec<MovedChanges>,
    #[serde(default)]
    pub ticket: Option<String>,
}
/// How much stayed behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LeftBehind {
    /// Credentials that were taken out.
    pub credentials: u64,
    /// Parts of the conversation, the oldest, because it was too long.
    pub words: u64,
}
impl MovedWork {
    /// What may move: without recognizable credentials, and no longer than it can be.
    #[must_use]
    pub fn cleaned(mut self) -> (Self, LeftBehind) {
        let mut left = LeftBehind::default();
        let mut clean = |t: &mut String| {
            let (text, n) = secrets::without(t);
            left.credentials += n;
            *t = text;
        };
        clean(&mut self.next);
        self.conversation.iter_mut().for_each(|w| clean(&mut w.text));
        self.plan.iter_mut().for_each(|p| clean(&mut p.text));
        let mut size = 0;
        let fits = self.conversation.iter().rev().take_while(|w| {
            size += w.text.len() + 20;
            size <= LONGEST
        });
        let fits = fits.count();
        left.words = (self.conversation.len() - fits) as u64;
        self.conversation.drain(..self.conversation.len() - fits);
        (self, left)
    }
    /// Stands for exactly this content.
    pub fn digest(&self) -> Result<String, Fault> {
        Ok(sha256_hex(&serde_json::to_vec(self)?))
    }
    /// As one text, for whoever goes on with it.
    pub fn told(&self) -> String {
        let mut out = String::new();
        for w in &self.conversation {
            let by = match w.by {
                MovedBy::Person => "Person",
                MovedBy::Agent => "Agent",
                MovedBy::Tool => "Result of a tool",
            };
            out += &format!("{by}:\n{}\n\n", w.text.trim());
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MoveState {
    /// Its person has not read it yet, and nothing began.
    Waits,
    /// An agent here goes on with it, or did.
    Accepted,
    Declined,
}
/// Work that someone's client sent here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Move {
    pub id: String,
    /// Whose work it is. Only they can accept it.
    pub member: String,
    /// The client that sent it, which is all that vouches for what is in it.
    pub by: Author,
    pub at: u64,
    /// The agent that is to go on with it.
    pub agent: String,
    pub place: Scope,
    pub work: MovedWork,
    pub left: LeftBehind,
    pub state: MoveState,
    pub answered_at: Option<u64>,
    pub run: Option<String>,
}
impl Move {
    pub fn subject(&self) -> String {
        format!("move:{}", self.id)
    }
}
impl Record for Move {
    const TABLE: &'static str = "move";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    /// Only theirs. What the agent is told can be read with its run.
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("member", (&self.member, u64::MAX - self.at, &self.id))];
        if self.state == MoveState::Waits {
            all.push(index("waits", (&self.member, self.at, &self.id)));
        }
        all
    }
}
/// A branch that a run pushed to, so that its changes can be found when the work moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pushed {
    pub run: String,
    pub repo: String,
    pub branch: String,
    pub commit: String,
}
impl Record for Pushed {
    const TABLE: &'static str = "move_pushed";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.repo.clone(), self.branch.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

#[derive(Serialize, JsonSchema)]
pub struct WorkMoved {
    /// It arrived here, or it left.
    pub here: bool,
    pub state: Option<MoveState>,
    pub run: Option<String>,
}
impl EventType for WorkMoved {
    const KIND: &'static str = "work.moved";
    const ABOUT: &'static str =
        "Work with an agent was sent here from someone's own machine, accepted or declined, or was taken back there.";
}

/// Who holds a ticket.
pub struct Holding {
    pub holder: Option<String>,
    /// Nobody does, and it can be started now.
    pub ready: bool,
}
type Pair = Result<Option<(String, String)>, Fault>;
type Either = Result<Result<String, String>, Fault>;
type AtWork = Result<Option<(String, MovedWork)>, Fault>;
/// What the parts of the product around this know how to do.
#[derive(Clone, Copy)]
pub struct Ways {
    /// An agent that works here, by name or identifier: its identifier and name.
    pub agent: fn(&View, &str) -> Pair,
    /// Where a branch is now, and the identifier of its repository. None if the actor cannot see it.
    pub branch: fn(&View, repo: &str, branch: &str) -> Pair,
    /// Who holds a ticket that the actor can see.
    pub holding: fn(&View, &str) -> Result<Option<Holding>, Fault>,
    /// Gives the hold on a ticket to a member.
    pub pass: fn(&mut Tx, ticket: &str, to: &str) -> Result<(), Fault>,
    /// Has the agent go on with it, for the person. Gives the run, or why it cannot begin.
    pub start: fn(&mut Tx, &Move) -> Either,
    /// What an agent at work has, and who it is. None if there is no such work, or the actor may not see it.
    pub work: fn(&View, run: &str) -> AtWork,
    /// Stops the run. Refuses whoever may not.
    pub stop: fn(&mut Tx, run: &str) -> Result<(), Fault>,
}
pub(crate) fn ways(v: &View) -> Result<Ways, Fault> {
    v.service::<Ways>().copied()
}
pub(crate) fn said(tx: &mut Tx, m: &Move) -> Result<(), Fault> {
    let e = WorkMoved { here: true, state: Some(m.state), run: m.run.clone() };
    tx.emit(&m.scope(), &m.subject(), &e)
}
pub(crate) fn text<'a>(data: &'a Value, name: &str) -> &'a str {
    data[name].as_str().unwrap_or_default()
}
