//! Model Context Protocol, versions 2026-07-28 and 2025-11-25 (MCP-14). Every operation in the
//! registry is a tool. Nothing is remembered between requests, so any server can answer any of
//! them.

use kernel::{Actor, Engine, Fault, Registry, Request};
use serde_json::{Value, json};

pub const VERSIONS: [&str; 2] = ["2026-07-28", "2025-11-25"];

/// `tickets.claim` is `tickets_claim` here, because common clients refuse dots.
pub fn tool_name(op: &str) -> String {
    op.replace('.', "_")
}
fn op_name(r: &Registry, tool: &str) -> Option<&'static str> {
    r.ops.keys().copied().find(|op| tool_name(op) == tool)
}

fn error(id: &Value, code: i64, message: &str, data: Value) -> Value {
    let mut e = json!({ "code": code, "message": message });
    if !data.is_null() {
        e["data"] = data;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": e })
}

/// The tools of the chosen areas, or all of them (MCP-7).
fn tools(r: &Registry, areas: &[String]) -> Vec<Value> {
    let chosen = |op: &str| areas.is_empty() || areas.iter().any(|a| op.split('.').next() == Some(a));
    r.ops
        .values()
        .filter(|o| chosen(o.name))
        .map(|o| {
            let mut input = serde_json::to_value(&o.input).unwrap_or_default();
            if !o.is_query() {
                input["properties"]["_request"] = json!({
                    "type": "object",
                    "description": "How to make the change. All of it can be left out.",
                    "properties": {
                        "key": { "type": "string", "description": "Any new text. Repeating the call with the same key has no further effect." },
                        "preview": { "type": "boolean", "description": "Say what would happen, and change nothing." },
                        "expect": {
                            "type": "object",
                            "description": "Refuse if this object changed since this version.",
                            "properties": { "subject": { "type": "string" }, "version": { "type": "integer" } },
                            "required": ["subject", "version"]
                        }
                    }
                });
            }
            if input["type"].is_null() {
                input["type"] = json!("object");
            }
            json!({
                "name": tool_name(o.name), "title": o.title, "description": o.about,
                "inputSchema": input, "outputSchema": o.output,
                "annotations": { "readOnlyHint": o.is_query(), "destructiveHint": o.destructive, "openWorldHint": false }
            })
        })
        .collect()
}

pub struct Caller<'a> {
    pub engine: &'a Engine,
    pub realm: &'a str,
    pub actor: Actor,
    pub areas: Vec<String>,
    pub now: u64,
}

/// Answers one message. `None` for notifications, which have no answer.
pub fn answer(c: &Caller, message: &Value) -> Option<Value> {
    let id = message.get("id").filter(|i| !i.is_null())?;
    let params = &message["params"];
    let version = params["_meta"]["io.modelcontextprotocol/protocolVersion"].as_str();
    if let Some(v) = version.filter(|v| !VERSIONS.contains(v)) {
        let data = json!({ "supported": VERSIONS, "requested": v });
        return Some(error(id, -32022, "Unsupported protocol version", data));
    }
    let server = json!({ "name": "plumbline", "title": "Plumbline", "version": env!("CARGO_PKG_VERSION") });
    let abilities = json!({ "tools": {} });
    let mut result = match message["method"].as_str().unwrap_or_default() {
        // The older version opens with this.
        "initialize" => {
            let asked = params["protocolVersion"].as_str().filter(|v| *v == VERSIONS[1]);
            json!({ "protocolVersion": asked.unwrap_or(VERSIONS[1]), "capabilities": abilities, "serverInfo": server })
        }
        "ping" => json!({}),
        "server/discover" => json!({
            "supportedVersions": VERSIONS, "capabilities": abilities, "ttlMs": 3_600_000, "cacheScope": "public"
        }),
        "tools/list" => {
            json!({ "tools": tools(c.engine.registry(), &c.areas), "ttlMs": 3_600_000, "cacheScope": "public" })
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let Some(op) = op_name(c.engine.registry(), name) else {
                return Some(error(id, -32602, &format!("There is no tool called {name}."), Value::Null));
            };
            match call(c, op, params["arguments"].clone()) {
                Ok(r) => r,
                Err(e) => return Some(error(id, -32603, &e, Value::Null)),
            }
        }
        other => return Some(error(id, -32601, &format!("There is no method called {other}."), Value::Null)),
    };
    if version == Some(VERSIONS[0]) {
        result["resultType"] = json!("complete");
        result["_meta"]["io.modelcontextprotocol/serverInfo"] = server;
    }
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn call(c: &Caller, op: &'static str, mut input: Value) -> Result<Value, String> {
    let how = input.as_object_mut().and_then(|o| o.remove("_request")).unwrap_or_default();
    let expect = &how["expect"];
    let request = Request {
        actor: c.actor.clone(),
        op: op.into(),
        input,
        key: how["key"].as_str().map(Into::into),
        expect: expect["subject"].as_str().zip(expect["version"].as_u64()).map(|(s, v)| (s.into(), v)),
        preview: how["preview"] == true,
    };
    let preview = request.preview;
    let done = crate::who::place(c.engine, c.realm, request.actor.clone(), op, c.now)
        .and_then(|(realm, actor)| c.engine.run(&realm, Request { actor, ..request }, c.now));
    let (output, failed) = match done {
        Ok(r) if preview => (json!({ "preview": true, "would_answer": r.output, "events": r.events }), false),
        Ok(r) => (r.output, false),
        Err(Fault::Refused(r)) => (json!(r), true),
        Err(Fault::Store(_)) => return Err("Plumbline cannot reach its storage. Try again with the same key.".into()),
        Err(Fault::Broken(_)) => return Err("Something is wrong inside Plumbline. Trying again will not help.".into()),
    };
    let mut result = json!({ "content": [{ "type": "text", "text": output.to_string() }], "isError": failed });
    // A preview and a refusal do not have the shape the tool promises.
    if !failed && !preview {
        result["structuredContent"] = output;
    }
    Ok(result)
}
