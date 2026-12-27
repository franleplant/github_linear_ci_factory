//! What steps write while they run (CI-6). The text goes to the file store in parts, and the log
//! of the organization only learns that there is more.

use crate::engine::{Attempt, Doing};
use crate::expr::matches;
use crate::model::*;
use crate::ops::operation;
use crate::runners::{SignedIn, WHY, who};
use files::store::Files;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Say>().query::<Read>()
}

/// The most text one attempt keeps.
pub const MOST: u64 = 64 << 20;
/// The most in one part.
pub const PART: usize = 512 << 10;

/// What one attempt at a step has written so far.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StepLog {
    pub run: String,
    pub at: u64,
    pub item: u64,
    pub attempt: u64,
    pub place: Option<Scope>,
    pub parts: u64,
    pub lines: u64,
    pub bytes: u64,
    /// The first line that reports an error, counted from 1.
    pub first_error: Option<u64>,
    /// It wrote more than is kept.
    pub cut: bool,
}
impl Record for StepLog {
    const TABLE: &'static str = "step_log";
    type Key = (String, u64, u64, u64);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.at, self.item, self.attempt)
    }
    fn scope(&self) -> Scope {
        self.place.clone().unwrap_or_else(Scope::org)
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Part {
    log: (String, u64, u64, u64),
    number: u64,
    place: Scope,
    /// The first line in it, counted from 1. Parts always end where a line ends.
    from: u64,
    hash: String,
}
/// Where the lines of a log are in the file store, in order.
pub fn contents(v: &View, log: &StepLog) -> Result<Vec<String>, Fault> {
    Ok(v.list::<Part>(&log.key(), None, usize::MAX)?.items.into_iter().map(|p| p.hash).collect())
}
impl Record for Part {
    const TABLE: &'static str = "step_log_part";
    type Key = (String, u64, u64, u64, u64);
    fn key(&self) -> Self::Key {
        let (run, at, item, attempt) = self.log.clone();
        (run, at, item, attempt, self.number)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// The most of a log that is read for what test programs said in it.
const READ: u64 = 4 << 20;
/// All of what an attempt wrote. None if it wrote nothing, or more than is kept or read at once,
/// because half of an output could say something else than all of it.
pub(crate) fn whole(v: &View, a: &Attempt) -> Result<Option<String>, Fault> {
    let key = (a.run.clone(), a.at, a.item, a.attempt);
    let Some(log) = v.get::<StepLog>(&key)?.filter(|l| !l.cut && l.bytes <= READ) else { return Ok(None) };
    let mut text = String::new();
    for hash in contents(v, &log)? {
        text.push_str(&String::from_utf8_lossy(&v.service::<Files>()?.read(&hash)?));
    }
    Ok(Some(text))
}

/// Text without the codes that colour it on a terminal.
pub fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
        } else if chars.next_if_eq(&'[').is_some() {
            // Up to the letter that ends it.
            while chars.next().is_some_and(|c| !('@'..='~').contains(&c)) {}
        } else if chars.next_if_eq(&']').is_some() {
            while chars.next().is_some_and(|c| c != '\u{7}') {}
        } else {
            chars.next();
        }
    }
    // What a progress bar wrote over itself.
    out.rsplit('\r').find(|p| !p.is_empty()).map_or(String::new(), str::to_owned)
}

/// Whether a line reports an error, as the common tools write them. It is a guess to start reading
/// from, so it prefers to miss one over pointing at something harmless.
pub fn is_error(line: &str) -> bool {
    let text = plain(line);
    let t = text.trim_start();
    let lower = t.to_ascii_lowercase();
    let harmless = ["0 errors", "no errors", "error: 0", "errors: 0", "0 failed", "without error", "if error"];
    if harmless.iter().any(|h| lower.contains(h)) {
        return false;
    }
    // At the start of a line: compilers, git, npm, make, shells, test runners.
    let starts = [
        "error:",
        "error[",
        "error ",
        "fatal:",
        "fatal error",
        "panic:",
        "assertionerror",
        "npm err!",
        "npm error",
        "traceback (most recent call last)",
        "make: ***",
        "e   ",
        "✕ ",
        "✗ ",
        "× ",
        "--- fail",
        "not ok ",
        "exception in thread",
        "uncaught ",
        "segmentation fault",
        "fail:",
        "failed:",
        "failures:",
        "##[error]",
        "::error",
    ];
    starts.iter().any(|s| lower.starts_with(s))
        // After the name of a file: `src/a.ts(3,1): error TS1` and `a.c:3:1: error:`.
        || lower.contains(": error:") || lower.contains(": error ") || lower.contains(": fatal error:")
        || (lower.starts_with("thread '") && lower.contains("panicked at"))
        || lower.contains(": command not found") || lower.contains(": no such file or directory")
}

