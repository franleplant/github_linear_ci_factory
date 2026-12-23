//! What a program that works today can rely on (MCP-15): whether a changed operation still takes
//! everything it took, and still says everything it said.
//!
//! Programs are told to pass over fields and values in answers that they do not know, so those can
//! be added.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// What programs send. Whatever was fine stays fine.
    In,
    /// What programs read. Whatever they look for is still there.
    Out,
}

/// Whether an operation is settled, so that a change which breaks programs is announced a year before.
/// `cargo xtask promise AREA` settles those of an area.
pub fn is_promised(op: &str) -> bool {
    static ALL: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
        let all: BTreeMap<String, Value> =
            serde_json::from_str(include_str!("../../../docs/api/promised.json")).unwrap_or_default();
        all.into_keys().collect()
    });
    ALL.contains(op)
}

/// What breaks between two forms of the same operation, in words. Both have `input` and `output`.
pub fn breaks(old: &Value, new: &Value) -> Vec<String> {
    let mut all = Vec::new();
    if new["needs_person"] == true && old["needs_person"] != true {
        all.push("only a person can do it now".into());
    }
    let mut c =
        Compare { all: &mut all, met: BTreeSet::new(), way: Way::In, wide: &new["input"], narrow: &old["input"] };
    c.fits(&new["input"], &old["input"], "input");
    let mut c =
        Compare { all: &mut all, met: BTreeSet::new(), way: Way::Out, wide: &old["output"], narrow: &new["output"] };
    c.fits(&old["output"], &new["output"], "output");
    all
}

struct Compare<'a> {
    all: &'a mut Vec<String>,
    met: BTreeSet<(String, String)>,
    way: Way,
    wide: &'a Value,
    narrow: &'a Value,
}

fn resolve<'a>(root: &'a Value, mut s: &'a Value) -> &'a Value {
    while let Some(name) = s["$ref"].as_str().and_then(|r| r.strip_prefix("#/$defs/")) {
        s = &root["$defs"][name];
    }
    s
}
/// Every one of a schema's alternatives, with those inside them.
fn ways<'a>(root: &'a Value, s: &'a Value, out: &mut Vec<&'a Value>) {
    let s = resolve(root, s);
    match ["anyOf", "oneOf"].iter().find_map(|k| s[*k].as_array()) {
        Some(all) => all.iter().for_each(|one| ways(root, one, out)),
        None => out.push(s),
    }
}
fn values(s: &Value) -> Option<Vec<Value>> {
    s.get("const").map(|c| vec![c.clone()]).or_else(|| s["enum"].as_array().cloned())
}
fn kinds(s: &Value) -> Vec<String> {
    let name = |v: &Value| v.as_str().map(Into::into);
    match &s["type"] {
        Value::Array(a) => a.iter().filter_map(name).collect(),
        Value::String(one) => vec![one.clone()],
        _ if s["properties"].is_object() => vec!["object".into()],
        _ => values(s)
            .into_iter()
            .flatten()
            .map(|v| match v {
                Value::String(_) => "string".into(),
                Value::Bool(_) => "boolean".into(),
                Value::Null => "null".into(),
                Value::Number(_) => "number".into(),
                Value::Array(_) => "array".into(),
                Value::Object(_) => "object".into(),
            })
            .collect(),
    }
}
/// Whether both name themselves, in a field that has one value, and by the same name.
fn same_form(a: &Value, b: &Value) -> bool {
    let named = |s: &Value| -> Vec<(String, Value)> {
        let fields = s["properties"].as_object().into_iter().flatten();
        fields.filter_map(|(k, of)| Some((k.clone(), of.get("const")?.clone()))).collect()
    };
    let b = named(b);
    named(a).iter().any(|n| b.contains(n))
}
fn names(v: &Value) -> BTreeSet<&str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

/// Anything that narrows what a value can be, apart from what [`Compare::one`] looks into.
const LIMITS: [&str; 10] = [
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "minLength",
    "maxLength",
    "pattern",
    "minItems",
    "maxItems",
    "allOf",
];

