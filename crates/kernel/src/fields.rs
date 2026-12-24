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
