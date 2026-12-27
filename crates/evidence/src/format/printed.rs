//! What the usual test programs print, for repositories that keep no report of their tests (EV-19).
//!
//! Nothing here guesses. A program is only recognized by how it ends, because output that stops early
//! could have gone on to say that something failed. Where a program names whole files and not each
//! test, so does the result, and it says so.

use super::tests::{cargo, property, skipped};
use super::*;
use std::collections::BTreeMap;

/// The name of a result that stands for everything a program ran.
const ALL: &str = "all tests";

/// What each test program said in the log of a step.
pub fn read(log: &str, exit: Exit) -> Vec<Report> {
    let s = plain(log).replace('\r', "");
    let all = [
        cargo_test(&s),
        go(&s),
        pytest(&s),
        unittest(&s),
        node(&s),
        vitest(&s),
        jest(&s),
        mocha(&s),
        playwright(&s),
        rspec(&s),
    ];
    let mut found: Vec<Report> = all.into_iter().flatten().filter(|r| !r.items.is_empty()).collect();
    // What failed in one of them says why the command did.
    let explained = found.iter().flat_map(|r| &r.items).any(|i| i.ended != Ended::Passed);
    if !explained {
        found.iter_mut().for_each(|r| doubt_all(r, exit));
    }
    found
}

/// Whether this stands for tests that are not named, and one that is named does not say already why
/// it failed. `all` is what came with it.
pub fn is_only_whole(i: &Item, all: &[Item]) -> bool {
    let whole = !i.limits.is_empty();
    let inside = |o: &Item| o.limits.is_empty() && (i.name == ALL || o.name.starts_with(&format!("{}::", i.name)));
    whole && !all.iter().any(|o| o.ended == Ended::Failed && inside(o))
}

/// Results in the order in which they came. Where one name comes twice, the worse one stays.
#[derive(Default)]
struct Found {
    items: Vec<Item>,
    at: BTreeMap<String, usize>,
}
impl Found {
    fn add(&mut self, i: Item) {
        if i.name.is_empty() {
            return;
        }
        let bad = |i: &Item| match i.ended {
            Ended::Failed => 2,
            Ended::Undecided => 1,
            Ended::Passed => 0,
        };
        match self.at.get(&i.name) {
            Some(n) if bad(&i) > bad(&self.items[*n]) => self.items[*n] = i,
            Some(_) => {}
            None => {
                self.at.insert(i.name.clone(), self.items.len());
                self.items.push(i);
            }
        }
    }
    fn test(&mut self, name: &str, ended: Option<Ended>, why: &str) {
        let name = short(name, 500);
        self.add(match ended {
            Some(e) => Item::new(name, Kind::Test, e),
            None => skipped(name, why),
        });
    }
    /// A file, or all there is, whose tests the program did not name.
    fn whole(&mut self, name: &str, failed: bool, cases: Option<u64>, how: &str) {
        if cases == Some(0) && !failed {
            return self.test(name, None, "");
        }
        let mut i = Item::new(short(name, 500), Kind::Test, if failed { Ended::Failed } else { Ended::Passed });
        i.cases = cases.filter(|n| *n > 0);
        i.limits.push(format!("The output does not name each test. {how}"));
        self.add(i);
    }
    /// What a failed test said. `fits` finds it by its name.
    fn why(&mut self, text: &str, fits: impl Fn(&str) -> bool) {
        if text.trim().is_empty() {
            return;
        }
        for i in self.items.iter_mut().filter(|i| i.ended == Ended::Failed && fits(&i.name)) {
            if i.why.is_none() {
                i.why = Some(short(text, 2000));
                property(i, text);
            }
        }
    }
    fn report(self, tool: &str) -> Option<Report> {
        (!self.items.is_empty()).then(|| Report::of(tool, self.items))
    }
}
fn indent(l: &str) -> usize {
    l.chars().take_while(|c| *c == ' ').count()
}
/// Names of groups, by how far each line stands in.
#[derive(Default)]
struct Groups(Vec<(usize, String)>);
impl Groups {
    fn open(&mut self, at: usize, name: &str) {
        self.0.retain(|(n, _)| *n < at);
        self.0.push((at, name.trim().to_owned()));
    }
    fn within(&self, at: usize, name: &str) -> String {
        let above = self.0.iter().filter(|(n, _)| *n < at).map(|(_, g)| g.as_str());
        above.chain([name.trim()]).collect::<Vec<_>>().join("::")
    }
    fn has(&self, at: usize, name: &str) -> bool {
        self.0.iter().any(|(n, g)| *n == at && g == name)
    }
}
/// A name without how long it took: `adds up (2 ms)`, `adds up 2ms`.
fn untimed(name: &str) -> &str {
    let n = name.trim();
    let time = |t: &str| {
        let t = t.trim().trim_end_matches(['m', 's', ' ']);
        !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.')
    };
    if let Some((before, _)) =
        n.strip_suffix(')').and_then(|n| n.rsplit_once(" (")).filter(|(_, t)| time(t) && t.ends_with('s'))
    {
        return before.trim_end();
    }
    n.rsplit_once(' ').filter(|(_, t)| t.ends_with('s') && time(t)).map_or(n, |x| x.0.trim_end())
}
fn is_script(path: &str) -> bool {
    [".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"].iter().any(|e| path.ends_with(e))
}

