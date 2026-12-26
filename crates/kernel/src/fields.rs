//! Whether an input has only fields that its operation takes (MCP-8).
//!
//! Without this a misspelled field would be dropped in silence, and an agent would believe that what
//! it asked for was done. It goes by the schema that everyone is shown, so that what is described
//! and what is taken are the same, at any depth.

use crate::op::{Fault, OpInfo};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// One form that an object can have.
#[derive(Clone, Default)]
struct Form<'a> {
    fields: BTreeMap<&'a str, &'a Value>,
    required: Vec<&'a str>,
    /// Any other name is a key of a map, whose values look like this.
    rest: Option<&'a Value>,
}

/// A field nobody knows, and those there are at that place.
struct Unknown {
    at: String,
    known: Vec<String>,
}

pub fn check(op: &OpInfo, input: &Value) -> Result<(), Fault> {
    let schema = op.input.as_value();
    let Some(u) = unknown(schema, schema, input, "") else { return Ok(()) };
    let takes = match u.known.as_slice() {
        [] => "Nothing can be given there.".to_owned(),
        known => format!("What can be given there: {}.", known.join(", ")),
    };
    Err(Fault::invalid(format!("{} takes no field called {}, so nothing was done. {takes}", op.name, u.at)))
}

/// Why an input cannot be read, in words that lead to one that can. `None` if the schema does not say
/// it, such as for a commit that is not one.
pub fn wrong(root: &Value, input: &Value) -> Option<String> {
    amiss(root, root, input, "")
}

fn amiss(root: &Value, schema: &Value, value: &Value, at: &str) -> Option<String> {
    let choices = plain(root, schema);
    if !choices.is_empty() && !choices.iter().any(|s| admits(s, value)) {
        let place = if at.is_empty() { "The input" } else { at };
        return Some(format!("{place} is {}. It has to be {}.", given(value), wanted(root, schema)));
    }
    match value {
        Value::Object(o) => {
            let forms = forms(root, schema);
            let lacks = |f: &Form| f.required.iter().any(|r| !o.contains_key(*r));
            let one = match forms.as_slice() {
                [one] => one,
                many => match many.iter().filter(|f| f.fits(root, o)).collect::<Vec<_>>().as_slice() {
                    [one] => one,
                    [] if many.iter().all(lacks) => {
                        let place = if at.is_empty() { "The input" } else { at };
                        return Some(format!("{place} has to be {}.", wanted(root, schema)));
                    }
                    _ => return None,
                },
            };
            let missing: Vec<&str> = one.required.iter().copied().filter(|r| !o.contains_key(*r)).collect();
            if !missing.is_empty() {
                return Some(lacking(root, one, &missing, at));
            }
            o.iter().find_map(|(name, v)| {
                let here = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
                amiss(root, one.fields.get(name.as_str()).copied().or(one.rest)?, v, &here)
            })
        }
        Value::Array(items) => {
            let of = choices.iter().find_map(|s| s.get("items"))?;
            items.iter().enumerate().find_map(|(i, v)| amiss(root, of, v, &format!("{at}[{i}]")))
        }
        _ => None,
    }
}
/// All that is missing at once, with what each is, so that nobody asks once for each.
fn lacking(root: &Value, form: &Form, missing: &[&str], at: &str) -> String {
    let named = |name: &str| if at.is_empty() { name.to_owned() } else { format!("{at}.{name}") };
    let names: Vec<String> = missing.iter().map(|m| named(m)).collect();
    let mut said = format!("{} {} missing.", listed_as(&names, "and"), if names.len() == 1 { "is" } else { "are" });
    for name in missing {
        let Some(schema) = form.fields.get(name) else { continue };
        let about = schema.get("description").or_else(|| follow(root, schema)?.get("description"));
        let about = about.and_then(Value::as_str).unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
        let end = about.find(". ").map_or(about.len(), |i| i + 1);
        if end > 0 {
            said += &format!(" {name}: {}", &about[..end]);
        } else if missing.len() == 1 {
            said += &format!(" It has to be {}.", wanted(root, schema));
        }
    }
    said
}
fn listed_as(words: &[String], last: &str) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., end] => format!("{} {last} {end}", first.join(", ")),
    }
}
fn given(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(_) => "true or false".into(),
        Value::Number(n) => format!("the number {n}"),
        // Short words are repeated, because they are likely a misspelled choice.
        Value::String(s) if s.chars().count() <= 40 => format!("the text {s:?}"),
        Value::String(_) => "text".into(),
        Value::Array(_) => "a list".into(),
        Value::Object(_) => "an object".into(),
    }
}
/// What fits a schema, in words.
fn wanted(root: &Value, schema: &Value) -> String {
    let (mut exact, mut kinds) = (Vec::new(), Vec::new());
    for s in plain(root, schema) {
        exact.extend(listed(s, "enum").chain(s.get("const")).filter(|v| !v.is_null()).map(|v| match v.as_str() {
            Some(text) => text.to_owned(),
            None => v.to_string(),
        }));
        if s.get("enum").is_some() || s.get("const").is_some() {
            continue;
        }
        let types: Vec<&str> = match s.get("type") {
            Some(Value::Array(several)) => several.iter().filter_map(Value::as_str).collect(),
            Some(one) => one.as_str().into_iter().collect(),
            None => vec![],
        };
        for t in types {
            let said = match t {
                "string" => "text".to_owned(),
                "integer" => "a whole number".to_owned(),
                "number" => "a number".to_owned(),
                "boolean" => "true or false".to_owned(),
                "array" => match s.get("items").map(|i| wanted(root, i)) {
                    Some(of) if of != "anything else" => format!("a list, with each entry {of}"),
                    _ => "a list".to_owned(),
                },
                "object" => object(root, s),
                _ => continue,
            };
            if !kinds.contains(&said) {
                kinds.push(said);
            }
        }
    }
    if !exact.is_empty() {
        let one = if exact.len() == 1 { exact.remove(0) } else { format!("one of {}", exact.join(", ")) };
        kinds.insert(0, one);
    }
    if kinds.is_empty() { "anything else".to_owned() } else { listed_as(&kinds, "or") }
}
fn object(root: &Value, schema: &Value) -> String {
    let forms = forms(root, schema);
    let Some(f) = forms.first() else { return "an object".into() };
    let names: Vec<String> = if f.required.is_empty() {
        f.fields.keys().map(|k| (*k).to_owned()).collect()
    } else {
        f.required.iter().map(|r| (*r).to_owned()).collect()
    };
    if names.is_empty() { "an object".into() } else { format!("an object with {}", listed_as(&names, "and")) }
}

