//! The web client's types, from the same declarations the server runs on.

use app::Registry;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Named types, gathered from every schema. One name has to mean one thing.
type Names = BTreeMap<String, String>;

fn doc(schema: &Value, indent: &str) -> String {
    // What would end the comment is shown with a character that looks the same.
    let safe = |d: &str| d.replace('\n', " ").replace("*/", "*\u{2215}");
    schema["description"].as_str().map_or(String::new(), |d| format!("{indent}/** {} */\n", safe(d)))
}

fn type_of(s: &Value) -> Result<String, String> {
    if let Some(r) = s["$ref"].as_str() {
        return Ok(r.rsplit('/').next().unwrap_or(r).to_owned());
    }
    if let Some(c) = s.get("const") {
        return Ok(c.to_string());
    }
    if let Some(e) = s["enum"].as_array() {
        return Ok(e.iter().map(Value::to_string).collect::<Vec<_>>().join(" | "));
    }
    for of in ["oneOf", "anyOf"] {
        if let Some(a) = s[of].as_array() {
            return Ok(a.iter().map(type_of).collect::<Result<Vec<_>, _>>()?.join(" | "));
        }
    }
    if let Some(all) = s["allOf"].as_array() {
        return Ok(all.iter().map(type_of).collect::<Result<Vec<_>, _>>()?.join(" & "));
    }
    let one = |t: &str| {
        Ok(match t {
            "string" => "string".to_owned(),
            "integer" | "number" => "number".into(),
            "boolean" => "boolean".into(),
            "null" => "null".into(),
            "array" => format!("({})[]", type_of(&s["items"])?),
            "object" => object(s)?,
            other => return Err(format!("no TypeScript for the JSON type {other}")),
        })
    };
    match &s["type"] {
        Value::String(t) => one(t),
        Value::Array(ts) => {
            Ok(ts.iter().filter_map(Value::as_str).map(one).collect::<Result<Vec<_>, String>>()?.join(" | "))
        }
        _ => Ok("unknown".into()),
    }
}

fn object(s: &Value) -> Result<String, String> {
    let Some(properties) = s["properties"].as_object() else {
        return Ok(match &s["additionalProperties"] {
            Value::Object(o) => format!("Record<string, {}>", type_of(&Value::Object(o.clone()))?),
            // Values of any kind. Without this, nothing else is let in.
            Value::Bool(true) => "Record<string, unknown>".into(),
            _ => "Record<string, never>".into(),
        });
    };
    let empty = Vec::new();
    let required = s["required"].as_array().unwrap_or(&empty);
    let mut out = "{\n".to_owned();
    for (name, p) in properties {
        let optional = if required.iter().any(|r| r == name) { "" } else { "?" };
        let _ = writeln!(out, "{}  {name}{optional}: {};", doc(p, "  "), type_of(p)?);
    }
    out.push('}');
    Ok(out)
}

fn gather(schema: &Value, names: &mut Names) -> Result<(), String> {
    for (name, s) in schema["$defs"].as_object().unwrap_or(&Map::new()) {
        let text = format!("{}export type {name} = {};\n", doc(s, ""), type_of(s)?);
        if names.insert(name.clone(), text.clone()).is_some_and(|old| old != text) {
            return Err(format!("Two different types are called {name}. Rename one, or its schema."));
        }
    }
    Ok(())
}

pub fn client(r: &Registry) -> Result<String, String> {
    let mut names = Names::new();
    let mut ops = String::new();
    let mut facts = String::new();
    for op in r.ops.values() {
        let (input, output) = (Value::from(op.input.clone()), Value::from(op.output.clone()));
        gather(&input, &mut names)?;
        gather(&output, &mut names)?;
        let _ = write!(
            ops,
            "  /** {} */\n  \"{}\": {{ input: {}; output: {} }};\n",
            op.about,
            op.name,
            type_of(&input)?,
            type_of(&output)?
        );
        let fields: Map<String, Value> = input["properties"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(f, s)| (f.clone(), format!("{:?}", cli::command::kind(&input, s)).to_lowercase().into()))
            .collect();
        let _ = writeln!(
            facts,
            "  \"{}\": {{ title: {:?}, about: {:?}, query: {}, destructive: {}, needs: {}, fields: {} }},",
            op.name,
            op.title,
            op.about,
            op.is_query(),
            op.destructive,
            serde_json::json!(cli::command::needed(&input)),
            Value::Object(fields)
        );
    }
    let events: String = r.events.values().map(|e| format!("  {:?}: {:?},\n", e.kind, e.about)).collect();
    let types: String = names.into_values().collect();
    Ok(format!(
        "// Written by `cargo xtask generate` from the operation registry. Do not edit.
import type {{ Kind }} from \"./command\";

{types}
export interface Ops {{
{ops}}}
export type OpName = keyof Ops;

export const ops: Record<OpName, {{ title: string; about: string; query: boolean; destructive: boolean; needs: string[]; fields: Record<string, Kind> }}> = {{
{facts}}};

/** What each kind of event says happened. */
export const events: Record<string, string> = {{
{events}}};
"
    ))
}
