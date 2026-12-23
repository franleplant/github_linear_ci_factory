//! Programs that use the API keep working (MCP-15).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use serde_json::{Map, Value, json};
use server::describe::{NOTICE_DAYS, http_date, leaving, openapi};
use server::promise::breaks;
use sim::inputs::{self, Seen};
use sim::rng::Rng;
use std::collections::BTreeSet;

fn shape(op: &kernel::op::OpInfo) -> Value {
    json!({ "input": op.input, "output": op.output, "needs_person": op.needs_person })
}

/// Every operation that was promised is still there and still fits, or ended after the notice.
#[test]
fn nothing_that_was_promised_breaks() {
    let r = app::registry();
    let promised: Map<String, Value> = serde_json::from_str(include_str!("../../../docs/api/promised.json")).unwrap();
    let ended: BTreeSet<String> = leaving().into_iter().filter(|l| l.until < server::now()).map(|l| l.op).collect();
    let mut wrong = Vec::new();
    for (name, old) in &promised {
        match r.ops.get(name.as_str()) {
            Some(op) => wrong.extend(breaks(old, &shape(op)).into_iter().map(|w| format!("{name}: {w}"))),
            None if ended.contains(name) => {}
            None => wrong.push(format!("{name} is gone")),
        }
    }
    assert!(
        wrong.is_empty(),
        "This breaks programs that use the API:\n{}\nKeep what was there and add the new beside it. To end an \
         operation, put it in docs/api/leaving.json and keep it for {NOTICE_DAYS} days.",
        wrong.join("\n")
    );
    assert!(promised.len() > 10);
}

#[test]
fn whatever_ends_was_announced_a_year_before() {
    let r = app::registry();
    for l in leaving() {
        assert!(l.until >= l.said + NOTICE_DAYS * 86_400_000, "{} ends too soon", l.op);
        assert!(l.instead.ends_with('.'), "{} does not say what to use", l.op);
        assert!(r.ops.contains_key(l.op.as_str()) || l.until < server::now(), "{} ended early", l.op);
    }
}

/// Whether a value is what a schema says. Written apart from the comparison it checks.
fn is(root: &Value, s: &Value, v: &Value) -> bool {
    if let Some(name) = s["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
        return is(root, &root["$defs"][name], v);
    }
    if let Some(of) = s["anyOf"].as_array().or_else(|| s["oneOf"].as_array()) {
        return of.iter().any(|one| is(root, one, v));
    }
    if s.get("const").is_some_and(|c| c != v) || s["enum"].as_array().is_some_and(|e| !e.contains(v)) {
        return false;
    }
    let kind = |k: &str| match k {
        "string" => v.is_string(),
        "integer" => v.is_u64() || v.is_i64(),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        "array" => v.is_array(),
        _ => v.is_object(),
    };
    let fits = match &s["type"] {
        Value::String(k) => kind(k),
        Value::Array(all) => all.iter().any(|k| kind(k.as_str().unwrap())),
        _ => true,
    };
    let inside = match v {
        Value::Array(a) if s["items"].is_object() => a.iter().all(|x| is(root, &s["items"], x)),
        Value::Object(o) => {
            let must = s["required"].as_array().into_iter().flatten();
            must.into_iter().all(|r| o.contains_key(r.as_str().unwrap()))
                && o.iter().all(|(k, x)| {
                    let of = s["properties"].get(k).or_else(|| s.get("additionalProperties").filter(|a| a.is_object()));
                    of.is_none_or(|of| is(root, of, x))
                })
        }
        _ => true,
    };
    fits && inside
}

/// One change somewhere in a schema, as someone would make it.
fn change(rng: &mut Rng, s: &mut Value) -> bool {
    let mut places: Vec<String> = Vec::new();
    find(s, String::new(), &mut places);
    let Some(at) = places.get(rng.below(places.len().max(1))) else { return false };
    let o = s.pointer_mut(at).unwrap().as_object_mut().unwrap();
    let fields: Vec<String> =
        o.get("properties").and_then(Value::as_object).into_iter().flatten().map(|(k, _)| k.clone()).collect();
    let one = (!fields.is_empty()).then(|| fields[rng.below(fields.len())].clone());
    let required = o.get("required").and_then(Value::as_array).cloned().unwrap_or_default();
    match (rng.below(7), one) {
        (0, Some(f)) => {
            o["properties"].as_object_mut().unwrap().remove(&f);
            o.insert("required".into(), required.into_iter().filter(|r| *r != f).collect());
        }
        (1, Some(f)) => {
            o.insert("required".into(), required.into_iter().filter(|r| *r != f).chain([f.clone().into()]).collect());
        }
        (2, Some(f)) => {
            o.insert("required".into(), required.into_iter().filter(|r| *r != f).collect());
        }
        (3, Some(_)) => {
            o["properties"]["brand_new"] = json!({ "type": "string" });
            if rng.one_in(2) {
                o.insert("required".into(), required.into_iter().chain(["brand_new".into()]).collect());
            }
        }
        (4, _) if o.contains_key("enum") => {
            o["enum"].as_array_mut().unwrap().pop();
        }
        (5, _) if o.contains_key("enum") => o["enum"].as_array_mut().unwrap().push("brand_new".into()),
        (6, _) if o.get("type").is_some_and(Value::is_string) => {
            let kinds = ["string", "integer", "number", "boolean"];
            o.insert("type".into(), kinds[rng.below(4)].into());
        }
        _ => return false,
    }
    true
}
fn find(s: &Value, at: String, out: &mut Vec<String>) {
    match s {
        Value::Object(o) => {
            if ["type", "enum"].iter().any(|k| o.get(*k).is_some_and(|v| !v.is_object())) {
                out.push(at.clone());
            }
            for (k, v) in o {
                find(v, format!("{at}/{}", k.replace('~', "~0").replace('/', "~1")), out);
            }
        }
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| find(v, format!("{at}/{i}"), out)),
        _ => {}
    }
}
/// Takes values an answer can grow by out of it: a program is told to expect those.
fn known(root: &Value, s: &Value, v: &Value) -> bool {
    is(root, s, v) || v.to_string().contains("brand_new")
}

