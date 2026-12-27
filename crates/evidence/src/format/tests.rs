//! Test runners, and the property testing tools whose words appear in a test's output.

use super::*;
use base64::Engine as _;
use std::collections::BTreeMap;

pub(super) const OUTSIDE: &str =
    "Something failed outside of any test in this file, so a pass in it cannot be relied on.";

pub(super) fn skipped(name: String, why: &str) -> Item {
    let what = if why.trim().is_empty() {
        "This test is skipped.".into()
    } else {
        format!("This test is skipped: {}", short(why, 300))
    };
    let mut i = Item::undecided(name, Kind::Test, "It did not run.");
    i.assumes.push(Assumption { kind: Assumed::DisabledCheck, what });
    i
}

// JUnit -------------------------------------------------------------------------------------------

pub fn junit(s: &str) -> Result<Report, String> {
    let d = xml::parse(s)?;
    let root = d.root_element();
    if !root.tag_name().name().starts_with("testsuite") {
        return Err("This is not a JUnit report.".into());
    }
    let statistics: BTreeMap<String, String> = xml::named(root, "property")
        .filter_map(|p| {
            let name = p.attribute("name")?.strip_prefix("hypothesis-statistics-")?;
            let text = base64::engine::general_purpose::STANDARD.decode(p.attribute("value")?).ok()?;
            Some((name.rsplit("::").next()?.to_owned(), String::from_utf8_lossy(&text).into_owned()))
        })
        .collect();
    let mut items = Vec::new();
    // Files or suites in which something failed that belongs to no test.
    let mut outside = false;
    for case in xml::named(root, "testcase") {
        let name = case.attribute("name").unwrap_or_default();
        let class = case.attribute("classname").filter(|c| !c.is_empty() && *c != "test");
        let full = class.map_or_else(|| name.to_owned(), |c| format!("{c}::{name}"));
        let full = short(full.lines().next().unwrap_or_default(), 500);
        let part = |n: &str| case.children().find(|c| c.tag_name().name() == n);
        let mut i = if let Some(k) = part("skipped") {
            skipped(full, k.attribute("message").unwrap_or_default())
        } else if let Some(f) = part("failure").or_else(|| part("error")) {
            let mut i = Item::new(full, Kind::Test, Ended::Failed);
            let message = f.attribute("message").unwrap_or_default();
            let all = format!("{message}\n{}", xml::text(f));
            i.why = Some(short(all.trim(), 2000));
            property(&mut i, &all);
            i
        } else {
            Item::new(full, Kind::Test, Ended::Passed)
        };
        let is_file = [".js", ".mjs", ".cjs", ".ts", ".mts", ".tsx", ".jsx"].iter().any(|e| name.ends_with(e));
        if i.ended == Ended::Failed && (is_file || class.is_some_and(|c| c.contains("unhandled errors"))) {
            outside = true;
        }
        if let Some(s) = statistics.get(name) {
            hypothesis(&mut i, s);
        }
        let printed: String = ["system-out", "system-err"].iter().filter_map(|n| part(n)).map(xml::text).collect();
        property(&mut i, &printed);
        i.place = case
            .attribute("file")
            .map(|f| Place { path: f.to_owned(), line: case.attribute("line").and_then(|l| l.parse().ok()) });
        items.push(i);
    }
    if outside {
        items.iter_mut().for_each(|i| i.doubt(OUTSIDE));
    }
    // The root counts for everything in it, and otherwise its suites do.
    let count = |n: roxmltree::Node| n.attribute("tests").and_then(|t| t.parse::<usize>().ok());
    let said = count(root).or_else(|| {
        let suites: Vec<_> = root.children().filter(roxmltree::Node::is_element).filter_map(count).collect();
        (!suites.is_empty()).then(|| suites.iter().sum())
    });
    if said.is_some_and(|n| n > items.len()) {
        items.push(Item::undecided("missing tests", Kind::Test, "The report counts more tests than it lists."));
    }
    Ok(Report::of("JUnit", items))
}

// cargo test --------------------------------------------------------------------------------------

