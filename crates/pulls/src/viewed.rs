//! Which files someone has looked at (PR-10). It is about what was in the file then, so a file that
//! changed since counts as new.

use crate::model::*;
use crate::ops::Which;
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub fn register(r: Registry) -> Registry {
    r.command::<Mark>().query::<Mine>()
}

/// One reader's own marks, which nobody else sees.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Marks {
    member: String,
    pull: u64,
    files: BTreeMap<String, Option<Oid>>,
}
impl Record for Marks {
    const TABLE: &'static str = "pull_viewed";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.pull)
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct Viewed {
    pub path: String,
    /// What was in it, as `code.compare` names it. Absent if the pull request deletes it.
    #[serde(default)]
    pub id: Option<Oid>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MarkIn {
    pub pull: u64,
    #[serde(flatten)]
    pub file: Viewed,
    pub viewed: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ViewedOut {
    pub files: Vec<Viewed>,
}
operation!(Mark: MarkIn => ViewedOut, "pulls.mark_viewed", "Mark as viewed", "Notes for yourself that you have looked at a file as it is now. The mark goes when the file changes.");
impl Command for Mark {
    fn run(tx: &mut Tx, i: MarkIn) -> Result<ViewedOut, Fault> {
        let p = get(tx, i.pull)?;
        let me = tx.actor().member.clone();
        if me.is_empty() {
            return Err(Fault::invalid("Sign in first, so that there is someone to remember this for."));
        }
        let mut m = own(tx, p.id)?;
        if i.viewed {
            code::map::looked(tx, &p.repo, [i.file.path.as_str()], code::map::How::Read, Some(&p.subject()))?;
            m.files.insert(i.file.path, i.file.id);
        } else {
            m.files.remove(&i.file.path);
        }
        tx.as_system("their own marks", |tx| tx.put(&m))?;
        Ok(out(m))
    }
}
operation!(Mine: Which => ViewedOut, "pulls.viewed", "Files you viewed", "Which files of a pull request you have marked as viewed, and what was in them then.");
impl Query for Mine {
    fn run(v: &View, i: Which) -> Result<ViewedOut, Fault> {
        let p = get(v, i.pull)?;
        Ok(out(own(v, p.id)?))
    }
}
fn own(v: &View, pull: u64) -> Result<Marks, Fault> {
    let member = v.actor().member.clone();
    let m = v.as_system("their own marks", |v| v.get::<Marks>(&(member.clone(), pull)))?;
    Ok(m.unwrap_or(Marks { member, pull, files: BTreeMap::new() }))
}
fn out(m: Marks) -> ViewedOut {
    ViewedOut { files: m.files.into_iter().map(|(path, id)| Viewed { path, id }).collect() }
}
