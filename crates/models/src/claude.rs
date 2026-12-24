//! The Claude API, through the official library, over this server's own guarded way out.

use crate::{invalid, refused, send};
use agents::talk::{
    Answer, Ask, Block, Connection, Effort, Failure, Kind, PATIENCE, Raw, Stop, Trouble, Turn, Use, Used,
};
use anthropic::transport::{AttemptOptions, Body, HttpClient, TransportError, http};
use anthropic::types::messages::{
    CacheControl, ContentBlock, EffortLevel, Message, MessageCreateParams, MessageParam, OutputConfig, StopReason,
    TextBlockParam, ThinkingConfigAdaptive, ThinkingDisplayMode, ToolUnion,
};
use anthropic::{CallError, Client, StreamError};
use serde_json::{Value, json};
use std::time::Duration;

struct Way(ureq::Agent);
impl HttpClient for Way {
    /// Waits in place. Each request has a thread of its own.
    async fn send(
        &self,
        request: http::Request<Body>,
        _: AttemptOptions,
    ) -> Result<http::Response<Body>, TransportError> {
        let (parts, body) = request.into_parts();
        let body = body.try_into_bytes().map_err(|_| TransportError::other("only a body in memory is sent"))?;
        let reply = send(&self.0, http::Request::from_parts(parts, body.to_vec()))
            .map_err(|l| if l.may_have_arrived { TransportError::io(l.why) } else { TransportError::connect(l.why) })?;
        let mut answer = http::Response::new(Body::from(reply.body));
        *answer.status_mut() = http::StatusCode::from_u16(reply.status).map_err(TransportError::other)?;
        *answer.headers_mut() = reply.headers;
        Ok(answer)
    }
}

fn params(ask: &Ask) -> MessageCreateParams {
    // Everything up to here is the same in each request of a conversation, and what follows only
    // grows, so all but the end is read from the provider's cache.
    let system = TextBlockParam::new(ask.system.as_str()).cache_control(CacheControl::ephemeral());
    let tool = |t: &agents::talk::Tool| {
        ToolUnion::from_raw(json!({ "name": t.name, "description": t.about, "input_schema": t.input }))
    };
    MessageCreateParams::new(
        ask.model.as_str(),
        messages(&ask.turns, ask.sees),
        i64::try_from(ask.most).unwrap_or(i64::MAX),
    )
    .system([system])
    .cache_control(CacheControl::ephemeral())
    .tools(ask.tools.iter().map(tool).collect::<Vec<_>>())
    .thinking(ThinkingConfigAdaptive::new().display(ThinkingDisplayMode::Summarized))
    .output_config(OutputConfig::new().effort(match ask.effort {
        Effort::Low => EffortLevel::Low,
        Effort::Medium => EffortLevel::Medium,
        Effort::High => EffortLevel::High,
        Effort::Xhigh => EffortLevel::XHigh,
        Effort::Max => EffortLevel::Max,
    }))
}
/// What people and tools said between two answers is one message.
fn messages(turns: &[Turn], sees: bool) -> Vec<MessageParam> {
    let mut out: Vec<(&str, Vec<Value>)> = Vec::new();
    for t in turns {
        let (role, blocks) = match t {
            Turn::Told(t) => ("user", vec![json!({ "type": "text", "text": t })]),
            Turn::Results(all) => (
                "user",
                all.iter()
                    .map(|d| {
                        let content = match &d.picture {
                            Some(p) if sees => json!([
                                { "type": "text", "text": d.text },
                                { "type": "image", "source": { "type": "base64", "media_type": p.media, "data": p.data } },
                            ]),
                            _ => json!(d.text),
                        };
                        json!({ "type": "tool_result", "tool_use_id": d.id, "content": content, "is_error": d.failed })
                    })
                    .collect(),
            ),
            Turn::Model { raw, .. } if raw.kind == Kind::Anthropic => {
                ("assistant", raw.content.as_array().cloned().unwrap_or_default())
            }
            // Said by a model of another provider before this one took over.
            Turn::Model { blocks, .. } => ("assistant", blocks.iter().filter_map(plain).collect()),
        };
        match out.last_mut() {
            Some((last, all)) if *last == role => all.extend(blocks),
            _ => out.push((role, blocks)),
        }
    }
    let message = |(role, content): (&str, Vec<Value>)| json!({ "role": role, "content": content });
    out.into_iter().filter(|(_, c)| !c.is_empty()).map(message).map(MessageParam::from_raw).collect()
}
fn plain(b: &Block) -> Option<Value> {
    match b {
        Block::Text(t) if !t.trim().is_empty() => Some(json!({ "type": "text", "text": t })),
        Block::Text(_) | Block::Thought(_) => None,
        Block::Use(u) => Some(json!({ "type": "tool_use", "id": u.id, "name": u.name, "input": u.input })),
    }
}