pub fn cargo(s: &str) -> Result<Report, String> {
    let mut items: Vec<Item> = Vec::new();
    let mut program = String::new();
    // How many the program said it would run, and how many came.
    let (mut said, mut came) = (0, 0);
    let mut unfinished = 0;
    for l in s.lines() {
        let t = l.trim();
        if let Some(r) = t.strip_prefix("Running ") {
            let file = r.rsplit_once('(').map_or(r, |x| x.1).trim_end_matches(')');
            let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
            program = file.rsplit_once('-').map_or(file, |x| x.0).to_owned();
        } else if let Some(r) = t.strip_prefix("Doc-tests ") {
            program = r.to_owned();
        } else if let Some(n) = l.strip_prefix("running ").filter(|l| l.ends_with(" tests") || l.ends_with(" test")) {
            unfinished += said - came;
            (said, came) = (number(n).unwrap_or(0), 0);
        } else if let Some(r) = l.strip_prefix("test result: ") {
            if came == 0 && said > 0 {
                // With `--quiet` there is only this.
                let mut i = Item::new(format!("{program} tests"), Kind::Test, Ended::Passed);
                i.cases = number_before(r, " passed");
                if !r.starts_with("ok") {
                    i.ended = Ended::Failed;
                    i.why = Some(short(r, 300));
                }
                items.push(i);
            }
            (said, came) = (0, 0);
        } else if let Some((name, end)) = l.strip_prefix("test ").and_then(|l| l.rsplit_once(" ... ")) {
            let name = name.trim_end_matches(" - should panic");
            let name = if program.is_empty() { name.to_owned() } else { format!("{program}::{name}") };
            came += 1;
            items.push(match end {
                "ok" => Item::new(name, Kind::Test, Ended::Passed),
                "FAILED" => Item::new(name, Kind::Test, Ended::Failed),
                e if e.starts_with("ignored") => {
                    skipped(name, e.trim_start_matches("ignored").trim_start_matches(", "))
                }
                _ => Item::undecided(name, Kind::Test, "Its result is not in the output."),
            });
        }
    }
    if items.is_empty() {
        let why = s.lines().find(|l| l.starts_with("error")).unwrap_or("This has no test results of cargo in it.");
        return Err(short(why, 500));
    }
    unfinished += said - came;
    if unfinished > 0 {
        let why = format!("{unfinished} more tests were to run, and their results are not in the output.");
        items.push(Item::undecided("missing tests", Kind::Test, why));
    }
    // What failed tests printed comes after all the results.
    for part in s.split("\n---- ").skip(1) {
        let Some((name, output)) = part.split_once(" stdout ----") else { continue };
        let output = output.split("\nfailures:").next().unwrap_or_default();
        let end = format!("::{name}");
        for i in items.iter_mut().filter(|i| i.ended == Ended::Failed && (i.name == name || i.name.ends_with(&end))) {
            i.why = Some(short(output, 2000));
            property(i, output);
        }
    }
    Ok(Report::of("cargo test", items))
}

// go test -json -----------------------------------------------------------------------------------

#[derive(Default)]
struct Ran {
    end: Option<String>,
    output: String,
}

pub fn go(s: &str) -> Result<Report, String> {
    let mut tests: BTreeMap<(String, Option<String>), Ran> = BTreeMap::new();
    for l in s.lines().filter(|l| l.starts_with('{')) {
        // A line that is cut off is the last one, and its test then has no result.
        let Ok(v) = serde_json::from_str::<serde_json::Value>(l) else { continue };
        let Some(package) = v["Package"].as_str() else { continue };
        let of = tests.entry((package.to_owned(), v["Test"].as_str().map(str::to_owned))).or_default();
        match v["Action"].as_str() {
            Some("output") if of.output.len() < 1 << 20 => of.output.push_str(v["Output"].as_str().unwrap_or_default()),
            Some(a @ ("pass" | "fail" | "skip")) => of.end = Some(a.to_owned()),
            _ => {}
        }
    }
    if tests.is_empty() {
        return Err("This is not what go test -json prints.".into());
    }
    let mut items = Vec::new();
    for ((package, test), r) in &tests {
        let Some(test) = test else {
            // A package that fails without a failing test did not build, or stopped early.
            let some = tests.iter().any(|((p, t), r)| p == package && t.is_some() && r.end.as_deref() == Some("fail"));
            if r.end.is_none() || (r.end.as_deref() == Some("fail") && !some) {
                items.push(Item::undecided(package.clone(), Kind::Test, short(&r.output, 1000)));
            }
            continue;
        };
        let name = format!("{package}.{test}");
        let said: String = r
            .output
            .lines()
            .filter(|l| !l.starts_with("=== ") && !l.trim_start().starts_with("--- "))
            .map(|l| format!("{l}\n"))
            .collect();
        let mut i = match r.end.as_deref() {
            Some("pass") => Item::new(name, Kind::Test, Ended::Passed),
            Some("fail") => Item { why: Some(short(&said, 2000)), ..Item::new(name, Kind::Test, Ended::Failed) },
            Some("skip") => skipped(name, said.trim().split_once(": ").map_or("", |s| s.1)),
            _ => Item::undecided(name, Kind::Test, "It had not finished when the output ended."),
        };
        property(&mut i, &said);
        items.push(i);
    }
    Ok(Report::of("go test", items))
}

