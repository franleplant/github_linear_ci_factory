//! Plumbline's own way to model providers, over a real connection, to the practice model: the same
//! conversation goes the same way over both protocols, and what goes wrong is told apart.
#![allow(clippy::unwrap_used)]

use agents::talk::{Answer, Ask, Block, Connection, Done, Effort, Failure, Kind, Models, Stop, Tool, Trouble, Turn};
use models::Providers;
use practice::part::read;
use practice::wire::{BUSY, CUT_OFF, MODEL, Provider, REFUSES, router};
use serde_json::json;
use std::collections::BTreeSet;
use std::time::Duration;

const KEY: &str = "a-key-for-practice";
const PART: &str = r#"
about = "Finds a ticket and says so."
when = ["Be brief", "Find tickets"]
says = [
  { thought = "Look first.", uses = [["find", { words = "ticket" }], ["find", { words = "té \"x\"" }]] },
  { find.id = 'ticket:(\w+)', text = "It is <<id>>." },
]
"#;

fn serve() -> (tokio::runtime::Runtime, String) {
    let parts = vec![read("part", PART).unwrap()];
    let at = tokio::runtime::Runtime::new().unwrap();
    let line = at.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = format!("http://localhost:{}", line.local_addr().unwrap().port());
    let provider = Provider { parts, key: KEY.into(), thinks: Duration::ZERO };
    at.spawn(async move { axum::serve(line, router(provider)).await });
    (at, address)
}
fn ask(address: &str, kind: Kind, key: &str, model: &str, turns: Vec<Turn>) -> Result<Answer, Failure> {
    let address = if kind == Kind::Compatible { format!("{address}/v1") } else { address.into() };
    Providers::new(BTreeSet::from(["localhost".into()])).answer(&Ask {
        to: Connection { kind, address, key: key.into() },
        model: model.into(),
        sees: false,
        effort: Effort::Low,
        system: "Be brief.".into(),
        tools: vec![Tool { name: "find", about: "Finds.", input: json!({ "type": "object" }) }],
        turns,
        most: 1_000,
    })
}
const BOTH: [Kind; 2] = [Kind::Anthropic, Kind::Compatible];

#[test]
fn a_conversation_goes_the_same_way_over_both_protocols() {
    let (_at, address) = serve();
    let mut all = Vec::new();
    for kind in BOTH {
        let mut turns = vec![Turn::Told("Find tickets.".into())];
        let a = ask(&address, kind, KEY, MODEL, turns.clone()).unwrap();
        assert_eq!(a.stop, Stop::Use);
        assert!(a.used.input > 0 && a.used.output > 0);
        let done = |b: &Block| match b {
            Block::Use(u) => Some(Done { id: u.id.clone(), text: "ticket:k3".into(), failed: false, picture: None }),
            _ => None,
        };
        let results = a.blocks.iter().filter_map(done).collect();
        turns.extend([Turn::Model { blocks: a.blocks.clone(), raw: a.raw }, Turn::Results(results)]);
        let b = ask(&address, kind, KEY, MODEL, turns).unwrap();
        assert_eq!((b.stop, &b.blocks), (Stop::End, &vec![Block::Text("It is k3.".into())]));
        all.push(a.blocks);
    }
    assert_eq!(all[0], all[1]);
    assert!(
        matches!(&all[0][..], [Block::Thought(_), Block::Use(_), Block::Use(u)] if u.input == json!({ "words": "té \"x\"" })),
        "{all:?}"
    );
}

#[test]
fn what_goes_wrong_is_told_apart() {
    let (_at, address) = serve();
    let hi = || vec![Turn::Told("Find tickets.".into())];
    for kind in BOTH {
        let trouble = |key, model| ask(&address, kind, key, model, hi()).unwrap_err().trouble;
        assert_eq!(trouble("another-key", MODEL), Trouble::Key);
        assert_eq!(trouble(KEY, BUSY), Trouble::Busy);
        assert_eq!(trouble(KEY, "no-such-model"), Trouble::Invalid);
        assert_eq!(ask(&address, kind, KEY, REFUSES, hi()).unwrap().stop, Stop::Refused);
        assert_eq!(ask(&address, kind, KEY, CUT_OFF, hi()).unwrap().stop, Stop::Length);
    }
}
