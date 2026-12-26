//! Evidence and claims in one line, for where people talk about them (EV-24).

use crate::format::Ended;
use crate::model::{Basis, Batch, Claim, Point};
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
    let (state, good) = stands(v, &c)?;
    Ok(Some(Glance { scope: c.scope(), title: c.text, state, good }))
}
fn stands(v: &View, c: &Claim) -> Result<(&'static str, Option<bool>), Fault> {
    let last = v.list::<Point>(&(&c.repo, &c.id), None, 1)?.items.into_iter().next().map(|p| p.standing);
    Ok(match last {
        Some(s) if s.failing => ("Failing", Some(false)),
        Some(s) if s.supported => (s.strength.word(), Some(true)),
        Some(_) => ("No evidence", None),
        // It was made for a change, which says how it stands there.
        None => ("Not on the main branch yet", None),
    })
}

/// Something the repository says always holds, as it stood when that was last worked out.
pub struct Always {
    pub id: String,
    pub text: String,
    pub paths: Vec<String>,
    pub state: &'static str,
    pub good: Option<bool>,
}
/// Everything that a repository says always holds, without what was withdrawn.
pub fn always(v: &View, repo: &str) -> Result<Vec<Always>, Fault> {
    let mut out = Vec::new();
    for c in v.list::<Claim>(&(repo,), None, usize::MAX)?.items {
        let Basis::Repository { paths } = &c.from else { continue };
        if crate::claims::state(v, repo, &c.id)?.withdrawn.is_some() {
            continue;
        }
        let paths = paths.clone();
        let (state, good) = stands(v, &c)?;
        out.push(Always { id: c.id, text: c.text, paths, state, good });
    }
    Ok(out)
}
