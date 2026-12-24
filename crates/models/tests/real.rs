//! A real provider, with a real key. Only runs when named, with `scripts/check.sh model`, because it
//! needs a key and costs a small part of a cent. The key comes from MODEL_KEY and is never printed.
#![allow(clippy::unwrap_used)]

use agents::talk::{Ask, Block, Connection, Done, Effort, Kind, Models, Stop, Tool, Trouble, Turn};
use models::Providers;
use serde_json::json;
use std::collections::BTreeSet;

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}
/// A model on this computer is only reached if `REACH_INSIDE` names its host, as for the server.
fn providers() -> Providers {
    let inside = setting("REACH_INSIDE").unwrap_or_default();
    Providers::new(inside.split(',').map(|h| h.trim().to_owned()).filter(|h| !h.is_empty()).collect::<BTreeSet<_>>())
}
fn ask(key: String, turns: Vec<Turn>) -> Ask {
    let address = setting("MODEL_ADDRESS");
    let kind = if address.is_some() { Kind::Compatible } else { Kind::Anthropic };
    let input = json!({
        "type": "object", "additionalProperties": false, "required": ["ticket"],
        "properties": { "ticket": { "type": "string" } },
    });
    Ask {
        to: Connection { kind, address: address.unwrap_or_else(|| "https://api.anthropic.com".into()), key },
        model: setting("MODEL_NAME").unwrap_or_else(|| "claude-haiku-5-5".into()),
        sees: false,
        effort: Effort::Low,
        system: "You look up tickets. Always use the tool `state` to find out how one stands, and answer in one word."
            .into(),
        tools: vec![Tool { name: "state", about: "Says how a ticket stands.", input }],
        turns,
        most: 2_000,
    }
}

#[test]
#[ignore = "needs a key"]
fn a_real_model_uses_a_tool_and_what_it_answered() {
    let key = setting("MODEL_KEY").expect("Set MODEL_KEY to the key of a model provider.");
    let models = providers();
    let told = Turn::Told("How does ticket k3f9 stand?".into());
    let a = models.answer(&ask(key.clone(), vec![told.clone()])).unwrap();
    let uses: Vec<_> = a.blocks.iter().filter_map(|b| if let Block::Use(u) = b { Some(u) } else { None }).collect();
    assert!(a.stop == Stop::Use && !uses.is_empty() && uses[0].name == "state", "{:?}", a.blocks);
    assert_eq!(uses[0].input["ticket"], "k3f9");
    assert!(a.used.output > 0, "{:?}", a.used);
    // The provider takes back what it said, and goes on from the result.
    let results = uses.iter().map(|u| Done { id: u.id.clone(), text: "purple".into(), failed: false, picture: None });
    let results = Turn::Results(results.collect());
    let turns = vec![told, Turn::Model { blocks: a.blocks.clone(), raw: a.raw }, results];
    let b = models.answer(&ask(key, turns)).unwrap();
    let text: String =
        b.blocks.iter().filter_map(|b| if let Block::Text(t) = b { Some(t.as_str()) } else { None }).collect();
    assert!(text.to_lowercase().contains("purple"), "{text}");
}

#[test]
#[ignore = "asks a real provider"]
fn a_real_provider_refuses_a_wrong_key_and_that_is_understood() {
    let told = vec![Turn::Told("How does ticket k3f9 stand?".into())];
    let f = providers().answer(&ask("sk-not-a-key-at-all".into(), told)).unwrap_err();
    assert_eq!(f.trouble, Trouble::Key, "{}", f.why);
    assert!(!f.may_cost && !f.why.contains("sk-not-a-key-at-all"));
}
