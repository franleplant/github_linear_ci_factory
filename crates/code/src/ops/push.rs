//! Moving branches and tags. `git push` comes through here too: the server first keeps what it
//! received and checked, as [`Received`], and then asks for this operation as whoever pushed.

use super::to_change;
use crate::gate::{self, Move, Through};
use crate::model::*;
use crate::secrets::{self, CredentialAt};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Objects that arrived with a push, already checked: they are what Git's format says, and all
/// they refer to is among them or in the repository.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Received {
    pub id: String,
    pub by: String,
    pub pack: Pack,
    /// Credentials in it.
    #[serde(default)]
    pub secrets: Vec<CredentialAt>,
}
impl Record for Received {
    const TABLE: &'static str = "received";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.pack.scope()
    }
}

pub(crate) const FORGET: &str = "code.forget_received";
const HOUR: u64 = 3_600_000;

/// For the server that received a push, before it asks for [`Push`]. No operation does this,
/// because only the server knows that it checked them.
pub fn received(tx: &mut Tx, pack: Pack, secrets: Vec<CredentialAt>) -> Result<Received, Fault> {
    let r = Received { id: tx.new_id(), by: tx.actor().member.clone(), pack, secrets };
    tx.put(&r)?;
    tx.at(FORGET, &r.scope(), json!({ "received": r.id }), tx.now() + HOUR)?;
    Ok(r)
}
/// A push that never got further leaves nothing.
pub(crate) fn forget(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    match tx.get::<Received>(&payload["received"].as_str().unwrap_or_default().to_owned())? {
        Some(r) => tx.remove(&r),
        None => Ok(()),
    }
}

operation!(Push: PushIn => PushOut, "code.push", "Move branches", "Creates, moves or deletes branches and tags, to commits that are already in the repository. The rules for each branch apply, as with git push.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PushIn {
    pub repo: String,
    /// At most 1,000.
    pub moves: Vec<Move>,
    /// Make all of the moves or none. Otherwise each one is made or refused by itself.
    #[serde(default)]
    pub all_or_nothing: bool,
    /// New commits that a `git push` just brought. Leave it out.
    #[serde(default)]
    pub received: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PushOut {
    pub moves: Vec<Moved>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Moved {
    pub name: String,
    /// Why it was not moved, and what to do. Absent if it was.
    pub refused: Option<Refusal>,
}
impl Command for Push {
    fn run(tx: &mut Tx, i: PushIn) -> Result<PushOut, Fault> {
        let mut repo = to_change(tx, &i.repo, Level::Write)?;
        if i.moves.is_empty() || i.moves.len() > 1000 {
            return Err(Fault::invalid("Move from 1 to 1,000 branches and tags at a time."));
        }
        if let Some(id) = i.received {
            let me = tx.actor().member.clone();
            let r = tx.get::<Received>(&id)?.filter(|r| r.by == me && r.pack.repo == repo.id);
            let r = r.ok_or_else(|| Fault::not_found("push waiting to be finished"))?;
            if r.pack.objects > 0 {
                tx.put(&r.pack)?;
            }
            tx.remove(&r)?;
            if !r.secrets.is_empty() {
                let tips: Vec<_> = i.moves.iter().filter_map(|m| m.to).collect();
                secrets::check(tx, &repo, &r.secrets, &repo.reader(tx)?, &tips)?;
            }
        }
        first_branch(tx, &mut repo, &i.moves)?;
        let mut moves = Vec::new();
        let mut first = None;
        for m in &i.moves {
            let refused = match gate::move_ref(tx, &repo, m, &Through::Push) {
                Ok(()) => None,
                Err(Fault::Refused(r)) => Some(r),
                Err(other) => return Err(other),
            };
            first = first.or_else(|| refused.clone());
            moves.push(Moved { name: m.name.clone(), refused });
        }
        let none = moves.iter().all(|m| m.refused.is_some());
        match first {
            Some(r) if none || i.all_or_nothing => {
                let mut facts = json!({ "moves": moves, "because": r.detail });
                rulebook::join(&mut facts, moves.iter().filter_map(|m| m.refused.as_ref()));
                Err(Fault::refuse(r.code, r.message).with(facts))
            }
            _ => {
                let who = tx.actor().author();
                tx.as_system("what a rule stopped is kept on the rule", |tx| {
                    moves.iter().filter_map(|m| m.refused.as_ref()).try_for_each(|r| rulebook::keep(tx, &who, r))
                })?;
                Ok(PushOut { moves })
            }
        }
    }
}

/// The first push to an empty repository says what its main branch is called, if it brings only
/// one and that is not the name chosen before.
pub(crate) fn first_branch(tx: &mut Tx, repo: &mut Repo, moves: &[Move]) -> Result<(), Fault> {
    let mut new = moves.iter().filter_map(|m| m.name.strip_prefix(HEADS).filter(|_| m.to.is_some()));
    if let (Some(name), None) = (new.next(), new.next())
        && name != repo.default_branch
        // A run that pushes has not read some other branch by this.
        && tx.as_system("only whether there is any", |v| v.list::<Ref>(&(&repo.id,), None, 1))?.items.is_empty()
    {
        repo.default_branch = name.into();
        tx.put(repo)?;
    }
    Ok(())
}
