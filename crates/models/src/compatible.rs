//! The chat completions protocol. Services differ in the details, so only what all of them
//! understand is sent, and what comes back is read forgivingly.

use crate::{Lost, invalid, refused, send};
use agents::talk::{Answer, Ask, Block, Connection, Done, Failure, Kind, Raw, Stop, Trouble, Turn, Use, Used};
use serde_json::{Map, Value, json};
use ureq::Agent;
use ureq::http::Request;

fn body(ask: &Ask) -> Value {
    let mut messages = vec![json!({ "role": "system", "content": ask.system })];
    for t in &ask.turns {
        match t {
            Turn::Told(t) => messages.push(json!({ "role": "user", "content": t })),
            Turn::Results(all) => {
                messages.extend(all.iter().map(result));
                // The answer to a tool can only be text here, so pictures follow it.
                let shown = all.iter().filter_map(|d| d.picture.as_ref().filter(|_| ask.sees).map(|p| (d, p)));
                messages.extend(shown.map(|(d, p)| {
                    let url = format!("data:{};base64,{}", p.media, p.data);
                    json!({ "role": "user", "content": [
                        { "type": "text", "text": format!("The picture {}", d.text) },
                        { "type": "image_url", "image_url": { "url": url } },
                    ] })
                }));
            }
            Turn::Model { raw, .. } if raw.kind == Kind::Compatible => messages.push(raw.content.clone()),
            Turn::Model { blocks, .. } => messages.push(said(blocks)),
        }
    }
    let tool = |t: &agents::talk::Tool| json!({ "type": "function", "function": { "name": t.name, "description": t.about, "parameters": t.input } });
    json!({
        "model": ask.model, "messages": messages, "max_tokens": ask.most, "stream": false,
        "tools": ask.tools.iter().map(tool).collect::<Vec<_>>(),
    })
}
fn result(d: &Done) -> Value {
    let content = if d.failed { format!("Failed: {}", d.text) } else { d.text.clone() };
    json!({ "role": "tool", "tool_call_id": d.id, "content": content })
}
/// Said by a model of another provider before this one took over.
fn said(blocks: &[Block]) -> Value {
    let (mut text, mut calls) = (String::new(), Vec::new());
    for b in blocks {
        match b {
            Block::Text(t) => text += t,
            Block::Thought(_) => {}
            Block::Use(u) => calls.push(json!({
                "id": u.id, "type": "function", "function": { "name": u.name, "arguments": u.input.to_string() },
            })),
        }
    }
    let mut m = json!({ "role": "assistant", "content": text });
    if !calls.is_empty() {
        m["tool_calls"] = calls.into();
    }
    m
}

pub fn answer(client: &Agent, ask: &Ask) -> Result<Answer, Failure> {
    pass(client, &ask.to, &body(ask)).map(|(a, _)| a)
}
/// Sends a request as it is.
pub fn pass(client: &Agent, to: &Connection, body: &Value) -> Result<(Answer, Value), Failure> {
    let mut request =
        Request::post(format!("{}/chat/completions", to.address)).header("content-type", "application/json");
    if !to.key.is_empty() {
        request = request.header("authorization", format!("Bearer {}", to.key));
    }
    let request = request.body(body.to_string().into_bytes());
    let request = request.map_err(|e| invalid(format!("The request could not be made: {e}.")))?;
    let reply = send(client, request).map_err(|Lost { may_have_arrived, why }| Failure {
        trouble: Trouble::Busy,
        why: format!("It could not be reached: {why}."),
        may_cost: may_have_arrived,
    })?;
    let read: Value = serde_json::from_slice(&reply.body).unwrap_or_default();
    if !(200..300).contains(&reply.status) {
        let e = &read["error"];
        let message = e["message"].as_str().or(e.as_str()).or(read["message"].as_str()).unwrap_or_default();
        return Err(refused(to, reply.status, message));
    }
    Ok((understand(body, &read)?, read))
}

fn understand(asked: &Value, read: &Value) -> Result<Answer, Failure> {
    let choice = &read["choices"][0];
    let Some(message) = choice["message"].as_object() else {
        let why =
            "It answered with something that is not a chat completion. Check the address, which usually ends in /v1.";
        return Err(Failure { trouble: Trouble::Invalid, why: why.into(), may_cost: true });
    };
    let mut blocks = Vec::new();
    for name in ["reasoning_content", "reasoning"] {
        if let Some(t) = message.get(name).and_then(Value::as_str).filter(|t| !t.is_empty()) {
            blocks.push(Block::Thought(t.into()));
            break;
        }
    }
    let text = message.get("content").and_then(Value::as_str).unwrap_or_default();
    if !text.is_empty() {
        blocks.push(Block::Text(text.into()));
    }
    let calls = message.get("tool_calls").and_then(Value::as_array).cloned().unwrap_or_default();
    for (n, c) in calls.iter().enumerate() {
        let f = &c["function"];
        let input = match &f["arguments"] {
            // What cannot be read reaches the tool as text, which says what is wrong with it.
            Value::String(s) => serde_json::from_str(s).unwrap_or_else(|_| s.clone().into()),
            v => v.clone(),
        };
        let id = c["id"].as_str().filter(|i| !i.is_empty()).map_or_else(|| format!("call-{n}"), Into::into);
        blocks.push(Block::Use(Use { id, name: f["name"].as_str().unwrap_or_default().into(), input }));
    }
    let stop = match choice["finish_reason"].as_str() {
        Some("length") => Stop::Length,
        Some("content_filter") => Stop::Refused,
        // Some say "stop" even though they asked for something.
        _ if !calls.is_empty() => Stop::Use,
        _ => Stop::End,
    };
    let u = &read["usage"];
    let cached = u["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0);
    // One that does not count is taken to have used the most it can have.
    let size = asked.to_string().len() as u64;
    let input = u["prompt_tokens"].as_u64().unwrap_or(size).max(cached);
    let output = u["completion_tokens"].as_u64().unwrap_or(asked["max_tokens"].as_u64().unwrap_or(0));
    // Only what every service takes back. Some refuse a request with their own extra fields in it.
    let mut raw = Map::new();
    raw.insert("role".into(), "assistant".into());
    raw.insert("content".into(), text.into());
    if !calls.is_empty() {
        let uses = blocks.iter().filter(|b| matches!(b, Block::Use(_))).cloned().collect::<Vec<_>>();
        raw.insert("tool_calls".into(), said(&uses)["tool_calls"].clone());
    }
    Ok(Answer {
        blocks,
        raw: Raw { kind: Kind::Compatible, content: raw.into() },
        stop,
        used: Used { input: input - cached, output, cache_read: cached, cache_write: 0 },
    })
}
