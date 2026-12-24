use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ExportOf")]
pub enum Of {
    /// All that the organization has.
    Organization,
    /// What is your own: what you wrote, made, uploaded and set.
    Mine,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ExportState")]
pub enum State {
    /// The members were told, and it begins at this time.
    Announced {
        begins_at: u64,
    },
    Making,
    /// It can be downloaded until then.
    Ready {
        until: u64,
    },
    /// Why it could not be made.
    Failed {
        why: String,
    },
    /// Stopped or deleted by someone.
    Stopped {
        by: Author,
    },
    /// It was there long enough, and is deleted.
    Expired,
}
impl State {
    pub fn is_under_way(&self) -> bool {
        matches!(self, State::Announced { .. } | State::Making)
    }
}

/// An export. That one of the organization was made stays on record, also after it is deleted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Export {
    pub id: String,
    pub of: Of,
    /// It has private channels, direct messages and what agents did in private, including those
    /// that whoever asked for it is not in. The members were told before.
    pub private: bool,
    /// What it is for, as shown to the members.
    pub reason: String,
    /// Only they can download it.
    pub by: Author,
    /// Milliseconds since 1970, as all times here.
    pub asked_at: u64,
    pub made_at: Option<u64>,
    pub state: State,
    /// The log position at which it began. What changed later may or may not be in it.
    pub position: u64,
    /// How many records it has of each kind.
    pub records: BTreeMap<String, u64>,
    /// How many files the archive has, and how large it is.
    pub files: u64,
    pub size: u64,
    /// Contents that a record names and that could not be found. The archive lists them.
    pub missing: u64,
    /// How many parts it is kept in.
    pub(crate) parts: u64,
}
impl Export {
    pub fn subject(&self) -> String {
        format!("export:{}", self.id)
    }
    pub fn place(&self) -> Scope {
        match self.of {
            Of::Organization => Scope::org(),
            Of::Mine => Scope::member(&self.by.member),
        }
    }
}
impl Record for Export {
    const TABLE: &'static str = "export";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place()
    }
}

/// A file in the archive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// With `/` between folders. One that ends with it is an empty folder.
    pub path: String,
    /// Where its contents are in the file store. They stay there as long as this names them.
    pub hash: String,
    pub size: u64,
}
/// Some of an export's files, in the order they have in the archive. Only for whoever asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Part {
    pub export: String,
    pub by: String,
    pub n: u64,
    pub entries: Vec<Entry>,
}
impl Record for Part {
    const TABLE: &'static str = "export_part";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.export.clone(), self.n)
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.by)
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal)+) => {
        $(
            #[derive(Serialize, JsonSchema)]
            pub struct $name { pub export: String, pub of: Of, pub private: bool }
            impl EventType for $name {
                const KIND: &'static str = $kind;
                const ABOUT: &'static str = $about;
            }
            impl From<&Export> for $name {
                fn from(e: &Export) -> Self {
                    $name { export: e.id.clone(), of: e.of, private: e.private }
                }
            }
        )+
    };
}
events! {
    Announced "export.announced" "An export with private conversations was announced to everyone in the organization. It begins a day later."
    Began "export.began" "An export began."
    Finished "export.finished" "An export is ready to be downloaded, or could not be made."
    Stopped "export.stopped" "An export was stopped, or deleted before its time."
}