fn cargo_test(s: &str) -> Option<Report> {
    let starts = |w: &str| s.lines().any(|l| l.starts_with(w));
    (starts("running ") && starts("test result: ")).then(|| cargo(s).ok()).flatten()
}

fn go(s: &str) -> Option<Report> {
    let mut out = Found::default();
    // The tests of a package come before its line.
    let mut tests: Vec<(String, Option<Ended>, String)> = Vec::new();
    let mut said: BTreeMap<String, String> = BTreeMap::new();
    let mut now = String::new();
    for l in s.lines() {
        let t = l.trim_start();
        let mark = ["=== RUN ", "=== CONT ", "=== NAME ", "=== PAUSE "].iter().find_map(|m| l.strip_prefix(m));
        if let Some(name) = mark {
            now = name.trim().to_owned();
            continue;
        }
        let ends = [("--- PASS: ", Some(Ended::Passed)), ("--- FAIL: ", Some(Ended::Failed)), ("--- SKIP: ", None)];
        if let Some((name, ended)) = ends.iter().find_map(|(m, e)| Some((t.strip_prefix(m)?, *e))) {
            now = untimed(name).to_owned();
            tests.push((now.clone(), ended, String::new()));
            continue;
        }
        let of = |w: &str| l.strip_prefix(w)?.split('\t').next().filter(|p| !p.trim().is_empty() && !p.contains(' '));
        let passed = of("ok  \t");
        let failed = l.strip_prefix("FAIL\t").map(|r| r.split(['\t', ' ']).next().unwrap_or(r));
        if let Some(package) = passed.or(failed) {
            let some_failed = tests.iter().any(|t| t.1 == Some(Ended::Failed));
            let named = !tests.is_empty();
            for (name, ended, _) in std::mem::take(&mut tests) {
                let why = said.get(&name).map_or("", String::as_str);
                let full = format!("{package}.{name}");
                out.test(&full, ended, why.trim().split_once(": ").map_or("", |w| w.1));
                out.why(why, |n| n == full);
            }
            if passed.is_some() && !named && !l.contains("[no tests to run]") {
                out.whole(package, false, None, "Run go test with -v to see each.");
            } else if failed.is_some() && !some_failed {
                out.add(Item::undecided(
                    package,
                    Kind::Test,
                    "It failed, and no test of it did. Perhaps it did not build.",
                ));
            }
            said.clear();
            now.clear();
        } else if !now.is_empty() && l != "FAIL" && l != "PASS" {
            let text = said.entry(now.clone()).or_default();
            if text.len() < 1 << 16 {
                text.push_str(t);
                text.push('\n');
            }
        }
    }
    out.report("go test")
}

