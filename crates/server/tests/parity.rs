//! G15: whatever the route, the same request gives the same result, and every operation is
//! reachable over MCP. These go through whatever is in the registry, so they cover an operation
//! from the moment it is added.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{How, NEW, OLD, Side, WAYS, Way, is_for_a_program, whoever_carried_it};
use serde_json::{Value, json};
use server::mcp;
use sim::inputs::{self, Seen};
use sim::rng::Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

/// Each history has several servers of its own in memory, so not all of them at the same time.
static AT_ONCE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(8);

#[tokio::test]
async fn every_operation_is_a_tool() {
    let s = Side::new().await;
    for version in [NEW, OLD] {
        let all = s.mcp_at("/mcp/r?areas=all", "owner", version, "tools/list", json!({})).await;
        let tools = all["result"]["tools"].as_array().unwrap().clone();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        let expected: Vec<String> = s.engine.registry().ops.keys().map(|o| mcp::tool_name(o)).collect();
        assert_eq!(names, expected);
        assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len(), "two operations share a tool name");
        for t in &tools {
            let name = t["name"].as_str().unwrap();
            // What common clients accept.
            assert!(name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "{name}");
            assert_eq!(t["inputSchema"]["type"], "object", "{name}");
            // One tool that promises something else makes a strict client refuse them all.
            let out = &t["outputSchema"];
            for (field, f) in [&t["inputSchema"], out].iter().filter_map(|s| s["properties"].as_object()).flatten() {
                assert!(f.is_object(), "{name}: {field}");
            }
            assert!(if version == OLD { out.is_null() || out["type"] == "object" } else { out.is_object() }, "{name}");
        }
    }
}

/// A field that would be lost is refused by name, or an agent that misspells one believes it was set.
#[tokio::test]
async fn no_operation_passes_over_a_field_it_does_not_take() {
    let s = Side::new().await;
    for way in WAYS {
        for op in s.engine.registry().ops.keys() {
            let refused = s.ask(way, "owner", op, &json!({ "no_such_field": 1 }), &How::default()).await.unwrap_err();
            let message = refused["message"].as_str().unwrap();
            assert!(message.starts_with(&format!("{op} takes no field called no_such_field")), "{way:?}: {message}");
        }
    }
}

/// The same random requests, by three members, over every route.
#[tokio::test(flavor = "multi_thread")]
async fn every_route_gives_the_same_results() {
    let mut runs = Vec::new();
    for seed in 0..144 {
        runs.push(tokio::spawn(async move {
            let _turn = AT_ONCE.acquire().await.unwrap();
            one_history(seed).await
        }));
    }
    let mut met: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for r in runs {
        for (op, (yes, no)) in r.await.unwrap() {
            let m = met.entry(op).or_default();
            m.0 += yes;
            m.1 += no;
        }
    }
    let all = app::registry().ops.len();
    let worked = met.values().filter(|(yes, _)| *yes > 0).count();
    let (yes, no) = met.values().fold((0, 0), |(y, n), m| (y + m.0, n + m.1));
    println!("{} operations, {worked} of them carried out at least once, {yes} yes, {no} no: {met:?}", met.len());
    assert_eq!(met.len(), all, "some operations were never asked for");
    assert!(yes > 500 && no > 500 && worked * 2 > all);
}