/// Changes operations at random. Where the comparison says that nothing breaks, every request that
/// was fine still is, and every answer still has what it had.
#[test]
fn what_the_comparison_lets_through_breaks_no_program() {
    let r = app::registry();
    let ops: Vec<_> = r.ops.values().collect();
    let mut rng = Rng(11);
    let (mut fine, mut broken, mut caught) = (0, 0, 0);
    for _ in 0..20_000 {
        let old = shape(ops[rng.below(ops.len())]);
        assert_eq!(breaks(&old, &old), Vec::<String>::new());
        let mut new = old.clone();
        let part = if rng.one_in(2) { "input" } else { "output" };
        if !change(&mut rng, &mut new[part]) {
            continue;
        }
        let said = breaks(&old, &new);
        let (from, to) = if part == "input" { (&old[part], &new[part]) } else { (&new[part], &old[part]) };
        let mut bad = None;
        for _ in 0..12 {
            let v = inputs::make(&mut rng, &Seen::default(), from, from, "");
            if is(from, from, &v) && !known(to, to, &v) {
                bad = Some(v);
            }
        }
        // A value nobody can find is also a break where a field is gone, which `is` does not see.
        match (said.is_empty(), bad) {
            (true, Some(v)) => panic!("{part} breaks unnoticed: {v}\nold {}\nnew {}", old[part], new[part]),
            (true, None) => fine += 1,
            (false, Some(_)) => caught += 1,
            (false, None) => broken += 1,
        }
    }
    println!("{fine} fine, {caught} caught with an example, {broken} said to break without one");
    assert!(fine > 1000 && caught > 1000);
}

#[test]
fn each_kind_of_break_is_told_in_words() {
    let form = |input: Value, output: Value| json!({ "input": input, "output": output });
    let text = json!({ "type": "string" });
    let old = form(
        json!({ "type": "object", "properties": { "a": text, "kind": { "enum": ["x", "y"] } } }),
        json!({ "type": "object", "required": ["id"], "properties": { "id": text, "more": text } }),
    );
    let mut new = old.clone();
    new["input"] =
        json!({ "type": "object", "required": ["b"], "properties": { "b": text, "kind": { "enum": ["x"] } } });
    new["output"] = json!({ "type": "object", "properties": { "id": { "type": "integer" } } });
    new["needs_person"] = true.into();
    assert_eq!(
        breaks(&old, &new),
        [
            "only a person can do it now",
            "input.b has to be given now",
            "input.a is gone",
            "input.kind can no longer be \"y\"",
            "output.id can be missing now",
            "output.id was string and is integer",
            "output.more is gone",
        ]
    );
}

#[test]
fn the_description_covers_every_operation_and_points_nowhere_wrong() {
    let r = app::registry();
    let d = openapi(&r, "https://plumbline.example.com");
    assert_eq!(d["paths"].as_object().unwrap().len(), r.ops.len());
    let text = d.to_string();
    assert!(!text.contains("$defs"));
    for to in text.split("\"$ref\":\"#").skip(1).map(|t| t.split('"').next().unwrap()) {
        assert!(d.pointer(to).is_some_and(|p| !p.is_null()), "{to} is not there");
    }
    // Two parts with one name would be one part here.
    let mut parts = std::collections::BTreeMap::new();
    for op in r.ops.values() {
        for s in [&op.input, &op.output] {
            for (name, part) in Value::from(s.clone())["$defs"].as_object().into_iter().flatten() {
                assert_eq!(parts.entry(name.clone()).or_insert_with(|| part.clone()), part, "two kinds of {name}");
            }
        }
    }
}

#[test]
fn dates_in_headers_are_right() {
    for (at, says) in [
        (0, "Thu, 01 Jan 1970 00:00:00 GMT"),
        (784_111_777_000, "Sun, 06 Nov 1994 08:49:37 GMT"),
        (1_709_208_000_000, "Thu, 29 Feb 2024 12:00:00 GMT"),
        (1_798_761_599_999, "Thu, 31 Dec 2026 23:59:59 GMT"),
    ] {
        assert_eq!(http_date(at), says);
    }
}

#[test]
fn a_form_of_an_answer_is_compared_with_the_form_of_the_same_name() {
    let form = |name: &str, key: Option<&str>| {
        let mut f = json!({ "type": "object", "required": ["state"], "properties": { "state": { "const": name } } });
        if let Some(kind) = key {
            f["properties"]["key"] = json!({ "type": kind });
            f["required"] = json!(["state", "key"]);
        }
        f
    };
    let op = |forms: Vec<Value>| json!({ "input": {}, "output": { "oneOf": forms } });
    let old = op(vec![form("no", None), form("by", Some("string"))]);
    let changed = op(vec![form("no", None), form("by", Some("integer"))]);
    assert_eq!(breaks(&old, &changed), ["output.key was string and is integer"]);
    // Programs are told to pass over what they do not know.
    let more = op(vec![form("no", None), form("by", Some("string")), form("lost", Some("integer"))]);
    assert_eq!(breaks(&old, &more), Vec::<String>::new());
}
