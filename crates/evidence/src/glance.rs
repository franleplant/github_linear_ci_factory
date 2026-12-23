//! Evidence and claims in one line, for where people talk about them (EV-24).

use crate::format::Ended;
use crate::model::{Batch, Claim, Point, Strength};
use kernel::{Fault, Record, Scope, View};

pub struct Glance {
    pub scope: Scope,
    pub title: String,
    pub state: &'static str,
    /// Whether it speaks for or against. Absent if for neither.
    pub good: Option<bool>,
}

/// One result, by `batch.number`.
pub fn result(v: &View, id: &str) -> Result<Option<Glance>, Fault> {
    let Some((batch, n)) = id.split_once('.').and_then(|(b, n)| Some((b, n.parse::<usize>().ok()?))) else {
        return Ok(None);
    };
    let Some(b) = v.get::<Batch>(&batch.to_owned())? else { return Ok(None) };
    let report = crate::intake::load(v, &b)?;
    let Some(i) = report.items.get(n) else { return Ok(None) };
    let (state, good) = match i.ended {
        Ended::Passed => ("Passed", Some(true)),
        Ended::Failed => ("Failed", Some(false)),
        Ended::Undecided => ("No result", None),
    };
    Ok(Some(Glance { scope: b.scope(), title: i.name.clone(), state, good }))
}

/// A claim as it stood on the main branch when that was last worked out. Those of tickets have no
/// name of their own.
pub fn claim(v: &View, id: &str) -> Result<Option<Glance>, Fault> {
    let Some(c) = v.by::<Claim>("id", &(id,), None, 1)?.items.into_iter().next() else { return Ok(None) };
    let last = v.list::<Point>(&(&c.repo, &c.id), None, 1)?.items.into_iter().next().map(|p| p.standing);
    let (state, good) = match last {
        Some(s) if s.failing => ("Failing", Some(false)),
        Some(s) if s.supported => (
            match s.strength {
                Strength::Proved => "Proved",
                Strength::CheckedWithinLimits => "Checked within limits",
                Strength::Tested => "Tested",
                Strength::Demonstrated => "Demonstrated",
                Strength::Reviewed => "Reviewed",
                Strength::Asserted => "Asserted",
            },
            Some(true),
        ),
        Some(_) => ("Asserted", None),
        // It was made for a change, which says how it stands there.
        None => ("Not on the main branch yet", None),
    };
    Ok(Some(Glance { scope: c.scope(), title: c.text, state, good }))
}
