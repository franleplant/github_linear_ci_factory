//! Inputs for any operation, made from its schema. Checks that run over the whole registry use
//! these, so an operation added tomorrow is covered without anyone writing a case for it.

use crate::rng::Rng;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Text that has been seen in answers, by the name of the field it was in, so that inputs can
/// name things that exist.
#[derive(Clone, Default)]
pub struct Seen {
    seen: BTreeMap<String, BTreeSet<String>>,
    /// What was there from the beginning. It stays likely however much is seen later, so that a
    /// good part of what happens is about the same few things.
    first: BTreeMap<String, BTreeSet<String>>,
}

/// A workflow that anyone can start and that uses most kinds of step.
pub const WORKFLOW: &str = r#"
name = "Try"
on = [{ by_hand = true }, { event = "ticket.created", place = "team:core" }]
may = { write = ["team:core"], secrets = ["NPM_TOKEN"] }
[[steps]]
id = "build"
run = "make"
[[steps]]
id = "tell"
act = { op = "tickets.create", input = { team = "core", title = "Built" } }
"#;

/// An agent that may work in the team.
pub const AGENT: &str = r#"
name = "Helper"
instructions = "Help."
memory = true
may = { write = ["team:core"] }
"#;

impl Seen {
    /// What a request in an organization with a team called `core` can name. Fields whose text
    /// has a form of its own would otherwise almost never be right.
    pub fn first() -> Self {
        let mut seen = Self::default();
        let known = [
            ("team", "core"),
            ("place", "team:core"),
            ("place", "org"),
            ("budget", "org"),
            ("budget", "team:core"),
            ("text", WORKFLOW),
            ("text", AGENT),
            ("url", "https://example.com/plumbline"),
            ("name", "NPM_TOKEN"),
            ("value", "npm_0123456789"),
            ("hash", "2c70e12b7a0646f92279f427c7b38e7334d8e5389cff167a1dc30e73f826b683"),
            ("key", "key"),
        ];
        known.iter().for_each(|(field, text)| seen.add(field, text));
        seen.stay();
        seen
    }
    /// Keeps what has been seen up to now likely.
    pub fn stay(&mut self) {
        self.first = self.seen.clone();
    }
    /// The same as [`Seen::learn`], and that what an operation answers with, such as a `Run`, is
    /// what a field called `run` asks for.
    pub fn learn_from(&mut self, op: &str, output: &Value, answer: &Value) {
        self.learn(answer);
        // `projects.create` answers with a project, whatever it calls it.
        let area = op.split('.').next().unwrap_or_default();
        if let (Some(one), Some(id)) = (area.strip_suffix('s'), answer["id"].as_str()) {
            self.add(one, id);
        }
        if let (Some(kind), Some(id)) = (output["title"].as_str(), answer["id"].as_str()) {
            let kind = kind.to_lowercase();
            self.add(&kind, id);
            // People talk in a channel, and about a ticket, under its name.
            if ["channel", "ticket"].contains(&kind.as_str()) {
                self.add("conversation", &format!("{kind}:{id}"));
            }
        }
    }
    pub fn add(&mut self, field: &str, text: &str) {
        self.seen.entry(field.into()).or_default().insert(text.into());
    }
    /// Remembers every short text in an answer.
    pub fn learn(&mut self, answer: &Value) {
        match answer {
            Value::Object(o) => {
                for (k, v) in o {
                    match v {
                        Value::String(s) if s.len() <= 80 => self.add(k, s),
                        other => {
                            // What is called `agent` in an answer is what a field `agent` asks for.
                            if let Some(id) = other["id"].as_str() {
                                self.add(k, id);
                            }
                            // And one of its `threads` is what a field `thread` asks for.
                            for one in other.as_array().into_iter().flatten() {
                                if let Some(id) = one["id"].as_str() {
                                    self.add(k.strip_suffix('s').unwrap_or(k), id);
                                }
                            }
                            self.learn(other);
                        }
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|v| self.learn(v)),
            _ => {}
        }
    }
    fn pick(&self, rng: &mut Rng, field: &str) -> Option<String> {
        let first = self.first.get(field).filter(|_| rng.one_in(2));
        let of = first.or_else(|| self.seen.get(field)).filter(|s| !s.is_empty())?;
        of.iter().nth(rng.below(of.len())).cloned()
    }
}

fn text(rng: &mut Rng, seen: &Seen, field: &str) -> String {
    let found = match rng.below(10) {
        0..=5 => seen.pick(rng, field).or_else(|| seen.pick(rng, "id")),
        6..=7 => seen.pick(rng, "id").or_else(|| seen.pick(rng, field)),
        _ => None,
    };
    found.unwrap_or_else(|| {
        let odd = ["", "x", "core", "team:core", " padded ", "Zoë ☕ \"quoted\"\nline", "../../etc", "\u{0}", "0"];
        odd[rng.below(odd.len())].to_owned()
    })
}

/// Something the schema allows, most of the time. `field` is the name it will be given under.
pub fn make(rng: &mut Rng, seen: &Seen, root: &Value, schema: &Value, field: &str) -> Value {
    if let Some(name) = schema["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
        return make(rng, seen, root, &root["$defs"][name], field);
    }
    if let Some(c) = schema.get("const") {
        return c.clone();
    }
    if let Some(of) = schema["enum"].as_array().filter(|e| !e.is_empty()) {
        return of[rng.below(of.len())].clone();
    }
    for any in ["oneOf", "anyOf"] {
        if let Some(of) = schema[any].as_array().filter(|a| !a.is_empty()) {
            let one = &of[rng.below(of.len())];
            return make(rng, seen, root, one, field);
        }
    }
    let kind = match &schema["type"] {
        Value::Array(kinds) => kinds[rng.below(kinds.len())].as_str(),
        one => one.as_str(),
    };
    match kind {
        Some("string") => text(rng, seen, field).into(),
        Some("integer") => json!([0, 1, 2, 5, 100, 1_000_000][rng.below(6)]),
        Some("number") => json!([0.0, 0.5, 1.0, 1e9][rng.below(4)]),
        Some("boolean") => rng.one_in(2).into(),
        Some("array") => (0..rng.below(3)).map(|_| make(rng, seen, root, &schema["items"], field)).collect(),
        Some("null") => Value::Null,
        _ => object(rng, seen, root, schema),
    }
}

fn object(rng: &mut Rng, seen: &Seen, root: &Value, schema: &Value) -> Value {
    let mut out = Map::new();
    let required: BTreeSet<&str> =
        schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    // Half of the time only what has to be there, because one thing that does not fit refuses it all.
    let plain = rng.one_in(2);
    let fields = schema["properties"].as_object();
    let optional: Vec<&String> =
        fields.into_iter().flatten().map(|(name, _)| name).filter(|n| !required.contains(n.as_str())).collect();
    // And of those half of the time one thing more, for those that ask for one of several.
    let one = (plain && !optional.is_empty() && rng.one_in(2)).then(|| optional[rng.below(optional.len())]);
    for (name, s) in fields.into_iter().flatten() {
        // Now and then something required is missing, which has to be refused everywhere alike.
        let given = if required.contains(name.as_str()) {
            !rng.one_in(40)
        } else {
            one == Some(name) || !plain && rng.one_in(3)
        };
        if given {
            out.insert(name.clone(), make(rng, seen, root, s, name));
        }
    }
    if schema["additionalProperties"].is_object() {
        for _ in 0..rng.below(3) {
            let key = text(rng, seen, "scope");
            out.insert(key, make(rng, seen, root, &schema["additionalProperties"], ""));
        }
    }
    out.into()
}

/// Every input that can be built from a few values for each field, and whether that is all of
/// them. For checks that go through every case within a limit.
pub fn every(root: &Value, texts: &[&str], limit: usize) -> (Vec<Value>, bool) {
    let mut whole = true;
    let all = values(root, root, texts, limit, &mut whole);
    (all, whole)
}

fn values(root: &Value, schema: &Value, texts: &[&str], limit: usize, whole: &mut bool) -> Vec<Value> {
    if let Some(name) = schema["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
        return values(root, &root["$defs"][name], texts, limit, whole);
    }
    if let Some(c) = schema.get("const") {
        return vec![c.clone()];
    }
    if let Some(of) = schema["enum"].as_array() {
        return of.clone();
    }
    for any in ["oneOf", "anyOf"] {
        if let Some(of) = schema[any].as_array() {
            return of.iter().flat_map(|s| values(root, s, texts, limit, whole)).collect();
        }
    }
    let kinds: Vec<&str> = match &schema["type"] {
        Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
        one => vec![one.as_str().unwrap_or("object")],
    };
    let mut out = Vec::new();
    for kind in kinds {
        match kind {
            "string" => out.extend(texts.iter().map(|t| json!(t))),
            "integer" | "number" => out.extend([json!(0), json!(1)]),
            "boolean" => out.extend([json!(false), json!(true)]),
            // Left out instead, which means the same.
            "null" => {}
            "array" => {
                out.push(json!([]));
                out.extend(values(root, &schema["items"], texts, limit, whole).into_iter().map(|v| json!([v])));
            }
            _ => out.extend(objects(root, schema, texts, limit, whole)),
        }
    }
    out
}

fn objects(root: &Value, schema: &Value, texts: &[&str], limit: usize, whole: &mut bool) -> Vec<Value> {
    let mut out = vec![Map::new()];
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    for (name, s) in schema["properties"].as_object().into_iter().flatten() {
        let choices = values(root, s, texts, limit, whole);
        // One more way each, if it can be left out.
        let ways = choices.len() + usize::from(!required.iter().any(|r| r == name));
        let all = out.len() * ways;
        // Spread what is kept over the whole, and not only its beginning. The rest is never made.
        let step = all.div_ceil(limit).max(1);
        *whole &= step == 1;
        // Each a little further along than the one before, or every one could end in the same choice.
        let next = (0..all).step_by(step).enumerate().map(|(n, at)| at + n % step).filter(|at| *at < all).map(|at| {
            let mut one = out[at / ways].clone();
            if let Some(c) = choices.get(at % ways) {
                one.insert(name.clone(), c.clone());
            }
            one
        });
        out = next.collect();
    }
    out.into_iter().map(Value::from).collect()
}

/// An answer without what may differ between routes: where it says which route was used, and the
/// seals over that.
pub fn whatever_the_route(answer: &Value) -> Value {
    match answer {
        Value::Object(o) => {
            let recorded = o.contains_key("route");
            let kept = o.iter().filter(|(k, _)| !recorded || !["route", "hash", "previous"].contains(&k.as_str()));
            Value::Object(kept.map(|(k, v)| (k.clone(), whatever_the_route(v))).collect())
        }
        Value::Array(a) => a.iter().map(whatever_the_route).collect(),
        // What was sent to another service is shown as it was sent.
        Value::String(s) if s.starts_with('{') => match serde_json::from_str(s) {
            Ok(inside) => whatever_the_route(&inside),
            Err(_) => answer.clone(),
        },
        other => other.clone(),
    }
}
