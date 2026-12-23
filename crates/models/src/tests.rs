//! Both ways of asking, against a service on this machine that answers with what is written here
//! and keeps what it was sent. No real provider is asked.

use crate::Providers;
use agents::talk::{
    Ask, Block, Connection, Done, Effort, Failure, Kind, Models, Picture, Raw, Stop, Tool, Trouble, Turn, Use,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;

/// Answers one request, and hands over what it was: its first line and headers, and its body.
fn service(status: &str, media: &str, answer: String) -> (String, JoinHandle<(String, Value)>) {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://localhost:{}", at.local_addr().unwrap().port());
    let head = format!(
        "HTTP/1.1 {status}\r\ncontent-type: {media}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        answer.len()
    );
    #[allow(clippy::disallowed_methods, reason = "the other end of a line needs a thread of its own")]
    let served = std::thread::spawn(move || {
        let (mut line, _) = at.accept().unwrap();
        let mut from = BufReader::new(line.try_clone().unwrap());
        let (mut top, mut length) = (String::new(), 0);
        loop {
            let mut l = String::new();
            from.read_line(&mut l).unwrap();
            if let Some(n) = l.to_lowercase().strip_prefix("content-length:") {
                length = n.trim().parse().unwrap();
            }
            if l.trim().is_empty() {
                break;
            }
            top += &l;
        }
        let mut body = vec![0; length];
        from.read_exact(&mut body).unwrap();
        line.write_all((head + &answer).as_bytes()).unwrap();
        (top, serde_json::from_slice(&body).unwrap())
    });
    (address, served)
}
fn inside() -> Providers {
    Providers::new(BTreeSet::from(["localhost".to_owned()]))
}
fn ask(kind: Kind, address: String, turns: Vec<Turn>) -> Ask {
    let input = json!({ "type": "object", "properties": { "words": { "type": "string" } } });
    Ask {
        to: Connection { kind, address, key: "sk-secret-key".into() },
        model: "claude-opus-5-6".into(),
        sees: true,
        effort: Effort::High,
        system: "Be brief.".into(),
        tools: vec![Tool { name: "find", about: "Finds.", input }],
        turns,
        most: 32_000,
    }
}
fn events(all: &[Value]) -> String {
    all.iter().map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap())).collect()
}
fn claude_says() -> String {
    let usage = json!({ "input_tokens": 12, "cache_read_input_tokens": 900, "cache_creation_input_tokens": 80, "output_tokens": 1 });
    events(&[
        json!({ "type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6", "content": [],
            "stop_reason": null, "stop_sequence": null, "usage": usage,
        } }),
        json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "thinking", "thinking": "", "signature": "" } }),
        json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "thinking_delta", "thinking": "Look first." } }),
        json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "signature_delta", "signature": "c2ln" } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "ping" }),
        json!({ "type": "content_block_start", "index": 1, "content_block": { "type": "tool_use", "id": "toolu_1", "name": "find", "input": {} } }),
        json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "input_json_delta", "partial_json": "{\"words\": \"tick" } }),
        json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "input_json_delta", "partial_json": "et\"}" } }),
        json!({ "type": "content_block_stop", "index": 1 }),
        json!({ "type": "message_delta", "delta": { "stop_reason": "tool_use", "stop_sequence": null }, "usage": { "output_tokens": 55 } }),
        json!({ "type": "message_stop" }),
    ])
}
fn failure(kind: Kind, status: &str, answer: Value) -> Failure {
    let (address, _served) = service(status, "application/json", answer.to_string());
    inside().answer(&ask(kind, address, vec![Turn::Told("Hi".into())])).unwrap_err()
}

#[test]
fn claude_is_asked_and_understood_and_hears_its_own_words_unchanged() {
    let (address, served) = service("200 OK", "text/event-stream", claude_says());
    let a = inside().answer(&ask(Kind::Anthropic, address, vec![Turn::Told("Find tickets.".into())])).unwrap();
    let (top, sent) = served.join().unwrap();
    assert!(top.starts_with("POST /v1/messages") && top.contains("sk-secret-key"), "{top}");
    assert_eq!(sent["model"], "claude-opus-5-6");
    assert_eq!((&sent["max_tokens"], &sent["output_config"]["effort"]), (&json!(32_000), &json!("high")));
    assert_eq!(sent["thinking"], json!({ "type": "adaptive", "display": "summarized" }));
    assert_eq!(sent["system"][0]["cache_control"], json!({ "type": "ephemeral" }));
    assert_eq!(sent["tools"][0]["name"], "find");
    let wants = Use { id: "toolu_1".into(), name: "find".into(), input: json!({ "words": "ticket" }) };
    assert_eq!(a.blocks, [Block::Thought("Look first.".into()), Block::Use(wants)]);
    assert_eq!(a.stop, Stop::Use);
    assert_eq!((a.used.input, a.used.output, a.used.cache_read, a.used.cache_write), (12, 55, 900, 80));

    // The next request holds the same, then the result and what a person said since, as one message.
    let (address, served) = service("200 OK", "text/event-stream", claude_says());
    let picture = Some(Picture { media: "image/png".into(), data: "aGk=".into() });
    let done = Done { id: "toolu_1".into(), text: "None.".into(), failed: true, picture };
    let turns = vec![
        Turn::Told("Find tickets.".into()),
        Turn::Model { blocks: a.blocks, raw: a.raw.clone() },
        Turn::Results(vec![done]),
        Turn::Told("Hurry.".into()),
    ];
    inside().answer(&ask(Kind::Anthropic, address, turns)).unwrap();
    let (_, again) = served.join().unwrap();
    assert_eq!((&again["system"], &again["tools"]), (&sent["system"], &sent["tools"]));
    let m = &again["messages"];
    assert_eq!(m[0], sent["messages"][0]);
    assert_eq!((&m[1]["role"], &m[1]["content"]), (&json!("assistant"), &a.raw.content));
    assert_eq!(m[1]["content"][0], json!({ "type": "thinking", "thinking": "Look first.", "signature": "c2ln" }));
    assert_eq!(m[2]["content"][0]["tool_use_id"], "toolu_1");
    assert_eq!(m[2]["content"][0]["content"][1]["source"]["data"], "aGk=");
    assert_eq!(m[2]["content"][1]["text"], "Hurry.");
    assert_eq!(m.as_array().unwrap().len(), 3);
}