/// The numbers at the end of a pytest run: `1 failed, 4 passed in 0.04s`.
fn pytest_end(l: &str) -> Option<(u64, u64)> {
    let l = l.trim_matches(['=', ' ']);
    let (counts, _) = l.rsplit_once(" in ").filter(|(_, t)| t.starts_with(|c: char| c.is_ascii_digit()))?;
    let (mut passed, mut failed) = (0, 0);
    for part in counts.split(", ") {
        let (n, what) = part.split_once(' ')?;
        let n: u64 = n.parse().ok()?;
        match what {
            "passed" => passed += n,
            "failed" | "error" | "errors" => failed += n,
            "skipped" | "xfailed" | "xpassed" | "deselected" | "warning" | "warnings" | "rerun" => {}
            _ => return None,
        }
    }
    Some((passed, failed))
}
fn pytest(s: &str) -> Option<Report> {
    let ends: Vec<(u64, u64)> = s.lines().filter_map(pytest_end).collect();
    if ends.is_empty() {
        return None;
    }
    let mut out = Found::default();
    let mut files: Vec<(String, String)> = Vec::new();
    let mut named = false;
    // The text of each failure, below a line such as `____ TestCart.test_adds ____`.
    let mut whys: Vec<(String, String)> = Vec::new();
    for l in s.lines() {
        let line = l.trim_end();
        let line = line.strip_suffix("%]").and_then(|l| l.rsplit_once('[')).map_or(line, |x| x.0.trim_end());
        let first = line.split(' ').next().unwrap_or_default();
        let rest = line[first.len()..].trim();
        let dots = |t: &str| !t.is_empty() && t.chars().all(|c| ".FEsxX".contains(c));
        if let Some((name, ended)) = first.contains(".py::").then(|| verbose(line)).flatten() {
            named = true;
            out.test(name, ended.0, ended.1);
        } else if first.ends_with(".py") && dots(rest) {
            files.push((first.to_owned(), rest.to_owned()));
        } else if l.ends_with("%]") && dots(line) {
            // Its results did not fit on one line. With `-q` there is no file.
            if let Some(f) = files.last_mut() {
                f.1.push_str(line);
            }
        } else if let Some(r) =
            l.strip_prefix("FAILED ").or_else(|| l.strip_prefix("ERROR ")).filter(|r| r.contains(".py"))
        {
            let (name, why) = r.split_once(" - ").unwrap_or((r, ""));
            out.test(name, Some(Ended::Failed), "");
            whys.push((name.replace("::", "."), why.to_owned()));
        } else if let Some(name) =
            l.strip_prefix("____").and_then(|l| l.strip_suffix("____")).map(|l| l.trim_matches(['_', ' ']))
        {
            whys.push((name.trim_start_matches("ERROR at setup of ").to_owned(), String::new()));
        } else if l.starts_with("====") {
            whys.push((String::new(), String::new()));
        } else if let Some((_, text)) = whys.last_mut().filter(|w| !w.0.is_empty() && w.1.len() < 1 << 16) {
            text.push_str(l);
            text.push('\n');
        }
    }
    let how = "Run pytest with -v to see each.";
    if !named {
        for (name, dots) in &files {
            let count = |of: &str| dots.chars().filter(|c| of.contains(*c)).count() as u64;
            out.whole(name, count("FE") > 0, Some(count(".X")), how);
        }
        if files.is_empty() {
            let (passed, failed) = ends.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            if passed + failed > 0 {
                out.whole(ALL, failed > 0, Some(passed), how);
            }
        }
    }
    for (name, text) in whys.iter().filter(|w| !w.0.is_empty() && !w.1.trim().is_empty()) {
        out.why(text, |n| n.replace("::", ".").ends_with(name.as_str()));
    }
    out.report("pytest")
}
/// `tests/test_cart.py::test_adds PASSED`, or skipped, with why.
fn verbose(l: &str) -> Option<(&str, (Option<Ended>, &str))> {
    let ends = [
        (" PASSED", Some(Ended::Passed)),
        (" XPASS", Some(Ended::Passed)),
        (" FAILED", Some(Ended::Failed)),
        (" ERROR", Some(Ended::Failed)),
        (" SKIPPED", None),
        (" XFAIL", None),
    ];
    ends.iter().find_map(|(word, ended)| {
        let (name, rest) = l.rsplit_once(word)?;
        let why = rest.trim().trim_matches(['(', ')']);
        let why = if *word == " XFAIL" && why.is_empty() { "it is expected to fail" } else { why };
        (rest.is_empty() || rest.starts_with(" (")).then_some((name, (*ended, why)))
    })
}

