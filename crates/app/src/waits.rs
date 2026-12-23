//! Tells tickets about what they can wait on elsewhere (TKT-6), in the commit that changes it.

use kernel::{Event, EventType, Fault, Tx};
use tickets::model::{Outside, OutsideKind};
use workflows::model::{Run, RunEnded, RunMoved};

/// A run began, moved on or ended.
pub fn on_run(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let finished = e.kind == RunEnded::KIND;
    if !finished && e.kind != RunMoved::KIND {
        return Ok(());
    }
    let Some(id) = e.data["run"].as_str() else { return Ok(()) };
    tx.as_system("what waits on a run goes on when it ends, whoever can see it", |tx| {
        let Some(run) = tx.get::<Run>(&id.to_owned())? else { return Ok(()) };
        let outcome = e.data["state"].as_str().filter(|_| finished).map(str::to_owned);
        let new = Outside { kind: OutsideKind::Run, id: run.id, scope: run.place, name: run.name, finished, outcome };
        tickets::outside::changed(tx, new)
    })
}
