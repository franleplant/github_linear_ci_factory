//! Answers for people to read. Programs ask for `--json`.

use serde_json::{Map, Value};
use std::fmt::Write;

/// A date and time from milliseconds since 1970, in UTC.
pub fn date(ms: u64) -> String {
    let (days, rest) = (ms / 86_400_000, ms % 86_400_000);
    // Counted from 1 March of year 0, so that a leap day comes last.
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02} UTC", rest / 3_600_000, rest / 60_000 % 60)
}

fn scalar(v: &Value) -> Option<String> {
    Some(match v {
        Value::Null => String::new(),
        Value::Bool(true) => "yes".into(),
        Value::Bool(false) => "no".into(),
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_u64() {
            Some(u64::MAX) => "no limit".into(),
            // Every time in an answer is milliseconds since 1970, and no other number is this large.
            Some(ms @ 1_000_000_000_000..=9_999_999_999_999) => date(ms),
            _ => n.to_string(),
        },
        Value::Array(a) if a.iter().all(Value::is_string) => {
            a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
        }
        Value::Object(o) if o.len() == 1 => {
            let (k, v) = o.iter().next()?;
            format!("{k}: {}", scalar(v)?)
        }
        _ => return None,
    })
}

const WIDE: usize = 60;
fn cell(v: &Value) -> Option<String> {
    let text = scalar(v)?.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(if text.chars().count() > WIDE { text.chars().take(WIDE - 1).chain(['…']).collect() } else { text })
}

const FIRST: [&str; 9] = ["id", "scope", "handle", "name", "title", "kind", "status", "state", "priority"];

fn table(rows: &[&Map<String, Value>], out: &mut String) {
    let mut columns: Vec<&String> = Vec::new();
    for r in rows {
        for (k, v) in *r {
            let says = cell(v).is_some_and(|t| !t.is_empty()) && *v != Value::Bool(false);
            if says && !columns.contains(&k) {
                columns.push(k);
            }
        }
    }
    let place = |k: &str| FIRST.iter().position(|f| *f == k).unwrap_or(FIRST.len());
    columns.sort_by_key(|k| place(k));
    columns.truncate(7);
    let text = |r: &Map<String, Value>, k: &str| r.get(k).and_then(cell).unwrap_or_default();
    let widths: Vec<usize> = columns
        .iter()
        .map(|k| rows.iter().map(|r| text(r, k).chars().count()).chain([k.len()]).max().unwrap_or(0))
        .collect();
    let mut row = |cells: Vec<String>| {
        let line: String = cells.iter().zip(&widths).map(|(c, w)| format!("{c:w$}  ", w = w)).collect();
        let _ = writeln!(out, "{}", line.trim_end());
    };
    row(columns.iter().map(|k| k.replace('_', " ").to_uppercase()).collect());
    for r in rows {
        row(columns.iter().map(|k| text(r, k)).collect());
    }
}

fn rows(v: &Value) -> Option<Vec<&Map<String, Value>>> {
    v.as_array()?.iter().map(Value::as_object).collect()
}

fn object(o: &Map<String, Value>, indent: &str, out: &mut String) {
    let short: Vec<(&String, String)> = o.iter().filter_map(|(k, v)| Some((k, scalar(v)?))).collect();
    let place = |k: &str| FIRST.iter().position(|f| *f == k).unwrap_or(FIRST.len());
    let mut short: Vec<_> = short.into_iter().filter(|(k, t)| !t.is_empty() && *k != "next").collect();
    short.sort_by_key(|(k, _)| place(k));
    let width = short.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
    for (k, t) in short {
        if t.contains('\n') {
            let _ = writeln!(out, "{indent}{}\n", k.replace('_', " "));
            t.lines().for_each(|l| {
                let _ = writeln!(out, "{indent}  {l}");
            });
        } else {
            let _ = writeln!(out, "{indent}{:width$}  {t}", k.replace('_', " "));
        }
    }
    for (k, v) in o {
        if scalar(v).is_some() {
            continue;
        }
        let name = k.replace('_', " ");
        match (v, rows(v)) {
            (_, Some(r)) if !r.is_empty() => {
                let _ = writeln!(out, "\n{indent}{name}");
                table(&r, out);
            }
            (Value::Object(inner), _) => {
                let _ = writeln!(out, "\n{indent}{name}");
                object(inner, &format!("{indent}  "), out);
            }
            (v, _) => {
                let _ = writeln!(out, "{indent}{name}  {v}");
            }
        }
    }
}

/// An answer in words, tables where there are lists.
pub fn answer(v: &Value) -> String {
    let mut out = String::new();
    match v {
        Value::Object(o) => {
            let lists: Vec<&String> = o.iter().filter(|(_, v)| v.is_array()).map(|(k, _)| k).collect();
            let only_list = lists.len() == 1 && o.iter().all(|(k, v)| v.is_array() || k == "next" || v.is_null());
            match only_list.then(|| rows(&o[lists[0]])).flatten() {
                Some(r) if r.is_empty() => out.push_str("Nothing here.\n"),
                Some(r) => table(&r, &mut out),
                None => object(o, "", &mut out),
            }
            if let Some(next) = o.get("next").and_then(Value::as_str) {
                let _ = writeln!(out, "\nThere is more. Add --after {next}");
            }
        }
        other => {
            let _ = writeln!(out, "{}", scalar(other).unwrap_or_else(|| other.to_string()));
        }
    }
    if out.is_empty() { "Done.\n".into() } else { out }
}

/// One field of an answer, by a path such as `ticket.id` or `items.0.id`.
pub fn only(v: &Value, path: &str) -> Option<String> {
    let mut at = v;
    for part in path.split('.') {
        at = match at {
            Value::Array(a) => a.get(part.parse::<usize>().ok()?)?,
            other => other.get(part)?,
        };
    }
    Some(at.as_str().map_or_else(|| at.to_string(), Into::into))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dates_are_right() {
        assert_eq!(date(0), "1970-01-01 00:00 UTC");
        assert_eq!(date(1_709_208_000_000), "2024-02-29 12:00 UTC");
        assert_eq!(date(1_798_761_599_999), "2026-12-31 23:59 UTC");
    }
    #[test]
    fn lists_are_tables_and_say_when_there_is_more() {
        let v = json!({ "items": [{ "title": "Pay", "id": "a1", "hold": null }, { "title": "Ship it", "id": "b" }], "next": "ff" });
        assert_eq!(answer(&v), "ID  TITLE\na1  Pay\nb   Ship it\n\nThere is more. Add --after ff\n");
        assert_eq!(only(&v, "items.1.id").as_deref(), Some("b"));
        assert_eq!(only(&v, "items.7.id"), None);
    }
}
