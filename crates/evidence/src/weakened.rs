//! Changes that make checks weaker (EV-10). This looks at the shape of the text, so it can warn
//! about something harmless. It says what it saw, and shows the old and the new.

use crate::change::FileChange;
use crate::source::{self, Language, Symbol, What};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WeakenedKind")]
pub enum Weakened {
    TestRemoved,
    TestSkipped,
    /// The statement of a theorem or a model's property is different.
    StatementChanged,
    AssumptionAdded,
    CheckDisabled,
    LimitsNarrowed,
    FewerCases,
    /// A test asserts less, or something else.
    ExpectationChanged,
    CriticalMarkingRemoved,
    OwnersChanged,
    PolicyChanged,
    WorkflowChanged,
    /// It gave a result on the base version, and gives none on this one.
    CheckMissing,
    /// It passes and fails on the same code, and someone decided that its failures do not count now.
    TestSetAside,
}
impl Weakened {
    /// It changes what judges changes, and not only one check.
    pub fn is_about_rules(self) -> bool {
        use Weakened::*;
        matches!(self, CriticalMarkingRemoved | OwnersChanged | PolicyChanged | WorkflowChanged)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WeakenedCheck")]
pub struct Warning {
    pub kind: Weakened,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// The test, theorem or setting it is about.
    pub about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

const OWNERS: [&str; 4] = [".forge/owners", "CODEOWNERS", ".github/CODEOWNERS", "docs/CODEOWNERS"];

fn clip(s: &str) -> String {
    let s = s.trim_end();
    match s.char_indices().nth(4000) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_owned(),
    }
}
/// The same but for spaces and line breaks.
fn squeezed(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ways to say that a test does not run. Some are in comments or attributes, so real text.
fn skips(l: Language, text: &str) -> bool {
    let marks: &[&str] = match l {
        Language::Rust => &["#[ignore"],
        Language::TypeScript => {
            &[".skip(", ".todo(", "skip: true", "skip: \"", "skip: '", "xit(", "xtest(", "test.fixme("]
        }
        Language::Python => &["mark.skip", "mark.xfail", "pytest.skip(", "unittest.skip", "self.skipTest("],
        Language::Go => &["t.Skip(", "t.Skipf(", "t.SkipNow("],
        Language::Java => &["@Disabled", "@Ignore", "assumeTrue(false"],
        Language::Lean | Language::Tla => &[],
    };
    marks.iter().any(|m| text.contains(m))
}

/// Steps left out and things taken for granted, in code.
fn assumptions(l: Language) -> &'static [&'static str] {
    match l {
        Language::Lean => &["sorry", "admit", "axiom", "native_decide", "opaque"],
        Language::Tla => &["ASSUME", "ASSUMPTION", "AXIOM", "OMITTED"],
        Language::Rust => &["kani::assume", "kani::stub", "prop_assume!"],
        Language::Python => &["assume("],
        Language::TypeScript => &["fc.pre("],
        _ => &[],
    }
}
/// Words that turn a check off, wherever they are.
fn disabling(l: Language) -> &'static [&'static str] {
    match l {
        Language::Rust => &["#[allow(", "#![allow("],
        Language::TypeScript => &["eslint-disable", "@ts-ignore", "@ts-nocheck", "@ts-expect-error", "biome-ignore"],
        Language::Python => &["# type: ignore", "# noqa", "# nosec", "# pragma: no cover", "pylint: disable"],
        Language::Go => &["//nolint", "// nolint", "#nosec"],
        Language::Java => &["@SuppressWarnings", "NOSONAR"],
        _ => &[],
    }
}
/// Settings where a smaller number means that less is looked at.
const LIMITS: [&str; 3] = ["kani::unwind(", "fuzztime=", "fuzztime "];
const CASES: [&str; 11] = [
    "cases:",
    "with_cases(",
    "max_examples=",
    "max_examples =",
    "numRuns:",
    "tries =",
    "tries=",
    "rapid.checks=",
    "SEEDS=",
    "max_success:",
    "numInst :=",
];
const ASSERTS: [&str; 9] =
    ["assert", "expect(", "prop_assert", ".should", "t.Error", "t.Fatal", "require.", "verify(", "fail("];

/// The text with some pieces of it blank, so that every line keeps its number.
fn without<'a>(text: &str, pieces: impl Iterator<Item = &'a Symbol>) -> String {
    let gone: Vec<(u32, u32)> = pieces.map(|s| (s.from, s.to)).collect();
    let is_gone = |n: u32| gone.iter().any(|(from, to)| (*from..=*to).contains(&n));
    let lines = text.lines().zip(1..).map(|(l, n)| if is_gone(n) { "" } else { l });
    lines.collect::<Vec<_>>().join("\n")
}