fn unknown(root: &Value, schema: &Value, value: &Value, at: &str) -> Option<Unknown> {
    match value {
        Value::Object(o) => {
            let mut forms = forms(root, schema);
            // Which form is meant shows in what is there. If it is none of them, reading it says so.
            if forms.len() > 1 {
                forms.retain(|f| f.fits(root, o));
            }
            let mut first = None;
            for f in &forms {
                first = first.or(Some(f.unknown(root, o, at)?));
            }
            first
        }
        Value::Array(items) => {
            let of: Vec<&Value> = plain(root, schema).into_iter().filter_map(|s| s.get("items")).collect();
            items.iter().enumerate().find_map(|(i, v)| in_all(root, &of, v, &format!("{at}[{i}]")))
        }
        _ => None,
    }
}

/// What is unknown whichever of the schemas is meant.
fn in_all(root: &Value, schemas: &[&Value], value: &Value, at: &str) -> Option<Unknown> {
    let mut first = None;
    for s in schemas {
        first = first.or(Some(unknown(root, s, value, at)?));
    }
    first
}

impl<'a> Form<'a> {
    fn fits(&self, root: &Value, o: &Map<String, Value>) -> bool {
        self.required.iter().all(|r| o.contains_key(*r))
            && self.fields.iter().all(|(name, schema)| {
                o.get(*name).is_none_or(|v| {
                    let one_of = plain(root, schema);
                    one_of.is_empty() || one_of.iter().any(|s| admits(s, v))
                })
            })
    }
    fn unknown(&self, root: &Value, o: &Map<String, Value>, at: &str) -> Option<Unknown> {
        o.iter().find_map(|(name, v)| {
            let here = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
            match self.fields.get(name.as_str()).copied().or(self.rest) {
                Some(schema) => unknown(root, schema, v, &here),
                None => Some(Unknown { at: here, known: self.fields.keys().map(|k| (*k).to_owned()).collect() }),
            }
        })
    }
    fn with(&self, other: &Form<'a>) -> Form<'a> {
        let mut both = self.clone();
        both.fields.extend(other.fields.iter());
        both.required.extend(&other.required);
        both.rest = both.rest.or(other.rest);
        both
    }
}

fn admits(schema: &Value, v: &Value) -> bool {
    let is = |t: &Value| match t.as_str() {
        Some("object") => v.is_object(),
        Some("array") => v.is_array(),
        Some("string") => v.is_string(),
        Some("boolean") => v.is_boolean(),
        Some("null") => v.is_null(),
        Some("integer" | "number") => v.is_number(),
        _ => true,
    };
    schema.get("const").is_none_or(|c| c == v)
        && schema.get("enum").and_then(Value::as_array).is_none_or(|e| e.contains(v))
        && match schema.get("type") {
            Some(Value::Array(several)) => several.iter().any(is),
            Some(one) => is(one),
            None => true,
        }
}

fn follow<'a>(root: &'a Value, schema: &'a Value) -> Option<&'a Value> {
    root.pointer(schema.get("$ref")?.as_str()?.strip_prefix('#')?)
}
fn listed<'a>(schema: &'a Value, word: &str) -> impl Iterator<Item = &'a Value> {
    schema.get(word).and_then(Value::as_array).into_iter().flatten()
}

