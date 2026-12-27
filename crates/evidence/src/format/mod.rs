//! Reading what tools say. Each adapter turns one tool's output into [`Item`]s, without deciding
//! how strong they are: that is [`Item::established`], by the kind of check and its result (EV-8).
//!
//! Output can be cut off, damaged, or from a run that failed for another reason. A result that is
//! not fully there is undecided, and never a pass.

mod benchmarks;
mod coverage;
mod kani;
mod lean;
mod open;
pub mod printed;
mod scans;
mod tests;
mod tlc;
mod xml;

use rules::evidence::{self as rule, Method, Ran};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The kinds of evidence with a view of their own (EV-19).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "EvidenceKind")]
pub enum Kind {
    TheoremProver,
    ModelChecker,
    PropertyTest,
    /// Random actions, compared with a model.
    ModelBasedTest,
    Simulation,
    Fuzzing,
    Test,
    Coverage,
    Mutation,
    StaticCheck,
    SecurityScan,
    Benchmark,
    Video,
    Screenshot,
    /// Text that something printed or answered, such as a command or an API.
    Output,
    Accessibility,
    Document,
}
impl Kind {
    pub fn method(self) -> Method {
        match self {
            Kind::TheoremProver => Method::Proof,
            Kind::ModelChecker => Method::Exhaustive,
            Kind::Video | Kind::Screenshot | Kind::Output => Method::Capture,
            Kind::Document => Method::Statement,
            _ => Method::Cases,
        }
    }
}

/// What a file holds. The names are those a workflow step uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "EvidenceFormat")]
pub enum Format {
    /// What `lean` prints, as text or JSON, for `#print axioms` and `#check`.
    Lean,
    /// What TLC prints, with its `.cfg` file beside it.
    Tlc,
    /// What `cargo kani` prints.
    Kani,
    /// JUnit XML, which most test runners write.
    Junit,
    /// What `cargo test` prints.
    CargoTest,
    /// What `go test -json` prints.
    GoTest,
    Lcov,
    Cobertura,
    /// What `go test -coverprofile` writes.
    GoCover,
    /// The mutation testing report that Stryker and others write.
    Mutation,
    /// SARIF, from linters, type checkers and security scanners.
    Sarif,
    /// What `go test -bench` prints.
    GoBench,
    /// The JSON of pytest-benchmark.
    PytestBenchmark,
    /// The JSON of hyperfine.
    Hyperfine,
    /// The JSON of axe.
    Axe,
    /// Our documented format, for any other tool, and for recordings.
    Evidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "CheckEnded")]
pub enum Ended {
    Passed,
    Failed,
    /// It says neither, for the reason given in `why`.
    Undecided,
}

/// Something a result takes for granted (EV-7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CheckAssumption")]
pub struct Assumption {
    pub kind: Assumed,
    pub what: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "AssumedKind")]
pub enum Assumed {
    UnprovedStep,
    AddedAxiom,
    DisabledCheck,
    ExcludedCases,
}

