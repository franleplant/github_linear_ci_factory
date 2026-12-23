//! Commands from operations, and back. `tickets.claim_next` is `tickets claim-next`, each field of
//! its input is an option, and the ones that are always needed can be given in order without
//! their names.

use crate::PROGRAM;
use serde_json::{Map, Value, json};

/// How to carry out an operation, whichever it is. An operation's own field wins over one of
/// these with the same name; before the area's name they always mean this.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct How {
    pub json: bool,
    pub only: Option<String>,
    pub preview: bool,
    pub key: Option<String>,
    pub expect: Option<String>,
    pub help: bool,
    /// On the copy in this folder.
    pub offline: bool,
}

pub const HOW: &str = "\
  --json              Answer in JSON, for programs.
  --only FIELD        Print one field of the answer, such as id or ticket.id.
  --preview           Say what would happen, and change nothing.
  --key TEXT          Repeating a command with the same key has no further effect.
  --expect OBJECT@N   Refuse if the object changed since version N.
  --offline           Use the copy in this folder. See `plumbline offline`.
  --input JSON        Fields as JSON. A dash reads them from standard input.";

pub fn words(op: &str) -> String {
    op.replacen('.', " ", 1).replace('_', "-")
}
pub fn option(field: &str) -> String {
    format!("--{}", field.replace('_', "-"))
}

/// What a value of this field looks like on the command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// As it is.
    Text,
    Flag,
    Json,
    /// Repeated, once for each.
    Texts,
}

fn resolve<'a>(root: &'a Value, schema: &'a Value) -> &'a Value {
    match schema["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
        Some(name) => resolve(root, &root["$defs"][name]),
        None => schema,
    }
}

/// The types a value can have, apart from null, which is the same as leaving it out.
fn types<'a>(root: &'a Value, schema: &'a Value, out: &mut Vec<&'a str>) {
    let s = resolve(root, schema);
    for any in ["oneOf", "anyOf"] {
        for one in s[any].as_array().into_iter().flatten() {
            types(root, one, out);
        }
    }
    let named = match &s["type"] {
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        Value::String(t) => vec![t.as_str()],
        _ if s["enum"].is_array() || s.get("const").is_some_and(Value::is_string) => vec!["string"],
        _ if s["oneOf"].is_array() || s["anyOf"].is_array() => vec![],
        _ => vec!["object"],
    };
    out.extend(named.into_iter().filter(|t| *t != "null"));
}

pub fn kind(root: &Value, schema: &Value) -> Kind {
    let mut found = Vec::new();
    types(root, schema, &mut found);
    if !found.is_empty() && found.iter().all(|t| *t == "string") {
        Kind::Text
    } else if found == ["boolean"] {
        Kind::Flag
    } else if found == ["array"] {
        let list = array(root, schema);
        if list.is_some_and(|s| kind(root, &s["items"]) == Kind::Text) { Kind::Texts } else { Kind::Json }
    } else {
        Kind::Json
    }
}
fn array<'a>(root: &'a Value, schema: &'a Value) -> Option<&'a Value> {
    let s = resolve(root, schema);
    if s["items"].is_object() {
        return Some(s);
    }
    ["oneOf", "anyOf"].iter().flat_map(|any| s[*any].as_array().into_iter().flatten()).find_map(|one| array(root, one))
}