operation!(Say: SayIn => Said, "machines.say", "Write to the log", "For the runner program: adds to the log of a step it holds, in whole lines.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineSayIn")]
pub struct SayIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    pub attempt: Attempt,
    /// How many parts came before this one. A part that is already there is not added again.
    pub part: u64,
    /// Ends with a line break, unless it is the last. At most 512 KB.
    pub text: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineSaid")]
pub struct Said {
    /// How many parts there are now.
    pub parts: u64,
}
/// Which of the steps in `doing` this machine writes about. The last words of a step that was
/// stopped or took too long are worth having, so it is enough that it was the last to have it.
fn writes_about(doing: &Doing, i: &SayIn) -> Option<usize> {
    let a = &i.attempt;
    let mine = |s: &StepRun| s.attempt == a.attempt && s.runner.as_deref() == Some(i.machine.machine.as_str());
    doing.find(a.at, a.item).filter(|at| mine(&doing.steps[*at]))
}

impl Command for Say {
    /// Keeps the text. Hundreds of steps write at once, and nobody should wait for a disk.
    const PREPARES: bool = true;
    fn prepare(v: &View, i: SayIn) -> Result<Later, Fault> {
        v.as_system(WHY, |v| {
            who(v, &i.machine)?;
            let doing = Doing::to_look(v, &i.attempt)?;
            let found = writes_about(&doing, &i).filter(|_| i.text.len() <= PART);
            let at = found.ok_or_else(|| Fault::conflict("It is not kept."))?;
            let text = crate::secrets::hidden(v, &doing, at, &i.text)?;
            let files = v.service::<Files>()?.clone();
            Ok(Box::new(move || Ok(files.put(&mut text.as_bytes())?.hash.into())) as Later)
        })
    }
    fn run(tx: &mut Tx, i: SayIn) -> Result<Said, Fault> {
        tx.as_system(WHY, |tx| {
            who(tx, &i.machine)?;
            if i.text.len() > PART {
                return Err(Fault::invalid("A part has at most 512 KB."));
            }
            let doing = Doing::to_look(tx, &i.attempt)?;
            let a = &i.attempt;
            let Some(at) = writes_about(&doing, &i) else {
                return Err(Fault::conflict("This step was given to another machine."));
            };
            let key = (a.run.clone(), a.at, a.item, a.attempt);
            let mut log = tx.get::<StepLog>(&key)?.unwrap_or_else(|| StepLog {
                run: a.run.clone(),
                at: a.at,
                item: a.item,
                attempt: a.attempt,
                place: Some(doing.run.place.clone()),
                ..StepLog::default()
            });
            // Written by the runner itself, in brackets of their own (FAC-15). A program can write the
            // same, which only makes someone look at it.
            // Told also when the log is full, so that filling it first hides nothing.
            if i.part >= log.parts && i.text.lines().any(|l| l.contains("[Blocked a connection to ")) {
                let e = Blocked { run: a.run.clone(), at: a.at, item: a.item };
                tx.emit(&doing.run.place, &run_subject(&a.run), &e)?;
            }
            if i.part < log.parts || i.text.is_empty() || log.cut {
                return Ok(Said { parts: log.parts });
            }
            if i.part > log.parts {
                return Err(Fault::conflict(format!("Part {} is missing.", log.parts)));
            }
            let mut text = crate::secrets::hidden(tx, &doing, at, &i.text)?;
            if log.bytes + text.len() as u64 > MOST {
                text = "[The rest is not kept, because this step wrote more than 64 MB.]\n".into();
                log.cut = true;
            }
            if log.first_error.is_none() {
                log.first_error = (log.lines + 1..).zip(text.lines()).find(|(_, l)| is_error(l)).map(|(n, _)| n);
            }
            let mut hash = kernel::log::sha256_hex(text.as_bytes());
            // Kept already, unless a secret or the size changed what it says since.
            if *tx.prepared() != hash {
                hash = tx.service::<Files>()?.put(&mut text.as_bytes())?.hash;
            }
            let part = Part { log: key, number: log.parts, place: doing.run.place.clone(), from: log.lines + 1, hash };
            log.parts += 1;
            log.lines += text.lines().count() as u64;
            log.bytes += text.len() as u64;
            tx.is_free::<Part>(&part.key());
            tx.put(&part)?;
            tx.put(&log)?;
            Ok(Said { parts: log.parts })
        })
    }
}