/// What one name was before a step and after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CaseChange")]
pub struct Changed {
    pub name: String,
    /// Absent at the start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    pub after: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CaseStep")]
pub struct Step {
    /// What was done, such as `Take`.
    pub action: String,
    #[serde(default)]
    pub changes: Vec<Changed>,
}
/// A failing case, as steps (EV-16).
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FailingCase")]
pub struct Counterexample {
    pub steps: Vec<Step>,
    /// The step, counted from 0, after which the claim no longer held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broke_at: Option<usize>,
    /// From the last step it goes back to this one, forever.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats_from: Option<usize>,
    /// Text that repeats it, such as a test or a command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<String>,
}
impl Counterexample {
    /// The values with which one check failed.
    fn of_values(values: Vec<(String, String)>) -> Self {
        let changes = values.into_iter().map(|(name, after)| Changed { name, before: None, after }).collect();
        let steps = vec![Step { action: "The smallest case that fails".into(), changes }];
        Counterexample { steps, broke_at: Some(0), ..Default::default() }
    }
}

/// Repeated measurements of one thing (EV-17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MeasuredThing")]
pub struct Measured {
    pub name: String,
    /// Such as `ms` or `bytes`.
    pub unit: String,
    #[serde(default)]
    pub more_is_better: bool,
    /// One for each repeat.
    pub samples: Vec<f64>,
    /// The same on the base version, when the tool measured both.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CodePlace")]
pub struct Place {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One thing a scan found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ScanFinding")]
pub struct Finding {
    pub rule: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// Whether it makes the check fail.
    pub serious: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "CaptureSide")]
pub enum Side {
    Before,
    After,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RecordingMoment")]
pub struct Moment {
    /// Milliseconds from the start.
    pub at: u64,
    pub text: String,
}
/// Something recorded: a video, a picture, or text (EV-14, EV-15).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidenceRecording")]
pub struct Recording {
    /// The same for a before and an after that belong together.
    pub scene: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    /// The name of the file, among those handed in with this one. Replaced by its identifier once
    /// it is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The text itself, for [`Kind::Output`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Parts of a video, for finding a moment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<Moment>,
    /// What is happening, step by step. Two recordings of a scene are kept in step by these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub captions: Vec<Moment>,
    /// How long it is, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<u64>,
    /// What is seen, for people who cannot see it and for agents.
    #[serde(default)]
    pub account: String,
    /// The script that made it, if there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
}

/// One result: a theorem, a property, a test, a scan, a recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CheckItem")]
pub struct Item {
    /// What the tool calls it. With the tool, this is the check's identity from version to version.
    pub name: String,
    pub kind: Kind,
    pub ended: Ended,
    /// Why it failed or is undecided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Exactly what was proved or tested, in the tool's own language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statement: Option<String>,
    /// What bounds the result.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cases: Option<u64>,
    /// Distinct states explored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub states: Option<u64>,
    /// It did not look at every case within its limits.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
    /// How cases were made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated: Option<String>,
    /// Repeats the same cases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumes: Vec<Assumption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counterexample: Option<Counterexample>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measured: Vec<Measured>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Finding>,
    /// How many there were, when only some are listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub all_findings: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording: Option<Recording>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// Claims it is meant for, by their identifiers. That is a proposal, for a reviewer to accept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<String>,
}
impl Item {
    fn new(name: impl Into<String>, kind: Kind, ended: Ended) -> Self {
        Item {
            name: name.into(),
            kind,
            ended,
            why: None,
            statement: None,
            limits: vec![],
            cases: None,
            states: None,
            partial: false,
            generated: None,
            seed: None,
            assumes: vec![],
            counterexample: None,
            measured: vec![],
            findings: vec![],
            all_findings: None,
            recording: None,
            place: None,
            claims: vec![],
        }
    }
    fn undecided(name: impl Into<String>, kind: Kind, why: impl Into<String>) -> Self {
        Item { why: Some(why.into()), ..Item::new(name, kind, Ended::Undecided) }
    }
    pub(crate) fn doubt(&mut self, why: &str) {
        if self.ended == Ended::Passed {
            self.ended = Ended::Undecided;
            self.why = Some(why.into());
        }
    }
    /// How strong it is and what it says, by the rule. `recognised` is whether the tool's word is
    /// taken for having proved something or looked at every case.
    pub fn established(&self, recognised: bool) -> (rule::Level, rule::Outcome) {
        rule::established(Ran {
            method: self.kind.method(),
            finished: self.ended != Ended::Undecided,
            passed: self.ended == Ended::Passed,
            looked_at_something: self.cases != Some(0) && self.states != Some(0),
            unproved_step: self.assumes.iter().any(|a| a.kind == Assumed::UnprovedStep),
            partial: self.partial,
            recognised,
        })
    }
}

/// Lines of one file that something ran, or could have run and did not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Covered {
    pub path: String,
    /// The test that ran them, where the tool says which.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    /// First and last line of each stretch.
    pub ran: Vec<(u32, u32)>,
    pub not_run: Vec<(u32, u32)>,
}

/// Everything read from one tool's output.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Report {
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// We know this tool's output. Others are taken at most for having tried some cases.
    pub recognised: bool,
    pub items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covered: Vec<Covered>,
}
impl Report {
    fn of(tool: &str, items: Vec<Item>) -> Self {
        Report { tool: tool.into(), version: None, recognised: true, items, covered: vec![] }
    }
}

/// The format with this name, as a workflow step writes it.
pub fn named(name: &str) -> Option<Format> {
    serde_json::from_value(name.into()).ok()
}

/// How the command that wrote the output ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Exit {
    Success,
    Failure,
    TimedOut,
    /// It was stopped, or could not be started.
    Stopped,
    /// Nobody knows, because the output was sent in without the command.
    Unknown,
}

