//! Every view as a resource, so that a client can read it by address and follow it (MCP-11).
//! `tickets.get` with the ticket `k3f9` is `plumbline://tickets/get?ticket=k3f9`.

use cli::command::{Kind, kind, needed};
use kernel::Registry;
use kernel::op::OpInfo;
use serde_json::{Map, Value, json};

const SCHEME: &str = "plumbline://";

fn address(op: &str) -> String {
    format!("{SCHEME}{}", op.replacen('.', "/", 1))
}

fn escape(text: &str) -> String {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"-._~".contains(b);
    text.bytes().map(|b| if plain(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
fn unescape(text: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        out.push(match b {
            b'%' => {
                let two = [bytes.next()?, bytes.next()?];
                u8::from_str_radix(std::str::from_utf8(&two).ok()?, 16).ok()?
            }
            b'+' => b' ',
            b => b,
        });
    }
    String::from_utf8(out).ok()
}

/// The address of a view with this input.
pub fn uri(op: &OpInfo, input: &Value) -> String {
    let schema = Value::from(op.input.clone());
    let mut query = Vec::new();
    for (f, v) in input.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()) {
        let text = match (kind(&schema, &schema["properties"][f]), v) {
            (Kind::Text, Value::String(s)) => s.clone(),
            _ => v.to_string(),
        };
        query.push(format!("{f}={}", escape(&text)));
    }
    let mark = if query.is_empty() { "" } else { "?" };
    format!("{}{mark}{}", address(op.name), query.join("&"))
}

/// The view and input an address stands for.
pub fn read<'a>(r: &'a Registry, uri: &str) -> Option<(&'a OpInfo, Value)> {
    let (path, query) = uri.strip_prefix(SCHEME)?.split_once('?').unwrap_or((uri.strip_prefix(SCHEME)?, ""));
    let op = r.ops.get(path.replacen('/', ".", 1).as_str()).filter(|o| o.is_query())?;
    let schema = Value::from(op.input.clone());
    let mut input = Map::new();
    for (f, v) in query.split('&').filter_map(|p| p.split_once('=')) {
        let text = unescape(v)?;
        let v = match kind(&schema, &schema["properties"][f]) {
            Kind::Text => Value::String(text),
            _ => serde_json::from_str(&text).ok()?,
        };
        input.insert(f.to_owned(), v);
    }
    Some((op, input.into()))
}

/// Views that need no input are listed. The others are templates.
pub fn list(r: &Registry, chosen: &dyn Fn(&str) -> bool) -> Vec<Value> {
    views(r, chosen)
        .filter(|o| needed(&Value::from(o.input.clone())).is_empty())
        .map(|o| json!({ "uri": address(o.name), "name": o.name, "title": o.title, "description": o.about, "mimeType": "application/json" }))
        .collect()
}
pub fn templates(r: &Registry, chosen: &dyn Fn(&str) -> bool) -> Vec<Value> {
    views(r, chosen)
        .filter_map(|o| {
            let schema = Value::from(o.input.clone());
            let fields: Vec<&str> = schema["properties"].as_object()?.keys().map(String::as_str).collect();
            let uri = format!("{}{{?{}}}", address(o.name), fields.join(","));
            (!fields.is_empty()).then(|| json!({ "uriTemplate": uri, "name": o.name, "title": o.title, "description": o.about, "mimeType": "application/json" }))
        })
        .collect()
}
fn views<'a>(r: &'a Registry, chosen: &'a dyn Fn(&str) -> bool) -> impl Iterator<Item = &'a OpInfo> {
    r.ops.values().filter(|o| o.is_query() && chosen(o.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::inputs::{self, Seen};
    use sim::rng::Rng;

    #[test]
    fn an_address_says_exactly_what_its_view_and_input_say() {
        let r = app::registry();
        let mut rng = Rng(5);
        let mut asked = 0;
        for op in r.ops.values().filter(|o| o.is_query()) {
            let schema = Value::from(op.input.clone());
            for _ in 0..200 {
                let mut input = inputs::make(&mut rng, &Seen::default(), &schema, &schema, "");
                input.as_object_mut().unwrap().retain(|_, v| !v.is_null());
                let uri = uri(op, &input);
                let (same, back) = read(&r, &uri).unwrap();
                assert_eq!((same.name, back), (op.name, input), "{uri}");
                asked += 1;
            }
        }
        println!("{asked} addresses");
        assert!(read(&r, "plumbline://tickets/create?team=core").is_none(), "a change is not something to read");
        assert!(read(&r, "https://example.com").is_none());
    }
}