/// How often a word that is one, and not part of another, appears.
fn count(text: &str, word: &str) -> usize {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let bounded = |at: usize| {
        let first = word.chars().next();
        let last = word.chars().next_back();
        !(part(first) && part(text[..at].chars().next_back()))
            && !(part(last) && part(text[at + word.len()..].chars().next()))
    };
    text.match_indices(word).filter(|(at, _)| bounded(*at)).count()
}
/// Numbers after a setting, in the order they appear.
fn numbers(text: &str, setting: &str) -> Vec<u64> {
    let after = text.match_indices(setting).map(|(at, _)| text[at + setting.len()..].trim_start());
    after
        .filter_map(|s| {
            let digits: String =
                s.chars().take_while(|c| c.is_ascii_digit() || *c == '_').filter(|c| *c != '_').collect();
            digits.parse().ok()
        })
        .collect()
}
fn line_with(text: &str, word: &str, skip: usize) -> Option<(u32, String)> {
    let mut lines = text.lines().enumerate().filter(|(_, l)| l.contains(word));
    lines.nth(skip).map(|(n, l)| (n as u32 + 1, l.trim().to_owned()))
}

struct Side<'a> {
    text: &'a str,
    bare: &'a str,
    symbols: &'a [Symbol],
}
impl<'a> Side<'a> {
    fn of(f: &'a FileChange, after: bool) -> Self {
        let text = if after { &f.after } else { &f.before };
        Side { text: text.as_deref().unwrap_or_default(), bare: f.bare(after), symbols: f.symbols(after) }
    }
    fn body(&self, s: &Symbol) -> String {
        source::lines(self.text, s.from, s.to).into_owned()
    }
}

/// What a theorem says: everything up to where its proof begins.
fn statement(body: &str) -> String {
    let said = body.find("theorem ").or_else(|| body.find("lemma ")).map_or(body, |at| &body[at..]);
    squeezed(said.split(":=").next().unwrap_or(said))
}

