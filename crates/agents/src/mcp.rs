//! Asking a server that speaks the Model Context Protocol (FAC-19), in version 2026-07-28, or for
//! those that do not know it yet, 2025-11-25. Each request is made by itself: nothing is kept open.

use base64::Engine as _;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use workflows::outside::{Answer, Ask, Network, Unanswered};

const NOW: &str = "2026-07-28";
const BEFORE: &str = "2025-11-25";

/// Where the server is, and what lets us in.
pub struct Server<'a> {
    pub net: &'a dyn Network,
    pub url: &'a str,
    pub headers: &'a BTreeMap<String, String>,
}
#[derive(Debug, PartialEq)]
pub enum Trouble {
    /// It does not accept the key.
    LockedOut,
    /// It did nothing, because it could not be reached or can do nothing now. In words.
    Away(String),
    /// It said no, or something that is not an answer. In words.
    Refused(String),
    /// It understood, and answered that this cannot be done.
    Said(String),
    /// Nobody knows whether it happened.
    Unknown(String),
}
impl From<Unanswered> for Trouble {
    fn from(u: Unanswered) -> Self {
        if u.may_have_arrived { Trouble::Unknown(u.why) } else { Trouble::Away(u.why) }
    }
}
/// A server of the earlier version is only recognized by how it refuses the new one.
enum Said {
    Result(Value),
    SpeaksBefore,
}

impl Server<'_> {
    /// `extra` are the parameters that a tool wants to have in headers too.
    pub fn ask(&self, method: &str, params: Value, extra: &BTreeMap<String, String>) -> Result<Value, Trouble> {
        match self.ask_now(method, params.clone(), extra)? {
            Said::Result(v) => Ok(v),
            Said::SpeaksBefore => self.ask_before(method, params),
        }
    }
    fn post(&self, more: &[(&str, &str)], body: &Value) -> Result<Answer, Unanswered> {
        let mut headers = self.headers.clone();
        headers.insert("content-type".into(), "application/json".into());
        headers.insert("accept".into(), "application/json, text/event-stream".into());
        headers.extend(more.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())));
        self.net.call(&Ask { method: "POST".into(), url: self.url.into(), headers, body: Some(body.to_string()) })
    }
    fn ask_now(&self, method: &str, mut params: Value, extra: &BTreeMap<String, String>) -> Result<Said, Trouble> {
        let name = params["name"].as_str().map(in_header);
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": NOW,
            "io.modelcontextprotocol/clientInfo": { "name": "agents", "version": "1" },
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let mut headers = vec![("mcp-protocol-version", NOW), ("mcp-method", method)];
        headers.extend(name.as_deref().map(|n| ("mcp-name", n)));
        headers.extend(extra.iter().map(|(n, v)| (n.as_str(), v.as_str())));
        let a = self.post(&headers, &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))?;
        let said = message(&a);
        let code = said.as_ref().and_then(|m| m["error"]["code"].as_i64());
        let knows_only =
            |v: &Value| v["error"]["data"]["supported"].as_array().is_some_and(|all| all.contains(&json!(BEFORE)));
        // -32022: this version is not known. -32020 and -32021 are only known to newer servers.
        let modern = matches!(code, Some(-32020 | -32021 | -32601))
            || (code == Some(-32022) && !said.as_ref().is_some_and(knows_only));
        if matches!(a.status, 400 | 404 | 405) && !modern {
            return Ok(Said::SpeaksBefore);
        }
        result(&a, said).map(Said::Result)
    }
    fn ask_before(&self, method: &str, params: Value) -> Result<Value, Trouble> {
        let hello = json!({ "protocolVersion": BEFORE, "capabilities": {}, "clientInfo": { "name": "agents", "version": "1" } });
        let a = self.post(&[], &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": hello }))?;
        let hello = result(&a, message(&a))?;
        let version = hello["protocolVersion"].as_str().unwrap_or(BEFORE).to_owned();
        let mut headers = vec![("mcp-protocol-version", version.as_str())];
        headers.extend(a.headers.get("mcp-session-id").map(|s| ("mcp-session-id", s.as_str())));
        self.post(&headers, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .map_err(|u| Trouble::Refused(u.why))?;
        let a = self.post(&headers, &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))?;
        result(&a, message(&a))
    }
}

/// The answer to our one request, whether it came alone or in a stream after other messages.
fn message(a: &Answer) -> Option<Value> {
    let ours = |v: &Value| v["id"] == 1 && (v.get("result").is_some() || v.get("error").is_some());
    if !a.media.contains("event-stream") {
        return serde_json::from_str(&a.body).ok().filter(|v: &Value| ours(v) || v.get("error").is_some());
    }
    let mut data = String::new();
    for line in a.body.lines().chain([""]) {
        if let Some(more) = line.strip_prefix("data:") {
            data += more.strip_prefix(' ').unwrap_or(more);
            data.push('\n');
        } else if line.is_empty() {
            if let Some(v) = serde_json::from_str(&data).ok().filter(ours) {
                return Some(v);
            }
            data.clear();
        }
    }
    None
}
fn result(a: &Answer, said: Option<Value>) -> Result<Value, Trouble> {
    match said {
        Some(mut v) if v.get("result").is_some() => Ok(v["result"].take()),
        Some(v) => Err(Trouble::Said(format!("It said: {}", v["error"]["message"].as_str().unwrap_or("no")))),
        None if (200..300).contains(&a.status) => Err(Trouble::Unknown("Its answer could not be read.".into())),
        None if a.status == 401 => Err(Trouble::LockedOut),
        None if matches!(a.status, 429 | 503) => Err(Trouble::Away(format!("It answered {}.", a.status))),
        None if a.status >= 500 => Err(Trouble::Unknown(format!("It answered {}.", a.status))),
        None => Err(Trouble::Refused(format!("It answered {}.", a.status))),
    }
}

