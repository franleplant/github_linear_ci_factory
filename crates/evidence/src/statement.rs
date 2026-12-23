//! Exactly what a check checks, as it stands in the code (EV-26). A tool often gives only a name.

use crate::format::{Item, Kind};
use crate::source::{self, What, language};
use objects::{Mode, Oid, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CheckStatement")]
pub struct Statement {
    /// In the language of the tool or the code.
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// How many random cases it tries, when the code says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cases: Option<u64>,
    /// It says that a property holds for cases that a tool makes up.
    #[serde(default)]
    pub property: bool,
}

/// How many files are looked at to find one name, and how much of them.
const FILES: usize = 4000;
const BYTES: u64 = 24 << 20;

/// What a check says, from its output if it is there, and otherwise from the code it ran on.
pub fn of(s: &impl Source, tree: Oid, item: &Item) -> objects::Result<Option<Statement>> {
    let from_code = if in_code(item.kind) { find(s, tree, &item.name)? } else { None };
    Ok(match (&item.statement, from_code) {
        // What the tool says is what it checked. Where it is in the code is only for looking.
        (Some(text), found) => Some(Statement {
            text: text.clone(),
            path: found.as_ref().and_then(|f| f.path.clone()),
            line: found.as_ref().and_then(|f| f.line),
            cases: None,
            property: false,
        }),
        (None, found) => found,
    })
}

fn in_code(k: Kind) -> bool {
    use Kind::*;
    matches!(k, TheoremProver | ModelChecker | PropertyTest | ModelBasedTest | Simulation | Fuzzing | Test | Benchmark)
}

/// Files that could hold it: those whose path has parts of the name first.
fn candidates(s: &impl Source, tree: Oid, name: &str) -> objects::Result<Vec<(String, Oid)>> {
    let mut found = Vec::new();
    let mut open = vec![(String::new(), tree)];
    while let Some((at, id)) = open.pop() {
        for e in s.tree(id)? {
            let path = format!("{at}{}", String::from_utf8_lossy(&e.name));
            match e.mode {
                Mode::Folder
                    if !matches!(path.rsplit('/').next(), Some("node_modules" | "vendor" | "target" | ".git")) =>
                {
                    open.push((format!("{path}/"), e.id));
                }
                Mode::File | Mode::Executable if language(&path).is_some() => found.push((path, e.id)),
                _ => {}
            }
        }
        if found.len() > 50_000 {
            break;
        }
    }
    let parts: Vec<&str> = name.split([':', '.', '/', ' ']).filter(|p| p.len() > 1).collect();
    let fit = |path: &str| {
        let words: Vec<&str> = path.split(['/', '.', '-']).collect();
        parts.iter().filter(|p| words.contains(p)).count() * 2 + usize::from(source::is_test_file(path))
    };
    found.sort_by_cached_key(|(path, _)| (std::cmp::Reverse(fit(path)), path.clone()));
    found.truncate(FILES);
    Ok(found)
}

fn find(s: &impl Source, tree: Oid, name: &str) -> objects::Result<Option<Statement>> {
    // The part of the name that has to be in the file.
    let last = if name.contains(' ') { name.rsplit("::").next() } else { name.rsplit([':', '.', '/']).next() };
    let last = last.unwrap_or(name).split(['[', '(']).next().unwrap_or(name).trim();
    if last.is_empty() {
        return Ok(None);
    }
    let mut left = BYTES;
    for (path, id) in candidates(s, tree, name)? {
        let size = s.header(id)?.map_or(0, |h| h.1);
        if size > 1 << 20 || size > left {
            continue;
        }
        left -= size;
        let bytes = s.blob(id)?;
        let text = String::from_utf8_lossy(&bytes);
        let Some(l) = language(&path).filter(|_| text.contains(last)) else { continue };
        let symbols = source::symbols(l, &text);
        let Some(at) = source::named(&symbols, name).filter(|s| s.what != What::Type) else { continue };
        let whole = source::lines(&text, at.from, at.to).into_owned();
        let property = ["proptest!", "quickcheck", "@given", "fc.property", "rapid.Check", "@Property", "prop_assert"];
        // For proptest, the settings and the macro stand before the test.
        let above = source::lines(&text, at.from.saturating_sub(12), at.from).into_owned();
        let here = |w: &str| whole.contains(w) || (w == "proptest!" && above.contains(w));
        return Ok(Some(Statement {
            cases: cases(&whole).or_else(|| cases(&above).filter(|_| above.contains("proptest"))),
            property: property.iter().any(|w| here(w)),
            text: if at.what == What::Theorem {
                whole.split(":=").next().unwrap_or(&whole).trim_end().to_owned()
            } else {
                whole
            },
            path: Some(path),
            line: Some(at.at),
        }));
    }
    Ok(None)
}
fn cases(text: &str) -> Option<u64> {
    ["cases: ", "with_cases(", "max_examples=", "numRuns: ", "tries = "].iter().find_map(|w| {
        let rest = text.split_once(w)?.1;
        rest.chars()
            .take_while(|c| c.is_ascii_digit() || *c == '_')
            .filter(|c| *c != '_')
            .collect::<String>()
            .parse()
            .ok()
    })
}
