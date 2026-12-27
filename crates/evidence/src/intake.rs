//! How evidence comes in: from a run of ours, or sent by someone (EV-8).

use crate::format::{self, Exit, Format, Handed, Report};
use crate::links::Links;
use crate::model::*;
use crate::standing;
use files::File;
use files::store::{Files, Kept};
use kernel::trust::{Origin, Untrusted};
use kernel::*;
use objects::{Mode, Oid, Source, names};
use std::collections::BTreeSet;

pub fn links<'a>(v: &View<'a>) -> Result<&'a Links, Fault> {
    v.service::<Links>()
}
pub fn damaged(e: objects::Damaged) -> Fault {
    if e.unreachable { Fault::Store(kernel::store::StoreError::Unavailable(e.what)) } else { Fault::Broken(e.what) }
}
pub fn sha(parts: &[&str]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_be_bytes());
        h.update(p);
    }
    h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// What a run of ours made. Only for the runner: whatever goes in here counts as ours.
pub struct Produced {
    pub repo: String,
    pub commit: Oid,
    pub made: Made,
    /// The files the step was given, when it was given nothing else of the repository. Leave it
    /// out if it could read more, because then nobody can say that its inputs stayed the same.
    pub inputs: Option<Vec<String>>,
    pub format: Format,
    /// What was read from the output already, because nobody asked for a report and it is in what the
    /// step printed. `format` then says nothing.
    pub printed: Option<Report>,
    pub exit: Exit,
    /// The output first, then what goes with it.
    pub files: Vec<(String, Kept)>,
    /// Whoever the run worked for.
    pub by: Author,
}
/// Takes in what a step of a run made, in the commit that ends the step. Returns the evidence.
pub fn produced(tx: &mut Tx, p: Produced) -> Result<Batch, Fault> {
    tx.as_system("the runner hands this in, and not a member", |tx| {
        let scope = Scope::repo(&p.repo);
        let hashes: Vec<&str> = p.files.iter().map(|f| f.1.hash.as_str()).collect();
        let mut origin = tx.origin(&scope, &hashes, None)?;
        // Only what the run worked with decides. That its workflow may not write in the repository says
        // nothing about its results.
        origin.untrusted = tx.is_untrusted_run(&p.made.run)?.then_some(Untrusted::Run);
        let mut files = Vec::new();
        for (name, k) in p.files {
            let f = File {
                id: tx.new_id(),
                place: scope.clone(),
                name,
                media: k.media,
                size: k.size,
                hash: k.hash,
                by: p.by.clone(),
                at: tx.now(),
            };
            tx.put(&f)?;
            files.push(f);
        }
        let new = New { repo: p.repo, commit: p.commit, source: Provenance::Run(p.made), by: p.by, origin };
        match p.printed {
            Some(report) => record(tx, new, p.inputs, report, files),
            None => take_in(tx, new, p.inputs, p.format, p.exit, files),
        }
    })
}

pub(crate) struct New {
    pub repo: String,
    pub commit: Oid,
    pub source: Provenance,
    pub by: Author,
    pub origin: Origin,
}
/// Reads the output and records it. Files are in the repository's place already.
pub(crate) fn take_in(
    tx: &mut Tx,
    n: New,
    inputs: Option<Vec<String>>,
    format: Format,
    exit: Exit,
    files: Vec<File>,
) -> Result<Batch, Fault> {
    let store = tx.service::<Files>()?;
    let mut bytes = Vec::new();
    for (i, f) in files.iter().enumerate() {
        // Videos and pictures are not for reading.
        let read = i == 0 || (f.size <= 1 << 20 && f.media.starts_with("text/"));
        if i == 0 && f.size > format::LARGEST {
            return Err(Fault::invalid("This output is over 64 MB, which is more than is read. Split it."));
        }
        bytes.push(if read { store.read(&f.hash)? } else { vec![] });
    }
    let handed: Vec<Handed> = files.iter().zip(&bytes).map(|(f, b)| Handed { name: &f.name, bytes: b }).collect();
    let mut report = format::read(format, &handed, exit);
    for i in &mut report.items {
        let Some(r) = &mut i.recording else { continue };
        let Some(name) = &r.file else { continue };
        r.file = files.iter().find(|f| f.name == *name).map(|f| f.id.clone());
        if r.file.is_none() {
            i.doubt("The recording itself is missing.");
        }
    }
    record(tx, n, inputs, report, files)
}
fn record(tx: &mut Tx, n: New, inputs: Option<Vec<String>>, report: Report, files: Vec<File>) -> Result<Batch, Fault> {
    let code = (links(tx)?.code)(tx, &n.repo)?;
    let tree = code.commit(n.commit).map_err(|_| Fault::not_found("such commit in this repository"))?.tree;
    let store = tx.service::<Files>()?;
    let inputs = match inputs {
        Some(paths) => Some(Inputs { hash: inputs_hash(&&*code, tree, &paths).map_err(damaged)?, paths }),
        None => None,
    };
    let count = |o| report.items.iter().filter(|i| i.ended == o).count() as u32;
    let b = Batch {
        id: tx.new_id(),
        repo: n.repo,
        commit: n.commit,
        tree,
        tool: report.tool.clone(),
        version: report.version.clone(),
        source: n.source,
        inputs,
        report: store.put(&mut serde_json::to_vec(&report)?.as_slice())?.hash,
        files: files.into_iter().map(|f| f.id).collect(),
        results: report.items.len() as u32,
        failed: count(format::Ended::Failed),
        undecided: count(format::Ended::Undecided),
        by: n.by,
        at: tx.now(),
        seq: tx.seq(),
        origin: n.origin,
        kept_for: None,
    };
    tx.put(&b)?;
    for r in report.items.iter().filter(|i| i.kind == format::Kind::Video).filter_map(|i| i.recording.as_ref()) {
        crate::pictures::wanted(tx, &b, r)?;
    }
    let scope = b.scope();

    let linked: BTreeSet<String> = tx
        .list::<Match>(&(&b.repo,), None, usize::MAX)?
        .items
        .into_iter()
        .flat_map(|m| m.tied_by.into_iter().chain([m.check]))
        .collect();
    let checks: BTreeSet<String> = report.items.iter().map(|i| check_name(&report, &i.name)).collect();
    for check in checks.intersection(&linked) {
        tx.put(&Seen { repo: b.repo.clone(), check: check.clone(), seq: b.seq, batch: b.id.clone() })?;
    }
    for i in &report.items {
        for claim in i.claims.iter().take(20) {
            // A tool may name claims that are gone. That is no reason to lose its results.
            let check = check_name(&report, &i.name);
            if crate::claims::exists(tx, &b.repo, claim)?
                && tx.get::<Match>(&(b.repo.clone(), claim.clone(), check.clone()))?.is_none()
            {
                let reading = i.statement.clone().unwrap_or_default();
                crate::claims::link(tx, &b.repo, claim, &check, reading, false, vec![], b.origin.clone(), &b.by)?;
            }
        }
    }
    if let (Some(days), None) = (Policy::in_force(tx, &b.repo)?.settings.keep_days, &b.kept_for) {
        let due = tx.now() + u64::from(days) * 86_400_000;
        tx.at(EXPIRE, &scope, serde_json::json!({ "batch": b.id }), due)?;
    }
    let e = Arrived {
        repo: b.repo.clone(),
        batch: b.id.clone(),
        commit: b.commit,
        tool: b.tool.clone(),
        reported: !b.ours(),
        failed: b.failed,
    };
    tx.emit(&scope, &format!("evidence:{}", b.id), &e)?;
    standing::changed(tx, &b.repo, Some(tree))?;
    Ok(b)
}

