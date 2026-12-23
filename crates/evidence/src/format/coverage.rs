//! Which lines ran. It supports no claim by itself. It says which evidence touches which code.

use super::*;
use std::collections::BTreeMap;

/// Path and test, then line and how often it ran.
type Lines = BTreeMap<(String, Option<String>), BTreeMap<u32, u64>>;

fn report(tool: &str, lines: Lines, whole: bool) -> Report {
    let (mut all, mut ran) = (0, 0);
    let mut covered = Vec::new();
    for ((path, test), lines) in lines {
        all += lines.len() as u64;
        ran += lines.values().filter(|n| **n > 0).count() as u64;
        let of = |hit: bool| stretches_of(lines.iter().filter(|(_, n)| (**n > 0) == hit).map(|(l, _)| *l), &lines);
        covered.push(Covered { path, test, ran: of(true), not_run: of(false) });
    }
    let mut i = Item::new("lines that ran", Kind::Coverage, Ended::Passed);
    i.cases = Some(all);
    i.statement = Some(format!("{ran} of {all} lines that can run did."));
    if !whole {
        i.doubt("The output is cut off.");
    }
    Report { covered, ..Report::of(tool, vec![i]) }
}
/// Lines that nothing says anything about, such as blank ones, do not end a stretch.
fn stretches_of(some: impl Iterator<Item = u32>, known: &BTreeMap<u32, u64>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for l in some {
        match out.last_mut() {
            Some((_, to)) if known.range(*to + 1..l).next().is_none() => *to = l,
            _ => out.push((l, l)),
        }
    }
    out
}

/// A path as it is in the repository, as far as the file says.
fn path(p: &str) -> String {
    p.trim_start_matches("./").replace('\\', "/")
}

pub fn lcov(s: &str) -> Result<Report, String> {
    let mut lines = Lines::new();
    let (mut test, mut file) = (None, None);
    let mut open = false;
    for l in s.lines() {
        if let Some(t) = l.strip_prefix("TN:") {
            test = Some(t.trim().to_owned()).filter(|t| !t.is_empty());
        } else if let Some(f) = l.strip_prefix("SF:") {
            file = Some(path(f.trim()));
            open = true;
        } else if let Some(d) = l.strip_prefix("DA:") {
            let mut d = d.split(',');
            let line = d.next().and_then(|n| n.trim().parse::<u32>().ok());
            let hits = d.next().and_then(|n| n.trim().parse::<u64>().ok());
            if let (Some(f), Some(line), Some(hits)) = (&file, line, hits) {
                *lines.entry((f.clone(), test.clone())).or_default().entry(line).or_default() += hits;
            }
        } else if l == "end_of_record" {
            open = false;
        }
    }
    if lines.is_empty() {
        Err("This has no lines in the LCOV format.".into())
    } else {
        Ok(report("LCOV", lines, !open))
    }
}

pub fn cobertura(s: &str) -> Result<Report, String> {
    let d = xml::parse(s)?;
    let mut lines = Lines::new();
    for class in xml::named(d.root(), "class") {
        let file = class.attribute("filename").unwrap_or_default();
        let of = lines.entry((path(file), None)).or_default();
        for l in xml::named(class, "line") {
            let n = |a| l.attribute(a).and_then(|v| v.parse::<u64>().ok());
            if let (Some(line), Some(hits)) = (n("number").and_then(|n| u32::try_from(n).ok()), n("hits")) {
                *of.entry(line).or_default() += hits;
            }
        }
    }
    lines.retain(|_, l| !l.is_empty());
    if lines.is_empty() { Err("This is not a Cobertura report.".into()) } else { Ok(report("Cobertura", lines, true)) }
}

/// `module/path/file.go:3.20,5.2 1 1`
pub fn go(s: &str) -> Result<Report, String> {
    if !s.starts_with("mode: ") {
        return Err("This is not a Go coverage profile.".into());
    }
    let mut lines = Lines::new();
    let mut whole = true;
    for l in s.lines().skip(1).filter(|l| !l.trim().is_empty()) {
        let Some((file, from, to, hits)) = go_block(l) else {
            whole = false;
            continue;
        };
        let of = lines.entry((path(file), None)).or_default();
        for line in from..=to.min(from.saturating_add(100_000)) {
            *of.entry(line).or_default() += hits;
        }
    }
    if lines.is_empty() { Err("Nothing in this profile ran.".into()) } else { Ok(report("Go coverage", lines, whole)) }
}
fn go_block(l: &str) -> Option<(&str, u32, u32, u64)> {
    let (file, rest) = l.rsplit_once(':')?;
    let mut words = rest.split(' ');
    let (from, to) = words.next()?.split_once(',')?;
    let line = |s: &str| s.split_once('.')?.0.parse::<u32>().ok();
    let _statements = words.next()?;
    Some((file, line(from)?, line(to)?, words.next()?.trim().parse().ok()?))
}
