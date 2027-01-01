//! What came of it when someone asked for changes: whether anything changed since, and which of their comments on
//! lines nobody answered (PR-5). That something changed there does not say that it is what they wanted.

use crate::comments;
use crate::count;
use crate::model::*;
use crate::others::others;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What someone who looks at a change again had asked for, and what came of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CameBack {
    /// Their last review. Its words are in `text`.
    pub review: u64,
    pub text: String,
    /// The version that it was about.
    pub version: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    /// How often they asked for changes here.
    pub times: u32,
    /// There is no new commit since, although they are asked to look again.
    pub unchanged: bool,
    /// Their comments on lines, by identifier, that nobody replied to or settled, and where the lines are still the
    /// same.
    pub untouched: Vec<String>,
}
impl CameBack {
    /// So often is more than the usual back and forth.
    pub const MANY: u32 = 3;
}

/// Nothing if the last that this member said about it was something else.
pub fn before(v: &View, p: &Pull, member: &str) -> Result<Option<CameBack>, Fault> {
    let all = count::reviews(v, p.id)?;
    let Some(last) = count::latest(&all).into_iter().find(|r| r.by.member == member) else { return Ok(None) };
    if last.verdict != Verdict::RequestChanges || p.state.is_finished() {
        return Ok(None);
    }
    let mut untouched = Vec::new();
    for t in comments::all(v, p.id)? {
        let theirs = t.by.member == member && t.is_open_question();
        if theirs && comments::now(v, p, &t)?.is_some() && !(others(v)?.replied)(v, &t.id, member)? {
            untouched.push(t.id);
        }
    }
    let times = all.iter().filter(|r| r.by.member == member && r.verdict == Verdict::RequestChanges).count();
    Ok(Some(CameBack {
        review: last.id,
        text: last.text.clone(),
        version: last.version,
        at: last.at,
        times: u32::try_from(times).unwrap_or(u32::MAX),
        unchanged: last.answered && last.head == p.head,
        untouched,
    }))
}

/// Requests for changes by this member that nobody has answered with a new version, the latest first.
pub fn unanswered(v: &View, member: &str, most: usize) -> Result<Vec<(Pull, Review)>, Fault> {
    let mut all: Vec<(Pull, Review)> = Vec::new();
    for r in v.by::<Review>("waits", &(member,), None, most)?.items {
        let Some(p) = v.get::<Pull>(&r.pull)?.filter(|p| p.state == State::Open && p.head == r.head) else { continue };
        let given = count::reviews(v, p.id)?;
        let stands = count::latest(&given).iter().any(|l| l.id == r.id);
        if stands && !all.iter().any(|(known, _)| known.id == p.id) {
            all.push((p, r));
        }
    }
    Ok(all)
}
