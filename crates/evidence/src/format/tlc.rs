//! TLC, the TLA+ model checker. Each property named in the configuration is one result, because one
//! run answers for all of them. TLC stops at the first that fails, and the others are then open.

use super::*;

/// What a configuration asks TLC to check, and within which bounds.
#[derive(Default)]
struct Asked {
    invariants: Vec<String>,
    properties: Vec<String>,
    constants: Vec<String>,
    /// `CHECK_DEADLOCK FALSE`
    deadlock_ignored: bool,
    constraint: Vec<String>,
}

const WORDS: [&str; 18] = [
    "SPECIFICATION",
    "INVARIANT",
    "INVARIANTS",
    "PROPERTY",
    "PROPERTIES",
    "CONSTANT",
    "CONSTANTS",
    "CONSTRAINT",
    "CONSTRAINTS",
    "ACTION_CONSTRAINT",
    "ACTION_CONSTRAINTS",
    "SYMMETRY",
    "VIEW",
    "CHECK_DEADLOCK",
    "INIT",
    "NEXT",
    "ALIAS",
    "POSTCONDITION",
];

fn asked(cfg: &str) -> Asked {
    let mut a = Asked::default();
    let mut word = "";
    for line in cfg.lines() {
        let line = line.split("\\*").next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let first = line.split_whitespace().next().unwrap_or_default();
        let rest = match WORDS.iter().find(|w| **w == first) {
            Some(w) => {
                word = w;
                line[first.len()..].trim()
            }
            None => line,
        };
        let names = || rest.split_whitespace().map(str::to_owned);
        match word {
            "INVARIANT" | "INVARIANTS" => a.invariants.extend(names()),
            "PROPERTY" | "PROPERTIES" => a.properties.extend(names()),
            "CONSTANT" | "CONSTANTS" if !rest.is_empty() => {
                // `w1 = w1` only gives a name to something.
                if rest.split_once('=').is_none_or(|(a, b)| a.trim() != b.trim()) {
                    a.constants.push(rest.split_whitespace().collect::<Vec<_>>().join(" "));
                }
            }
            "CONSTRAINT" | "CONSTRAINTS" | "ACTION_CONSTRAINT" | "ACTION_CONSTRAINTS" => a.constraint.extend(names()),
            "CHECK_DEADLOCK" => a.deadlock_ignored = rest == "FALSE",
            _ => {}
        }
    }
    a
}

