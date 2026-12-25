//! Whether the check of workflow runs against `spec/tla/Workflows.tla` notices what is wrong: a recorded log
//! is altered as if a server had broken a rule, and that has to be found, at that place.

use conformance::Verdict;
use conformance::runs::{Kept, Line, Place, Runs};
use kernel::Fault;
use kernel::tx::Happened;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Nothing is known from before.
struct Nothing;
impl Kept for Nothing {
    fn line(&self, _: &str) -> Result<Option<Line>, Fault> {
        Ok(None)
    }
    fn place(&self, _: &str) -> Result<Option<Place>, Fault> {
        Ok(None)
    }
}
/// The commands with a step that is not allowed, and its name.
fn refused(log: &[Happened]) -> Vec<(u64, String)> {
    let mut reader = Runs::new(&Nothing);
    let all = log.chunk_by(|a, b| a.seq == b.seq).flat_map(|did| reader.read(did).unwrap());
    all.filter(|j| j.verdict == Verdict::NotAllowed).map(|j| (j.seq, j.step)).collect()
}

/// Alters each log in every way that it allows, once, and counts what was found.
pub fn check_the_check(all: Vec<Happened>, caught: &mut BTreeMap<&'static str, usize>) {
    let concerns = |h: &Happened| matches!(h.event.kind.as_str(), "run.changed" | "run.finished" | "step.changed");
    let log: Vec<Happened> = all.into_iter().filter(concerns).collect();
    assert_eq!(refused(&log), [], "as it was recorded");
    let mut done: Vec<&'static str> = Vec::new();
    let mut lie = |name: &'static str, altered: Vec<Happened>, seq: u64, step: &str| {
        if !done.contains(&name) {
            let found = refused(&altered);
            assert_eq!(found.first(), Some(&(seq, step.to_owned())), "{name}");
            *caught.entry(name).or_default() += 1;
            done.push(name);
        }
    };
    // The same log with another command right after the one at `n`.
    let after = |n: usize, kind: &str, data: Value| {
        let mut all = log.clone();
        let at = n + log[n..].iter().take_while(|o| o.seq == log[n].seq).count();
        let mut new = log[n].clone();
        new.seq += 1;
        new.event.kind = kind.into();
        new.event.data = data;
        all[at..].iter_mut().for_each(|o| o.seq += 1);
        all.insert(at, new);
        (all, log[n].seq + 1)
    };
    // Runs that have not ended, with their line and how they take turns.
    let mut open: BTreeMap<String, (String, String)> = BTreeMap::new();
    for (n, h) in log.iter().enumerate() {
        let d = &h.event.data;
        let run = d["run"].as_str().unwrap().to_owned();
        let later = |f: &dyn Fn(&Happened) -> bool| log[n..].iter().any(|o| o.seq == h.seq && f(o));
        match h.event.kind.as_str() {
            "run.changed" => {
                if let Some(line) = d["line"].as_str() {
                    let overlap = d["overlap"].as_str().unwrap().to_owned();
                    if open.values().any(|(l, _)| l == line) && !later(&|o| o.event.kind != "run.changed") {
                        if overlap == "wait" {
                            let (all, seq) = after(n, "run.changed", json!({ "run": run, "state": "running" }));
                            lie("a run starts before its turn", all, seq, "Start");
                        }
                        let mut all = log.clone();
                        all[n].event.data["overlap"] = json!("skip");
                        lie("a run is made that had to be left out", all, h.seq, "Handle");
                    }
                    open.insert(run.clone(), (line.to_owned(), overlap));
                }
                if d["state"] == "cancelling" {
                    let work = json!({ "run": run, "step": "work", "item": 0, "state": "running", "cleanup": false });
                    let (all, seq) = after(n, "step.changed", work);
                    lie("work begins after the run was stopped", all, seq, "Effect");
                }
            }
            "run.finished" => {
                open.remove(&run);
                let (all, seq) = after(n, "run.changed", json!({ "run": run, "state": "running" }));
                lie("a run goes on after it ended", all, seq, "Start");
            }
            _ if d["state"] == "succeeded" && d["cleanup"] == false && open.contains_key(&run) => {
                let ends = |o: &Happened| o.event.kind == "run.finished" && o.event.data["run"] == *run;
                if !later(&ends) {
                    let mut again = d.clone();
                    again["state"] = json!("running");
                    let (all, seq) = after(n, "step.changed", again);
                    lie("a step is done twice", all, seq, "Effect");
                }
                let part = |o: &&Happened| {
                    o.event.kind == "step.changed" && ["run", "step", "item"].iter().all(|k| o.event.data[k] == d[k])
                };
                let began = log[..n].iter().rev().find(part).is_some_and(|o| o.event.data["state"] == "running");
                let end = log[n..].iter().find(|o| ends(o));
                if let Some(end) = end.filter(|e| began && e.event.data["state"] == "succeeded") {
                    let mut all = log.clone();
                    all.remove(n);
                    lie("a run succeeds while a step goes on", all, end.seq, "Succeed");
                }
            }
            _ => {}
        }
    }
    // A log that starts in the middle says less, and nothing is held against it.
    for from in (0..log.len()).step_by(1 + log.len() / 8).filter(|n| *n == 0 || log[n - 1].seq != log[*n].seq) {
        assert_eq!(refused(&log[from..]), [], "from {from}");
    }
    // Before 2026-12-25, less was said about runs and steps.
    let mut old = log.clone();
    for h in &mut old {
        for k in ["line", "overlap", "cleanup"] {
            h.event.data.as_object_mut().unwrap().remove(k);
        }
    }
    assert_eq!(refused(&old), [], "an old log");
}
