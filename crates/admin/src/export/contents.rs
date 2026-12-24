//! What is in an export. Each area's records go in as they are kept, one JSON object a line, with a
//! schema that says what each field means.

use crate::export::{Export, Of};
use kernel::*;
use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema};
use serde_json::Value;

/// A file that belongs to a record.
pub enum Held {
    /// Something in the file store, by its hash.
    Kept {
        path: String,
        hash: String,
    },
    Made {
        path: String,
        text: String,
    },
    /// An empty folder.
    Folder(String),
}

/// The folders with legal holds and what they kept. Whoever is no owner is not told of them.
pub const OF_OWNERS: [&str; 2] = ["legal-holds", "held-content"];

/// Whose an export is, for deciding what goes in.
pub struct For<'a> {
    pub of: Of,
    pub private: bool,
    pub by: &'a str,
}
impl<'a> From<&'a Export> for For<'a> {
    fn from(e: &'a Export) -> Self {
        For { of: e.of, private: e.private, by: &e.by.member }
    }
}

pub struct Batch {
    pub lines: Vec<Value>,
    pub held: Vec<Held>,
    pub next: Option<String>,
}
type Read = dyn Fn(&View, &For, Option<&str>, usize) -> Result<Batch, Fault> + Send + Sync;

/// One kind of record, which becomes one folder in the archive.
pub struct Kind {
    /// The name of its folder.
    pub name: &'static str,
    /// One sentence for people.
    pub about: &'static str,
    pub table: &'static str,
    pub schema: Schema,
    pub(crate) read: Box<Read>,
}

type Seen<R> = fn(&View, &R) -> Result<bool, Fault>;

/// How the records of one kind are chosen and completed.
pub struct How<R> {
    /// The field that says whose a record is. Empty if it is nobody's own.
    pub own: &'static str,
    /// Whether the actor may see a record that only the system can list. None if the place it is
    /// in says so, which is the usual case.
    pub seen: Option<Seen<R>>,
    /// Files that belong to it.
    pub held: fn(&View, &R) -> Result<Vec<Held>, Fault>,
}
/// Records that belong to whoever is named in this field.
pub fn own<R>(field: &'static str) -> How<R> {
    How { own: field, seen: None, held: |_, _| Ok(Vec::new()) }
}

fn is_own(record: &Value, field: &str, me: &str) -> bool {
    let value = &record[field];
    !me.is_empty() && (value == me || value["member"] == me)
}

impl Kind {
    pub fn new<R: Record + JsonSchema + 'static>(name: &'static str, about: &'static str, how: How<R>) -> Self {
        let read = move |v: &View, f: &For, after: Option<&str>, limit: usize| {
            let whole = f.of == Of::Organization;
            let announced = whole && f.private;
            let page = if announced || how.seen.is_some() {
                v.as_system("each record is looked at below", |v| v.list::<R>(&(), after, limit))?
            } else {
                v.list::<R>(&(), after, limit)?
            };
            let (mut lines, mut held) = (Vec::new(), Vec::new());
            for r in page.items {
                let place = r.scope();
                let line = serde_json::to_value(&r)?;
                let asked = rules::export::Asked { whole, announced };
                let record = rules::export::Record {
                    sees: how.seen.map_or(Ok(!announced), |seen| seen(v, &r))?,
                    own: is_own(&line, how.own, f.by),
                    kept_by_another: place.0.strip_prefix("member:").is_some_and(|m| m != f.by),
                };
                if rules::export::goes_in(asked, record) {
                    held.extend(v.as_system("the record it belongs to goes in", |v| (how.held)(v, &r))?);
                    lines.push(line);
                }
            }
            Ok(Batch { lines, held, next: page.next })
        };
        let schema = SchemaSettings::draft2020_12().into_generator().into_root_schema_for::<R>();
        Kind { name, about, table: R::TABLE, schema, read: Box::new(read) }
    }
}

/// What the engine is given: every kind, and the tables that are left out, each with the reason.
pub struct Contents {
    pub kinds: Vec<Kind>,
    pub left_out: &'static [(&'static str, &'static str)],
}
