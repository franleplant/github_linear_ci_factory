//! Lean, for files that ask about theorems with `#print axioms` and `#check`. A theorem counts once
//! Lean lists what it rests on, because only that shows a step left out anywhere below it.

use super::*;
use std::collections::BTreeMap;

const STANDARD: [&str; 3] = ["propext", "Classical.choice", "Quot.sound"];

struct Message {
    /// Absent for what was only printed.
    at: Option<Place>,
    error: bool,
    text: String,
}

pub fn read(s: &str) -> Result<Report, String> {
    let messages = if s.trim_start().starts_with('{') { json(s) } else { text(s) };
    let mut statements = BTreeMap::new();
    let mut items = Vec::new();
    for m in messages {
        if m.error {
            let at = m.at.as_ref().map_or_else(String::new, |p| match p.line {
                Some(l) => format!("{}:{l}", p.path),
                None => p.path.clone(),
            });
            let mut i = Item::undecided(format!("error {at}"), Kind::TheoremProver, short(&m.text, 2000));
            i.place = m.at;
            items.push(i);
        } else if let Some((name, axioms)) = rests_on(&m.text) {
            items.push(theorem(name, &axioms));
        } else if let Some((name, statement)) = checked(&m.text) {
            statements.insert(name, statement);
        }
    }
    for i in &mut items {
        i.statement = statements.remove(&i.name);
    }
    Ok(Report::of("Lean", items))
}

fn theorem(name: &str, axioms: &[&str]) -> Item {
    let mut i = Item::new(name, Kind::TheoremProver, Ended::Passed);
    let mut standard = Vec::new();
    for a in axioms {
        let (kind, what) = match *a {
            "sorryAx" => (Assumed::UnprovedStep, "A step is marked `sorry`, which means that it is not proved.".into()),
            a if STANDARD.contains(&a) => {
                standard.push(a);
                continue;
            }
            a if a.contains("native_decide") || a.starts_with("Lean.ofReduce") || a == "Lean.trustCompiler" => {
                (Assumed::AddedAxiom, format!("That compiled code computes correctly ({a})."))
            }
            a => (Assumed::AddedAxiom, format!("The axiom {a}, which was added without proof.")),
        };
        i.assumes.push(Assumption { kind, what });
    }
    i.assumes.sort();
    if i.assumes.iter().any(|a| a.kind == Assumed::UnprovedStep) {
        i.ended = Ended::Undecided;
        i.why = Some("Part of this proof is missing.".into());
    }
    if !standard.is_empty() {
        i.limits.push(format!("Uses {} of Lean's standard axioms.", standard.join(", ")));
    }
    i
}

/// `'name' depends on axioms: [a, b]`
fn rests_on(s: &str) -> Option<(&str, Vec<&str>)> {
    if let Some(name) = s.trim().strip_suffix("does not depend on any axioms") {
        return Some((quoted(name)?, vec![]));
    }
    let (name, list) = s.split_once("depends on axioms: [")?;
    let list = list.trim_end().strip_suffix(']')?;
    Some((quoted(name)?, list.split(',').map(str::trim).filter(|a| !a.is_empty()).collect()))
}
fn quoted(s: &str) -> Option<&str> {
    // A name can end in a quote of its own.
    s.trim().strip_prefix('\'')?.strip_suffix('\'')
}
/// `name (a : Nat) : statement` or `name : statement`
fn checked(s: &str) -> Option<(String, String)> {
    let name = s.trim_start_matches('@').split([' ', '\n', '.']).next()?;
    let full = s.trim_start_matches('@').split([' ', '\n']).next()?;
    let ok = s.contains(" : ") && name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_');
    ok.then(|| (full.to_owned(), s.split_whitespace().collect::<Vec<_>>().join(" ")))
}

fn json(s: &str) -> Vec<Message> {
    let mut out = Vec::new();
    for line in s.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            out.push(Message { at: None, error: true, text: format!("Not a whole message: {}", short(line, 200)) });
            continue;
        };
        let at = v["fileName"]
            .as_str()
            .map(|p| Place { path: p.to_owned(), line: v["pos"]["line"].as_u64().and_then(|l| u32::try_from(l).ok()) });
        let text = v["data"].as_str().unwrap_or_default().to_owned();
        out.push(Message { at, error: v["severity"] == "error", text });
    }
    out
}

/// Messages as text. One can go on over several lines, the later ones indented.
fn text(s: &str) -> Vec<Message> {
    let mut out: Vec<Message> = Vec::new();
    for line in s.lines() {
        // From Lake: `info: File.lean:3:0: text`, or `File.lean:3:0: error: text`.
        let bare = line.strip_prefix("info: ").or_else(|| line.strip_prefix("error: ")).unwrap_or(line);
        let place = located(bare);
        if place.is_none()
            && line.starts_with([' ', '\t'])
            && let Some(m) = out.last_mut()
        {
            m.text.push('\n');
            m.text.push_str(line);
            continue;
        }
        let (at, rest) = match place {
            Some((p, rest)) => (Some(p), rest),
            None => (None, line),
        };
        let error =
            line.starts_with("error:") || (at.is_some() && (rest.starts_with("error:") || rest.starts_with("error(")));
        let rest = match rest.split_once(": ") {
            Some((kind, rest)) if kind.starts_with("error") || kind == "warning" || kind == "info" => rest,
            _ => rest,
        };
        out.push(Message { at, error, text: rest.to_owned() });
    }
    out
}
/// `File.lean:3:8: rest`
fn located(s: &str) -> Option<(Place, &str)> {
    let end = s.find(".lean:")? + 5;
    let mut rest = s[end + 1..].splitn(3, ':');
    let (line, column, rest) = (rest.next()?, rest.next()?, rest.next()?);
    column.parse::<u32>().ok()?;
    Some((Place { path: s[..end].to_owned(), line: Some(line.parse().ok()?) }, rest.trim_start()))
}
