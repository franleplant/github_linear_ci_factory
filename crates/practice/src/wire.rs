//! Both protocols: the Claude API's messages, answered as a stream, and chat completions.

use crate::part::Part;
use crate::play::{self, Answer, Conversation};
use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

/// The one that answers. The others go wrong in the ways that providers do.
pub const MODEL: &str = "practice";
/// Always too busy to answer.
pub const BUSY: &str = "practice-busy";
/// Refuses every request.
pub const REFUSES: &str = "practice-refuses";
/// Its answers are cut off in the middle.
pub const CUT_OFF: &str = "practice-cut-off";
pub const MODELS: &[&str] = &[MODEL, BUSY, REFUSES, CUT_OFF];

pub struct Provider {
    pub parts: Vec<Part>,
    /// The only key it accepts. Any, if it is empty.
    pub key: String,
    /// How long it thinks before each answer, so that people can follow.
    pub thinks: Duration,
}

pub fn router(p: Provider) -> Router {
    Router::new()
        .route("/", get(about))
        .route("/v1/models", get(models))
        .route("/v1/messages", post(messages))
        .route("/v1/chat/completions", post(completions))
        // A long conversation of an agent comes back whole each time.
        .layer(DefaultBodyLimit::max(64 << 20))
        .with_state(Arc::new(p))
}

type Shared = State<Arc<Provider>>;

async fn about(State(p): Shared) -> String {
    let mut out = String::from("A practice model. It has prepared answers for these, and thinks nothing up:\n");
    for part in &p.parts {
        let _ = write!(out, "\n{}: {}\n", part.name, part.about);
        if !part.r#try.is_empty() {
            let _ = writeln!(out, "  Try: {}", part.r#try);
        }
    }
    out
}
async fn models() -> Response {
    let one = |m: &&str| json!({ "id": m, "object": "model", "type": "model", "display_name": m });
    axum::Json(json!({ "object": "list", "data": MODELS.iter().map(one).collect::<Vec<_>>() })).into_response()
}

fn error(status: StatusCode, kind: &str, message: &str) -> Response {
    let body = json!({ "type": "error", "error": { "type": kind, "message": message } });
    (status, axum::Json(body)).into_response()
}
/// What is wrong with a request before anyone answers it.
fn refused(p: &Provider, h: &HeaderMap, body: &Value) -> Option<Response> {
    // Programs give a key in either way, whichever protocol they speak.
    let bearer = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
    let key = bearer.or_else(|| h.get("x-api-key").and_then(|v| v.to_str().ok()));
    if !p.key.is_empty() && key != Some(p.key.as_str()) {
        return Some(error(
            StatusCode::UNAUTHORIZED,
            "authentication_error",
            "This is not the key of this practice model.",
        ));
    }
    let model = body["model"].as_str().unwrap_or_default();
    if model == BUSY {
        let busy = StatusCode::from_u16(529).unwrap_or(StatusCode::SERVICE_UNAVAILABLE);
        return Some(error(busy, "overloaded_error", "This practice model is always busy."));
    }
    if !MODELS.contains(&model) {
        return Some(error(
            StatusCode::NOT_FOUND,
            "not_found_error",
            &format!("There is no practice model called {model}."),
        ));
    }
    None
}
fn read(body: &str) -> Value {
    serde_json::from_str(body).unwrap_or_default()
}
async fn reply(p: &Provider, c: &Conversation) -> Answer {
    let a = play::answer(&p.parts, c);
    tokio::time::sleep(p.thinks + Duration::from_secs(play::pause(a.waited))).await;
    a
}
/// About as many tokens as a model would count.
fn tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}
fn written(a: &Answer) -> usize {
    let uses: usize = a.uses.iter().map(|(n, v)| n.len() + v.to_string().len()).sum();
    1 + tokens(&a.thought) + tokens(&a.text) + uses.div_ceil(4)
}

/// The text of a message or a result, which is either text or a list of blocks.
fn text(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(all) => all
            .iter()
            .filter_map(|b| match b["type"].as_str() {
                Some("text") => b["text"].as_str().map(Into::into),
                Some("tool_result") => Some(text(&b["content"])),
                _ => None,
            })
            .collect::<Vec<String>>()
            .join("\n"),
        _ => String::new(),
    }
}
/// The conversation in the messages of a request, which both protocols call the same.
fn conversation(system: &str, body: &Value, tool: impl Fn(&Value) -> Option<String>) -> Conversation {
    let mut heard = vec![system.to_owned()];
    for m in body["messages"].as_array().into_iter().flatten() {
        match m["role"].as_str() {
            Some("assistant") => heard.push(String::new()),
            Some("system") => {}
            _ => {
                if let Some(last) = heard.last_mut() {
                    last.push('\n');
                    last.push_str(&text(&m["content"]));
                }
            }
        }
    }
    Conversation { tools: body["tools"].as_array().into_iter().flatten().filter_map(tool).collect(), heard }
}

