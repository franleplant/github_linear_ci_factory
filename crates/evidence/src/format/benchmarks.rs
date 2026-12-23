//! Repeated measurements (EV-17). Whether a difference is real is decided in [`crate::measure`].

use super::*;
use std::collections::BTreeMap;

/// More repeats than this say nothing more, so evenly spaced ones of all in order are kept.
const KEPT: usize = 101;

fn item(name: &str, unit: &str, more_is_better: bool, mut samples: Vec<f64>) -> Item {
    samples.retain(|s| s.is_finite());
    samples.sort_by(f64::total_cmp);
    let n = samples.len();
    let mut i = Item::new(name, Kind::Benchmark, Ended::Passed);
    i.cases = Some(n as u64);
    if n > KEPT {
        samples = (0..KEPT).map(|k| samples[k * (n - 1) / (KEPT - 1)]).collect();
    }
    i.measured.push(Measured { name: "time".into(), unit: unit.into(), more_is_better, samples, base: vec![] });
    i
}

/// `BenchmarkTotal-4   100   299.5 ns/op   16 B/op`
pub fn go(s: &str) -> Result<Report, String> {
    let mut found: BTreeMap<String, BTreeMap<String, Vec<f64>>> = BTreeMap::new();
    let mut package = "";
    for l in s.lines() {
        if let Some(p) = l.strip_prefix("pkg: ") {
            package = p.trim();
        }
        let mut words = l.split_whitespace();
        let Some(name) = words.next().filter(|n| n.starts_with("Benchmark")) else { continue };
        // The number of processors is not part of the name.
        let name = name.rsplit_once('-').filter(|(_, n)| n.parse::<u32>().is_ok()).map_or(name, |n| n.0);
        let Some(Ok(_)) = words.next().map(str::parse::<u64>) else { continue };
        let of = found.entry(format!("{package}.{name}")).or_default();
        while let (Some(value), Some(unit)) = (words.next(), words.next()) {
            if let Ok(v) = value.parse() {
                of.entry(unit.to_owned()).or_default().push(v);
            }
        }
    }
    let mut items = Vec::new();
    for (name, units) in found {
        let mut one: Option<Item> = None;
        for (unit, samples) in units {
            let mut i = item(&name, &unit, unit == "MB/s", samples);
            i.measured[0].name.clone_from(&unit);
            match &mut one {
                Some(o) => o.measured.append(&mut i.measured),
                None => one = Some(i),
            }
        }
        items.extend(one);
    }
    let whole = s.lines().any(|l| l == "PASS" || l.starts_with("ok "));
    if !whole {
        items.iter_mut().for_each(|i| i.doubt("The benchmarks did not all finish."));
    }
    Ok(Report::of("Go benchmarks", items))
}

fn parse(s: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(s).map_err(|e| format!("This is not complete JSON: {e}."))
}
fn samples(v: &serde_json::Value, times: f64) -> Vec<f64> {
    v.as_array().into_iter().flatten().filter_map(serde_json::Value::as_f64).map(|t| t * times).collect()
}

pub fn pytest(s: &str) -> Result<Report, String> {
    let v = parse(s)?;
    let all = v["benchmarks"].as_array().ok_or("This is not from pytest-benchmark.")?;
    let items = all.iter().map(|b| {
        let stats = &b["stats"];
        let mut data = samples(&stats["data"], 1000.0);
        if data.is_empty() {
            // Without --benchmark-save-data only these are there.
            let known = ["min", "q1", "median", "q3", "max"].map(|k| stats[k].as_f64().map(|t| t * 1000.0));
            data = known.into_iter().flatten().collect();
        }
        item(b["fullname"].as_str().unwrap_or("benchmark"), "ms", false, data)
    });
    Ok(Report { version: v["version"].as_str().map(str::to_owned), ..Report::of("pytest-benchmark", items.collect()) })
}

pub fn hyperfine(s: &str) -> Result<Report, String> {
    let v = parse(s)?;
    let all = v["results"].as_array().ok_or("This is not from hyperfine.")?;
    let items = all.iter().map(|r| {
        let mut i = item(r["command"].as_str().unwrap_or("command"), "ms", false, samples(&r["times"], 1000.0));
        let failed = r["exit_codes"].as_array().is_some_and(|c| c.iter().any(|c| c.as_i64().is_some_and(|c| c != 0)));
        if failed {
            i.doubt("The command failed in some of the repeats.");
        }
        i
    });
    Ok(Report::of("hyperfine", items.collect()))
}