/// The schemas behind references and choices.
fn plain<'a>(root: &'a Value, schema: &'a Value) -> Vec<&'a Value> {
    let further: Vec<&Value> = follow(root, schema)
        .into_iter()
        .chain(["anyOf", "oneOf", "allOf"].into_iter().flat_map(|w| listed(schema, w)))
        .collect();
    if further.is_empty() { vec![schema] } else { further.into_iter().flat_map(|s| plain(root, s)).collect() }
}

/// Every form of an object that a schema describes. None, if it describes no object.
fn forms<'a>(root: &'a Value, schema: &'a Value) -> Vec<Form<'a>> {
    static ANYTHING: Value = Value::Bool(true);
    let mut own = Form::default();
    let has = |word: &str| ["anyOf", "oneOf", "allOf"].contains(&word) || word == "$ref";
    let further = schema.as_object().is_some_and(|s| s.keys().any(|k| has(k)));
    let is_object = match schema.get("type") {
        Some(Value::Array(several)) => several.iter().any(|t| t == "object"),
        Some(one) => one == "object",
        None => schema.get("properties").is_some() || further,
    };
    // `true`, or only a description: anything goes.
    let open = schema.get("type").is_none() && schema.get("properties").is_none() && !further;
    if !is_object && !open {
        return Vec::new();
    }
    if let Some(p) = schema.get("properties").and_then(Value::as_object) {
        own.fields = p.iter().map(|(k, v)| (k.as_str(), v)).collect();
    }
    own.required = listed(schema, "required").filter_map(Value::as_str).collect();
    own.rest = match schema.get("additionalProperties") {
        Some(Value::Bool(false)) => None,
        Some(of) => Some(of),
        None => open.then_some(&ANYTHING),
    };
    let mut all = vec![own];
    let mut join = |these: Vec<Form<'a>>| {
        all = all.iter().flat_map(|a| these.iter().map(|b| a.with(b))).collect();
    };
    if let Some(s) = follow(root, schema) {
        join(forms(root, s));
    }
    for s in listed(schema, "allOf") {
        join(forms(root, s));
    }
    for word in ["anyOf", "oneOf"] {
        if schema.get(word).is_some() {
            // Beside fields of its own, `{}` stands for a merged choice that was left out.
            let left_out = |s: &Value| schema.get("properties").is_some() && *s == Value::Object(Map::new());
            join(
                listed(schema, word)
                    .flat_map(|s| if left_out(s) { vec![Form::default()] } else { forms(root, s) })
                    .collect(),
            );
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use schemars::{JsonSchema, schema_for};
    use serde::{Deserialize, Serialize};
    use serde_json::json;

    #[derive(Serialize, Deserialize, JsonSchema)]
    struct Whole {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        part: Option<Part>,
        #[serde(default)]
        parts: Vec<Part>,
        #[serde(default)]
        by_name: BTreeMap<String, Part>,
        #[serde(default)]
        free: Value,
        #[serde(default)]
        map: Map<String, Value>,
        #[serde(default)]
        tagged: Option<Tagged>,
        #[serde(default)]
        outside: Option<Outside>,
        #[serde(default)]
        either: Option<Either>,
        #[serde(flatten)]
        more: More,
        #[serde(flatten)]
        kind: Option<Kind>,
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    struct Part {
        #[serde(default)]
        size: u32,
        /// The same thing within itself.
        #[serde(default)]
        within: Vec<Part>,
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    struct More {
        #[serde(default)]
        extra: bool,
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    #[serde(tag = "do", rename_all = "snake_case")]
    enum Tagged {
        Write { path: String },
        Move { from: String, to: String },
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    enum Kind {
        Round { radius: u32 },
        Square { side: u32 },
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    #[serde(rename_all = "snake_case")]
    enum Outside {
        Team(String),
        Within(Part),
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    #[serde(untagged)]
    enum Either {
        Word(String),
        Part { size: u32 },
        Name { name: String },
    }

    fn found(v: &Value) -> Option<String> {
        let s = schema_for!(Whole);
        unknown(s.as_value(), s.as_value(), v, "").map(|u| u.at)
    }

    #[derive(Serialize, Deserialize, JsonSchema)]
    struct Needs {
        /// The team, such as core. It has a handle.
        team: String,
        title: String,
        #[serde(default)]
        who: Vec<Outside>,
        #[serde(default)]
        level: Option<Level>,
        #[serde(default)]
        parts: Vec<Round>,
        #[serde(default)]
        count: Option<u32>,
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    struct Round {
        label: String,
        radius: u32,
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    #[serde(rename_all = "snake_case")]
    enum Level {
        Read,
        Write,
    }

    #[test]
    fn what_cannot_be_read_says_what_can() {
        let s = schema_for!(Needs);
        let with = |name: &str, v: Value| {
            let mut all = json!({ "team": "core", "title": "a" });
            all[name] = v;
            all
        };
        for (v, said) in [
            (json!({ "title": "a" }), "team is missing. team: The team, such as core."),
            (json!({ "team": "a" }), "title is missing. It has to be text."),
            (json!({}), "team and title are missing. team: The team, such as core."),
            (with("team", json!(1)), "team is the number 1. It has to be text."),
            (
                with("who", json!(["Ada"])),
                "who[0] is the text \"Ada\". It has to be an object with team or an object with within.",
            ),
            (with("who", json!([{}])), "who[0] has to be an object with team or an object with within."),
            (with("level", json!("all")), "level is the text \"all\". It has to be one of read, write."),
            (with("parts", json!(["a"])), "parts[0] is the text \"a\". It has to be an object with label and radius."),
            (with("parts", json!([{ "label": "a" }])), "parts[0].radius is missing. It has to be a whole number."),
            (
                with("parts", json!("a")),
                "parts is the text \"a\". It has to be a list, with each entry an object with label and radius.",
            ),
        ] {
            assert!(serde_json::from_value::<Needs>(v.clone()).is_err(), "{v}");
            assert_eq!(wrong(s.as_value(), &v).as_deref(), Some(said), "{v}");
        }
        // The schema admits it, so what Rust says about it is all there is.
        assert_eq!(wrong(s.as_value(), &with("count", json!(-1))), None);
    }

    #[test]
    fn only_what_would_be_lost_is_unknown() {
        for v in [
            json!({}),
            json!({ "name": null, "part": null, "extra": true }),
            json!({ "part": { "size": 1, "within": [{ "within": [{ "size": 2 }] }] } }),
            json!({ "by_name": { "any": { "size": 1 } }, "free": { "a": { "b": 1 } }, "map": { "c": [{}] } }),
            json!({ "tagged": { "do": "write", "path": "a" } }),
            json!({ "tagged": { "do": "move", "from": "a", "to": "b" } }),
            json!({ "outside": { "team": "core" } }),
            json!({ "outside": { "within": { "size": 1 } } }),
            json!({ "either": "a" }),
            json!({ "either": { "size": 1 } }),
            json!({ "either": { "name": "a" } }),
            json!({ "kind": "round", "radius": 1 }),
        ] {
            assert_eq!(found(&v), None, "{v}");
            serde_json::from_value::<Whole>(v).unwrap();
        }
        for (v, at) in [
            (json!({ "nmae": "a" }), "nmae"),
            (json!({ "part": { "sise": 1 } }), "part.sise"),
            (json!({ "parts": [{}, { "within": [{ "sise": 1 }] }] }), "parts[1].within[0].sise"),
            (json!({ "by_name": { "any": { "sise": 1 } } }), "by_name.any.sise"),
            (json!({ "tagged": { "do": "write", "path": "a", "to": "b" } }), "tagged.to"),
            (json!({ "outside": { "within": { "sise": 1 } } }), "outside.within.sise"),
            (json!({ "either": { "size": 1, "sise": 1 } }), "either.sise"),
            (json!({ "kind": "round", "radius": 1, "side": 1 }), "side"),
        ] {
            assert_eq!(found(&v).as_deref(), Some(at), "{v}");
            // Reading it alone loses it in silence, which is what this is for.
            serde_json::from_value::<Whole>(v).unwrap();
        }
    }
}