// Property testing --------------------------------------------------------------------------------

fn is(i: &mut Item, tool: &str) {
    i.kind = Kind::PropertyTest;
    i.generated = Some(format!("Random cases, by {tool}"));
}

/// How many cases Hypothesis tried: `- 100 passing, 0 failing, and 17 invalid test cases`.
fn hypothesis(i: &mut Item, statistics: &str) {
    is(i, "Hypothesis");
    let tried = statistics.lines().filter(|l| l.contains(" passing"));
    i.cases = Some(
        tried.map(|l| number_before(l, " passing").unwrap_or(0) + number_before(l, " failing").unwrap_or(0)).sum(),
    );
}

pub(super) fn property(i: &mut Item, s: &str) {
    let mut values = Vec::new();
    // What to write in the source so that this case is tried every time, where a tool has a way.
    let mut stays = None;
    if let Some(at) = s.find("minimal failing input: ") {
        is(i, "proptest");
        let rest = &s[at + "minimal failing input: ".len()..];
        let end = rest.find("\n\tsuccesses: ").unwrap_or(rest.len());
        values = pairs(&rest[..end]);
        i.cases = between(rest, "successes: ", "\n").and_then(number).map(|n| n + 1);
        // proptest only says this when it finds a case, and not when it repeats a kept one.
        let kept = between(s, "Saving this and future failures in ", "\n");
        let line = s.lines().map(str::trim).find_map(|l| l.strip_prefix("cc ")).filter(|c| plain(c));
        if let (Some(file), Some(line)) = (kept, line) {
            // Its folder is one of the machine that ran it.
            let from = file.rfind("proptest-regressions/").or_else(|| file.rfind('/').map(|n| n + 1)).unwrap_or(0);
            stays = Some(format!("# In {}, which is kept with the code:\ncc {line}", &file[from..]));
        }
    } else if let Some(rest) = s.split_once("[quickcheck] TEST FAILED. Arguments: (").map(|x| x.1) {
        is(i, "quickcheck");
        let line = rest.lines().next().unwrap_or(rest);
        values = numbered(line.rsplit_once(')').map_or(line, |x| x.0));
    } else if let Some(rest) =
        ["Failing test case: ", "Falsifying example: "].iter().find_map(|w| s.split_once(w)).map(|x| x.1)
    {
        is(i, "Hypothesis");
        // Each value is on a line of its own, and pytest puts an E before it.
        let mut depth = 0_i32;
        let mut call = String::new();
        for c in rest.lines().map(|l| l.strip_prefix("E ").unwrap_or(l).trim()).flat_map(|l| l.chars().chain([' '])) {
            depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
            call.push(c);
            if depth == 0 && c == ')' {
                break;
            }
        }
        let inside = call.split_once('(').map_or("", |x| x.1).trim_end_matches(')').trim().trim_end_matches(',');
        values = split(inside)
            .iter()
            .filter_map(|p| p.split_once('='))
            .map(|(k, v)| (k.trim().into(), v.trim().into()))
            .collect();
        stays = Some(format!("# from hypothesis import example\n# Above the test, beside @given:\n@example({inside})"));
    } else if s.contains("Property failed after ") {
        is(i, "fast-check");
        i.cases = between(s, "Property failed after ", " tests").and_then(number);
        i.seed = between(s, "seed: ", ",").map(str::to_owned);
        if let Some(rest) = s.split_once("Counterexample: [").map(|x| x.1) {
            let case = &rest[..closing(rest)];
            values = numbered(case);
            stays = Some(format!("// As the second argument of fc.assert:\n{{ examples: [[{case}]] }}"));
        }
    } else if s.contains("[rapid] failed after ") {
        is(i, "rapid");
        i.cases = between(s, "[rapid] failed after ", " test").and_then(number);
        i.seed = between(s, "-rapid.seed=", ")").map(str::to_owned);
        values = s
            .lines()
            .filter_map(|l| l.split_once("[rapid] draw ")?.1.split_once(": "))
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        // rapid tries the files in this folder first, every time.
        let kept = between(s, "-rapid.failfile=\"", "\"").and_then(|f| f.rsplit_once('/')).map(|x| x.0);
        if let (Some(seed), Some(test), Some(folder)) = (&i.seed, between(s, "specify -run=\"", "\""), kept) {
            // Someone will paste this into a terminal, and a test can print anything.
            if [seed, test, folder].iter().all(|x| plain(x)) {
                stays = Some(format!(
                    "go test -run '^{test}$' -rapid.seed={seed}\n# This writes the case to a file. Keep it with the code:\ngit add {folder}"
                ));
            }
        }
    } else if let Some(rest) = s.split_once("[rapid] OK, passed ").map(|x| x.1) {
        is(i, "rapid");
        i.cases = number(rest);
    } else if s.contains("|--------------------jqwik--------------------") {
        is(i, "jqwik");
        let row = |name: &str| {
            s.lines().find_map(|l| {
                Some(l.trim().strip_prefix(name)?.trim_start().strip_prefix('=')?.split('|').next()?.trim())
            })
        };
        i.cases = row("tries").and_then(number);
        i.seed = row("seed").map(str::to_owned);
        let sample = s.split_once("Shrunk Sample").or_else(|| s.split_once("\nSample"));
        if let Some((_, rest)) = sample {
            values = rest
                .lines()
                .skip(2)
                .map_while(|l| l.trim().split_once(": "))
                .map(|(k, v)| (k.into(), v.into()))
                .collect();
        }
    } else if let Some(rest) = s.split_once("Found a counter-example!").map(|x| x.1) {
        is(i, "Plausible");
        values = rest
            .lines()
            .skip(1)
            .map_while(|l| l.trim().split_once(" := "))
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
    }
    if !values.is_empty() && i.ended == Ended::Failed {
        i.counterexample = Some(Counterexample { replay: stays, ..Counterexample::of_values(values) });
    }
}

