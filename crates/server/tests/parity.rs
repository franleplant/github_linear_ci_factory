//! G15: whatever the route, the same request gives the same result, and every operation is
//! reachable over MCP.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use server::mcp::{self, Caller};
use sim::world;
use std::sync::Arc;

const NEW: &str = "2026-07-28";

struct Side {
    engine: Engine,
    owner: String,
}
impl Side {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = world::found(&engine, "r").owner;
        Side { engine, owner }
    }
    fn mcp(&self, method: &str, mut params: Value, version: &str) -> Value {
        params["_meta"]["io.modelcontextprotocol/protocolVersion"] = json!(version);
        let actor = Actor::member(&self.owner, "mcp");
        let caller = Caller { engine: &self.engine, realm: "r", actor, areas: vec![], now: 10 };
        mcp::answer(&caller, &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })).unwrap()
    }
}

#[test]
fn every_operation_is_a_tool() {
    let s = Side::new();
    let tools = s.mcp("tools/list", json!({}), NEW)["result"]["tools"].as_array().unwrap().clone();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    let expected: Vec<String> = s.engine.registry().ops.keys().map(|o| mcp::tool_name(o)).collect();
    assert_eq!(names, expected);
    for t in &tools {
        assert!(t["name"].as_str().unwrap().chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "{}", t["name"]);
        assert_eq!(t["inputSchema"]["type"], "object", "{}", t["name"]);
    }
}

#[test]
fn mcp_and_the_api_give_the_same_results() {
    let (a, b) = (Side::new(), Side::new());
    let id = |i: usize| {
        // The same requests give the same identifiers on both sides.
        let r = world::ask(
            &a.engine,
            "r",
            &Actor::member(&a.owner, "api"),
            "tickets.list",
            json!({ "team": "core" }),
            None,
            10,
        );
        r.unwrap().output["items"][i]["id"].clone()
    };
    let mut steps: Vec<(&str, Value)> = vec![
        ("tickets.create", json!({ "team": "core", "title": "First" })),
        ("tickets.create", json!({ "team": "core", "title": "Second" })),
        ("tickets.create", json!({ "team": "core", "title": "" })),
        ("tickets.create", json!({ "team": "nowhere", "title": "Third" })),
        ("tickets.create", json!({ "titel": "Misspelt" })),
        ("access.members", json!({})),
        ("tickets.ready", json!({ "team": "core" })),
    ];
    let mut at = 0;
    while at < steps.len() {
        let (op, input) = steps[at].clone();
        let api = world::ask(&a.engine, "r", &Actor::member(&a.owner, "api"), op, input.clone(), None, 10);
        let tool = b.mcp("tools/call", json!({ "name": mcp::tool_name(op), "arguments": input }), NEW);
        let result = &tool["result"];
        assert_eq!(result["resultType"], "complete");
        match api {
            Ok(r) => assert_eq!((&result["structuredContent"], &result["isError"]), (&r.output, &json!(false)), "{op}"),
            Err(Fault::Refused(r)) => {
                let said: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
                assert_eq!((said, &result["isError"]), (json!(r), &json!(true)), "{op}");
            }
            Err(e) => panic!("{op}: {e:?}"),
        }
        at += 1;
        if at == 7 {
            let (first, second) = (id(0), id(1));
            steps.extend([
                ("tickets.link", json!({ "ticket": first, "kind": "blocked_by", "other": second })),
                ("tickets.link", json!({ "ticket": second, "kind": "child_of", "other": first })),
                ("tickets.claim", json!({ "ticket": first })),
                ("tickets.claim_next", json!({ "team": "core" })),
                ("tickets.finish", json!({ "ticket": second, "epoch": 1 })),
                ("tickets.get", json!({ "ticket": first })),
            ]);
        }
    }
}

#[test]
fn a_preview_changes_nothing_and_a_repeat_changes_nothing_more() {
    let s = Side::new();
    let call = |how: Value| {
        let arguments = json!({ "team": "core", "title": "T", "_request": how });
        s.mcp("tools/call", json!({ "name": "tickets_create", "arguments": arguments }), NEW)["result"].clone()
    };
    let count = || {
        s.mcp("tools/call", json!({ "name": "tickets_list", "arguments": { "team": "core" } }), NEW)["result"]["structuredContent"]["items"].as_array().unwrap().len()
    };
    call(json!({ "preview": true }));
    assert_eq!(count(), 0);
    let first = call(json!({ "key": "k" }));
    assert_eq!(first, call(json!({ "key": "k" })));
    assert_eq!(count(), 1);
}

#[test]
fn both_supported_versions_work_and_others_are_refused() {
    let s = Side::new();
    assert_eq!(s.mcp("server/discover", json!({}), NEW)["result"]["supportedVersions"], json!(mcp::VERSIONS));
    let hello = s.mcp("initialize", json!({ "protocolVersion": "2025-11-25" }), "2025-11-25");
    assert_eq!(hello["result"]["protocolVersion"], "2025-11-25");
    assert!(hello["result"]["resultType"].is_null());
    assert_eq!(s.mcp("tools/list", json!({}), "1999-01-01")["error"]["code"], -32022);
}