pub fn answer(client: ureq::Agent, ask: &Ask) -> Result<Answer, Failure> {
    read(&say(client, &ask.to, params(ask))?)
}
/// Hands on what a program asked, with nothing changed.
pub fn pass(client: ureq::Agent, to: &Connection, body: &Value) -> Result<(Answer, Value), Failure> {
    let params = serde_json::from_value(body.clone())
        .map_err(|e| invalid(format!("This is no request to the Claude API: {e}")))?;
    let m = say(client, to, params)?;
    let whole = serde_json::to_value(&m).map_err(|e| unkept(&e))?;
    Ok((read(&m)?, whole))
}
fn say(client: ureq::Agent, to: &Connection, params: MessageCreateParams) -> Result<Message, Failure> {
    let library = |e: String| invalid(format!("The request could not be made: {e}"));
    let claude = Client::builder()
        .api_key(to.key.as_str())
        .base_url(to.address.as_str())
        .http_client(Way(client))
        // Asked again by the agent's own loop, which counts what each attempt may cost.
        .max_retries(0)
        .max_redirects(0)
        .timeout(Duration::from_millis(PATIENCE))
        .build()
        .map_err(|e| library(e.to_string()))?;
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build();
    let runtime = runtime.map_err(|e| library(e.to_string()))?;
    // As a stream, so that no part of the way between gives up during a long silence.
    runtime.block_on(async {
        let stream = claude.messages().create_stream(params).accumulate().await.map_err(|e| failed(to, &e))?;
        stream.final_message().await.map_err(|e| broke_off(&e))
    })
}
fn unkept(e: &dyn std::error::Error) -> Failure {
    Failure { trouble: Trouble::Busy, why: format!("Its answer could not be kept: {e}."), may_cost: true }
}

fn read(m: &Message) -> Result<Answer, Failure> {
    let blocks = m.content.iter().filter_map(|b| match b {
        ContentBlock::Text(t) => Some(Block::Text(t.text.clone())),
        ContentBlock::Thinking(t) if !t.thinking.is_empty() => Some(Block::Thought(t.thinking.clone())),
        ContentBlock::ToolUse(u) => {
            let input = serde_json::to_value(&u.input).unwrap_or_default();
            Some(Block::Use(Use { id: u.id.clone(), name: u.name.clone(), input }))
        }
        _ => None,
    });
    let count = |n: Option<i64>| u64::try_from(n.unwrap_or(0)).unwrap_or(0);
    let used = Used {
        input: count(Some(m.usage.input_tokens)),
        output: count(Some(m.usage.output_tokens)),
        cache_read: count(m.usage.cache_read_input_tokens),
        cache_write: count(m.usage.cache_creation_input_tokens),
    };
    let stop = match &m.stop_reason {
        Some(StopReason::ToolUse) => Stop::Use,
        Some(StopReason::Refusal) => Stop::Refused,
        Some(StopReason::MaxTokens | StopReason::ModelContextWindowExceeded) => Stop::Length,
        _ => Stop::End,
    };
    // Kept whole, because the service checks that what it said comes back unchanged.
    let content = serde_json::to_value(&m.content).map_err(|e| unkept(&e))?;
    Ok(Answer { blocks: blocks.collect(), raw: Raw { kind: Kind::Anthropic, content }, stop, used })
}

fn failed(to: &Connection, e: &CallError) -> Failure {
    match e {
        CallError::Api(e) => {
            let mut f = refused(to, e.status().as_u16(), e.message().unwrap_or_default());
            if e.status() == http::StatusCode::PAYMENT_REQUIRED {
                f.why = "The account has no credit left. Add some in the Claude Console, at platform.claude.com, under Billing.".into();
            }
            f
        }
        CallError::Connection(e) if e.is_connect() => lost(e, false),
        CallError::Request(e) => invalid(format!("The request could not be made: {}", causes(e))),
        e => lost(e, true),
    }
}
fn broke_off(e: &StreamError) -> Failure {
    lost(e, true)
}
fn lost(e: &dyn std::error::Error, may_cost: bool) -> Failure {
    Failure { trouble: Trouble::Busy, why: format!("It could not be reached: {}.", causes(e)), may_cost }
}
/// What went wrong, down to its cause.
fn causes(e: &dyn std::error::Error) -> String {
    let mut all = vec![e.to_string()];
    let mut next = e.source();
    while let Some(e) = next {
        let text = e.to_string();
        if !all.iter().any(|a| a.contains(&text)) {
            all.push(text);
        }
        next = e.source();
    }
    all.join(": ")
}
