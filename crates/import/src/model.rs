use crate::item::{Missed, What};
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Where imports live. Only administrators can look into it.
pub fn place() -> Scope {
    Scope("imports:all".into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "gitlab")]
    GitLab,
    Linear,
    Jira,
    Slack,
    Beads,
}
impl Service {
    pub const ALL: [Service; 6] =
        [Service::GitHub, Service::GitLab, Service::Linear, Service::Jira, Service::Slack, Service::Beads];
    pub fn name(self) -> &'static str {
        match self {
            Service::GitHub => "GitHub",
            Service::GitLab => "GitLab",
            Service::Linear => "Linear",
            Service::Jira => "Jira",
            Service::Slack => "Slack",
            Service::Beads => "Beads",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ImportState")]
pub enum State {
    /// Finding out what is there. Nothing is written.
    Reading,
    /// Waits for someone to look at it and begin.
    Ready,
    Writing,
    /// Someone stopped it. What was written stays, and it can go on.
    Stopped,
    Done,
    Failed,
}

/// How many there are of one kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImportCount")]
pub struct Count {
    /// Read there this time.
    pub found: u64,
    /// Made here this time.
    pub made: u64,
    /// Changed here this time, because they changed there.
    pub changed: u64,
    /// Not imported this time.
    pub left_out: u64,
}

/// How far writing is: the pass, the chunk in it, and the item in that.
pub type At = (u8, u32, u32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Import {
    pub id: String,
    pub from: Service,
    pub name: String,
    /// Where its tickets go.
    pub team: String,
    /// SHA-256 of the file it reads.
    pub file: Option<String>,
    /// Where the service is, for one that is read over the network.
    pub address: Option<String>,
    /// The account that the key for it belongs to.
    pub user: Option<String>,
    /// Only these teams or projects there. Everything the key can read, if there are none.
    pub within: Vec<String>,
    pub state: State,
    /// How often it was read. Repeating it begins the next round.
    pub round: u32,
    pub by: kernel::Author,
    /// Milliseconds since 1970.
    pub at: u64,
    pub changed_at: u64,
    pub counts: BTreeMap<What, Count>,
    /// How many were in need of writing and how many of those are written.
    pub total: u64,
    pub written: u64,
    /// Lines in the report on what was not imported.
    pub missed: u64,
    /// Why it failed or does not get on, and what to do.
    pub problem: Option<String>,
    /// Who accepted what it brought, so that agents can rely on it.
    pub accepted: Option<Accepted>,
    /// How many of the items it found were already brought in by another import, and by which.
    pub elsewhere: Option<Elsewhere>,
    pub next: At,
    /// When writing began this time.
    pub began: u64,
    /// When reading began this time.
    #[serde(default)]
    pub read_at: u64,
    /// Only what changed there after this moment is read. Everything if left out.
    #[serde(default)]
    pub since: Option<u64>,
    /// Set while it is kept in step with the service.
    #[serde(default)]
    pub step: Option<InStep>,
}
/// How an import is kept in step, in both directions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImportInStep")]
pub struct InStep {
    /// Who turned it on, and when.
    pub by: kernel::Author,
    pub at: u64,
    /// What changed there before this moment is here.
    pub seen: u64,
    /// When the last look began.
    pub looking: u64,
    /// When both sides were last brought together.
    pub looked_at: Option<u64>,
    /// Why it does not work at the moment.
    pub problem: Option<String>,
    /// Which of the times it was asked to look counts.
    pub turn: u64,
    pub next_at: Option<u64>,
    /// How often it failed since it last worked.
    pub failures: u32,
}
/// Something here that changed, and that the other service has to be told about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Due {
    pub import: String,
    pub subject: String,
    /// When it first had to be told. What is told follows this order, so that a ticket is there
    /// before what was said about it.
    pub first: u64,
    /// Something else has to be there before it. It is tried again then.
    pub wait: u64,
    /// How often it was not there.
    pub waited: u32,
    /// Goes up with each change.
    pub n: u64,
}
impl Record for Due {
    const TABLE: &'static str = "import_due";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.import.clone(), self.subject.clone())
    }
    fn scope(&self) -> Scope {
        place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("next", (&self.import, self.first, &self.subject))]
    }
}
/// Another import that brought some of the same.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImportedElsewhere")]
pub struct Elsewhere {
    pub import: String,
    pub count: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImportAccepted")]
pub struct Accepted {
    pub by: String,
    pub at: u64,
    pub round: u32,
    /// Only what was written by people who are members with write access here.
    pub only_members: bool,
    pub count: u64,
    /// The code too: its branches, its tags, and the commits of pull requests that merged.
    #[serde(default)]
    pub code: bool,
    /// Still going through it.
    pub going: bool,
}
impl Import {
    pub fn subject(&self) -> String {
        format!("import:{}", self.id)
    }
    pub fn count(&mut self, w: What) -> &mut Count {
        self.counts.entry(w).or_default()
    }
}
impl Import {
    /// It only looks at what is new there, by itself.
    pub fn looks(&self) -> bool {
        self.since.is_some() && matches!(self.state, State::Reading | State::Writing)
    }
}
impl Record for Import {
    const TABLE: &'static str = "import";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let step = self.step.is_some().then(|| index("in_step", (&self.id,)));
        [index("newest", (u64::MAX - self.at,))].into_iter().chain(step).collect()
    }
}

/// Some of what was read, until it is written. The items are in the file store.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chunk {
    pub import: String,
    pub phase: u8,
    pub n: u32,
    pub hash: String,
    pub items: u32,
}
impl Record for Chunk {
    const TABLE: &'static str = "import_chunk";
    const WRITE: Level = Level::Manage;
    type Key = (String, u64, u64);
    fn key(&self) -> Self::Key {
        (self.import.clone(), self.phase.into(), self.n.into())
    }
    fn scope(&self) -> Scope {
        place()
    }
}