/// A file as it was handed in.
pub struct Handed<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
}
impl Handed<'_> {
    fn text(&self) -> String {
        plain(&String::from_utf8_lossy(self.bytes))
    }
}

/// The most of one output that is read. A larger one is a mistake, or an attempt to use up memory.
pub const LARGEST: u64 = 64 << 20;

/// Reads a tool's output. The first file is the output, and others are what goes with it, such as
/// a configuration. What cannot be read is a result too, an undecided one that says why.
pub fn read(format: Format, files: &[Handed], exit: Exit) -> Report {
    let Some((output, beside)) = files.split_first() else {
        return unreadable(format, "There is no output.");
    };
    let read = match format {
        Format::Lean => lean::read(&output.text()),
        Format::Tlc => tlc::read(&output.text(), beside),
        Format::Kani => kani::read(&output.text()),
        Format::Junit => tests::junit(&output.text()),
        Format::CargoTest => tests::cargo(&output.text()),
        Format::GoTest => tests::go(&output.text()),
        Format::Lcov => coverage::lcov(&output.text()),
        Format::Cobertura => coverage::cobertura(&output.text()),
        Format::GoCover => coverage::go(&output.text()),
        Format::Mutation => scans::mutation(&output.text()),
        Format::Sarif => scans::sarif(&output.text()),
        Format::Axe => scans::axe(&output.text()),
        Format::GoBench => benchmarks::go(&output.text()),
        Format::PytestBenchmark => benchmarks::pytest(&output.text()),
        Format::Hyperfine => benchmarks::hyperfine(&output.text()),
        Format::Evidence => open::read(&output.text()),
    };
    let mut report = match read {
        Ok(r) if r.items.is_empty() && r.covered.is_empty() => unreadable(format, "The output has no results in it."),
        Ok(r) => r,
        Err(why) => unreadable(format, &why),
    };
    if report.items.iter().all(|i| i.ended == Ended::Passed) {
        doubt_all(&mut report, exit);
    }
    report
}
/// A command that fails for a reason its output does not show leaves the rest in doubt.
fn doubt_all(report: &mut Report, exit: Exit) {
    if exit == Exit::Failure {
        report.items.iter_mut().for_each(|i| i.doubt("The command failed, and its output does not say why."));
    }
}

fn unreadable(format: Format, why: &str) -> Report {
    let kind = match format {
        Format::Lean => Kind::TheoremProver,
        Format::Tlc | Format::Kani => Kind::ModelChecker,
        Format::Junit | Format::CargoTest | Format::GoTest => Kind::Test,
        Format::Lcov | Format::Cobertura | Format::GoCover => Kind::Coverage,
        Format::Mutation => Kind::Mutation,
        Format::Sarif => Kind::StaticCheck,
        Format::Axe => Kind::Accessibility,
        Format::GoBench | Format::PytestBenchmark | Format::Hyperfine => Kind::Benchmark,
        Format::Evidence => Kind::Document,
    };
    Report::of("output", vec![Item::undecided("output", kind, why)])
}

/// Text without the codes that color it in a terminal.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
        } else if chars.next_if_eq(&'[').is_some() {
            for c in chars.by_ref() {
                if ('@'..='~').contains(&c) {
                    break;
                }
            }
        }
    }
    out
}

/// The number at the start of a text, which may have commas in it.
fn number(s: &str) -> Option<u64> {
    let digits: String = s.trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == ',').collect();
    digits.replace(',', "").parse().ok()
}
/// The number just before a word.
fn number_before(line: &str, word: &str) -> Option<u64> {
    let before = line.split_once(word)?.0.trim_end();
    let start = before.rfind(|c: char| !c.is_ascii_digit() && c != ',').map_or(0, |i| {
        // The character found can be longer than a byte.
        i + before[i..].chars().next().map_or(1, char::len_utf8)
    });
    number(&before[start..])
}
/// What is between two texts, the first time they appear.
fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let rest = &s[s.find(from)? + from.len()..];
    Some(&rest[..rest.find(to)?])
}
/// The start of a text, for showing. A failure can print megabytes.
fn short(s: &str, most: usize) -> String {
    let s = s.trim();
    match s.char_indices().nth(most) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_owned(),
    }
}
