use kernel::record::index;
use kernel::{Caps, EventType, Level, Record, Scope};
use rules::refresh::Chain;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A program that can ask to be connected. What it says about itself is only what it says, apart
/// from its address if it has one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Program {
    /// The address of a document about it, which shows whose it is, or an identifier it was given
    /// when it registered.
    pub id: String,
    pub name: String,
    pub website: Option<String>,
    /// Where a person may be sent back to.
    pub back: Vec<String>,
    /// Registered here, and not described by its own document.
    pub registered: bool,
    /// Its document could not be used, and why.
    pub problem: Option<String>,
    /// Being looked up.
    pub looking: bool,
    /// When it registered or its document was read.
    pub at: u64,
}

/// A program that acts for a member.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    /// Also what its actions are recorded under.
    pub id: String,
    pub program: String,
    pub name: String,
    /// The host it belongs to, or nothing for a program on the person's own machine.
    pub host: Option<String>,
    pub member: String,
    /// Every limit: what was granted, and those of whoever granted it.
    pub caps: Vec<Caps>,
    pub granted: Caps,
    /// The token of the program that connected this one. When that goes, so does this.
    pub made_by: Option<String>,
    pub created: u64,
    pub ends: Option<u64>,
    pub newest: u64,
    pub before: Option<(u64, u64)>,
}
impl Connection {
    pub(crate) fn chain(&self) -> Chain {
        Chain { newest: self.newest, before: self.before }
    }
}

/// What a person allowed, until the program collects it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Allowance {
    /// SHA-256 of the code.
    pub hash: String,
    pub connection: Connection,
    pub back: String,
    /// What proves that whoever collects it also asked for it (RFC 7636).
    pub challenge: String,
    pub until: u64,
    pub collected: bool,
}
/// One refresh token that was given out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Refresh {
    pub hash: String,
    pub connection: String,
    pub member: String,
    pub number: u64,
    pub until: u64,
}

/// Which programs people here may connect.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProgramRules")]
pub struct Allowed {
    /// Only programs that belong to these hosts, such as `example.com`, which stands for everything under it too. Any, if absent.
    pub hosts: Option<Vec<String>>,
    /// Programs on a person's own machine. Nobody can check what those say about themselves.
    pub local: bool,
}
impl Default for Allowed {
    fn default() -> Self {
        Allowed { hosts: None, local: true }
    }
}
impl Allowed {
    pub fn lets(&self, host: Option<&str>) -> bool {
        match (host, &self.hosts) {
            (None, _) => self.local,
            (Some(_), None) => true,
            (Some(h), Some(all)) => {
                all.iter().any(|a| h == a || h.strip_suffix(a.as_str()).is_some_and(|r| r.ends_with('.')))
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    pub rules: Allowed,
}

macro_rules! records {
    ($($t:ident $table:literal, |$r:ident| $key:expr, $scope:expr $(, $index:literal $parts:expr)*;)+) => {$(
        impl Record for $t {
            const TABLE: &'static str = $table;
            const WRITE: Level = Level::Manage;
            type Key = String;
            fn key(&self) -> String { let $r = self; let _ = $r; $key }
            fn scope(&self) -> Scope { let $r = self; let _ = $r; $scope }
            fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> { let $r = self; let _ = $r; vec![$(index($index, $parts)),*] }
        }
    )+};
}
records! {
    Program "connect_program", |r| r.id.clone(), Scope::org();
    Connection "program_connection", |r| r.id.clone(), Scope::member(&r.member), "member" (&r.member,);
    Allowance "connect_grant", |r| r.hash.clone(), Scope::member(&r.connection.member);
    Refresh "connect_refresh", |r| r.hash.clone(), Scope::member(&r.member), "connection" (&r.connection, r.number);
    Kept "connect_rules", |r| "all".into(), Scope::org();
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {$(
        #[derive(Serialize, Deserialize, JsonSchema)]
        #[schemars(rename = $kind)]
        pub struct $name { $(pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
            const AUDITED: bool = true;
        }
    )+};
}
events! {
    Added "program.connected" "Someone let a program act for them." { connection: String }
    Ended "program.disconnected" "A program can no longer act for someone." { connection: String, why: Why }
    RulesChanged "program_rules.changed" "Which programs people may connect was changed." {}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ProgramEnd")]
pub enum Why {
    /// Someone removed it, or the program gave it up.
    Removed,
    /// Two programs used the same token, so one of them had copied it.
    Copied,
    /// The organization no longer allows this program.
    NotAllowed,
}