fn unittest(s: &str) -> Option<Report> {
    let mut lines = s.lines().peekable();
    let mut out = Found::default();
    let (mut ran, mut failed, mut ended) = (0, false, false);
    // `test_a (tests.test_cart.Cart.test_a)`, and before Python 3.11 without the last part.
    let named = |l: &str| {
        let (test, of) = l.trim().strip_suffix(')')?.split_once(" (")?;
        let plain = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || "_.".contains(c));
        (plain(test) && plain(of) && of.contains('.'))
            .then(|| if of.ends_with(&format!(".{test}")) { of.to_owned() } else { format!("{of}.{test}") })
    };
    let mut before: Option<String> = None;
    let mut why: Option<(String, String)> = None;
    while let Some(l) = lines.next() {
        if let Some((said, end)) = l.rsplit_once(" ... ")
            && let Some(name) = named(said).or_else(|| before.take())
        {
            match end {
                "ok" => out.test(&name, Some(Ended::Passed), ""),
                "FAIL" | "ERROR" => out.test(&name, Some(Ended::Failed), ""),
                "expected failure" => out.test(&name, None, end),
                e if e.starts_with("skipped") => {
                    out.test(&name, None, e.trim_start_matches("skipped ").trim_matches('\''))
                }
                _ => out.add(Item::undecided(name, Kind::Test, "Its result is not in the output.")),
            }
        } else if let Some(name) = l.strip_prefix("FAIL: ").or_else(|| l.strip_prefix("ERROR: ")).and_then(named) {
            out.test(&name, Some(Ended::Failed), "");
            why = Some((name, String::new()));
        } else if let Some(n) = l.strip_prefix("Ran ").and_then(ran_tests) {
            ran += n;
            while lines.next_if(|l| l.trim().is_empty()).is_some() {}
            let how = lines.peek().copied().unwrap_or_default();
            ended |= how.starts_with("OK") || how.starts_with("FAILED");
            failed |= how.starts_with("FAILED");
        } else if l.starts_with("=====") {
            if let Some((name, text)) = why.take() {
                out.why(&text, |n| n == name);
            }
        } else if let Some((_, text)) = why.as_mut().filter(|w| w.1.len() < 1 << 16) {
            text.push_str(l.trim_start_matches('-'));
            text.push('\n');
        }
        before = named(l);
    }
    if let Some((name, text)) = why {
        out.why(&text, |n| n == name);
    }
    if !ended {
        return None;
    }
    if ran > 0 && out.items.iter().all(|i| i.ended == Ended::Failed) {
        out.whole(ALL, failed, Some(ran), "Run unittest with -v to see each.");
    }
    out.report("unittest")
}