/// The fields that are always needed, in the order they are declared.
pub fn needed(schema: &Value) -> Vec<&str> {
    schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

/// Reads options. `rest` starts after the operation's name, or, with `schema` null, at the start
/// of the command, and then stops at the first word that is not an option.
pub fn read(
    rest: &[String],
    schema: &Value,
    how: &mut How,
    read_all: &mut dyn FnMut() -> Result<Vec<u8>, String>,
) -> Result<(Value, usize), String> {
    let mut input = Map::new();
    let mut in_order = needed(schema).into_iter();
    let mut last = None;
    let mut at = 0;
    while let Some(word) = rest.get(at) {
        let Some(name) = word.strip_prefix("--").filter(|n| !n.is_empty()) else {
            if schema.is_null() {
                break;
            }
            // A list at the end takes all that is left.
            let list = last.filter(|f| kind(schema, &schema["properties"][*f]) == Kind::Texts);
            let field = in_order.by_ref().find(|f| !input.contains_key(*f)).or(list);
            let field = field.ok_or_else(|| format!("There is one value too many: {word}"))?;
            last = Some(field);
            give(&mut input, schema, field, word, read_all)?;
            at += 1;
            continue;
        };
        let (name, inline) = match name.split_once('=') {
            Some((n, v)) => (n, Some(v.to_owned())),
            None => (name, None),
        };
        at += 1;
        let mut value = |what: &str| match inline.clone() {
            Some(v) => Ok(v),
            None => {
                at += 1;
                rest.get(at - 1).cloned().ok_or_else(|| format!("--{name} needs {what} after it."))
            }
        };
        let field = name.replace('-', "_");
        if schema["properties"].get(&field).is_some() {
            if kind(schema, &schema["properties"][&field]) == Kind::Flag && inline.is_none() {
                input.insert(field, true.into());
            } else {
                let v = value("a value")?;
                give(&mut input, schema, &field, &v, read_all)?;
            }
            continue;
        }
        match name {
            "json" => how.json = true,
            "preview" => how.preview = true,
            "help" => how.help = true,
            "offline" => how.offline = true,
            "only" => how.only = Some(value("the name of a field")?),
            "key" => how.key = Some(value("any new text")?),
            "expect" => how.expect = Some(value("OBJECT@VERSION")?),
            // The second name is for an operation that has a field called `input`.
            "input" | "all-fields" => {
                let text = value("JSON, or a dash")?;
                let text = if text == "-" { text_of(read_all()?)? } else { text };
                let given: Value = serde_json::from_str(&text).map_err(|e| format!("--{name} is not JSON: {e}"))?;
                let Value::Object(given) = given else { return Err(format!("--{name} has to be a JSON object.")) };
                input.extend(given);
            }
            _ => {
                let known: Vec<String> =
                    schema["properties"].as_object().into_iter().flatten().map(|(f, _)| option(f)).collect();
                let hint = if known.is_empty() { String::new() } else { format!(" It takes {}.", known.join(", ")) };
                return Err(format!("There is no option --{name} here.{hint}"));
            }
        }
    }
    Ok((input.into(), at))
}

fn text_of(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "Standard input has to be text here.".into())
}

/// A dash stands for all of standard input, without the line break that ends a file. That keeps a
/// secret out of the list of commands, and lets a longer text come from a file. A field that takes
/// a file gets it whole and as it is.
fn give(
    input: &mut Map<String, Value>,
    schema: &Value,
    field: &str,
    text: &str,
    read_all: &mut dyn FnMut() -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    let file = schema["properties"][field]["contentEncoding"] == "base64";
    if text == "-" && file {
        input.insert(field.into(), crate::run::base64(&read_all()?).into());
        return Ok(());
    }
    let all = if text == "-" { Some(text_of(read_all()?)?) } else { None };
    let text = all.as_deref().map_or(text, |t| t.strip_suffix("\r\n").or(t.strip_suffix('\n')).unwrap_or(t));
    let v = match kind(schema, &schema["properties"][field]) {
        Kind::Text => json!(text),
        Kind::Texts => {
            if let Some(Value::Array(list)) = input.get_mut(field) {
                list.push(json!(text));
                return Ok(());
            }
            json!([text])
        }
        Kind::Flag | Kind::Json => serde_json::from_str(text)
            .map_err(|e| format!("{} has to be JSON, such as 5 or '{{\"a\": 1}}': {e}", option(field)))?,
    };
    input.insert(field.into(), v);
    Ok(())
}

/// Quotes for a POSIX shell, where that is needed.
pub fn quote(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-./:@%+=,".contains(c);
    if !text.is_empty() && text.chars().all(plain) { text.into() } else { format!("'{}'", text.replace('\'', "'\\''")) }
}