async fn messages(State(p): Shared, h: HeaderMap, body: String) -> Response {
    let body = read(&body);
    if let Some(r) = refused(&p, &h, &body) {
        return r;
    }
    let c = conversation(&text(&body["system"]), &body, |t| t["name"].as_str().map(Into::into));
    let a = reply(&p, &c).await;
    let sent = tokens(&body.to_string());
    ([(header::CONTENT_TYPE, "text/event-stream")], stream(&a, &body["model"], c.heard.len(), sent)).into_response()
}
/// The events of the Claude API for one answer.
fn stream(a: &Answer, model: &Value, turn: usize, sent: usize) -> String {
    let mut out = String::new();
    let mut say = |e: Value| {
        let _ = write!(out, "event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap_or_default());
    };
    let usage = json!({ "input_tokens": sent, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0, "output_tokens": 1 });
    say(json!({ "type": "message_start", "message": {
        "id": format!("msg_practice_{turn}"), "type": "message", "role": "assistant", "model": model, "content": [],
        "stop_reason": null, "stop_sequence": null, "usage": usage,
    } }));
    let stop = match model.as_str() {
        Some(REFUSES) => "refusal",
        Some(CUT_OFF) => "max_tokens",
        _ if a.uses.is_empty() => "end_turn",
        _ => "tool_use",
    };
    let mut blocks = Vec::new();
    if !a.thought.is_empty() {
        let deltas = vec![
            json!({ "type": "thinking_delta", "thinking": a.thought }),
            json!({ "type": "signature_delta", "signature": "cHJhY3RpY2U=" }),
        ];
        blocks.push((json!({ "type": "thinking", "thinking": "", "signature": "" }), deltas));
    }
    if !a.text.is_empty() {
        blocks.push((json!({ "type": "text", "text": "" }), vec![json!({ "type": "text_delta", "text": a.text })]));
    }
    for (n, (name, input)) in a.uses.iter().enumerate() {
        let start = json!({ "type": "tool_use", "id": id(turn, n), "name": name, "input": {} });
        blocks.push((start, vec![json!({ "type": "input_json_delta", "partial_json": input.to_string() })]));
    }
    if stop == "refusal" {
        blocks.clear();
    }
    for (index, (block, deltas)) in blocks.into_iter().enumerate() {
        say(json!({ "type": "content_block_start", "index": index, "content_block": block }));
        deltas.into_iter().for_each(|d| say(json!({ "type": "content_block_delta", "index": index, "delta": d })));
        say(json!({ "type": "content_block_stop", "index": index }));
    }
    let usage = json!({ "output_tokens": written(a) });
    say(json!({ "type": "message_delta", "delta": { "stop_reason": stop, "stop_sequence": null }, "usage": usage }));
    say(json!({ "type": "message_stop" }));
    out
}
fn id(turn: usize, n: usize) -> String {
    format!("practice_{turn}_{n}")
}

async fn completions(State(p): Shared, h: HeaderMap, body: String) -> Response {
    let body = read(&body);
    if let Some(r) = refused(&p, &h, &body) {
        return r;
    }
    let all = body["messages"].as_array().into_iter().flatten();
    let system: Vec<String> = all.filter(|m| m["role"] == "system").map(|m| text(&m["content"])).collect();
    let c = conversation(&system.join("\n"), &body, |t| t["function"]["name"].as_str().map(Into::into));
    let a = reply(&p, &c).await;
    let model = body["model"].as_str();
    let call = |(n, (name, input)): (usize, &(String, Value))| json!({ "id": id(c.heard.len(), n), "type": "function", "function": { "name": name, "arguments": input.to_string() } });
    let calls: Vec<Value> = a.uses.iter().enumerate().map(call).collect();
    let mut message = json!({ "role": "assistant", "content": a.text });
    if model == Some(REFUSES) {
        message["content"] = "".into();
    } else {
        if !a.thought.is_empty() {
            message["reasoning_content"] = a.thought.clone().into();
        }
        if !calls.is_empty() {
            message["tool_calls"] = calls.into();
        }
    }
    let stop = match model {
        Some(REFUSES) => "content_filter",
        Some(CUT_OFF) => "length",
        _ if a.uses.is_empty() => "stop",
        _ => "tool_calls",
    };
    axum::Json(json!({
        "id": format!("practice-{}", c.heard.len()), "object": "chat.completion", "model": model,
        "choices": [{ "index": 0, "message": message, "finish_reason": stop }],
        "usage": { "prompt_tokens": tokens(&body.to_string()), "completion_tokens": written(&a) },
    }))
    .into_response()
}