/// What a check is called from version to version.
pub fn check_name(r: &Report, item: &str) -> String {
    format!("{}/{item}", r.tool)
}
pub fn load(v: &View, b: &Batch) -> Result<Report, Fault> {
    Ok(serde_json::from_slice(&v.service::<Files>()?.read(&b.report)?)?)
}

/// Whether one of these patterns stands for a file. One that fits a folder stands for everything in it.
pub fn is_input(patterns: &[String], path: &str) -> bool {
    let above = path.char_indices().filter(|(_, c)| *c == '/').map(|(n, _)| &path[..n]);
    let at: Vec<&str> = above.chain([path]).collect();
    patterns.iter().any(|p| {
        let parts: Vec<&str> = p.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
        parts.is_empty() || at.iter().any(|at| names::matches(&parts.join("/"), at))
    })
}
/// Identifies the contents of some files of a version, and that there are no others.
pub fn inputs_hash(s: &impl Source, tree: Oid, patterns: &[String]) -> objects::Result<String> {
    let mut found: Vec<String> = Vec::new();
    let mut open = vec![(String::new(), tree)];
    while let Some((at, id)) = open.pop() {
        for e in s.tree(id)? {
            // Names that are not text are kept apart, whatever they would be shown as.
            let raw: String = match std::str::from_utf8(&e.name) {
                Ok(n) => n.to_owned(),
                Err(_) => e.name.iter().map(|b| format!("\\x{b:02x}")).collect(),
            };
            let path = format!("{at}{raw}");
            if e.mode == Mode::Folder {
                open.push((format!("{path}/"), e.id));
            } else if is_input(patterns, &path) {
                found.push(format!("{path}\0{:?}\0{}", e.mode, e.id));
            }
        }
    }
    found.sort();
    Ok(sha(&found.iter().map(String::as_str).collect::<Vec<_>>()))
}

pub const EXPIRE: &str = "evidence.expire";
/// Removes evidence whose time is over, unless it justified a merge or the time was made longer.
pub fn expire(tx: &mut Tx, payload: &serde_json::Value) -> Result<(), Fault> {
    let id = payload["batch"].as_str().unwrap_or_default().to_owned();
    let Some(b) = tx.get::<Batch>(&id)?.filter(|b| b.kept_for.is_none()) else { return Ok(()) };
    let Some(days) = Policy::in_force(tx, &b.repo)?.settings.keep_days else { return Ok(()) };
    let due = b.at + u64::from(days) * 86_400_000;
    if tx.now() < due {
        tx.at(EXPIRE, &b.scope(), payload.clone(), due)?;
        return Ok(());
    }
    for f in &b.files {
        crate::pictures::forget(tx, f)?;
        files::remove(tx, f)?;
    }
    for s in tx.list::<Seen>(&(&b.repo,), None, usize::MAX)?.items.into_iter().filter(|s| s.batch == b.id) {
        tx.remove(&s)?;
    }
    tx.remove(&b)?;
    tx.emit(&b.scope(), &format!("evidence:{}", b.id), &Removed { repo: b.repo.clone(), batch: b.id.clone() })?;
    standing::changed(tx, &b.repo, Some(b.tree))
}
/// Keeps evidence for good because a merge relied on it (EV-25). Call it when something merges.
pub fn keep(tx: &mut Tx, on: &str, evidence: &[String]) -> Result<(), Fault> {
    let batches: BTreeSet<&str> = evidence.iter().map(|e| e.split('.').next().unwrap_or(e)).collect();
    tx.as_system("the merge that relies on it was allowed", |tx| {
        for id in batches {
            if let Some(mut b) = tx.get::<Batch>(&id.to_owned())?.filter(|b| b.kept_for.is_none()) {
                b.kept_for = Some(on.to_owned());
                tx.put(&b)?;
            }
        }
        Ok(())
    })
}
