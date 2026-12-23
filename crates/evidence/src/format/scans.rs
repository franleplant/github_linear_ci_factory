//! Tools that look for something wrong: linters, type checkers, security scanners, mutation
//! testing, and accessibility checks.

use super::*;
use serde_json::Value;

/// As many findings as one result keeps. How many there were is kept too.
const LISTED: usize = 200;

fn parse(s: &str) -> Result<Value, String> {
    serde_json::from_str(s).map_err(|e| format!("This is not complete JSON: {e}."))
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn line(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| u32::try_from(n).ok())
}

/// Serious ones first, and only so many.
fn with(mut i: Item, mut findings: Vec<Finding>) -> Item {
    findings.sort_by_key(|f| !f.serious);
    if findings.len() > LISTED {
        i.all_findings = Some(findings.len() as u64);
        findings.truncate(LISTED);
    }
    i.findings = findings;
    i
}

pub fn sarif(s: &str) -> Result<Report, String> {
    let v = parse(s)?;
    let runs = v["runs"].as_array().ok_or("This is not a SARIF report.")?;
    let mut items = Vec::new();
    for run in runs {
        let driver = &run["tool"]["driver"];
        let rules: Vec<&Value> = list(&driver["rules"]).collect();
        let mut security = false;
        let mut findings = Vec::new();
        for r in list(&run["results"]) {
            // Accepted before, or there before this change.
            if list(&r["suppressions"]).next().is_some() || matches!(text(&r["baselineState"]), "unchanged" | "absent")
            {
                continue;
            }
            let rule = rules.iter().find(|d| d["id"] == r["ruleId"]);
            let severity = rule.map(|r| &r["properties"]["security-severity"]).filter(|s| !s.is_null());
            security |= severity.is_some()
                || rule.is_some_and(|r| list(&r["properties"]["tags"]).any(|t| text(t).contains("security")));
            let level =
                r["level"].as_str().or_else(|| rule?["defaultConfiguration"]["level"].as_str()).unwrap_or("warning");
            let at = &r["locations"][0]["physicalLocation"];
            let place = at["artifactLocation"]["uri"].as_str().map(|p| Place {
                path: p.trim_start_matches("file://").trim_start_matches("./").to_owned(),
                line: line(&at["region"]["startLine"]),
            });
            findings.push(Finding {
                rule: text(&r["ruleId"]).into(),
                text: short(text(&r["message"]["text"]), 500),
                place,
                serious: matches!(level, "error" | "warning"),
            });
        }
        let kind = if security { Kind::SecurityScan } else { Kind::StaticCheck };
        let mut i = Item::new(text(&driver["name"]), kind, Ended::Passed);
        let serious = findings.iter().filter(|f| f.serious).count();
        let finished = list(&run["invocations"]).all(|i| i["executionSuccessful"] != false);
        if serious > 0 {
            i.ended = Ended::Failed;
            i.why =
                Some(if serious == 1 { "It found a problem.".into() } else { format!("It found {serious} problems.") });
        } else if !finished {
            i.doubt("The tool says that it did not finish.");
        }
        if !rules.is_empty() {
            i.limits.push(format!("Looks for what its {} rules describe, and nothing else.", rules.len()));
        }
        i.statement = Some(format!("{} finds nothing that it takes for a problem.", text(&driver["name"])));
        items.push(with(i, findings));
    }
    let tool = items.first().map_or_else(|| "SARIF".into(), |i| i.name.clone());
    Ok(Report::of(&tool, items))
}

/// The schema at <https://github.com/stryker-mutator/mutation-testing-elements>.
pub fn mutation(s: &str) -> Result<Report, String> {
    let v = parse(s)?;
    let files = v["files"].as_object().ok_or("This is not a mutation testing report.")?;
    let (mut caught, mut missed) = (0_u64, 0_u64);
    let mut findings = Vec::new();
    for (path, f) in files {
        for m in list(&f["mutants"]) {
            match text(&m["status"]) {
                "Killed" | "Timeout" => caught += 1,
                "Survived" | "NoCoverage" => {
                    missed += 1;
                    let change = m["replacement"].as_str().unwrap_or("something else");
                    findings.push(Finding {
                        rule: text(&m["mutatorName"]).into(),
                        text: format!("No test notices when this becomes `{}`.", short(change, 200)),
                        place: Some(Place { path: path.clone(), line: line(&m["location"]["start"]["line"]) }),
                        serious: false,
                    });
                }
                _ => {}
            }
        }
    }
    let all = caught + missed;
    let mut i = Item::new("mistakes that tests catch", Kind::Mutation, Ended::Passed);
    i.cases = Some(all);
    i.generated = Some("Small mistakes made on purpose, one at a time".into());
    i.statement = Some(format!("Tests catch {caught} of {all} mistakes made on purpose."));
    // The project says how many may be missed. Without that there is no failing.
    let least = v["thresholds"]["break"].as_f64();
    if least.is_some_and(|l| all > 0 && (caught as f64) * 100.0 < l * all as f64) {
        i.ended = Ended::Failed;
        i.why = Some("Fewer are caught than the project asks for.".into());
    }
    let tool = v["framework"]["name"].as_str().unwrap_or("Stryker");
    Ok(Report::of(tool, vec![with(i, findings)]))
}

/// One result of `axe.run`, or a list of them.
pub fn axe(s: &str) -> Result<Report, String> {
    let v = parse(s)?;
    let one = std::slice::from_ref(&v);
    let mut items = Vec::new();
    for page in v.as_array().map_or(one, Vec::as_slice) {
        let violations = page["violations"].as_array().ok_or("This is not a result of axe.")?;
        let mut i = Item::new(page["url"].as_str().unwrap_or("page"), Kind::Accessibility, Ended::Passed);
        let findings: Vec<Finding> = violations
            .iter()
            .map(|r| Finding {
                rule: text(&r["id"]).into(),
                text: format!("{} ({} places)", short(text(&r["help"]), 300), list(&r["nodes"]).count()),
                place: None,
                serious: true,
            })
            .collect();
        if !findings.is_empty() {
            i.ended = Ended::Failed;
            i.why = Some(format!("{} rules are broken.", findings.len()));
        }
        i.cases = Some((list(&page["passes"]).count() + violations.len()) as u64);
        i.limits.push("Only what a program can tell. Many barriers need a person to find them.".into());
        let open = list(&page["incomplete"]).count();
        if open > 0 {
            i.limits.push(format!("{open} rules could not be decided without a person."));
        }
        items.push(with(i, findings));
    }
    Ok(Report::of("axe", items))
}
