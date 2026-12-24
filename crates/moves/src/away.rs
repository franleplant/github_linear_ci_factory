//! From here to someone's machine.

use crate::here::{held, refusal};
use crate::model::*;
use kernel::tx::Happened;
use kernel::*;
use rules::moves::{self as rule, Moving};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LookIn {
    pub run: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WorkToTake {
    pub agent: String,
    pub work: MovedWork,
    pub left: LeftBehind,
    /// Stands for exactly this content. Give it back when you take the work.
    pub digest: String,
}
fn look(v: &View, run: &str) -> Result<WorkToTake, Fault> {
    let found = (ways(v)?.work)(v, run)?;
    let (agent, mut work) = found.ok_or_else(|| Fault::not_found("agent at work in this run"))?;
    work.changes = v
        .list::<Pushed>(&(run,), None, usize::MAX)?
        .items
        .into_iter()
        .map(|p| MovedChanges { repo: p.repo, branch: p.branch, commit: p.commit })
        .collect();
    let (work, left) = work.cleaned();
    Ok(WorkToTake { agent, digest: work.digest()?, work, left })
}
operation!(Look: LookIn => WorkToTake, "moves.look", "What you would take", "Shows exactly what you get if you take the work of an agent here to your own machine: the conversation, its plan, the branches it pushed and its ticket. Changes that it has not pushed stay behind.");
impl Query for Look {
    fn run(v: &View, i: LookIn) -> Result<WorkToTake, Fault> {
        look(v, &i.run)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TakeWorkIn {
    pub run: String,
    /// The `digest` of what you looked at with `moves.look`.
    pub digest: String,
}
operation!(Take: TakeWorkIn => WorkToTake, "moves.take", "Take work with you", "Ends the work of an agent here and gives it to you, to go on with on your own machine. You hold its ticket from then on. Refused if it went on since you looked, so pause it first if it is quick.");
impl Command for Take {
    fn run(tx: &mut Tx, i: TakeWorkIn) -> Result<WorkToTake, Fault> {
        let w = ways(tx)?;
        let it = look(tx, &i.run)?;
        rule::moves(Moving {
            // With their own client, which is where it goes. Runs do not take work from each other.
            person: !tx.actor().member.is_empty() && tx.actor().run.is_none(),
            open: true,
            shown: it.digest == i.digest,
            // Whether they may stop it is asked below, and where they hold the ticket when it is passed on.
            could: true,
            held: held(tx, it.work.ticket.as_ref(), &[&it.agent, &tx.actor().member.clone()])?,
        })
        .map_err(refusal)?;
        (w.stop)(tx, &i.run)?;
        if let Some(t) = &it.work.ticket {
            let me = tx.actor().member.clone();
            (w.pass)(tx, t, &me)?;
        }
        let me = Scope::member(&tx.actor().member);
        let e = WorkMoved { here: false, state: None, run: Some(i.run.clone()) };
        tx.emit(&me, &format!("run:{}", i.run), &e)?;
        Ok(it)
    }
}

pub(crate) fn wants(_: &View, e: &Event) -> Result<bool, Fault> {
    Ok(e.kind == "branch.moved")
}
pub(crate) fn hear(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let Some(run) = h.actor.run.clone() else { return Ok(()) };
    let d = &h.event.data;
    let (repo, branch, commit) = (text(d, "repo").into(), text(d, "branch").into(), text(d, "to").into());
    tx.put(&Pushed { run, repo, branch, commit })
}
