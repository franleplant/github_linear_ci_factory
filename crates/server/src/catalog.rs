//! What Plumbline can do, as data: for the web client, the command line, the parity page and the
//! reference (MCP-2, MCP-15).

use kernel::Registry;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The operations of one area, and the names of all areas. For a program that carries out one command.
pub fn area(r: &Registry, area: &str) -> Value {
    let of = |name: &'static str| name.split('.').next().unwrap_or_default();
    let areas: BTreeSet<&str> = r.ops.keys().map(|o| of(o)).collect();
    json!({ "ops": ops(r, |o| of(o) == area), "areas": areas })
}

fn ops(r: &Registry, wanted: impl Fn(&'static str) -> bool) -> Vec<Value> {
    r.ops
        .values()
        .filter(|o| wanted(o.name))
        .map(|o| {
            json!({
                "name": o.name, "tool": crate::mcp::tool_name(o.name), "title": o.title, "about": o.about,
                "query": o.is_query(), "destructive": o.destructive, "needs_person": o.needs_person,
                "personal": o.personal,
                "input": o.input, "output": o.output,
            })
        })
        .collect()
}

pub fn catalog(r: &Registry) -> Value {
    let ops = ops(r, |_| true);
    let events: Vec<Value> =
        r.events.values().map(|e| json!({ "kind": e.kind, "about": e.about, "data": e.data })).collect();
    let doors: Vec<Value> =
        crate::http::doors().iter().map(|d| json!({ "path": d.path, "what": d.what, "instead": d.instead })).collect();
    json!({ "ops": ops, "events": events, "doors": doors })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_is_that_part_of_the_whole() {
        let r = app::registry();
        let whole = catalog(&r);
        let mut parts = Vec::new();
        let size = |v: &Value| v.to_string().len();
        for name in area(&r, "none of them")["areas"].as_array().unwrap() {
            let part = area(&r, name.as_str().unwrap());
            // Every command waits for this, so it has to stay small.
            assert!(size(&part) * 4 < size(&whole), "{name} is {} of {}", size(&part), size(&whole));
            parts.extend(part["ops"].as_array().unwrap().clone());
        }
        let by_name = |o: &Value| o["name"].to_string();
        let mut all = whole["ops"].as_array().unwrap().clone();
        all.sort_by_key(by_name);
        parts.sort_by_key(by_name);
        assert_eq!(parts, all);
        println!("{} bytes in all", size(&whole));
    }
}