impl Compare<'_> {
    /// Everything that is `narrow` has to be `wide` too.
    fn fits(&mut self, wide: &Value, narrow: &Value, at: &str) {
        let (mut w, mut n) = (Vec::new(), Vec::new());
        let (wide_root, narrow_root) = (self.wide, self.narrow);
        ways(wide_root, wide, &mut w);
        ways(narrow_root, narrow, &mut n);
        for one in n {
            // In an answer, `{"state": "by", …}` is read as that, so it cannot pass for another form.
            let same: Vec<&Value> = w.iter().copied().filter(|other| same_form(other, one)).collect();
            let w = if self.way == Way::Out && !same.is_empty() { &same } else { &w };
            // As good as the best of the alternatives.
            let mut best: Option<Vec<String>> = None;
            for other in w {
                let key = (other.to_string(), one.to_string());
                if !self.met.insert(key.clone()) {
                    // Being looked at further up, or done.
                    best = Some(Vec::new());
                    break;
                }
                let mut said = Vec::new();
                let mut inner = Compare {
                    all: &mut said,
                    met: std::mem::take(&mut self.met),
                    way: self.way,
                    wide: wide_root,
                    narrow: narrow_root,
                };
                inner.one(other, one, at);
                self.met = inner.met;
                if !said.is_empty() {
                    // Another place may meet it again, and has to say the same.
                    self.met.remove(&key);
                }
                if best.as_ref().is_none_or(|b| said.len() < b.len()) {
                    best = Some(said);
                }
                if best.as_ref().is_some_and(Vec::is_empty) {
                    break;
                }
            }
            self.all.extend(best.unwrap_or_default());
        }
    }

    fn one(&mut self, wide: &Value, narrow: &Value, at: &str) {
        let (w, n) = (kinds(wide), kinds(narrow));
        let (took, takes) = if self.way == Way::In { (&n, &w) } else { (&w, &n) };
        if !w.is_empty() {
            let has = |k: &String| w.contains(k) || (k == "integer" && w.contains(&"number".into()));
            if n.is_empty() || !n.iter().all(has) {
                self.all.push(format!("{at} was {} and is {}", say(took), say(takes)));
                return;
            }
        }
        match (values(wide), values(narrow)) {
            // An answer can have values that nobody knew before.
            (Some(_), Some(_)) if self.way == Way::Out => {}
            (Some(_), None) if self.way == Way::Out => self.all.push(format!("{at} can be anything now")),
            (Some(w), Some(n)) => {
                for gone in n.iter().filter(|v| !w.contains(v)) {
                    self.all.push(format!("{at} can no longer be {gone}"));
                }
            }
            (Some(_), None) => self.all.push(format!("{at} can only be some values now")),
            _ => {}
        }
        for limit in LIMITS {
            if wide.get(limit).is_some() && wide.get(limit) != narrow.get(limit) && self.way == Way::In {
                self.all.push(format!("{at} has another limit: {limit}"));
            }
        }
        if wide["items"].is_object() && narrow["items"].is_object() {
            self.fits(&wide["items"], &narrow["items"], &format!("each of {at}"));
        }
        if wide["additionalProperties"].is_object() && narrow["additionalProperties"].is_object() {
            self.fits(&wide["additionalProperties"], &narrow["additionalProperties"], &format!("each in {at}"));
        }
        let (has, had) = (&wide["properties"], &narrow["properties"]);
        let (must, given) = (names(&wide["required"]), names(&narrow["required"]));
        for field in must.difference(&given) {
            self.all.push(match self.way {
                Way::In => format!("{at}.{field} has to be given now"),
                Way::Out => format!("{at}.{field} can be missing now"),
            });
        }
        let old = if self.way == Way::In { had } else { has };
        let new = if self.way == Way::In { has } else { had };
        for (field, _) in old.as_object().into_iter().flatten() {
            if new.get(field).is_none() {
                // A map takes any name.
                if !(self.way == Way::In && wide["additionalProperties"].is_object()) && !must.contains(field.as_str())
                {
                    self.all.push(format!("{at}.{field} is gone"));
                }
            } else {
                self.fits(&has[field], &had[field], &format!("{at}.{field}"));
            }
        }
        if wide["additionalProperties"] == false && self.way == Way::In {
            for (field, _) in had.as_object().into_iter().flatten().filter(|(f, _)| has.get(f).is_none()) {
                self.all.push(format!("{at}.{field} is refused now"));
            }
        }
    }
}
fn say(kinds: &[String]) -> String {
    if kinds.is_empty() { "anything".into() } else { kinds.join(" or ") }
}