/// Everything in a change that makes a check weaker. `wanted` are names that a model checker is
/// told to check, where that is known.
pub fn warnings(files: &[FileChange]) -> Vec<Warning> {
    let mut out = Vec::new();
    // A test that moved to another file is still there.
    let tests = |after: bool| -> BTreeSet<String> {
        let all = files.iter().flat_map(|f| f.symbols(after));
        all.filter(|s| matches!(s.what, What::Test | What::Theorem)).map(|s| s.name.clone()).collect()
    };
    let (had, kept) = (tests(false), tests(true));
    for f in files.iter().filter(|f| !f.generated) {
        special(f, &mut out);
        if let Some(l) = f.language() {
            code(f, l, &had, &kept, &mut out);
        } else if f.path.ends_with(".cfg") {
            model_config(f, &mut out);
        } else {
            settings(f, &mut out);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn special(f: &FileChange, out: &mut Vec<Warning>) {
    let (before, after) = (f.before.as_deref().unwrap_or_default(), f.after.as_deref().unwrap_or_default());
    let path = &f.path;
    let whole = |kind, about: &str| Warning {
        kind,
        path: path.clone(),
        line: None,
        about: about.into(),
        before: Some(clip(&differing(before, after))).filter(|s| !s.is_empty()),
        after: Some(clip(&differing(after, before))).filter(|s| !s.is_empty()),
    };
    let was = f.moved_from.as_deref().unwrap_or(path);
    if path == ".forge/critical" || was == ".forge/critical" {
        let now: BTreeSet<String> = after.lines().map(squeezed).collect();
        for l in before.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("# ")) {
            if !now.contains(&squeezed(l)) {
                out.push(Warning {
                    kind: Weakened::CriticalMarkingRemoved,
                    path: path.clone(),
                    line: None,
                    about: l.split_whitespace().next().unwrap_or_default().into(),
                    before: Some(l.trim().into()),
                    after: None,
                });
            }
        }
    } else if OWNERS.contains(&path.as_str()) || OWNERS.contains(&was) {
        out.push(whole(Weakened::OwnersChanged, "who owns code"));
    } else if (path.starts_with(".forge/workflows/") || path.starts_with(".github/workflows/")) && f.existed {
        out.push(whole(Weakened::WorkflowChanged, path.rsplit('/').next().unwrap_or(path)));
    } else if path.starts_with(".forge/") && f.existed {
        out.push(whole(Weakened::PolicyChanged, path.rsplit('/').next().unwrap_or(path)));
    }
    let expected = [".snap", ".golden", ".approved.txt", ".expected"].iter().any(|e| path.ends_with(e))
        || path.contains("/__snapshots__/");
    if expected && f.existed {
        out.push(whole(Weakened::ExpectationChanged, "a result that tests compare with"));
    }
}
/// Lines of one text that the other does not have.
fn differing(a: &str, b: &str) -> String {
    let other: BTreeSet<&str> = b.lines().map(str::trim).collect();
    a.lines().filter(|l| !other.contains(l.trim())).collect::<Vec<_>>().join("\n")
}

/// Definitions of a model that say how it moves, and not what holds: those with a primed variable,
/// those made of them, and by custom where it begins and the list of its variables.
fn steps(side: &Side) -> BTreeSet<String> {
    let all: Vec<(&str, String)> = side.symbols.iter().map(|s| (s.name.as_str(), side.body(s))).collect();
    let mut out: BTreeSet<String> = ["Init", "vars"].map(str::to_owned).into();
    loop {
        let more: Vec<&str> = all
            .iter()
            .filter(|(name, text)| !out.contains(*name) && !text.contains("[]"))
            .filter(|(_, text)| {
                text.contains('\'')
                    || all.iter().any(|(n, _)| out.contains(*n) && *n != "Init" && *n != "vars" && count(text, n) > 0)
            })
            .map(|(name, _)| *name)
            .collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more.into_iter().map(str::to_owned));
    }
}
fn code(f: &FileChange, l: Language, had: &BTreeSet<String>, kept: &BTreeSet<String>, out: &mut Vec<Warning>) {
    let (old, new) = (Side::of(f, false), Side::of(f, true));
    let warn = |kind, line, about: &str, before: Option<String>, after: Option<String>| Warning {
        kind,
        path: f.path.clone(),
        line,
        about: about.into(),
        before: before.map(|b| clip(&b)),
        after: after.map(|a| clip(&a)),
    };
    let steps = if l == Language::Tla { steps(&old) } else { BTreeSet::new() };
    let mut same: BTreeMap<(&str, usize), &Symbol> = BTreeMap::new();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for s in new.symbols {
        let n = seen.entry(&s.name).or_default();
        same.insert((&s.name, *n), s);
        *n += 1;
    }
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for s in old.symbols {
        let n = seen.entry(&s.name).or_default();
        let now = same.get(&(s.name.as_str(), *n)).copied();
        *n += 1;
        let was = old.body(s);
        let Some(now) = now else {
            if matches!(s.what, What::Test | What::Theorem) && !kept.contains(&s.name) {
                let kind = if s.what == What::Test { Weakened::TestRemoved } else { Weakened::StatementChanged };
                out.push(warn(kind, None, &s.name, Some(was), None));
            }
            continue;
        };
        let is = new.body(now);
        if was == is {
            continue;
        }
        match s.what {
            What::Theorem if statement(&was) != statement(&is) => {
                out.push(warn(
                    Weakened::StatementChanged,
                    Some(now.at),
                    &s.name,
                    Some(statement(&was)),
                    Some(statement(&is)),
                ));
            }
            // Whether a definition of a model is a property is known only by whoever runs it.
            What::Function if l == Language::Tla && !steps.contains(&s.name) && squeezed(&was) != squeezed(&is) => {
                out.push(warn(Weakened::StatementChanged, Some(now.at), &s.name, Some(was), Some(is)));
            }
            What::Test => {
                if skips(l, &is) && !skips(l, &was) {
                    out.push(warn(Weakened::TestSkipped, Some(now.at), &s.name, Some(was.clone()), Some(is.clone())));
                    // What it would compare does not matter any more.
                    continue;
                }
                let asserts = |t: &str| -> Vec<String> {
                    t.lines().filter(|l| ASSERTS.iter().any(|a| l.contains(a))).map(squeezed).collect()
                };
                let (a, b) = (asserts(&was), asserts(&is));
                let gone: Vec<&String> = a.iter().filter(|x| !b.contains(x)).collect();
                if !gone.is_empty() {
                    let new: Vec<&str> = b.iter().filter(|x| !a.contains(x)).map(String::as_str).collect();
                    let gone = gone.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n");
                    let new = Some(new.join("\n")).filter(|s| !s.is_empty());
                    out.push(warn(Weakened::ExpectationChanged, Some(now.at), &s.name, Some(gone), new));
                }
            }
            _ => {}
        }
    }
    // What a test assumes that did not exist before makes nothing weaker, and neither does what is
    // turned off in a new file of tests. If the test only has a new name, the old one is missing.
    let added = |s: &&Symbol| s.what == What::Test && !had.contains(&s.name);
    let settled = without(new.bare, new.symbols.iter().filter(added));
    let turns_off = f.before.is_some() || !f.is_test();
    for (words, kind, comments) in [
        (assumptions(l), Weakened::AssumptionAdded, false),
        (if turns_off { disabling(l) } else { &[] }, Weakened::CheckDisabled, true),
    ] {
        for w in words {
            let (a, b) = if comments { (old.text, new.text) } else { (old.bare, settled.as_str()) };
            let (had, has) = (count(a, w), count(b, w));
            if has > had {
                // The last one, if it is not clear which is new.
                let new_line = b.lines().enumerate().find(|(_, l)| count(l, w) > 0 && !a.contains(l.trim()));
                let line = new_line.map_or_else(|| line_with(b, w, had), |(n, _)| Some((n as u32 + 1, String::new())));
                let line = line.map(|(n, _)| n);
                let shown = line.map(|n| source::lines(new.text, n, n).trim().to_owned());
                let inside = line.and_then(|n| source::around(new.symbols, n)).map(|s| s.name.clone());
                out.push(warn(
                    kind,
                    line,
                    &inside.unwrap_or_else(|| w.trim_matches(['(', '#', '!', '[']).trim().into()),
                    None,
                    shown,
                ));
            }
        }
    }
    numbers_down(f, old.bare, new.bare, out);
}

fn numbers_down(f: &FileChange, old: &str, new: &str, out: &mut Vec<Warning>) {
    let limits = LIMITS.iter().map(|s| (s, Weakened::LimitsNarrowed));
    for (setting, kind) in limits.chain(CASES.iter().map(|s| (s, Weakened::FewerCases))) {
        let (a, b) = (numbers(old, setting), numbers(new, setting));
        if a.len() != b.len() {
            continue;
        }
        for (n, _) in a.iter().zip(&b).enumerate().filter(|(_, (a, b))| b < a) {
            let (before, after) = (line_with(old, setting, n), line_with(new, setting, n));
            out.push(Warning {
                kind,
                path: f.path.clone(),
                line: after.as_ref().map(|l| l.0),
                about: setting.trim_end_matches([':', '(', '=', ' ']).into(),
                before: before.map(|l| l.1),
                after: after.map(|l| l.1),
            });
        }
    }
}

/// What a TLC configuration checks, and the size of its constants.
fn model_config(f: &FileChange, out: &mut Vec<Warning>) {
    let read = |t: Option<&String>| -> (BTreeSet<String>, BTreeMap<String, String>) {
        let (mut checks, mut constants, mut word) = (BTreeSet::new(), BTreeMap::new(), "");
        for l in t.map_or("", String::as_str).lines().map(|l| l.split("\\*").next().unwrap_or_default().trim()) {
            let first = l.split_whitespace().next().unwrap_or_default();
            let mut rest = l;
            if first.len() > 3 && first.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
                word = first;
                rest = l[first.len()..].trim();
            }
            if word.starts_with("INVARIANT") || word.starts_with("PROPERT") {
                checks.extend(rest.split_whitespace().map(str::to_owned));
            } else if let Some((k, v)) = rest.split_once('=').filter(|_| word.starts_with("CONSTANT")) {
                constants.insert(k.trim().to_owned(), v.trim().to_owned());
            }
        }
        (checks, constants)
    };
    let ((checks, constants), (checks_now, constants_now)) = (read(f.before.as_ref()), read(f.after.as_ref()));
    let warn = |kind, about: &str, before: String, after: Option<String>| Warning {
        kind,
        path: f.path.clone(),
        line: None,
        about: about.into(),
        before: Some(before),
        after,
    };
    for c in checks.difference(&checks_now) {
        out.push(warn(Weakened::TestRemoved, c, format!("checks {c}"), None));
    }
    for (k, v) in &constants {
        let Some(now) = constants_now.get(k) else { continue };
        // A number, or how many things are in a set.
        let size = |v: &str| v.parse::<usize>().ok().or_else(|| v.starts_with('{').then(|| v.split(',').count()));
        if size(v).zip(size(now)).is_some_and(|(a, b)| b < a) {
            out.push(warn(Weakened::LimitsNarrowed, k, format!("{k} = {v}"), Some(format!("{k} = {now}"))));
        }
    }
}

/// Test settings in files that are not code, such as `pyproject.toml`.
fn settings(f: &FileChange, out: &mut Vec<Warning>) {
    if let (Some(a), Some(b)) = (&f.before, &f.after) {
        numbers_down(f, a, b, out);
        for l in differing(b, a).lines().map(str::trim) {
            let excludes = ["--ignore=", "--deselect", "testPathIgnorePatterns", "exclude_lines", "--skip"]
                .iter()
                .any(|w| l.contains(w));
            if excludes {
                out.push(Warning {
                    kind: Weakened::CheckDisabled,
                    path: f.path.clone(),
                    line: line_with(b, l, 0).map(|l| l.0),
                    about: "tests that are left out".into(),
                    before: None,
                    after: Some(clip(l)),
                });
            }
        }
    }
}
