//! Published advisories, in the OSV format, and whether one is about a version.

use crate::{Ecosystem, version::compare};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;

/// How bad it is, as its publisher says or as its CVSS score comes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Such as a package that nobody looks after any more.
    Notice,
    Unknown,
    Low,
    Medium,
    High,
    /// Also for a package that was made to do harm.
    Critical,
}

/// From one version up to another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub from: String,
    /// The first version without the problem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<String>,
    /// The last version with it, where no version without it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
}
/// What one advisory says about one package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advisory {
    pub id: String,
    /// Other names for the same problem, such as its CVE number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    pub package: String,
    pub summary: String,
    pub severity: Severity,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<Range>,
    /// Single versions that are not in any range.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<String>,
    /// When it was published, as in `2026-12-22T09:45:02Z`.
    pub published: String,
}

/// A time as advisories write it, from milliseconds since 1970.
pub fn when(at: u64) -> String {
    let (seconds, days) = (at / 1000 % 86_400, at / 86_400_000);
    // Counted in years that begin in March, so that a leap day is the last of its year.
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let (year, day) = (yoe + era * 400 + u64::from(month <= 2), doy - (153 * mp + 2) / 5 + 1);
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}Z")
}

impl Range {
    /// Nothing if the versions cannot be compared.
    fn has(&self, e: Ecosystem, v: &str) -> Option<bool> {
        let from = self.from == "0" || compare(e, v, &self.from)? != Ordering::Less;
        let to = match (&self.fixed, &self.last) {
            (Some(f), _) => compare(e, v, f)? == Ordering::Less,
            (None, Some(l)) => compare(e, v, l)? != Ordering::Greater,
            (None, None) => true,
        };
        Some(from && to)
    }
}
impl Advisory {
    /// Whether it is about this version of its package.
    pub fn is_about(&self, e: Ecosystem, v: &str) -> bool {
        self.versions.iter().any(|x| x == v || compare(e, x, v) == Some(Ordering::Equal))
            || self.ranges.iter().any(|r| r.has(e, v) == Some(true))
    }
    /// The nearest later version that has it fixed.
    pub fn fixed_in(&self, e: Ecosystem, v: &str) -> Option<&str> {
        let later = self.ranges.iter().filter(|r| r.has(e, v) == Some(true)).filter_map(|r| r.fixed.as_deref());
        later.min_by(|a, b| compare(e, a, b).unwrap_or(Ordering::Equal))
    }
}

/// What a file in the OSV format says about the packages of one ecosystem. Nothing if it was
/// withdrawn, or is about something else.
pub fn read(e: Ecosystem, text: &[u8]) -> serde_json::Result<Vec<Advisory>> {
    let v: Value = serde_json::from_slice(text)?;
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    if v["withdrawn"].is_string() {
        return Ok(vec![]);
    }
    let id = s(&v["id"]);
    let first_line = |t: &str| t.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_owned();
    let mut summary = first_line(v["summary"].as_str().unwrap_or_default());
    if summary.is_empty() {
        summary = first_line(v["details"].as_str().unwrap_or_default()).trim_start_matches('#').trim().to_owned();
    }
    let mut out: Vec<Advisory> = Vec::new();
    for a in v["affected"].as_array().into_iter().flatten() {
        if a["package"]["ecosystem"] != e.name() {
            continue;
        }
        let package = e.same_name(a["package"]["name"].as_str().unwrap_or_default());
        let mut ranges = Vec::new();
        for r in a["ranges"].as_array().into_iter().flatten().filter(|r| r["type"] != "GIT") {
            ranges.extend(read_range(e, &r["events"]));
        }
        let listed = a["versions"].as_array().into_iter().flatten().filter_map(Value::as_str);
        // Most lists only repeat what the ranges say.
        let versions = listed.filter(|v| !ranges.iter().any(|r: &Range| r.has(e, v) == Some(true))).map(str::to_owned);
        let versions: Vec<String> = versions.collect();
        if ranges.is_empty() && versions.is_empty() {
            continue;
        }
        let one = Advisory {
            id: id.clone(),
            aliases: v["aliases"].as_array().into_iter().flatten().map(s).collect(),
            package,
            summary: summary.chars().take(300).collect(),
            severity: severity(&v, a, &id),
            ranges,
            versions,
            published: s(&v["published"]),
        };
        // Several lines about one package say more about it together.
        match out.iter_mut().find(|o| o.package == one.package) {
            Some(o) => {
                o.ranges.extend(one.ranges);
                o.versions.extend(one.versions);
            }
            None => out.push(one),
        }
    }
    Ok(out)
}