/// Only what cannot mean anything else to a terminal.
fn plain(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || "_-./".contains(c))
}

/// Splits at commas that are not inside brackets or quotes.
fn split(s: &str) -> Vec<&str> {
    let (mut out, mut depth, mut from, mut quoted) = (Vec::new(), 0_i32, 0, None);
    let mut escaped = false;
    for (at, c) in s.char_indices() {
        match (quoted, c) {
            _ if escaped => escaped = false,
            (Some(_), '\\') => escaped = true,
            (Some(q), c) if c == q => quoted = None,
            (Some(_), _) => {}
            (None, '"') => quoted = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(s[from..at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    out.push(s[from..].trim());
    out.retain(|p| !p.is_empty());
    out
}
/// Where the bracket that is already open closes.
fn closing(s: &str) -> usize {
    let (mut depth, mut quoted, mut escaped) = (0_i32, false, false);
    for (at, c) in s.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '(' | '[' | '{' if !quoted => depth += 1,
            ')' | ']' | '}' if !quoted && depth == 0 => return at,
            ')' | ']' | '}' if !quoted => depth -= 1,
            _ => {}
        }
    }
    s.len()
}
fn numbered(s: &str) -> Vec<(String, String)> {
    split(s).iter().enumerate().map(|(n, v)| (format!("value {}", n + 1), (*v).to_owned())).collect()
}
/// `p = [], d = 1`
fn pairs(s: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for p in split(s) {
        match p.split_once(" = ") {
            Some((k, v)) => out.push((k.to_owned(), v.to_owned())),
            None => out.push((format!("value {}", out.len() + 1), p.to_owned())),
        }
    }
    out
}
