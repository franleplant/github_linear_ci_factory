use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Someone's own agent, and where they talk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Assistant {
    pub member: String,
    pub agent: String,
    /// The direct conversation, such as `channel:k3f9`.
    pub conversation: String,
    pub at: u64,
}
impl Assistant {
    pub fn place(&self) -> Scope {
        Scope(self.conversation.clone())
    }
}
impl Record for Assistant {
    const TABLE: &'static str = "assistant";
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        self.place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("agent", (&self.agent,))]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HandedState {
    /// The person has to agree to the text first.
    Waits,
    /// Whoever got it is at work.
    Working,
    Done,
    /// It could not be done, or not begun.
    Failed,
    /// The person did not agree.
    Declined,
}
/// Something that one's own agent asked of someone else.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Handed {
    pub id: String,
    /// Whose agent it was.
    pub member: String,
    pub agent: String,
    /// Who it is for: `agent:ID` or `workflow:ID`.
    pub to: String,
    /// The team or repository that it is work for, where others can read it.
    pub place: Scope,
    /// Exactly what they were told, or would be.
    pub text: String,
    /// The person wrote these words themselves in the conversation.
    pub own_words: bool,
    pub state: HandedState,
    /// What went wrong, if something did.
    pub note: String,
    /// The work itself.
    pub run: Option<String>,
    pub at: u64,
    /// When the person agreed or declined, if they were asked.
    pub answered_at: Option<u64>,
    /// The conversation it came from.
    pub conversation: String,
}
impl Handed {
    pub fn subject(&self) -> String {
        format!("handed:{}", self.id)
    }
}
impl Record for Handed {
    const TABLE: &'static str = "assistant_handed";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope(self.conversation.clone())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("member", (&self.member, u64::MAX - self.at, &self.id))];
        all.extend(self.run.iter().map(|r| index("run", (r, &self.id))));
        if self.state == HandedState::Waits {
            all.push(index("waits", (&self.member, self.at, &self.id)));
        }
        // The person agreed that something goes there.
        if self.answered_at.is_some() && self.state != HandedState::Declined {
            all.push(index("known", (&self.member, &self.place.0, &self.id)));
        }
        all
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StandingEvery {
    Hour,
    Day,
    Week,
}
impl StandingEvery {
    pub fn time(self) -> u64 {
        const HOUR: u64 = 3_600_000;
        match self {
            StandingEvery::Hour => HOUR,
            StandingEvery::Day => 24 * HOUR,
            StandingEvery::Week => 7 * 24 * HOUR,
        }
    }
}
/// What someone wants to hear about from now on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Standing {
    pub id: String,
    pub member: String,
    pub text: String,
    /// How often the agent looks.
    pub every: StandingEvery,
    pub at: u64,
    pub by: Author,
    /// When it looks next.
    pub next: u64,
    /// When it last looked, and the run in which it did.
    pub looked: Option<u64>,
    pub run: Option<String>,
    /// When it last had something to say.
    pub told: Option<u64>,
    pub conversation: String,
}
impl Record for Standing {
    const TABLE: &'static str = "assistant_standing";
    type Key = (String, String);
    fn key(&self) -> (String, String) {
        (self.member.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope(self.conversation.clone())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.run.iter().map(|r| index("run", (r, &self.id))).collect()
    }
}

/// Whether people may have an agent of their own, for the whole organization.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AssistantPolicy {
    pub allowed: bool,
    /// The most that a new one may spend in 30 days, in dollars.
    pub dollars_a_month: f64,
    pub version: u64,
    pub set_by: Option<Author>,
    pub set_at: u64,
}
impl Default for AssistantPolicy {
    fn default() -> Self {
        AssistantPolicy { allowed: true, dollars_a_month: 50.0, version: 0, set_by: None, set_at: 0 }
    }
}
impl Record for AssistantPolicy {
    const TABLE: &'static str = "assistant_policy";
    type Key = String;
    fn key(&self) -> String {
        Scope::org().0
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// How work that was handed over ended.
pub struct Over {
    pub done: bool,
    /// What whoever did it reports.
    pub text: String,
}
/// What a run about the conversation is told.
pub struct Said {
    pub text: String,
    pub information: Vec<String>,
    /// The run that the information is from. Whatever that read, this one has read too.
    pub from: Option<String>,
    /// Nothing shows in the conversation until the agent writes there.
    pub quietly: bool,
}
type Either = Result<Result<String, String>, Fault>;
/// An agent, and the conversation with it.
type Made = Result<(String, String), Fault>;
/// An identifier, and what it is called.
type Found = Result<Option<(String, String)>, Fault>;
/// What the parts of the product around this know how to do.
#[derive(Clone, Copy)]
pub struct Ways {
    /// Makes an agent that the actor answers for, with this name and most dollars a month. Gives the agent and
    /// the conversation with it.
    pub create: fn(&mut Tx, &str, f64) -> Made,
    /// Ends the agent. What it had under way stops.
    pub remove: fn(&mut Tx, &str) -> Result<(), Fault>,
    /// Pauses it because of the policy, or lets it go on.
    pub hold: fn(&mut Tx, &str, bool) -> Result<(), Fault>,
    /// Whether this member wrote these words in the conversation themselves.
    pub wrote: fn(&View, &Assistant, &str) -> Result<bool, Fault>,
    /// Whether this run wrote something in the conversation.
    pub told: fn(&View, &Assistant, &str) -> Result<bool, Fault>,
    /// Has the agent take up something in the conversation. Gives the run, or why it cannot.
    pub say: fn(&mut Tx, &Assistant, Said) -> Either,
    /// The full identifier of an agent or workflow with this name or identifier, and what it is called.
    pub who: fn(&View, &str) -> Found,
    /// Gives them the work, for the person. Gives the run, or why it cannot begin.
    pub give: fn(&mut Tx, &Handed) -> Either,
    /// How a run ended. None while it goes on.
    pub over: fn(&View, &str) -> Result<Option<Over>, Fault>,
}