fn read_range(e: Ecosystem, events: &Value) -> Vec<Range> {
    let mut all: Vec<(&str, &str)> = events
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .flat_map(|o| o.iter().filter_map(|(k, v)| Some((k.as_str(), v.as_str()?))))
        .collect();
    let order = |k: &str| match k {
        "fixed" => 0,
        "introduced" => 1,
        _ => 2,
    };
    let place = |x: &(&str, &str), y: &(&str, &str)| match (x.1, y.1) {
        ("0", "0") => Ordering::Equal,
        ("0", _) => Ordering::Less,
        (_, "0") => Ordering::Greater,
        // At one version, an end comes before a beginning, and "up to and with" after it.
        (a, b) => compare(e, a, b).unwrap_or(Ordering::Equal).then_with(|| order(x.0).cmp(&order(y.0))),
    };
    all.sort_by(place);
    let mut out: Vec<Range> = Vec::new();
    let mut open: Option<&str> = None;
    for (kind, v) in all {
        let close = |from: &str, fixed: bool| Range {
            from: from.to_owned(),
            fixed: fixed.then(|| v.to_owned()),
            last: (!fixed).then(|| v.to_owned()),
        };
        match (kind, open) {
            ("introduced", None) => open = Some(v),
            ("fixed" | "limit", Some(from)) => {
                out.push(close(from, true));
                open = None;
            }
            ("last_affected", Some(from)) => {
                out.push(close(from, false));
                open = None;
            }
            _ => {}
        }
    }
    if let Some(from) = open {
        out.push(Range { from: from.to_owned(), fixed: None, last: None });
    }
    out
}

