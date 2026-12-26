//! Comments on lines that someone wrote while reading and has not sent. They go with the review, so
//! that the author hears of everything at once (PR-10). They wait at the server and not in one
//! browser, so a review begun on one device can be finished on another.

use crate::comments::LineComment;
use crate::model::*;
use crate::ops::Which;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub fn register(r: Registry) -> Registry {
    r.command::<Keep>().command::<LetGo>().query::<Mine>()
}

/// What one reader keeps for one pull request, which nobody else sees.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Unsent {
    pub member: String,
    pub pull: u64,
    /// In the order in which they were written.
    pub comments: Vec<Kept>,
}
impl Record for Unsent {
    const TABLE: &'static str = "pull_unsent";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.pull)
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}
/// A comment that waits for the review it goes with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "KeptComment")]
pub struct Kept {
    /// Names it when you drop it.
    pub id: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    #[serde(flatten)]
    pub comment: LineComment,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeepIn {
    pub pull: u64,
    #[serde(flatten)]
    pub comment: LineComment,
    /// One that you kept before, which this takes the place of.
    #[serde(default)]
    pub instead_of: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DropIn {
    pub pull: u64,
    /// The comment, as `pulls.kept_comments` names it. All of them, if left out.
    #[serde(default)]
    pub comment: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeptOut {
    /// In the order in which you wrote them.
    pub comments: Vec<Kept>,
}

operation!(Keep: KeepIn => KeptOut, "pulls.keep_comment", "Keep for your review", "Keeps a comment on lines until you review the pull request. Only you see it until then. Send it with your review by saying `with_kept`.");
impl Command for Keep {
    fn run(tx: &mut Tx, i: KeepIn) -> Result<KeptOut, Fault> {
        const MANY: usize = 200;
        let p = get(tx, i.pull)?;
        tx.allow(Action::Comment, &p.scope())?;
        if tx.actor().member.is_empty() {
            return Err(Fault::invalid("Sign in first, so that there is someone to remember this for."));
        }
        i.comment.check(tx, &p)?;
        let mut mine = own(tx, p.id)?;
        if let Some(id) = i.instead_of {
            let old = mine.comments.iter_mut().find(|c| c.id == id);
            let old = old.ok_or_else(|| Fault::not_found("such comment among those you keep"))?;
            old.comment = i.comment;
            tx.as_system("their own comments", |tx| tx.put(&mine))?;
            return Ok(KeptOut { comments: mine.comments });
        }
        if mine.comments.len() >= MANY {
            return Err(Fault::invalid(format!("You keep {MANY} comments already. Send your review, then go on.")));
        }
        mine.comments.push(Kept { id: tx.seq(), at: tx.now(), comment: i.comment });
        tx.as_system("their own comments", |tx| tx.put(&mine))?;
        Ok(KeptOut { comments: mine.comments })
    }
}
operation!(LetGo: DropIn => KeptOut, "pulls.drop_comment", "Drop a kept comment", "Takes away a comment that you kept for your review and have not sent, or all of them.");
impl Command for LetGo {
    fn run(tx: &mut Tx, i: DropIn) -> Result<KeptOut, Fault> {
        let p = get(tx, i.pull)?;
        let mut mine = own(tx, p.id)?;
        mine.comments.retain(|c| i.comment.is_some_and(|id| id != c.id));
        save(tx, &mine)?;
        Ok(KeptOut { comments: mine.comments })
    }
}
operation!(Mine: Which => KeptOut, "pulls.kept_comments", "Comments you kept", "The comments on a pull request that you keep for your review and have not sent. Nobody else sees them.");
impl Query for Mine {
    fn run(v: &View, i: Which) -> Result<KeptOut, Fault> {
        let p = get(v, i.pull)?;
        Ok(KeptOut { comments: own(v, p.id)?.comments })
    }
}

fn own(v: &View, pull: u64) -> Result<Unsent, Fault> {
    let member = v.actor().member.clone();
    let mine = v.as_system("their own comments", |v| v.get::<Unsent>(&(member.clone(), pull)))?;
    Ok(mine.unwrap_or(Unsent { member, pull, comments: vec![] }))
}
fn save(tx: &mut Tx, mine: &Unsent) -> Result<(), Fault> {
    tx.as_system("their own comments", |tx| match mine.comments.is_empty() {
        true => tx.remove(mine),
        false => tx.put(mine),
    })
}
/// Takes them away, because they are being sent.
pub(crate) fn take(tx: &mut Tx, pull: u64) -> Result<Vec<LineComment>, Fault> {
    let mut mine = own(tx, pull)?;
    let all = std::mem::take(&mut mine.comments);
    if !all.is_empty() {
        save(tx, &mine)?;
    }
    Ok(all.into_iter().map(|c| c.comment).collect())
}
