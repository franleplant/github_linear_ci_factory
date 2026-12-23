//! What Plumbline can do, as data: for the web client, the command line, the parity page and the
//! reference (MCP-2, MCP-15).

use kernel::Registry;
use serde_json::{Value, json};

pub fn catalog(r: &Registry) -> Value {
    let ops: Vec<Value> = r
        .ops
        .values()
        .map(|o| {
            json!({
                "name": o.name, "tool": crate::mcp::tool_name(o.name), "title": o.title, "about": o.about,
                "query": o.is_query(), "destructive": o.destructive, "needs_person": o.needs_person,
                "personal": o.personal,
                "input": o.input, "output": o.output,
            })
        })
        .collect();
    let events: Vec<Value> =
        r.events.values().map(|e| json!({ "kind": e.kind, "about": e.about, "data": e.data })).collect();
    let doors: Vec<Value> =
        crate::http::doors().iter().map(|d| json!({ "path": d.path, "what": d.what, "instead": d.instead })).collect();
    json!({ "ops": ops, "events": events, "doors": doors })
}
