//! The history of an organization can be read in pages from either end, and nothing is left out
//! or shown twice (MCP-5, MCP-11).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{How, Side, Way};
use serde_json::{Value, json};

async fn act(s: &Side, op: &str, input: Value) -> Value {
    as_member(s, "owner", op, input).await
}
async fn as_member(s: &Side, who: &str, op: &str, input: Value) -> Value {
    s.ask(Way::Api, who, op, &input, &How::default()).await.unwrap()
}

/// Everything one way of asking finds, page by page.
async fn all(s: &Side, asked: &Value, forwards: bool, limit: usize) -> Vec<Value> {
    let mut found = Vec::new();
    let mut at = forwards.then_some(0);
    for _ in 0..1000 {
        let mut i = asked.clone();
        i["limit"] = json!(limit);
        if let Some(at) = at {
            i[if forwards { "after" } else { "before" }] = json!(at);
        }
        let page = act(s, "activity.list", i).await;
        let changes = page["changes"].as_array().unwrap();
        found.extend(changes.iter().cloned());
        let next = if forwards {
            page["more"].as_bool().unwrap().then(|| page["reached"].as_u64().unwrap())
        } else {
            page["earlier"].as_u64()
        };
        match next {
            None => return found,
            Some(n) => at = Some(n),
        }
    }
    panic!("the pages never end");
}

type Fits<'a> = &'a dyn Fn(&Value) -> bool;

/// Newest first, with what was done together in the order it was done.
fn turned(mut v: Vec<Value>) -> Vec<Value> {
    v.sort_by_key(|c| u64::MAX - c["seq"].as_u64().unwrap());
    v
}

#[tokio::test(flavor = "multi_thread")]
async fn every_page_together_is_the_whole_history_from_either_end() {
    let s = Side::new().await;
    let agent = act(&s, "access.members", json!({})).await["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["kind"] == "agent")
        .unwrap()["id"]
        .clone();
    act(&s, "access.give", json!({ "place": "team:core", "to": { "member": agent }, "level": "write" })).await;
    let mut last = String::new();
    // More than one stretch of what a request looks through at a time.
    for n in 0..230 {
        let t = act(&s, "tickets.create", json!({ "team": "core", "title": format!("Ticket {n}"), "assignee": agent }))
            .await;
        last = t["id"].as_str().unwrap().to_owned();
        if n % 40 == 0 {
            // Two changes at once, by an agent.
            as_member(&s, "agent", "tickets.claim", json!({ "ticket": last })).await;
        }
    }
    let whole = all(&s, &json!({}), true, 200).await;
    assert!(whole.len() > 250, "{}", whole.len());
    assert!(whole.windows(2).any(|w| w[0]["seq"] == w[1]["seq"]), "nothing was done together");

    let me = whole.iter().find(|c| c["kind"] == "team.created").unwrap()["by"].clone();
    let asks: [(Value, Fits); 7] = [
        (json!({}), &|_| true),
        (json!({ "kinds": ["ticket.claimed"] }), &|c| c["kind"] == "ticket.claimed"),
        (json!({ "kinds": ["team."] }), &|c| c["kind"].as_str().unwrap().starts_with("team.")),
        (json!({ "subject": format!("ticket:{last}") }), &|c| c["subject"] == format!("ticket:{last}")),
        (json!({ "by": me }), &|c| c["by"] == me),
        (json!({ "whose": "people" }), &|c| c["by"] == me && c["route"] != "system"),
        (json!({ "whose": "agents" }), &|c| c["by"] == agent && c["route"] != "system"),
    ];
    // Says which are missing or shown twice, and not everything there is.
    let same = |found: Vec<Value>, expected: &[Value], how: String| {
        let differs = (0..found.len().max(expected.len())).find(|n| found.get(*n) != expected.get(*n));
        if let Some(n) = differs {
            panic!("{how}: number {n} is {:?} and not {:?}", found.get(n), expected.get(n));
        }
    };
    for (asked, fits) in asks {
        let expected: Vec<Value> = whole.iter().filter(|c| fits(c)).cloned().collect();
        for limit in [1, 7, 200] {
            same(all(&s, &asked, true, limit).await, &expected, format!("{asked} forwards by {limit}"));
            same(
                all(&s, &asked, false, limit).await,
                &turned(expected.clone()),
                format!("{asked} backwards by {limit}"),
            );
        }
    }
}