async fn one_history(seed: u64) -> BTreeMap<String, (u32, u32)> {
    let mut rng = Rng(seed);
    let mut sides = Vec::new();
    for way in WAYS {
        sides.push((way, Side::new().await));
    }
    let ops: Vec<_> = sides[0].1.engine.registry().ops.values().cloned().collect();
    let mut seen = Seen::first();
    for (_, side) in &sides {
        side.begin(&mut seen).await;
    }
    let mut area = String::new();
    let mut met: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut keys: Vec<(String, String, Value)> = Vec::new();
    // As many tries for each, however many operations there are.
    for step in 0..ops.len() {
        // Half of the time something in the area where the last request worked, because there is
        // something there now to work with.
        let near: Vec<_> = ops.iter().filter(|o| o.name.starts_with(&area)).collect();
        let op = if rng.one_in(2) { near[rng.below(near.len())] } else { &ops[rng.below(ops.len())] };
        let schema = Value::from(op.input.clone());
        let (mut name, mut input) = (op.name.to_owned(), inputs::make(&mut rng, &seen, &schema, &schema, ""));
        let mut how = How::default();
        if !op.is_query() {
            how.preview = rng.one_in(8);
            if rng.one_in(3) {
                how.key = Some(format!("k{step}"));
            }
            if rng.one_in(8) {
                how.expect = Some((
                    format!(
                        "ticket:{}",
                        inputs::make(&mut rng, &seen, &json!({}), &json!({ "type": "string" }), "id")
                            .as_str()
                            .unwrap()
                            .trim()
                            .replace(|c: char| !c.is_ascii_alphanumeric(), "")
                    ),
                    rng.below(30) as u64,
                ));
            }
            // An earlier request again, with its key.
            if let Some((k, o, i)) = keys.get(rng.below(keys.len() * 6 + 1)) {
                (how, name, input) = (How { key: Some(k.clone()), ..How::default() }, o.clone(), i.clone());
            } else if let Some(k) = &how.key {
                keys.push((k.clone(), name.clone(), input.clone()));
            }
        }
        let who = ["owner", "owner", "owner", "agent", "guest"][rng.below(5)];
        // Only a program reports progress, or on a topic, and a person in a browser is none.
        if name == "chat.post" && who != "agent" {
            input["progress"] = Value::Null;
        }
        if name == "pulls.comment" && who != "agent" {
            input["topic"] = Value::Null;
        }
        let later = [0, 1, 60_000, 3_600_000][rng.below(4)];
        let mut first: Option<Result<Value, Value>> = None;
        let mut told = None;
        for (way, side) in &sides {
            side.clock.fetch_add(later, Ordering::SeqCst);
            let whole = side.ask(*way, who, &name, &input, &how).await;
            if who == "agent" && whole.as_ref().is_ok_and(Value::is_object) && !how.preview {
                side.hears(*way, who, &name).await;
            }
            let mut answer = whole.as_ref().map(whoever_carried_it).map_err(whoever_carried_it);
            // How many things wait, without those that are asked only because a program did something.
            if name == "home.count"
                && let Ok(n) = &mut answer
            {
                let all = side.ask(*way, who, "home.show", &json!({}), &How::default()).await.unwrap();
                let asked = all["needs"].as_array().unwrap().iter().filter(|x| is_for_a_program(x)).count();
                n["needs"] = json!(n["needs"].as_u64().unwrap() - asked as u64);
            }
            told.get_or_insert(whole);
            match &first {
                None => first = Some(answer),
                Some(f) => assert_eq!(
                    *f, answer,
                    "seed {seed}, step {step}: {way:?} differs for {who} asking {name} {input} {how:?}"
                ),
            }
        }
        let asked = name.clone();
        let m = met.entry(name).or_default();
        match told.unwrap() {
            Ok(v) => {
                // Signing out all other devices leaves a browser its own, and a program none.
                if asked == "account.sign_out" {
                    for (_, side) in &sides {
                        side.sign_browsers_in();
                    }
                }
                m.0 += 1;
                // The guest's token was revoked, and with it every token made with it. One made in a
                // browser rightly stays, so from here on there are different tokens to work with.
                if asked == "access.revoke_token" {
                    // The same goes for any other token that was made with the revoked one. All else
                    // that happened has to be the same.
                    let mut histories: Vec<_> = sides.iter().map(|(_, side)| side.history()).collect();
                    let revoked: Vec<_> = histories.iter_mut().map(|h| h.pop().unwrap().events).collect();
                    if revoked.iter().any(|e| *e != revoked[0]) {
                        assert!(histories.iter().all(|h| *h == histories[0]), "seed {seed}: the histories differ");
                        assert!(revoked.iter().all(|e| e[0] == revoked[0][0]), "seed {seed}: {revoked:?}");
                        return met;
                    }
                    // The history names only the first token that was revoked. Where a token went with it over
                    // one route and rightly stayed over another, the same one can be made again only there.
                    let went: Vec<_> =
                        sides.iter().map(|(_, side)| side.log().last().map_or(0, |r| r.events.len())).collect();
                    if went.iter().any(|n| *n != went[0]) {
                        assert!(histories.iter().all(|h| *h == histories[0]), "seed {seed}: the histories differ");
                        return met;
                    }
                    let mut gone = false;
                    for (way, side) in &sides {
                        gone = side.ask(*way, "guest", "access.me", &json!({}), &How::default()).await.is_err();
                    }
                    if gone {
                        break;
                    }
                }
                area = asked.split_inclusive('.').next().unwrap_or_default().to_owned();
                seen.learn_from(
                    &asked,
                    &Value::from(sides[0].1.engine.registry().ops[asked.as_str()].output.clone()),
                    &v,
                );
            }
            Err(e) => {
                m.1 += 1;
                // They revoked the access token they were using.
                if e["code"] == "sign_in" {
                    let mut gone = false;
                    for (way, side) in &sides {
                        gone = side.ask(*way, "owner", "access.me", &json!({}), &How::default()).await.is_err();
                    }
                    if gone {
                        break;
                    }
                }
                assert!(e["message"].as_str().is_some_and(|m| m.ends_with('.')), "a refusal is a sentence: {e}");
                assert!(
                    ["no", "later", "after_a_change", "with_the_same_key"].contains(&e["try_again"].as_str().unwrap())
                );
            }
        }
    }
    let history = sides[0].1.history();
    for (way, side) in &sides[1..] {
        assert_eq!(history, side.history(), "seed {seed}: {way:?} left a different history");
    }
    met
}