pub fn read(s: &str, beside: &[Handed]) -> Result<Report, String> {
    let lines: Vec<&str> = s.lines().filter(|l| !l.starts_with("@!@!@")).collect();
    if !lines.iter().any(|l| l.starts_with("TLC2 Version")) {
        return Err("This is not what TLC prints.".into());
    }
    let cfg = beside.iter().find(|f| f.name.ends_with(".cfg")).map(|f| asked(&f.text()));
    let has_cfg = cfg.is_some();
    let cfg = cfg.unwrap_or_default();
    let module = lines.iter().rev().find_map(|l| l.strip_prefix("Semantic processing of module "));
    let module = module.unwrap_or("model").trim();
    let find = |from: &str, to: &str| lines.iter().find_map(|l| between(l, from, to));

    let counted = lines.iter().rev().find(|l| l.contains("distinct states found"));
    let states = counted.and_then(|l| number_before(l, "distinct states found"));
    let left = counted.and_then(|l| number_before(l, "states left on queue"));
    let simulated = lines.iter().any(|l| l.starts_with("Running Random Simulation"));
    let complete = lines.iter().any(|l| l.contains("Model checking completed. No error has been found."));
    let finished = lines.iter().any(|l| l.starts_with("Finished in"));

    let mut broken: Vec<&str> = Vec::new();
    broken.extend(find("Invariant ", " is violated"));
    broken.extend(find("Action property ", " is violated"));
    let deadlock = lines.iter().any(|l| l.contains("Deadlock reached"));
    let temporal = lines.iter().any(|l| l.contains("Temporal properties were violated"));
    let error = lines.iter().position(|l| {
        l.contains("rror: ")
            && !l.contains("The behavior up to")
            && !l.contains("counter-example")
            && !l.contains("No error")
    });

    let mut names: Vec<String> = cfg.invariants.iter().chain(&cfg.properties).cloned().collect();
    if deadlock || (has_cfg && !cfg.deadlock_ignored) {
        names.push("no deadlock".into());
    }
    if names.is_empty() || !has_cfg {
        for b in &broken {
            if !names.iter().any(|n| n == b) {
                names.push((*b).to_owned());
            }
        }
    }
    // TLC does not say which of several failed.
    let which_failed: Option<String> = if temporal {
        match cfg.properties.as_slice() {
            [one] => Some(one.clone()),
            _ => {
                names.push("temporal properties".into());
                Some("temporal properties".into())
            }
        }
    } else if deadlock {
        Some("no deadlock".into())
    } else {
        broken.first().map(|b| (*b).to_owned())
    };
    if names.is_empty() {
        names.push("specification".into());
    }

    let trace = trace(&lines, temporal);
    let mut items = Vec::new();
    for name in names {
        let mut i = Item::new(format!("{module}.{name}"), Kind::ModelChecker, Ended::Undecided);
        i.states = states;
        i.limits.clone_from(&cfg.constants);
        i.limits.extend(cfg.constraint.iter().map(|c| format!("Only states that satisfy {c}")));
        if which_failed.as_deref() == Some(name.as_str()) {
            i.ended = Ended::Failed;
            i.why = Some(match () {
                () if deadlock => "The model can reach a state from which nothing can happen.".into(),
                () if temporal => "There is a behavior in which it never comes true.".into(),
                () => format!("{name} does not hold in every state that can be reached."),
            });
            i.counterexample.clone_from(&trace);
        } else if which_failed.is_some() {
            i.why = Some("TLC stopped at another property that failed.".into());
        } else if let Some(e) = error {
            i.why = Some(short(lines[e].split_once("rror: ").map_or("", |l| l.1), 500));
        } else if complete && finished && left == Some(0) && !simulated {
            i.ended = Ended::Passed;
        } else if simulated && finished {
            i.ended = Ended::Passed;
            i.partial = true;
            i.generated = Some("Random behaviors of the model".into());
            i.cases = lines.iter().rev().find_map(|l| number(l.strip_prefix("Progress: ")?));
            i.states = None;
        } else {
            i.why = Some("The output ends before TLC had finished.".into());
        }
        if simulated {
            i.seed = find("with seed ", " ").map(str::to_owned);
        }
        items.push(i);
    }
    let version = find("TLC2 Version ", " (").map(str::to_owned);
    Ok(Report { version, ..Report::of("TLC", items) })
}

/// The states that lead to the failure, with what changed in each.
fn trace(lines: &[&str], temporal: bool) -> Option<Counterexample> {
    let mut found = Counterexample::default();
    let mut before: Vec<(String, String)> = Vec::new();
    let mut n = 0;
    while n < lines.len() {
        let line = lines[n].strip_prefix("State ").unwrap_or(lines[n]);
        let head = line.split_once(": ").and_then(|(k, a)| Some((k.parse::<usize>().ok()?, a)));
        n += 1;
        if let Some(back) = lines[n - 1].strip_prefix("Back to state ").and_then(number) {
            found.repeats_from = usize::try_from(back).ok().and_then(|b| b.checked_sub(1));
            continue;
        }
        if line.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(": Stuttering") {
            // Nothing happens any more, which is one way of never getting there.
            found.repeats_from = found.steps.len().checked_sub(1);
            continue;
        }
        let Some((_, action)) = head.filter(|(k, a)| *k == found.steps.len() + 1 && a.starts_with('<')) else {
            continue;
        };
        let mut now: Vec<(String, String)> = Vec::new();
        while n < lines.len() && !lines[n].trim().is_empty() {
            let l = lines[n];
            let var = l.trim_start_matches("/\\ ");
            match var.split_once(" = ") {
                Some((name, value)) if l.starts_with("/\\ ") || now.is_empty() => now.push((name.into(), value.into())),
                _ => {
                    if let Some(last) = now.last_mut() {
                        last.1.push(' ');
                        last.1.push_str(l.trim());
                    }
                }
            }
            n += 1;
        }
        let was = |name: &str| before.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
        let changes = now.iter().filter(|(k, v)| was(k).as_ref() != Some(v)).map(|(k, v)| Changed {
            name: k.clone(),
            before: was(k),
            after: v.clone(),
        });
        let changes = changes.collect();
        let action = action.trim_matches(['<', '>']);
        let action =
            if action == "Initial predicate" { "Start" } else { action.split(" line ").next().unwrap_or(action) };
        found.steps.push(Step { action: action.to_owned(), changes });
        before = now;
    }
    if !temporal {
        found.broke_at = found.steps.len().checked_sub(1);
    }
    (!found.steps.is_empty()).then_some(found)
}
