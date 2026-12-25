//! Why a run probably failed (CI-9). This looks for signs that common tools leave, and says which
//! lines, tests and changed files it goes by, so that a reader can see at once whether it is right.

use crate::definition::Definition;
use crate::in_code::Repositories;
use crate::logs;
use crate::model::*;
use crate::ops::operation;
use crate::results::{Suite, TestOutcome, Unsteady};
use kernel::tx::Page;
use kernel::*;
use rules::access::Level;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Explain>().query::<Repairs>()
}

operation!(Explain: ExplainIn => Explanation, "runs.explain", "Why it failed", "The likely cause of each failed step, with the log lines, tests and changed files that support it. It is a suggestion and can be wrong.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunExplainIn")]
pub struct ExplainIn {
    pub run: String,
    /// The version to look for changes since, such as where the branch began. The one before the
    /// run's own, if left out.
    #[serde(default)]
    pub base: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunExplanation")]
pub struct Explanation {
    /// Always true: this was worked out from signs, and nobody has confirmed it.
    pub suggestion: bool,
    pub causes: Vec<Likely>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CauseKind {
    /// Something that this version changed.
    Change,
    /// It failed in the same way before this version.
    Before,
    /// A test that passes and fails on the same contents.
    Unreliable,
    /// The step's settings: its time, memory, permissions, image or secrets.
    Settings,
    /// Nothing points anywhere in particular.
    Unclear,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "LikelyCause")]
pub struct Likely {
    pub at: u64,
    pub item: u64,
    pub attempt: u64,
    pub step: String,
    pub kind: CauseKind,
    pub text: String,
    /// The lines of the step's log that say so.
    pub lines: Vec<logs::LogLine>,
    /// Files that the lines or tests name.
    pub files: Vec<Named>,
    /// The tests that failed, those that this version broke first.
    pub tests: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NamedFile")]
pub struct Named {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    /// Whether this version changed it.
    pub changed: bool,
}

/// Files that a line of a log names, as in `src/a.ts:3:1`, `src/a.ts(3,1)` and `File "a.py", line 3`.
fn named(line: &str) -> Vec<(String, Option<u64>)> {
    let text = logs::plain(line);
    let mut all = Vec::new();
    let mut words = text.split(|c: char| c.is_whitespace() || "\"'`<>[]{}".contains(c)).peekable();
    while let Some(w) = words.next() {
        let w = w.trim_start_matches('(');
        let (path, rest) = match w.find([':', '(']) {
            Some(n) => w.split_at(n),
            None => (w, ""),
        };
        let path = path.trim_start_matches("./").trim_end_matches([',', '.', ')']);
        let path = path.strip_prefix("/work/").unwrap_or(path);
        let name = path.rsplit('/').next().unwrap_or_default();
        let ending = name.rsplit_once('.').filter(|(n, e)| {
            !n.is_empty() && (1..=5).contains(&e.len()) && e.starts_with(|c: char| c.is_ascii_alphabetic())
        });
        if ending.is_none() || path.starts_with('/') || rest.starts_with("//") || path.starts_with("..") {
            continue;
        }
        let digits = |s: &str| {
            let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
            s[..end].parse::<u64>().ok()
        };
        let line = match rest.get(1..) {
            Some(r) => digits(r),
            // Python: File "a.py", line 3
            None => {
                let next: Vec<_> = words.clone().filter(|w| !w.is_empty()).skip_while(|w| *w == ",").take(2).collect();
                if next.first() == Some(&"line") { next.get(1).and_then(|n| digits(n)) } else { None }
            }
        };
        all.push((path.to_owned(), line));
    }
    all
}

/// The first line that is an error. One that ends with a colon says nothing without what follows it.
fn whole(log: &[logs::LogLine]) -> Option<String> {
    let mut said = log.iter().skip_while(|l| !l.error).map(|l| logs::plain(&l.text).trim().to_owned());
    let first = said.next()?;
    let next = if first.ends_with(':') { said.find(|l| !l.is_empty() && *l != first) } else { None };
    Some(next.map_or(first.clone(), |n| format!("{first} {n}")))
}

/// Signs in a line, and what they mean.
fn sign(line: &str) -> Option<(CauseKind, String)> {
    let text = logs::plain(line);
    let lower = text.to_lowercase();
    if let Some(host) = text.split("Blocked a connection to ").nth(1).and_then(|t| t.split(". Add it").next()) {
        return Some((
            CauseKind::Settings,
            format!(
                "The step tried to reach {host}, which the workflow does not allow. Add it to may.reach if it should."
            ),
        ));
    }
    if lower.contains("command not found") || (lower.starts_with("sh:") && lower.ends_with("not found")) {
        let what = lower.replace("command not found", "").replace("not found", "");
        let what = what.split([':', ' ']).rfind(|w| !w.is_empty()).unwrap_or("a program").to_owned();
        return Some((
            CauseKind::Settings,
            format!("The image has no program called {what}. Install it in the step, or choose another image."),
        ));
    }
    if lower.contains("no space left on device") {
        return Some((CauseKind::Settings, "The disk of the machine is full.".into()));
    }
    if lower.contains("permission denied") {
        return Some((CauseKind::Settings, "Something the step needs is closed to it.".into()));
    }
    None
}

impl Query for Explain {
    fn run(v: &View, i: ExplainIn) -> Result<Explanation, Fault> {
        let run = v.get::<Run>(&i.run)?.ok_or_else(|| Fault::not_found("such run"))?;
        let changed: BTreeSet<String> = match (&run.contents, v.service::<Repositories>()) {
            // Only for those who may read the code.
            (Some(c), Ok(code)) if v.level(&Scope::repo(&c.repo))? >= rules::access::Level::Read => {
                code.0.changed(v, &c.repo, i.base.as_deref(), &c.commit)?.into_iter().collect()
            }
            _ => BTreeSet::new(),
        };
        let mut causes = Vec::new();
        for s in v.list::<StepRun>(&(&run.id,), None, usize::MAX)?.items {
            // A step with several items fails because one of them did.
            if s.state == StepState::Failed && s.items.is_none() && s.attempt > 0 {
                causes.push(step(v, &run, &s, &changed)?);
            }
        }
        causes.sort_by_key(|c| (c.kind == CauseKind::Unclear, c.at, c.item));
        causes.truncate(20);
        Ok(Explanation { suggestion: true, causes })
    }
}

fn step(v: &View, run: &Run, s: &StepRun, changed: &BTreeSet<String>) -> Result<Likely, Fault> {
    let mut found = Likely {
        at: s.at,
        item: s.item,
        attempt: s.attempt,
        step: s.name.clone(),
        kind: CauseKind::Unclear,
        text: s.note.clone(),
        lines: Vec::new(),
        files: Vec::new(),
        tests: Vec::new(),
    };
    let read = |at_error, search, limit| {
        let from = None;
        let i =
            logs::ReadIn { run: s.run.clone(), at: s.at, item: s.item, attempt: None, from, at_error, search, limit };
        logs::Read::run(v, i)
    };
    let log = read(true, None, Some(60))?.lines;
    let whole = whole(&log);
    let mut lines: Vec<_> = log.into_iter().filter(|l| l.error).collect();
    // Test programs often say the same twice, once where it happens and once at the end.
    lines.dedup_by(|a, b| logs::plain(&a.text).trim() == logs::plain(&b.text).trim());
    lines.truncate(5);
    let mut signs = lines.iter().find_map(|l| sign(&l.text));
    if signs.is_none() {
        let blocked = read(false, Some("Blocked a connection to".into()), Some(3))?.lines;
        signs = blocked.iter().find_map(|l| sign(&l.text));
        if signs.is_some() {
            lines = blocked;
        }
    }
    let mut files: BTreeMap<String, Option<u64>> = BTreeMap::new();
    for (path, line) in lines.iter().flat_map(|l| named(&l.text)) {
        files.entry(path).or_insert(line);
    }

    // What the tests say is more exact than the log.
    let suites = v.list::<Suite>(&(&s.run, s.at, s.item, s.attempt), None, usize::MAX)?.items;
    let mut failed = Vec::new();
    let mut unreliable = 0;
    for suite in suites.iter().filter(|s| s.failed > 0) {
        for c in suite.cases(v)?.into_iter().filter(|c| c.outcome == TestOutcome::Failed) {
            let key = (run.workflow.clone(), s.id.clone(), c.test.clone());
            // With a seed it fails each time, however often it passes with others.
            unreliable += usize::from(c.seed.is_none() && v.get::<Unsteady>(&key)?.is_some());
            failed.push(c);
        }
    }
    let before: BTreeSet<String> = if failed.is_empty() {
        BTreeSet::new()
    } else {
        let mut all = BTreeSet::new();
        for old in crate::results::base(v, run, &s.id, None)?.iter().filter(|o| o.item == s.item) {
            all.extend(old.cases(v)?.into_iter().filter(|c| c.outcome == TestOutcome::Failed).map(|c| c.test));
        }
        all
    };
    for c in &failed {
        for (path, line) in c.message.lines().flat_map(named).take(20) {
            files.entry(path).or_insert(line);
        }
        if let Some(f) = &c.file {
            files.entry(f.clone()).or_insert(None);
        }
    }
    found.files =
        files.into_iter().map(|(path, line)| Named { changed: changed.contains(&path), path, line }).collect();
    found.files.sort_by_key(|f| !f.changed);
    found.files.truncate(10);
    failed.sort_by_key(|c| before.contains(&c.test));
    found.tests = failed.iter().map(|c| c.test.clone()).take(20).collect();
    let first_changed = found.files.iter().find(|f| f.changed).map(|f| f.path.clone());
    let count = |n: usize| if n == 1 { "1 test".to_owned() } else { format!("{n} tests") };

    let own = ["memory", "time limit", "not given", "secret", "image", "paused"];
    (found.kind, found.text) = if !failed.is_empty() && unreliable == failed.len() {
        let text =
            format!("{} failed that passed on the same contents before, so trying again may help.", count(unreliable));
        (CauseKind::Unreliable, text)
    } else if !failed.is_empty() && failed.iter().all(|c| before.contains(&c.test)) {
        (CauseKind::Before, format!("{} failed, and failed in the run before this one too.", count(failed.len())))
    } else if let Some(c) = failed.first() {
        let more = if failed.len() > 1 { format!(", and {} more", failed.len() - 1) } else { String::new() };
        let why = c
            .message
            .lines()
            .find(|l| !l.trim().is_empty())
            .map_or(String::new(), |l| format!(": {}", crate::expr::cut(l.trim(), 200)));
        let kind = if first_changed.is_some() { CauseKind::Change } else { CauseKind::Unclear };
        (kind, format!("{} fails{more}{why}", c.test))
    } else if let Some(sign) = signs {
        sign
    } else if own.iter().any(|w| s.note.contains(w)) {
        (CauseKind::Settings, s.note.clone())
    } else if let Some(text) = whole {
        let kind = if first_changed.is_some() { CauseKind::Change } else { CauseKind::Unclear };
        (kind, crate::expr::cut(&text, 300))
    } else {
        (CauseKind::Unclear, s.note.clone())
    };
    if let (CauseKind::Change, Some(f)) = (found.kind, first_changed) {
        found.text = format!("{} This version changed {f}.", found.text.trim_end_matches('.').to_owned() + ".");
    }
    found.lines = lines;
    Ok(found)
}

/// Whether a workflow is for asking an agent to look at a run that failed: someone starts it, it asks
/// for a run, and it has a step for an agent.
pub fn repairs(d: &Definition) -> bool {
    d.on.iter().any(|t| t.by_hand)
        && d.inputs.iter().any(|i| i.name == "run")
        && d.steps.iter().any(|s| s.agent.is_some())
}
operation!(Repairs: RepairsIn => Page<Workflow>, "runs.helpers", "Who can fix it", "The workflows that let an agent look at a run that failed. Start one with workflows.start, and give it the run's identifier as the input called run.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunHelpersIn")]
pub struct RepairsIn {
    pub run: String,
}
impl Query for Repairs {
    fn run(v: &View, i: RepairsIn) -> Result<Page<Workflow>, Fault> {
        let run = crate::ops::run(v, &i.run)?;
        let mut page = v.by::<Workflow>("repairs", &(), None, 200)?;
        // Those that can be started by whoever asks, the ones that belong where it failed first.
        let mut items = Vec::new();
        for w in std::mem::take(&mut page.items) {
            if w.status == Status::On && v.level(&w.place)? >= Level::Write {
                items.push(w);
            }
        }
        items.sort_by_key(|w| w.place != run.place);
        Ok(Page { items, next: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_found_as_tools_name_them() {
        let of = |s: &str| named(s);
        assert_eq!(of("src/a.ts(3,1): error TS2307: x"), [("src/a.ts".into(), Some(3))]);
        assert_eq!(of("  --> crates/x/src/lib.rs:12:5"), [("crates/x/src/lib.rs".into(), Some(12))]);
        assert_eq!(of("  File \"/work/app/main.py\", line 7, in f"), [("app/main.py".into(), Some(7))]);
        assert_eq!(of("at run (./src/cart.test.ts:9:3)"), [("src/cart.test.ts".into(), Some(9))]);
        for none in ["https://example.com/a.js", "error: 3.5 s", "e.g. nothing", "/usr/lib/x.so:3", "v1.2.3"] {
            assert!(of(none).iter().all(|(p, _)| p == "e.g"), "{none}: {:?}", of(none));
        }
    }
    #[test]
    fn what_a_message_announces_goes_with_it() {
        let line = |text: &str, error| logs::LogLine { n: 0, text: text.into(), error };
        let log = [
            line("running", false),
            line("Expected values to be strictly equal:", true),
            line("", false),
            line("401 !== 400", false),
        ];
        assert_eq!(whole(&log).as_deref(), Some("Expected values to be strictly equal: 401 !== 400"));
        assert_eq!(whole(&log[1..2]).as_deref(), Some("Expected values to be strictly equal:"));
        assert_eq!(whole(&log[..1]), None);
    }
    #[test]
    fn signs_say_what_to_do() {
        let of = |s: &str| sign(s).map(|(_, t)| t).unwrap_or_default();
        assert!(of("sh: 1: jq: not found").contains("called jq"));
        assert!(of("bash: line 3: jq: command not found").contains("called jq"));
        assert!(
            of("[Blocked a connection to evil.com. Add it to may.reach in the workflow to allow it]")
                .contains("reach evil.com,")
        );
        assert!(sign("all is well").is_none());
    }
}