/// A file of the other service, by its address there. What was kept of it lasts, so that a
/// repeated import does not bring it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Carried {
    pub import: String,
    pub url: String,
    /// The whole address, while it is still wanted. It can hold a key.
    #[serde(default)]
    pub from: Option<String>,
    pub name: String,
    #[serde(default)]
    pub size: Option<u64>,
    /// What it belongs to, as people know it there.
    pub of: String,
    pub wanted: bool,
    /// Its SHA-256, size and media type. Nothing if it could not be brought.
    pub kept: Option<(String, u64, String)>,
}
impl Record for Carried {
    const TABLE: &'static str = "import_file";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.import.clone(), self.url.clone())
    }
    fn scope(&self) -> Scope {
        place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        if self.wanted { vec![index("wanted", (&self.import,))] } else { vec![] }
    }
}

/// What opens the service. Kept apart, where nobody can read, and sealed.
#[derive(Clone, Serialize, Deserialize)]
pub struct Key {
    pub import: String,
    pub sealed: String,
}
impl Record for Key {
    const TABLE: &'static str = "import_key";
    type Key = String;
    fn key(&self) -> String {
        self.import.clone()
    }
    fn scope(&self) -> Scope {
        Scope("import_keys".into())
    }
}
/// What the key is bound to. With the address in it, it cannot be sent anywhere else.
pub fn bound(i: &Import) -> String {
    format!("import {} {}", i.id, i.address.as_deref().unwrap_or_default())
}

/// Something that an item is or was called.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Called {
    pub import: String,
    pub name: String,
    pub key: String,
}
impl Record for Called {
    const TABLE: &'static str = "import_name";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.import.clone(), self.name.clone())
    }
    fn scope(&self) -> Scope {
        place()
    }
}

/// What an item became.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImportArrived")]
pub struct Arrived {
    pub import: String,
    pub key: String,
    pub what: What,
    /// What people know it by there.
    pub label: String,
    pub subject: String,
    pub url: Option<String>,
    pub by: Option<String>,
    pub at: u64,
    /// What it was there, in our words, when the two were last brought together.
    pub theirs: Value,
    /// What it was here then.
    pub ours: Value,
    /// Its exact content, as it was written here.
    pub hash: Option<String>,
    /// The last round it was found in.
    pub round: u32,
}
impl Record for Arrived {
    const TABLE: &'static str = "import_arrived";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.import.clone(), self.key.clone())
    }
    fn scope(&self) -> Scope {
        place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![
            index("subject", (&self.subject,)),
            index("round", (&self.import, u64::from(self.round))),
            index("key", (&self.key,)),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Matched {
    /// Nobody here has their address.
    No,
    /// By an email address that the member has shown to be theirs.
    Email,
    /// Someone chose the member, or that there is none.
    Chosen,
}
/// Someone in the other service. The same in all imports from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImportedPerson")]
pub struct Known {
    pub key: String,
    pub name: String,
    pub email: Option<String>,
    pub member: Option<String>,
    pub matched: Matched,
    /// The member without access who stands for them here, so that what they wrote has an author.
    pub stand_in: Option<String>,
}
impl Record for Known {
    const TABLE: &'static str = "import_person";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.key.clone()
    }
    fn scope(&self) -> Scope {
        place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.member.iter().chain(&self.stand_in).map(|m| index("member", (m,))).collect()
    }
}
/// That someone is part of an import.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub import: String,
    pub person: String,
}
impl Record for Seen {
    const TABLE: &'static str = "import_seen";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.import.clone(), self.person.clone())
    }
    fn scope(&self) -> Scope {
        place()
    }
}

/// One line of the report on what was not imported.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImportLine")]
pub struct Line {
    pub import: String,
    pub n: u64,
    pub missed: Missed,
}
impl Record for Line {
    const TABLE: &'static str = "import_missed";
    const WRITE: Level = Level::Manage;
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.import.clone(), self.n)
    }
    fn scope(&self) -> Scope {
        place()
    }
}

/// Something that was changed both here and there, each differently. It stays as it is here until
/// a person decides.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImportConflict")]
pub struct Conflict {
    pub import: String,
    pub key: String,
    /// What people know it by there.
    pub label: String,
    pub field: String,
    pub subject: String,
    pub ours: Value,
    pub theirs: Value,
}
impl Record for Conflict {
    const TABLE: &'static str = "import_conflict";
    const WRITE: Level = Level::Manage;
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.import.clone(), self.key.clone(), self.field.clone())
    }
    fn scope(&self) -> Scope {
        place()
    }
}

/// An import went into another state.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Moved {
    pub import: String,
    pub state: State,
}
impl EventType for Moved {
    const KIND: &'static str = "import.moved";
    const ABOUT: &'static str =
        "An import was started, is ready to look at, began to write, stopped, finished or failed.";
}

/// Saves it in another state and says so.
pub fn enter(tx: &mut Tx, i: &mut Import, state: State) -> Result<(), Fault> {
    (i.state, i.changed_at) = (state, tx.now());
    tx.put(i)?;
    tx.emit(&place(), &i.subject(), &Moved { import: i.id.clone(), state })
}
pub fn load(v: &View, id: &str) -> Result<Import, Fault> {
    v.get::<Import>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such import"))
}
/// Adds a line to the report. Saving the import is left to the caller.
pub fn miss(tx: &mut Tx, i: &mut Import, missed: Missed) -> Result<(), Fault> {
    i.missed += 1;
    tx.put(&Line { import: i.id.clone(), n: i.missed, missed })
}