/// Every operation with every input built from a few values for each field, over every route, in
/// one state. Nothing within those limits is left out.
#[tokio::test(flavor = "multi_thread")]
async fn no_input_within_limits_tells_the_routes_apart() {
    const LIMIT: usize = 1500;
    let registry = app::registry();
    let mut runs = Vec::new();
    for op in registry.ops.values() {
        let (name, schema) = (op.name, Value::from(op.input.clone()));
        runs.push(tokio::spawn(async move {
            let _turn = AT_ONCE.acquire().await.unwrap();
            let mut sides = Vec::new();
            for way in WAYS {
                let s = Side::new().await;
                let t = s
                    .ask(Way::Api, "owner", "tickets.create", &json!({ "team": "core", "title": "T" }), &How::default())
                    .await;
                sides.push((way, s, t.unwrap()["id"].as_str().unwrap().to_owned()));
            }
            let ticket = sides[0].2.clone();
            let (all, whole) = inputs::every(&schema, &["core", &ticket, ""], LIMIT);
            let mut asked = 0;
            for input in &all {
                for who in ["owner", "guest"] {
                    // Changes are previewed, so that each is asked in the same state.
                    let how = How { preview: true, ..How::default() };
                    let mut first = None;
                    for (way, side, _) in &sides {
                        let query = side.engine.registry().ops[name].is_query();
                        let how = if query { How::default() } else { how.clone() };
                        let answer = side.ask(*way, who, name, input, &how).await.map(|a| whoever_carried_it(&a));
                        asked += 1;
                        assert_eq!(*first.get_or_insert_with(|| answer.clone()), answer, "{way:?}: {name} {input}");
                    }
                }
            }
            (name, all.len(), whole, asked)
        }));
    }
    let (mut total, mut sampled) = (0, Vec::new());
    for r in runs {
        let (name, _, whole, asked) = r.await.unwrap();
        total += asked;
        if !whole {
            sampled.push(name);
        }
    }
    println!("{total} requests. Too many inputs to try them all, so {LIMIT} spread over them: {sampled:?}");
    assert!(sampled.len() * 3 < registry.ops.len(), "most operations should be gone through whole");
}

#[tokio::test]
async fn a_preview_changes_nothing_and_a_repeat_changes_nothing_more() {
    let mut rng = Rng(7);
    let mut s = Side::new().await;
    let mut seen = Seen::first();
    s.begin(&mut seen).await;
    let ops: Vec<_> = s.engine.registry().ops.values().filter(|o| !o.is_query()).cloned().collect();
    let mut done = BTreeMap::new();
    let mut why: BTreeMap<&str, BTreeMap<String, u32>> = BTreeMap::new();
    // As many tries, however many operations there are.
    const ENOUGH: i32 = 40;
    for step in 0..150 * ops.len() {
        // Comparing takes longer the more there is, so it begins anew now and then.
        if step % (25 * ops.len()) == 0 && step > 0 {
            (s, seen) = (Side::new().await, Seen::first());
            s.begin(&mut seen).await;
        }
        // What was carried out often enough gives its turn to something that never was.
        let mut op = &ops[step % ops.len()];
        if done.get(op.name).is_some_and(|n| *n >= ENOUGH) {
            let never: Vec<_> = ops.iter().filter(|o| !done.contains_key(o.name)).collect();
            op = never[step % never.len()];
        }
        let schema = Value::from(op.input.clone());
        let input = inputs::make(&mut rng, &seen, &schema, &schema, "");
        let before = s.history();
        let preview = s.ask(Way::Mcp, "owner", op.name, &input, &How { preview: true, ..How::default() }).await;
        assert_eq!(before, s.history(), "{}: a preview changed something", op.name);
        let how = How { key: Some(format!("k{step}")), ..How::default() };
        let first = s.ask(Way::Mcp, "owner", op.name, &input, &how).await;
        // The link for a person carries the key, and a preview has none.
        let said = |mut answer: Result<Value, Value>| {
            if let Err(Value::Object(refusal)) = &mut answer {
                refusal.remove("link");
            }
            answer
        };
        assert_eq!(said(preview), said(first.clone()), "{}: the preview said something else", op.name);
        let after = s.history();
        if let Ok(v) = &first {
            // Whoever repeats it may write the same fields in another order.
            let again = s.ask(Way::Mcp, "owner", op.name, &backwards(&input), &how).await;
            // They revoked the access token they were using.
            if again.as_ref().is_err_and(|e| e["code"] == "sign_in") {
                (s, seen) = (Side::new().await, Seen::first());
                s.begin(&mut seen).await;
                // Once is enough, because everything that was made has to be made again.
                done.insert(op.name, ENOUGH);
                continue;
            }
            assert_eq!(first, again, "{}", op.name);
            assert_eq!(after, s.history(), "{}: a repeat changed something", op.name);
            seen.learn_from(op.name, &Value::from(op.output.clone()), v);
            *done.entry(op.name).or_insert(0) += 1;
        } else if let Err(e) = &first {
            *why.entry(op.name).or_default().entry(format!("{} {}", e["code"], e["message"])).or_insert(0) += 1;
        }
    }
    why.retain(|op, _| !done.contains_key(op));
    println!("{} of {} were carried out.", done.len(), ops.len());
    println!("carried out: {done:?}\nalways refused, and with what: {why:#?}");
    assert!(done.len() * 2 > ops.len());
}

