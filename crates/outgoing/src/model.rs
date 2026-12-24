use kernel::record::index;
use kernel::{Actor, EventType, Level, Record, Scope};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Somewhere outside that is told what happens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Address {
    pub id: String,
    pub name: String,
    pub url: String,
    pub place: Scope,
    pub kinds: Vec<String>,
    pub active: bool,
    /// Why it is not, if Plumbline stopped it.
    pub problem: Option<String>,
    /// Whoever set it up. It is sent only what they can see, now and with the limits they had.
    pub authority: Actor,
    pub created: u64,
    /// Goes up when the key is replaced.
    pub key: u64,
}
impl Record for Address {
    const TABLE: &'static str = "outgoing_address";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}
impl Address {
    pub fn subject(&self) -> String {
        format!("outgoing_address:{}", self.id)
    }
    /// A kind that ends in a dot stands for all that start with it. None stands for all.
    pub fn wants(&self, kind: &str) -> bool {
        self.kinds.is_empty() || self.kinds.iter().any(|k| k == kind || (k.ends_with('.') && kind.starts_with(k)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "DeliveryState")]
pub enum State {
    /// On its way, or waiting for the next attempt.
    Waiting,
    Delivered,
    /// Every attempt failed. It can be repeated.
    Failed,
}

/// One time it was sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Attempt {
    /// Milliseconds since 1970.
    pub at: u64,
    /// The HTTP status of the answer. Absent if there was none.
    pub status: Option<u16>,
    /// What went wrong, if something did.
    pub problem: Option<String>,
    /// How long the answer took.
    pub milliseconds: u64,
}

/// One thing that happened, for one address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Delivery {
    /// Sent as `webhook-id`, and the same each time this is sent.
    pub id: String,
    pub address: String,
    /// The kind of event, such as `ticket.closed`.
    pub kind: String,
    pub place: Scope,
    /// Exactly what is sent.
    pub body: String,
    pub state: State,
    /// Milliseconds since 1970.
    pub created: u64,
    /// When it is sent next, if it is. Milliseconds since 1970.
    pub next: Option<u64>,
    /// The latest 20.
    pub attempts: Vec<Attempt>,
    /// How often it has failed since it was made or last repeated.
    pub failures: usize,
    /// How often it was put on its way, for the first time or again.
    #[serde(default)]
    pub turn: u64,
}
impl Record for Delivery {
    const TABLE: &'static str = "outgoing_delivery";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    /// Where it happened, and not where the address is: who may not see one may not see the other.
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let newest = u64::MAX - self.created;
        vec![
            index("address", (&self.address, newest)),
            index("failed", (&self.address, self.state != State::Failed, newest)),
        ]
    }
}

/// What the body of a request says. Like the history, it names things and does not quote people.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Body {
    /// The kind of event, such as `ticket.closed`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Milliseconds since 1970.
    pub timestamp: u64,
    pub data: BodyData,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BodyData {
    pub organization: String,
    /// The position in the organization's history. Requests can arrive in another order.
    pub seq: u64,
    /// What it happened to, such as `ticket:k3f9`.
    pub subject: String,
    pub place: String,
    /// Who did it.
    pub by: String,
    pub route: String,
    /// It came from a run that had read or executed untrusted content.
    pub untrusted: bool,
    /// As the reference of events describes for this kind.
    pub event: Value,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Changed {
    pub address: String,
    /// It no longer exists.
    pub removed: bool,
}
impl EventType for Changed {
    const KIND: &'static str = "outgoing.changed";
    const ABOUT: &'static str = "An address that is told what happens was added, changed or removed.";
    const AUDITED: bool = true;
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Stopped {
    pub address: String,
}
impl EventType for Stopped {
    const KIND: &'static str = "outgoing.stopped";
    const ABOUT: &'static str = "Plumbline stopped sending to an address, because nothing had reached it for days or it asked to be left alone.";
}
