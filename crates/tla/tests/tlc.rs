//! Compares this reader of TLA+ with TLC, on the models themselves.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tla::{Allowed, Model, State, Value};

const MODELS: [&str; 4] = ["Tickets", "MergeQueue", "Workflows", "Messages"];

fn read(name: &str) -> String {
    std::fs::read_to_string(format!("../../spec/tla/{name}.tla")).unwrap()
}
/// The model that also says the name of each step.
fn with_names(name: &str) -> Model {
    Model::read(&[&read(name), &read(&format!("{name}Trace"))]).unwrap()
}
/// A constant as it stands in a configuration for TLC, where a word is a value of its own.
fn constant(text: &str) -> Value {
    let text = text.trim();
    if let Some(all) = text.strip_prefix('{') {
        return Value::set(all.trim_end_matches('}').split(',').map(constant));
    }
    text.parse().map_or_else(|_| Value::text(text.trim_matches('"')), Value::Int)
}
fn allowed<'m>(m: &'m Model, constants: &Json) -> Allowed<'m> {
    let given = constants.as_object().unwrap();
    let mut constants: BTreeMap<Arc<str>, Value> =
        given.iter().map(|(n, v)| (n.as_str().into(), constant(v.as_str().unwrap()))).collect();
    constants.insert("Bug".into(), "none".into());
    Allowed { model: m, constants, most: 10_000_000 }
}
/// As Python writes it, because sets are kept in that order.
fn dumped(v: &Json) -> String {
    match v {
        Json::Array(all) => format!("[{}]", all.iter().map(dumped).collect::<Vec<_>>().join(", ")),
        Json::Object(all) => {
            let all: Vec<String> = all.iter().map(|(k, v)| format!("{k:?}: {}", dumped(v))).collect();
            format!("{{{}}}", all.join(", "))
        }
        v => v.to_string(),
    }
}
/// As `spec/traces.py` writes values. It does not tell a set from a sequence.
fn written(v: &Value) -> Json {
    match v {
        Value::Bool(b) => Json::from(*b),
        Value::Int(n) => Json::from(*n),
        Value::Text(s) => Json::from(&**s),
        Value::Set(s) => {
            let mut all: Vec<Json> = s.iter().map(written).collect();
            all.sort_by_key(dumped);
            Json::from(all)
        }
        Value::Fun(f) if f.keys().zip(1..).all(|(k, n)| *k == Value::Int(n)) => f.values().map(written).collect(),
        Value::Fun(f) => {
            let name = |k: &Value| if let Value::Text(s) = k { s.to_string() } else { k.to_string() };
            f.iter().map(|(k, v)| (name(k), written(v))).collect()
        }
    }
}
/// The same however the fields of a record are ordered. Where a list holds records, its own order is
/// not looked at, because a set of them was sorted with their fields in the order TLC gave them.
fn plain(v: &Json) -> Json {
    match v {
        Json::Array(all) => {
            let mut all: Vec<Json> = all.iter().map(plain).collect();
            if all.iter().all(Json::is_object) {
                all.sort_by_key(ToString::to_string);
            }
            Json::from(all)
        }
        Json::Object(all) => {
            all.iter().map(|(k, v)| (k.clone(), plain(v))).collect::<BTreeMap<_, _>>().into_iter().collect()
        }
        v => v.clone(),
    }
}
fn shown(s: &State) -> Json {
    let all = s.iter().filter(|(n, _)| &***n != "did").map(|(n, v)| (n.to_string(), plain(&written(v))));
    all.collect::<BTreeMap<_, _>>().into_iter().collect()
}

/// Every step that TLC took is one that this finds too, with the same name and the same state after it.
#[test]
fn every_exported_step_is_found_here_too() {
    for name in ["Tickets", "TicketsOtherWays", "MergeQueue", "Workflows", "Messages"] {
        let (m, text) = (
            with_names(name.trim_end_matches("OtherWays")),
            std::fs::read_to_string(format!("../../spec/traces/{name}.jsonl")).unwrap(),
        );
        let (mut steps, mut others) = (0, 0);
        for line in text.lines() {
            let line: Json = serde_json::from_str(line).unwrap();
            let a = allowed(&m, &line["constants"]);
            let mut now: Option<State> = None;
            for step in line["steps"].as_array().unwrap() {
                let next = match &now {
                    None => a.first("TraceInit"),
                    Some(now) => a.next(now, "TraceNext", &[]),
                }
                .unwrap_or_else(|e| panic!("{name}: {e:?} after {:?}", step["action"]));
                let is = |s: &&State| {
                    plain(&written(&s["did"])) == plain(&step["action"]) && shown(s) == plain(&step["state"])
                };
                let found = next.iter().find(is);
                others += next.len() - 1;
                steps += 1;
                now = Some(found.unwrap_or_else(|| panic!("{name}: {} is not found", step["action"])).clone());
            }
        }
        println!("{name}: {steps} steps, among {others} others that were possible");
        assert!(steps > 100 && others > steps, "{name}: {steps} {others}");
    }
}

/// From the first state on, there are exactly as many states as TLC finds: no step too many, and none
/// too few. `spec/check.py` writes down how many TLC finds.
#[test]
fn there_are_as_many_states_as_tlc_finds() {
    let known: Json = serde_json::from_str(&std::fs::read_to_string("../../spec/tla/states.json").unwrap()).unwrap();
    for name in MODELS {
        for config in known[name].as_array().unwrap() {
            let (m, want) = (Model::read(&[&read(name)]).unwrap(), config["states"].as_u64().unwrap() as usize);
            let a = allowed(&m, &config["constants"]);
            let mut seen: BTreeSet<State> = a.first("Init").unwrap_or_default();
            let mut todo: Vec<State> = seen.iter().cloned().collect();
            while let Some(s) = todo.pop() {
                for n in a.next(&s, "Next", &[]).unwrap() {
                    if seen.insert(n.clone()) {
                        todo.push(n);
                    }
                }
                assert!(seen.len() <= want, "{name}: more than {want} states");
            }
            println!("{name}: {} states", seen.len());
            assert_eq!(seen.len(), want, "{name} {}", config["constants"]);
        }
    }
}