/// How many tests "Ran 3 tests in 0.001s" speaks of, without its first word.
fn ran_tests(l: &str) -> Option<u64> {
    let (n, rest) = l.split_once(" test")?;
    let time = rest.trim_end().strip_suffix('s')?.rsplit_once(" in ")?.1;
    time.parse::<f64>().ok().and(n.parse().ok())
}
/// Node's own test runner, which prints TAP or a tree, by its version.
fn node(s: &str) -> Option<Report> {
    let mut out = Found::default();
    let outside = |out: &mut Found| {
        // A file that failed by itself has tests that never ran.
        if out.items.iter().any(|i| i.ended == Ended::Failed && is_script(&i.name)) {
            out.items.iter_mut().for_each(|i| i.doubt(super::tests::OUTSIDE));
        }
    };
    if s.contains("# Subtest: ") && s.lines().any(|l| l.starts_with("# pass ")) {
        let mut groups = Groups::default();
        let mut lines = s.lines().peekable();
        while let Some(l) = lines.next() {
            let (at, t) = (indent(l), l.trim_start());
            if let Some(name) = t.strip_prefix("# Subtest: ") {
                groups.open(at, &unescaped(name));
                continue;
            }
            let result = t.strip_prefix("ok ").map(|r| (r, Ended::Passed));
            let Some((r, ended)) = result.or_else(|| t.strip_prefix("not ok ").map(|r| (r, Ended::Failed))) else {
                continue;
            };
            let Some((_, name)) = r.split_once(" - ").filter(|(n, _)| n.parse::<u32>().is_ok()) else { continue };
            let (name, note) = [" # SKIP", " # TODO"]
                .iter()
                .find_map(|m| name.split_once(m))
                .map_or((name, None), |(n, w)| (n, Some(w)));
            let name = unescaped(name);
            // What it says about the result stands below it.
            let mut about = String::new();
            while let Some(l) = lines.next_if(|l| indent(l) > at || l.trim().is_empty()) {
                about.push_str(l.trim());
                about.push('\n');
            }
            let is_group = about.contains("type: 'suite'");
            let error = between(&about, "error: ", "\n").unwrap_or_default().trim_matches(['\'', '|', '-']);
            let its_tests_failed = about.contains("failureType: 'subtestsFailed'");
            if is_group || (is_script(&name) && (ended == Ended::Passed || its_tests_failed)) {
                continue;
            }
            // Older versions put the tests of each file below its name.
            let above = groups.0.iter().filter(|(n, g)| *n < at && !is_script(g)).map(|(_, g)| g.as_str());
            let full = above.chain([name.as_str()]).collect::<Vec<_>>().join("::");
            out.test(&full, if note.is_some() { None } else { Some(ended) }, note.unwrap_or_default());
            let error = if error.is_empty() { &about } else { error };
            out.why(error, |n| n == full);
        }
    } else if s.lines().any(|l| l.starts_with("ℹ pass ")) {
        let mut groups = Groups::default();
        let (tree, failures) = s.split_once("✖ failing tests:").unwrap_or((s, ""));
        for l in tree.lines() {
            let (at, t) = (indent(l), l.trim_start());
            if let Some(name) = t.strip_prefix("▶ ") {
                groups.open(at, name);
                continue;
            }
            let marks = [("✔ ", Some(Ended::Passed)), ("✖ ", Some(Ended::Failed)), ("﹣ ", None)];
            let Some((name, ended)) = marks.iter().find_map(|(m, e)| Some((t.strip_prefix(m)?, *e))) else { continue };
            let (name, note) = match name.rsplit_once("ms) # ") {
                Some((n, w)) => (format!("{n}ms)"), Some(w)),
                None => (name.to_owned(), None),
            };
            let name = untimed(&name);
            // A group is named once more when it ends.
            if !groups.has(at, name) {
                out.test(
                    &groups.within(at, name),
                    if note.is_some() { None } else { ended },
                    note.unwrap_or_default().trim_start_matches("SKIP"),
                );
            }
        }
        for part in failures.split("\n✖ ").skip(1) {
            let (name, text) = part.split_once('\n').unwrap_or((part, ""));
            let end = untimed(name);
            out.why(text, |n| n == end || n.ends_with(&format!("::{end}")));
        }
    }
    outside(&mut out);
    out.report("node --test")
}
fn unescaped(name: &str) -> String {
    name.trim().replace("\\#", "#").replace("\\\\", "\\")
}