/// The same with whole numbers written as such, `5` and not `5.0`, which mean the same to every
/// operation.
#[allow(clippy::cast_possible_truncation)]
pub fn plain(v: &Value) -> Value {
    match v {
        Value::Number(n) => match n.as_f64().filter(|f| n.is_f64() && f.fract() == 0.0 && f.abs() < 9e15) {
            Some(f) => json!(f as i64),
            None => v.clone(),
        },
        Value::Array(a) => a.iter().map(plain).collect(),
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), plain(v))).collect::<Map<_, _>>().into(),
        _ => v.clone(),
    }
}

/// The option that takes any fields as JSON.
pub fn as_json(schema: &Value) -> &'static str {
    if schema["properties"]["input"].is_null() { "--input" } else { "--all-fields" }
}

/// The words of the command that asks for the same thing.
pub fn arguments(op: &str, schema: &Value, input: &Value) -> Vec<String> {
    let mut out: Vec<String> = words(op).split(' ').map(Into::into).collect();
    let mut odd = Map::new();
    for (field, v) in input.as_object().into_iter().flatten() {
        let how = schema["properties"].get(field).map(|s| kind(schema, s));
        let mut say = |text: &str| {
            // Joined with `=` when it could be taken for an option.
            if text.starts_with("--") {
                out.push(format!("{}={text}", option(field)));
            } else {
                out.extend([option(field), text.to_owned()]);
            }
        };
        // A dash by itself would be read as standard input.
        let dash = |v: &Value| v == "-";
        match (how, v) {
            (_, Value::Null) => {}
            (Some(Kind::Text), Value::String(s)) if s != "-" => say(s),
            (Some(Kind::Texts), Value::Array(a))
                if !a.is_empty() && a.iter().all(Value::is_string) && !a.iter().any(dash) =>
            {
                a.iter().filter_map(Value::as_str).for_each(say);
            }
            (Some(Kind::Flag), Value::Bool(true)) => out.push(option(field)),
            (Some(Kind::Flag), Value::Bool(false)) => out.push(format!("{}=false", option(field))),
            (Some(Kind::Json), v) => say(&plain(v).to_string()),
            _ => {
                odd.insert(field.clone(), plain(v));
            }
        }
    }
    if !odd.is_empty() {
        out.extend([as_json(schema).into(), Value::from(odd).to_string()]);
    }
    out
}

/// The same, ready to paste into a shell (MCP-4).
pub fn line(op: &str, schema: &Value, input: &Value) -> String {
    let words: Vec<String> = arguments(op, schema, input).iter().map(|w| quote(w)).collect();
    format!("{PROGRAM} {}", words.join(" "))
}

/// A short name for what a field takes: `text`, `number`, `read|write`.
pub fn takes(root: &Value, schema: &Value) -> String {
    let s = resolve(root, schema);
    let mut choices: Vec<String> = Vec::new();
    for one in s["enum"].as_array().into_iter().flatten() {
        choices.extend(one.as_str().map(Into::into));
    }
    for any in ["oneOf", "anyOf"] {
        for one in s[any].as_array().into_iter().flatten().filter(|o| o["type"] != "null") {
            choices.push(one["const"].as_str().map_or_else(|| takes(root, one), Into::into));
        }
    }
    if !choices.is_empty() {
        choices.dedup();
        return choices.join("|");
    }
    let mut found = Vec::new();
    types(root, s, &mut found);
    match found.first() {
        Some(&"string") => "text".into(),
        Some(&("integer" | "number")) => "number".into(),
        Some(&"boolean") => "yes or no".into(),
        Some(&"array") => array(root, s).map_or("list".into(), |a| format!("list of {}", takes(root, &a["items"]))),
        _ => match s["properties"].as_object() {
            Some(p) => format!("{{{}}}", p.keys().cloned().collect::<Vec<_>>().join(", ")),
            None => "JSON".into(),
        },
    }
}