operation!(Read: ReadIn => ReadOut, "runs.log", "Log", "What a step wrote, by line. Starts at its first error if asked, and can search.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunLogIn")]
pub struct ReadIn {
    pub run: String,
    /// The step's position, from `runs.get`.
    pub at: u64,
    #[serde(default)]
    pub item: u64,
    /// The newest attempt if left out.
    #[serde(default)]
    pub attempt: Option<u64>,
    /// The first line to show, counted from 1.
    #[serde(default)]
    pub from: Option<u64>,
    /// Start a little before the first error instead, if there is one.
    #[serde(default)]
    pub at_error: bool,
    /// Only lines with this text, or that fit it as a pattern with `*`. Capitals do not matter.
    #[serde(default)]
    pub search: Option<String>,
    /// At most 5000 lines. 1000 if left out.
    #[serde(default)]
    pub limit: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct LogLine {
    pub n: u64,
    /// As written, with the codes for colours.
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub error: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunLog")]
pub struct ReadOut {
    pub lines: Vec<LogLine>,
    pub total: u64,
    pub first_error: Option<u64>,
    /// Ask again from here for more. Absent when the step has ended and this was all of it.
    pub next: Option<u64>,
    pub cut: bool,
}
impl Query for Read {
    fn run(v: &View, i: ReadIn) -> Result<ReadOut, Fault> {
        let s = v.get::<StepRun>(&(i.run.clone(), i.at, i.item))?.ok_or_else(|| Fault::not_found("such step"))?;
        crate::ops::may_know(v, &i.run)?;
        let attempt = i.attempt.unwrap_or(s.attempt);
        let more_may_come = attempt == s.attempt && !runs_ended(s.state);
        let key = (i.run, i.at, i.item, attempt);
        let Some(log) = v.get::<StepLog>(&key)? else {
            let next = more_may_come.then_some(1);
            return Ok(ReadOut { lines: Vec::new(), total: 0, first_error: None, next, cut: false });
        };
        let start = match (i.from, log.first_error.filter(|_| i.at_error)) {
            (_, Some(e)) => e.saturating_sub(10).max(1),
            (Some(n), None) => n.max(1),
            (None, None) => 1,
        };
        let limit = usize::try_from(i.limit.unwrap_or(1000).clamp(1, 5000)).unwrap_or(1000);
        let pattern = i.search.filter(|s| !s.is_empty()).map(|s| format!("*{}*", s.to_lowercase()));
        let mut lines = Vec::new();
        let mut next = None;
        // The last part that begins at or before the start, and on from there.
        let (mut low, mut high) = (0, log.parts);
        let part = |n: u64| {
            let (run, at, item, attempt) = key.clone();
            v.get::<Part>(&(run, at, item, attempt, n))?.ok_or_else(|| Fault::Broken("part of a log is missing".into()))
        };
        while low + 1 < high {
            let middle = low.midpoint(high);
            if part(middle)?.from <= start { low = middle } else { high = middle }
        }
        'parts: for n in low..log.parts {
            let p = part(n)?;
            let text = String::from_utf8_lossy(&v.service::<Files>()?.read(&p.hash)?).into_owned();
            for (n, line) in (p.from..).zip(text.lines()).skip_while(|(n, _)| *n < start) {
                if lines.len() == limit {
                    next = Some(n);
                    break 'parts;
                }
                if pattern.as_ref().is_none_or(|p| matches(p, &plain(line).to_lowercase())) {
                    lines.push(LogLine { n, text: line.to_owned(), error: is_error(line) });
                }
            }
        }
        let next = next.or_else(|| more_may_come.then_some(log.lines.max(start - 1) + 1));
        Ok(ReadOut { lines, total: log.lines, first_error: log.first_error, next, cut: log.cut })
    }
}
fn runs_ended(s: StepState) -> bool {
    !matches!(s, StepState::Pending | StepState::Running | StepState::Waiting)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_error_is_a_real_one() {
        for bad in [
            "error[E0308]: mismatched types",
            "\u{1b}[31merror\u{1b}[0m: could not compile",
            "src/a.ts(3,1): error TS2307: Cannot find module",
            "main.c:3:1: error: expected ';'",
            "npm ERR! code ELIFECYCLE",
            "Traceback (most recent call last):",
            "thread 'main' (12) panicked at src/main.rs:2:5:",
            "--- FAIL: TestX (0.00s)",
            "sh: 1: foo: command not found",
            "10%\r100%\rfatal: not a git repository",
        ] {
            assert!(is_error(bad), "{bad}");
        }
        for fine in [
            "0 errors, 2 warnings",
            "Compiling thiserror v1.0",
            "test error_is_shown ... ok",
            "test result: ok. 12 passed; 0 failed",
            "warning: unused variable",
            "Downloading error-chain",
            "",
        ] {
            assert!(!is_error(fine), "{fine}");
        }
    }
}