fn vitest(s: &str) -> Option<Report> {
    let is_end = |l: &str| l.trim_start().starts_with("Test Files  ");
    if !s.contains(" RUN  v") || !s.lines().any(is_end) {
        return None;
    }
    let mut out = Found::default();
    let mut groups = Groups::default();
    let mut file = String::new();
    for l in s.lines() {
        let (at, t) = (indent(l), l.trim_start());
        if let Some(name) = t.strip_prefix("FAIL  ").or_else(|| t.strip_prefix("Failed Tests")) {
            // Failures come after all results, and look like them.
            if !name.is_empty() {
                break;
            }
        }
        let marks =
            [("✓ ", Some(Ended::Passed)), ("× ", Some(Ended::Failed)), ("❯ ", Some(Ended::Failed)), ("↓ ", None)];
        let Some((mark, ended)) = marks.iter().find(|(m, _)| t.starts_with(m)) else { continue };
        let name = untimed(&t[mark.len()..]);
        // With several projects, each is named before the file.
        let name = name.strip_prefix('|').and_then(|n| n.split_once("| ")).map_or(name, |x| x.1);
        if let Some((path, test)) = name.split_once(" > ").filter(|(p, _)| is_script(p)) {
            out.test(&format!("{path}::{}", test.replace(" > ", "::")), *ended, "");
        } else if at <= 1
            && let Some((path, count)) = name.rsplit_once(" (").filter(|(p, _)| is_script(p.trim()))
        {
            file = path.trim().to_owned();
            groups = Groups::default();
            let n = |w: &str| count.split(['|', ')']).find(|p| p.contains(w)).and_then(number).unwrap_or(0);
            let failed = *ended == Some(Ended::Failed);
            let passed = number(count).unwrap_or(0).saturating_sub(n("failed") + n("skipped"));
            out.whole(&file, failed, Some(passed), "Run vitest with --reporter=verbose to see each.");
        } else if at > 1 && !file.is_empty() {
            if *mark == "❯ " {
                groups.open(at, name.rsplit_once(" (").map_or(name, |x| x.0));
            } else if *mark == "× " {
                // Others are named only while one of their file fails, so they would come and go.
                out.test(&format!("{file}::{}", groups.within(at, name)), *ended, "");
            }
        }
    }
    for part in s.split("\n FAIL  ").skip(1) {
        let (name, text) = part.split_once('\n').unwrap_or((part, ""));
        let name = name.trim().replace(" > ", "::");
        let text = text.split("⎯⎯⎯⎯").next().unwrap_or(text);
        out.why(text, |n| n == name);
    }
    out.report("Vitest")
}

fn jest(s: &str) -> Option<Report> {
    let starts = |w: &str| s.lines().any(|l| l.starts_with(w));
    if !(starts("Test Suites: ") && starts("Tests: ")) {
        return None;
    }
    let mut out = Found::default();
    let mut whys: Vec<(String, String)> = Vec::new();
    let mut lines = s.lines().peekable();
    while let Some(l) = lines.next() {
        if l.starts_with("Test Suites: ") {
            whys.push((String::new(), String::new()));
            continue;
        }
        if let Some(name) = l.strip_prefix("  ● ") {
            whys.push((name.trim().replace(" › ", "::"), String::new()));
            continue;
        }
        let Some((r, failed)) =
            l.strip_prefix("PASS ").map(|r| (r, false)).or_else(|| l.strip_prefix("FAIL ").map(|r| (r, true)))
        else {
            if let Some((_, text)) = whys.last_mut().filter(|w| !w.0.is_empty() && w.1.len() < 1 << 16) {
                text.push_str(l);
                text.push('\n');
            }
            continue;
        };
        whys.push((String::new(), String::new()));
        // With several projects, each is named before the file.
        let Some(file) = untimed(r).split(' ').rfind(|p| is_script(p)) else { continue };
        let mut groups = Groups::default();
        let mut some = false;
        while let Some(l) = lines.next_if(|l| l.starts_with("  ") && !l.trim_start().starts_with("● ")) {
            let (at, t) = (indent(l), l.trim_start());
            let marks = [("✓ ", Some(Ended::Passed)), ("✕ ", Some(Ended::Failed)), ("○ ", None), ("✎ ", None)];
            match marks.iter().find_map(|(m, e)| Some((t.strip_prefix(m)?, *e))) {
                Some((name, ended)) => {
                    some = true;
                    let name = untimed(name);
                    let name = if ended.is_none() {
                        name.trim_start_matches("skipped ").trim_start_matches("todo ")
                    } else {
                        name
                    };
                    out.test(&format!("{file}::{}", groups.within(at, name)), ended, "");
                }
                None => groups.open(at, t),
            }
        }
        if !some {
            out.whole(file, failed, None, "Run jest with --verbose to see each.");
            // Those that failed are named below it all the same.
            while lines.next_if(|l| l.trim().is_empty()).is_some() {}
            for l in lines
                .clone()
                .take_while(|l| !l.starts_with("PASS ") && !l.starts_with("FAIL ") && !l.starts_with("Test Suites: "))
            {
                let name = l.strip_prefix("  ● ").filter(|n| failed && *n != "Console" && !n.contains("failed to run"));
                if let Some(n) = name {
                    out.test(&format!("{file}::{}", n.trim().replace(" › ", "::")), Some(Ended::Failed), "");
                }
            }
        }
    }
    for (name, text) in whys.iter().filter(|w| !w.0.is_empty() && w.0 != "Console") {
        out.why(text, |n| n.ends_with(&format!("::{name}")));
    }
    out.report("Jest")
}