#[test]
fn a_model_of_your_own_is_asked_and_understood() {
    let says = json!({
        "choices": [{ "finish_reason": "stop", "message": {
            "role": "assistant", "content": "Looking.", "reasoning_content": "Hm.", "surprise": 1,
            "tool_calls": [
                { "id": "c1", "type": "function", "function": { "name": "find", "arguments": "{\"words\":\"x\"}" } },
                { "id": "c2", "type": "function", "function": { "name": "find", "arguments": "{\"words" } },
            ],
        } }],
        "usage": { "prompt_tokens": 100, "completion_tokens": 7, "prompt_tokens_details": { "cached_tokens": 60 } },
    });
    let (address, served) = service("200 OK", "application/json", says.to_string());
    // What a model of another provider said before is told without what only that provider reads.
    let before = Turn::Model {
        blocks: vec![
            Block::Thought("T".into()),
            Block::Use(Use { id: "t1".into(), name: "find".into(), input: json!({}) }),
        ],
        raw: Raw { kind: Kind::Anthropic, content: json!([{ "type": "thinking", "signature": "s" }]) },
    };
    let picture = Some(Picture { media: "image/png".into(), data: "aGk=".into() });
    let done = Done { id: "t1".into(), text: "None.".into(), failed: false, picture };
    let turns = vec![Turn::Told("Find.".into()), before, Turn::Results(vec![done])];
    let a = inside().answer(&ask(Kind::Compatible, address + "/v1", turns)).unwrap();
    let (top, sent) = served.join().unwrap();
    assert!(top.starts_with("POST /v1/chat/completions") && top.contains("Bearer sk-secret-key"), "{top}");
    let m = &sent["messages"];
    assert_eq!((&m[0]["role"], &m[2]["tool_calls"][0]["id"]), (&json!("system"), &json!("t1")));
    assert_eq!(m[3], json!({ "role": "tool", "tool_call_id": "t1", "content": "None." }));
    assert_eq!(m[4]["content"][1]["image_url"]["url"], "data:image/png;base64,aGk=");
    assert!(!sent.to_string().contains("signature"));
    assert_eq!(a.stop, Stop::Use);
    assert_eq!(a.blocks.len(), 4);
    assert!(matches!(&a.blocks[3], Block::Use(u) if u.input == "{\"words"));
    assert_eq!((a.used.input, a.used.cache_read, a.used.output), (40, 60, 7));
    assert!(a.raw.content.get("surprise").is_none() && a.raw.content["tool_calls"][0]["id"] == "c1");
}

#[test]
fn what_went_wrong_is_told_apart_and_never_holds_the_key() {
    for kind in [Kind::Anthropic, Kind::Compatible] {
        let error = |text: &str| json!({ "type": "error", "error": { "type": "some_error", "message": text } });
        let f = failure(kind, "401 Unauthorized", error("bad key sk-secret-key"));
        assert_eq!((f.trouble, f.may_cost), (Trouble::Key, false), "{f:?}");
        assert!(!f.why.contains("sk-secret-key"), "{f:?}");
        let f = failure(kind, "429 Too Many Requests", error("Slow down."));
        assert_eq!((f.trouble, f.may_cost, f.why.as_str()), (Trouble::Busy, false, "Slow down."));
        assert_eq!(failure(kind, "529 Overloaded", error("")).trouble, Trouble::Busy);
        assert_eq!(failure(kind, "400 Bad Request", error("No.")).trouble, Trouble::Invalid);
        // Nobody listens there any more, so nothing was sent.
        let address = service("200 OK", "text/plain", String::new()).0.replace("localhost:", "localhost:1");
        let gone = address.rsplit_once(':').unwrap().0.to_owned() + ":1";
        let f = inside().answer(&ask(kind, gone, vec![Turn::Told("Hi".into())])).unwrap_err();
        assert_eq!((f.trouble, f.may_cost), (Trouble::Busy, false), "{f:?}");
    }
    // Claude breaks off in the middle. What it said until then may have to be paid for.
    let half = claude_says().split("event: message_delta").next().unwrap().to_owned();
    let (address, _served) = service("200 OK", "text/event-stream", half);
    let f = inside().answer(&ask(Kind::Anthropic, address, vec![Turn::Told("Hi".into())])).unwrap_err();
    assert_eq!((f.trouble, f.may_cost), (Trouble::Busy, true), "{f:?}");
}

#[test]
fn a_connection_in_the_open_is_only_made_to_named_places_inside() {
    let nowhere = Providers::new(BTreeSet::new());
    let f = nowhere.answer(&ask(Kind::Compatible, "http://localhost:1".into(), vec![])).unwrap_err();
    assert!(f.trouble == Trouble::Invalid && f.why.contains("REACH_INSIDE"), "{f:?}");
}