/// A value as a header can hold it.
fn in_header(v: &str) -> String {
    let plain = v.bytes().all(|b| b == b' ' || b.is_ascii_graphic()) && v.trim() == v;
    if plain && !(v.starts_with("=?base64?") && v.ends_with("?=")) {
        return v.into();
    }
    format!("=?base64?{}?=", base64::engine::general_purpose::STANDARD.encode(v))
}
/// The headers in which a tool wants some of its parameters, or nothing if what it wants is not sound.
/// Such a tool has to be left out.
pub fn headers(schema: &Value, input: &Value) -> Option<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let mut names = std::collections::BTreeSet::new();
    let sound =
        |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
    let mut reached = 0;
    let mut open = vec![(schema, input)];
    while let Some((s, i)) = open.pop() {
        for (name, p) in s["properties"].as_object().into_iter().flatten() {
            let v = &i[name];
            if let Some(h) = p.get("x-mcp-header") {
                reached += 1;
                let h = h.as_str().filter(|h| sound(h))?;
                if !names.insert(h.to_ascii_lowercase())
                    || !matches!(p["type"].as_str(), Some("string" | "integer" | "boolean"))
                {
                    return None;
                }
                let v = match v {
                    Value::Null => None,
                    Value::String(s) => Some(s.clone()),
                    v => Some(v.to_string()),
                };
                out.extend(v.map(|v| (format!("mcp-param-{}", h.to_ascii_lowercase()), in_header(&v))));
            }
            open.push((p, v));
        }
    }
    // One that stands anywhere else is not allowed.
    (marks(schema) == reached).then_some(out)
}
fn marks(v: &Value) -> usize {
    match v {
        Value::Object(o) => o.iter().map(|(k, v)| usize::from(k == "x-mcp-header") + marks(v)).sum(),
        Value::Array(a) => a.iter().map(marks).sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Answers as a server of either version would, and keeps what it was asked.
    struct Fake {
        before: bool,
        heard: Mutex<Vec<Ask>>,
    }
    impl Network for Fake {
        fn call(&self, a: &Ask) -> Result<Answer, Unanswered> {
            self.heard.lock().unwrap().push(a.clone());
            let body: Value = serde_json::from_str(a.body.as_ref().unwrap()).unwrap();
            let answer =
                |status, media: &str, body: String| Answer { status, media: media.into(), body, ..Answer::default() };
            if self.before && a.headers.contains_key("mcp-method") {
                return Ok(answer(400, "text/plain", "Bad Request: no valid session".into()));
            }
            Ok(match body["method"].as_str().unwrap() {
                "initialize" => Answer {
                    headers: BTreeMap::from([("mcp-session-id".into(), "s1".into())]),
                    ..answer(
                        200,
                        "application/json",
                        json!({ "jsonrpc": "2.0", "id": 1, "result": { "protocolVersion": BEFORE } }).to_string(),
                    )
                },
                "notifications/initialized" => answer(202, "", String::new()),
                m => {
                    let note = json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": {} });
                    let end = json!({ "jsonrpc": "2.0", "id": 1, "result": { "of": m } });
                    answer(200, "text/event-stream", format!(": hi\nevent: message\ndata: {note}\n\ndata: {end}\n\n"))
                }
            })
        }
    }

    #[test]
    fn servers_of_both_versions_answer() {
        let headers = BTreeMap::from([("authorization".to_owned(), "Bearer k".to_owned())]);
        for before in [false, true] {
            let net = Fake { before, heard: Mutex::default() };
            let s = Server { net: &net, url: "https://x.example/mcp", headers: &headers };
            let said = s.ask("tools/call", json!({ "name": "Größe", "arguments": {} }), &BTreeMap::new());
            assert_eq!(said, Ok(json!({ "of": "tools/call" })));
            let heard = net.heard.lock().unwrap();
            assert!(heard.iter().all(|a| a.headers["authorization"] == "Bearer k"));
            assert_eq!(heard[0].headers["mcp-name"], "=?base64?R3LDtsOfZQ==?=");
            assert_eq!(heard.len(), if before { 4 } else { 1 });
            assert_eq!(heard.last().unwrap().headers.contains_key("mcp-session-id"), before);
        }
    }

    #[test]
    fn parameters_are_repeated_in_headers_only_where_that_is_sound() {
        let tool = |region: Value| json!({ "type": "object", "properties": { "region": region, "to": { "properties": { "n": { "type": "integer", "x-mcp-header": "N" } } } } });
        let input = json!({ "region": " a\n", "to": { "n": 4 } });
        let good = headers(&tool(json!({ "type": "string", "x-mcp-header": "Region" })), &input).unwrap();
        assert_eq!(good["mcp-param-region"], "=?base64?IGEK?=");
        assert_eq!(good["mcp-param-n"], "4");
        for bad in [
            json!({ "type": "string", "x-mcp-header": "a b" }),
            json!({ "type": "string", "x-mcp-header": "n" }),
            json!({ "type": "number", "x-mcp-header": "R" }),
            json!({ "type": "array", "items": { "type": "string", "x-mcp-header": "R" } }),
        ] {
            assert_eq!(headers(&tool(bad.clone()), &input), None, "{bad}");
        }
    }
}