fn mocha(s: &str) -> Option<Report> {
    let is_end =
        |l: &str| l.starts_with("  ") && l.trim().split_once(" passing (").is_some_and(|x| x.0.parse::<u64>().is_ok());
    let mut out = Found::default();
    let mut groups = Groups::default();
    let mut failed: Vec<(String, String)> = Vec::new();
    let (mut before, mut ended) = (Vec::<(String, Option<Ended>)>::new(), false);
    for l in s.lines() {
        let (at, t) = (indent(l), l.trim());
        let numbered = |t: &str| {
            t.split_once(") ").filter(|(n, _)| n.parse::<u32>().is_ok()).map(|(n, r)| (n.to_owned(), r.to_owned()))
        };
        if is_end(l) {
            // Only now is it known that this was Mocha.
            for (name, end) in std::mem::take(&mut before) {
                out.test(&name, end, "");
            }
            ended = true;
        } else if at < 2 || t.is_empty() {
        } else if let Some(name) = t.strip_prefix("✔ ").or_else(|| t.strip_prefix("✓ ")) {
            before.push((groups.within(at, untimed(name)), Some(Ended::Passed)));
        } else if let Some(name) = t.strip_prefix("- ").filter(|_| !ended) {
            before.push((groups.within(at, name), None));
        } else if let Some((n, name)) = numbered(t).filter(|_| !ended) {
            let full = groups.within(at, &name);
            failed.push((n, full.clone()));
            before.push((full, Some(Ended::Failed)));
        } else if !ended {
            groups.open(at, t);
        }
    }
    let after = s.lines().skip_while(|l| !is_end(l)).collect::<Vec<_>>().join("\n");
    for (n, full) in &failed {
        let text = after.split_once(&format!("\n  {n}) ")).map_or("", |x| x.1);
        // The names of its groups come first, and end with a colon.
        let text = text.split_once(":\n").map_or(text, |x| x.1);
        let next = n.parse::<u32>().map_or(String::new(), |n| format!("\n  {}) ", n + 1));
        out.why(text.split(next.as_str()).next().unwrap_or(text), |x| x == full);
    }
    if ended { out.report("Mocha") } else { None }
}

