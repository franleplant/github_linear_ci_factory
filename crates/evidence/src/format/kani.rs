//! Kani, which checks Rust code for all inputs within bounds.

use super::*;

pub fn read(s: &str) -> Result<Report, String> {
    let mut parts = s.split("Checking harness ");
    let head = parts.next().unwrap_or_default();
    let mut items: Vec<Item> = parts.map(harness).collect();
    if items.is_empty() {
        if !head.contains("Kani Rust Verifier") {
            return Err("This is not what Kani prints.".into());
        }
        let why = s.lines().find(|l| l.starts_with("error")).unwrap_or("Kani checked nothing.");
        items.push(Item::undecided("compile", Kind::ModelChecker, short(why, 500)));
    }
    let version = head.lines().find_map(|l| l.strip_prefix("Kani Rust Verifier ")).and_then(|l| l.split(' ').next());
    Ok(Report { version: version.map(str::to_owned), ..Report::of("Kani", items) })
}

fn harness(s: &str) -> Item {
    let name = s.lines().next().unwrap_or_default().trim_end_matches('.').trim();
    let mut i = Item::new(name, Kind::ModelChecker, Ended::Undecided);
    let checks = s.lines().find(|l| l.starts_with(" ** ") && l.contains(" failed") && l.contains(" of "));
    i.cases = checks.and_then(|l| number(l.split_once(" of ")?.1));
    if let Some(n) = i.cases {
        i.limits.push(format!("All inputs that the harness allows, for {n} conditions in the code it reaches."));
    }
    let failed: Vec<&str> = s.lines().filter_map(|l| l.strip_prefix("Failed Checks: ")).collect();
    let (short_of, real): (Vec<&str>, Vec<&str>) = failed
        .iter()
        .partition(|f| f.starts_with("unwinding assertion") || f.contains("is not currently supported by Kani"));
    let verdict = s.lines().find_map(|l| l.strip_prefix("VERIFICATION:- "));
    // Every cover property has to be reached, or the assumptions can leave nothing to check.
    let covers = s.lines().find(|l| l.contains("cover properties satisfied"));
    let missed = covers.is_some_and(|l| {
        let l = l.trim_start_matches(" ** ");
        number(l) != l.split_once(" of ").and_then(|l| number(l.1))
    });
    match verdict {
        Some(v) if v.starts_with("SUCCESSFUL") && missed => {
            i.why =
                Some("A situation that it should have reached cannot happen, so it may have checked nothing.".into());
        }
        Some(v) if v.starts_with("SUCCESSFUL") => i.ended = Ended::Passed,
        Some(_) if real.is_empty() && !short_of.is_empty() => {
            i.why = Some(format!("Its limits were too small to see every case: {}.", short_of.join(", ")));
        }
        Some(_) => {
            i.ended = Ended::Failed;
            i.why = Some(short(&real.iter().map(|f| f.trim_matches('"')).collect::<Vec<_>>().join(", "), 1000));
        }
        None => i.why = Some("The output ends before Kani had finished with this.".into()),
    }
    let mut place = s.lines().filter_map(|l| {
        let l = l.trim_start().strip_prefix("File: \"")?;
        let (path, rest) = l.split_once('"')?;
        Some(Place {
            path: path.to_owned(),
            line: number(between(rest, "line ", ",")?).and_then(|n| u32::try_from(n).ok()),
        })
    });
    i.place = place.next();
    if let Some(test) = between(s, "```\n", "\n```") {
        i.counterexample = Some(playback(test));
    }
    i
}

/// The test Kani writes for a failing case. It gives each value in a comment, in the order that
/// the harness asks for them.
fn playback(test: &str) -> Counterexample {
    let values = test.lines().filter_map(|l| l.trim().strip_prefix("// "));
    let values = values.enumerate().map(|(n, v)| (format!("value {}", n + 1), v.to_owned())).collect();
    Counterexample { replay: Some(test.to_owned()), ..Counterexample::of_values(values) }
}