fn severity(v: &Value, a: &Value, id: &str) -> Severity {
    if id.starts_with("MAL-") {
        return Severity::Critical;
    }
    if a["database_specific"]["informational"].is_string() {
        return Severity::Notice;
    }
    let said = [&v["database_specific"]["severity"], &a["database_specific"]["severity"]];
    let said = said.iter().find_map(|s| match s.as_str()?.to_ascii_uppercase().as_str() {
        "LOW" => Some(Severity::Low),
        "MODERATE" | "MEDIUM" => Some(Severity::Medium),
        "HIGH" => Some(Severity::High),
        "CRITICAL" => Some(Severity::Critical),
        _ => None,
    });
    let given = v["severity"].as_array().into_iter().chain(a["severity"].as_array()).flatten();
    let mut scores = given.filter_map(|s| score(s["score"].as_str()?));
    said.or_else(|| scores.next().map(of_score)).unwrap_or(Severity::Unknown)
}
fn of_score(tenths: u32) -> Severity {
    match tenths {
        0 => Severity::Notice,
        1..40 => Severity::Low,
        40..70 => Severity::Medium,
        70..90 => Severity::High,
        _ => Severity::Critical,
    }
}
/// The base score of a CVSS 3 vector in tenths, by the formula in its specification.
pub fn score(vector: &str) -> Option<u32> {
    let all = vector.strip_prefix("CVSS:3.0/").or(vector.strip_prefix("CVSS:3.1/"))?;
    let get = |name: &str| all.split('/').find_map(|p| p.split_once(':').filter(|(k, _)| *k == name)).map(|(_, v)| v);
    let changed = get("S")? == "C";
    let one_of = |name: &str, all: &[(&str, f64)]| {
        let v = get(name)?;
        all.iter().find(|(k, _)| *k == v).map(|(_, w)| *w)
    };
    let reach = one_of("AV", &[("N", 0.85), ("A", 0.62), ("L", 0.55), ("P", 0.2)])?;
    let ease = one_of("AC", &[("L", 0.77), ("H", 0.44)])?;
    let (low, high) = if changed { (0.68, 0.5) } else { (0.62, 0.27) };
    let rights = one_of("PR", &[("N", 0.85), ("L", low), ("H", high)])?;
    let help = one_of("UI", &[("N", 0.85), ("R", 0.62)])?;
    let loss = |name: &str| one_of(name, &[("H", 0.56), ("L", 0.22), ("N", 0.0)]);
    let base = 1.0 - (1.0 - loss("C")?) * (1.0 - loss("I")?) * (1.0 - loss("A")?);
    let impact = if changed { 7.52 * (base - 0.029) - 3.25 * (base - 0.02).powi(15) } else { 6.42 * base };
    if impact <= 0.0 {
        return Some(0);
    }
    let sum = impact + 8.22 * reach * ease * rights * help;
    let total = (if changed { 1.08 * sum } else { sum }).min(10.0);
    // Rounded up to a tenth, by whole numbers as the specification asks.
    let exact = (total * 100_000.0).round();
    let tenth = (exact / 10_000.0).floor();
    let up = if (exact % 10_000.0).abs() < 0.5 { tenth } else { tenth + 1.0 };
    (0..=100).find(|n| f64::from(*n) >= up)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_written_as_advisories_write_them() {
        assert_eq!(when(0), "1970-01-01T00:00:00Z");
        assert_eq!(when(951_782_399_000), "2000-02-28T23:59:59Z");
        assert_eq!(when(951_782_400_000), "2000-02-29T00:00:00Z");
        assert_eq!(when(1_798_022_702_999), "2026-12-23T10:45:02Z");
        assert_eq!(when(4_107_542_400_000), "2100-03-01T00:00:00Z");
    }

    #[test]
    fn a_range_is_read_as_the_format_says() {
        let text = br#"{"id":"GHSA-x","summary":"Bad","published":"2026-01-01T00:00:00Z","aliases":["CVE-1"],
            "database_specific":{"severity":"HIGH"},
            "affected":[
              {"package":{"ecosystem":"npm","name":"a"},"ranges":[{"type":"SEMVER","events":[
                {"introduced":"0"},{"fixed":"1.2.0"},{"introduced":"2.0.0"},{"last_affected":"2.3.0"}]}]},
              {"package":{"ecosystem":"npm","name":"a"},"versions":["5.0.0", "1.0.0"],
                "ranges":[{"type":"SEMVER","events":[{"introduced":"3.0.0"}, {"fixed":"3.0.1"}]}]},
              {"package":{"ecosystem":"PyPI","name":"a"},"versions":["1"]}]}"#;
        let all = read(Ecosystem::Npm, text).unwrap();
        assert_eq!(all.len(), 1);
        let a = &all[0];
        assert_eq!(a.severity, Severity::High);
        for (v, is) in [
            ("0.1.0", true),
            ("1.2.0-rc.1", true),
            ("1.2.0", false),
            ("2.0.0", true),
            ("2.3.0", true),
            ("2.3.1", false),
            ("3.0.0", true),
            ("3.0.1", false),
            ("5.0.0", true),
            ("main", false),
        ] {
            assert_eq!(a.is_about(Ecosystem::Npm, v), is, "{v}");
        }
        assert_eq!(a.fixed_in(Ecosystem::Npm, "1.0.0"), Some("1.2.0"));
        assert_eq!(a.fixed_in(Ecosystem::Npm, "2.1.0"), None);
        assert!(read(Ecosystem::Npm, br#"{"id":"x","withdrawn":"2026-01-01T00:00:00Z"}"#).unwrap().is_empty());
    }

    #[test]
    fn scores_are_those_of_the_specification() {
        // Examples published with CVSS 3.1.
        for (vector, tenths) in [
            ("CVSS:3.1/AV:N/AC:L/PR:L/UI:N/S:C/C:L/I:L/A:N", 64),
            ("CVSS:3.0/AV:N/AC:L/PR:N/UI:R/S:C/C:L/I:L/A:N", 61),
            ("CVSS:3.1/AV:N/AC:H/PR:N/UI:R/S:U/C:L/I:N/A:N", 31),
            ("CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H", 98),
            ("CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:C/C:H/I:H/A:H", 100),
            ("CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:N", 0),
            ("CVSS:3.1/AV:L/AC:L/PR:L/UI:N/S:U/C:H/I:H/A:H", 78),
        ] {
            assert_eq!(score(vector), Some(tenths), "{vector}");
        }
        assert_eq!(score("CVSS:4.0/AV:N"), None);
    }
}