fn playwright(s: &str) -> Option<Report> {
    let begins =
        |l: &str| l.starts_with("Running ") && l.contains(" test") && l.contains(" using ") && l.contains(" worker");
    let count = |w: &str| {
        s.lines().find_map(|l| {
            l.strip_prefix("  ")?
                .split_once(w)
                .filter(|(_, r)| r.is_empty() || r.starts_with(" ("))?
                .0
                .parse::<u64>()
                .ok()
        })
    };
    let (passed, failed) = (count(" passed"), count(" failed"));
    if !s.lines().any(begins) || (passed.is_none() && failed.is_none()) {
        return None;
    }
    // `[chromium] › e2e/cart.spec.ts:3:1 › cart › ships`
    let named = |t: &str| {
        let (project, t) =
            t.strip_prefix('[').and_then(|t| t.split_once("] › ")).map_or((None, t), |(p, r)| (Some(p), r));
        let (place, name) = t.split_once(" › ")?;
        let mut at = place.split(':');
        let path = at.next().filter(|p| is_script(p))?.to_owned();
        let line = at.next().and_then(|l| l.parse().ok());
        let name = untimed(name.trim_end_matches(['─', ' ']));
        let name = name.split_once(" (retry #").map_or(name, |x| x.0).replace(" › ", "::");
        let project = project.map_or(String::new(), |p| format!("[{p}] "));
        Some((format!("{project}{path}::{name}"), Place { path, line }))
    };
    // A test that is tried again has the result of the last time.
    let mut last: BTreeMap<String, (usize, Option<Ended>, Place)> = BTreeMap::new();
    for (n, l) in s.lines().enumerate() {
        let t = l.trim_start();
        let marks = [("✓ ", Some(Ended::Passed)), ("✘ ", Some(Ended::Failed)), ("- ", None)];
        let Some((r, ended)) = marks.iter().find_map(|(m, e)| Some((t.strip_prefix(m)?.trim_start(), *e))) else {
            continue;
        };
        let Some((name, place)) = r.split_once(' ').filter(|(n, _)| n.parse::<u32>().is_ok()).and_then(|x| named(x.1))
        else {
            continue;
        };
        let first = last.get(&name).map_or(n, |x| x.0);
        last.insert(name, (first, ended, place));
    }
    let mut out = Found::default();
    let mut all: Vec<_> = last.into_iter().collect();
    all.sort_by_key(|(_, x)| x.0);
    let listed = !all.is_empty();
    for (name, (_, ended, place)) in all {
        out.test(&name, ended, "");
        if let Some(i) = out.items.last_mut() {
            i.place = Some(place);
        }
    }
    for part in s.split("\n  ").filter(|p| p.contains(" › ")) {
        let Some((n, r)) = part.split_once(") ").filter(|(n, _)| n.parse::<u32>().is_ok()) else { continue };
        let _ = n;
        let Some((name, place)) = named(r.lines().next().unwrap_or(r)) else { continue };
        if !listed {
            out.test(&name, Some(Ended::Failed), "");
            if let Some(i) = out.items.last_mut() {
                i.place = Some(place);
            }
        }
        let text = s.split_once(part).map_or("", |x| x.1);
        let text: Vec<&str> = text.lines().take_while(|l| !l.contains(" › ")).take(40).collect();
        out.why(&text.join("\n"), |x| x == name);
    }
    if !listed {
        out.whole(ALL, failed.is_some(), passed.or(Some(0)), "Run playwright with --reporter=list to see each.");
    }
    out.report("Playwright")
}

fn rspec(s: &str) -> Option<Report> {
    // `3 examples, 1 failure, 1 pending`
    let counts = |l: &str| {
        let mut parts = l.split(", ");
        let ran = parts.next()?;
        let ran: u64 = ran.strip_suffix(" examples").or_else(|| ran.strip_suffix(" example"))?.parse().ok()?;
        let failed = number(parts.next().filter(|p| p.contains(" failure"))?)?;
        Some((ran, failed, parts.next().filter(|p| p.contains(" pending")).and_then(number).unwrap_or(0)))
    };
    let ends: Vec<_> = s.lines().filter_map(counts).collect();
    let (ran, failed, waiting) = ends.iter().copied().reduce(|a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2))?;
    let mut out = Found::default();
    let text = s.split_once("\nFailures:\n").map_or("", |x| x.1);
    for l in s.lines().filter_map(|l| l.strip_prefix("rspec ./")) {
        let Some((place, name)) = l.split_once(" # ") else { continue };
        let Some((path, line)) = place.rsplit_once(':') else { continue };
        let full = format!("{path}::{name}");
        out.test(&full, Some(Ended::Failed), "");
        if let Some(i) = out.items.last_mut() {
            i.place = Some(Place { path: path.to_owned(), line: line.parse().ok() });
        }
        let why = text.split_once(&format!(") {name}\n")).map_or("", |x| x.1);
        out.why(why.split("\n\n  ").next().unwrap_or(why), |n| n == full);
    }
    if ran > 0 {
        let how = "Keep a JUnit report to see each.";
        out.whole(ALL, failed > 0, Some(ran.saturating_sub(failed + waiting)), how);
    }
    out.report("RSpec")
}