fn backwards(v: &Value) -> Value {
    match v {
        Value::Object(o) => o.iter().rev().map(|(k, v)| (k.clone(), backwards(v))).collect(),
        Value::Array(a) => a.iter().map(backwards).collect(),
        other => other.clone(),
    }
}

#[tokio::test]
async fn actions_with_consequences_say_so() {
    // Clients offer a preview first for these (MCP-10), so an area has to mark them.
    let telling = ["delete", "remove", "merge", "deploy", "revoke", "give", "purge", "transfer"];
    let mut silent = Vec::new();
    for op in app::registry().ops.values() {
        let verb = op.name.split_once('.').unwrap().1;
        // These can be taken back, or change nothing that anyone would miss.
        let mild = [
            "pulls.auto_merge",
            "pulls.try_merge",
            "queue.remove",
            "chat.remove_member",
            "code.cancel_transfer",
            "code.offered_transfer",
            "decisions.give_back",
            "inbox.remove_device",
            // Assigning a ticket does the same. Its run can be stopped, and the ticket given to someone else.
            "tickets.give",
            "tickets.give_out",
            // Access that is taken back as easily. It is never less than there was.
            "agents.give_access",
            // It only lets a task go on, and that can be stopped.
            "agents.give_more",
        ];
        if mild.contains(&op.name) {
            continue;
        }
        if telling.iter().any(|t| verb.split('_').any(|w| w == *t)) && !op.is_query() && !op.destructive {
            silent.push(op.name);
        }
    }
    assert!(silent.is_empty(), "these need DESTRUCTIVE = true: {silent:?}");
}

#[tokio::test]
async fn both_supported_versions_work_and_others_are_refused() {
    let s = Side::new().await;
    assert_eq!(
        s.mcp("owner", NEW, "server/discover", json!({})).await["result"]["supportedVersions"],
        json!(mcp::VERSIONS)
    );
    let hello = s.mcp("owner", OLD, "initialize", json!({ "protocolVersion": OLD })).await;
    assert_eq!(hello["result"]["protocolVersion"], OLD);
    assert!(hello["result"]["resultType"].is_null());
    // Every request of the newer version says how it is to be answered.
    let headers = |name: &str| match name {
        "mcp-protocol-version" => Some(NEW),
        "mcp-method" => Some("tools/list"),
        _ => None,
    };
    let version = json!({ "io.modelcontextprotocol/protocolVersion": NEW });
    let abilities = json!({ "io.modelcontextprotocol/clientCapabilities": {} });
    for (meta, code) in [(json!({}), -32602), (version, -32602), (abilities, -32602)] {
        let message = json!({ "id": 1, "method": "tools/list", "params": { "_meta": meta } });
        assert_eq!(mcp::headers_agree(&message, headers).unwrap_err()["error"]["code"], code);
    }
    assert_eq!(s.mcp("owner", "1999-01-01", "tools/list", json!({})).await["error"]["code"], -32022);
}
