//! A stand-in for a model that says what a test wants it to say.

use agents::talk::{
    Answer, Ask, Block, Connection, Done, Effort, Failure, Kind, Models, Raw, Stop, Trouble, Turn, Use, Used,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

type Lines = VecDeque<Vec<(&'static str, Value)>>;
type Answers = dyn Fn(&Ask) -> Vec<(&'static str, Value)> + Send + Sync;

#[derive(Default)]
pub struct Script {
    lines: Mutex<Lines>,
    /// For agents that work side by side: what each says, by its name.
    of: Mutex<BTreeMap<String, Lines>>,
    /// Works out every answer from what is asked, if it is set.
    answers: Mutex<Option<Box<Answers>>>,
    /// It gives no answer for as long as this is set, and this is why.
    pub down: Mutex<Option<Trouble>>,
    /// Keys that it does not accept.
    pub refuses: Mutex<Vec<String>>,
    /// Every request, in order.
    pub heard: Mutex<Vec<Ask>>,
}
impl Script {
    /// What to ask for next, one list for each answer. `say` is not a tool: it only speaks.
    pub fn says(&self, lines: Vec<Vec<(&'static str, Value)>>) {
        self.lines.lock().unwrap().extend(lines);
    }
    pub fn says_as(&self, agent: &str, lines: Vec<Vec<(&'static str, Value)>>) {
        self.of.lock().unwrap().entry(agent.into()).or_default().extend(lines);
    }
    /// From now on, answers with what this makes of each request.
    pub fn answers(&self, f: impl Fn(&Ask) -> Vec<(&'static str, Value)> + Send + Sync + 'static) {
        *self.answers.lock().unwrap() = Some(Box::new(f));
    }
}
impl Models for Script {
    fn answer(&self, ask: &Ask) -> Result<Answer, Failure> {
        self.heard.lock().unwrap().push(ask.clone());
        if let Some(trouble) = *self.down.lock().unwrap() {
            return Err(Failure { trouble, why: "It is a stand-in.".into(), may_cost: false });
        }
        if self.refuses.lock().unwrap().contains(&ask.to.key) {
            return Err(Failure { trouble: Trouble::Key, why: "It knows no such key.".into(), may_cost: false });
        }
        let mut of = self.of.lock().unwrap();
        let own = of.iter_mut().find(|(name, _)| ask.system.starts_with(&format!("You are {name}, ")));
        let made = self.answers.lock().unwrap().as_ref().map(|f| f(ask));
        let next = match own {
            _ if made.is_some() => made,
            Some((_, lines)) => lines.pop_front(),
            None => self.lines.lock().unwrap().pop_front(),
        };
        let next = next.unwrap_or_else(|| panic!("the script is over, after {:?}", ask.turns.last()));
        let block = |(n, (name, input)): (usize, (&str, Value))| match name {
            "say" => Block::Text(input.as_str().unwrap_or_default().into()),
            _ => Block::Use(Use { id: format!("{}-{n}", ask.turns.len()), name: name.into(), input }),
        };
        let blocks: Vec<Block> = next.into_iter().enumerate().map(block).collect();
        let raw = Raw { kind: Kind::Compatible, content: json!(blocks) };
        let used = Used { input: 1000, output: 100, cache_read: 0, cache_write: 0 };
        let stop = if blocks.iter().any(|b| matches!(b, Block::Use(_))) { Stop::Use } else { Stop::End };
        Ok(Answer { blocks, raw, stop, used })
    }
    /// The same for an agent program, which speaks to a provider in the provider's own words.
    fn pass(&self, to: &Connection, body: &Value) -> Result<(Answer, Value), Failure> {
        let ask = Ask {
            to: to.clone(),
            model: body["model"].as_str().unwrap_or_default().into(),
            sees: true,
            effort: Effort::Medium,
            system: system(body),
            tools: vec![],
            turns: turns(body),
            most: body["max_tokens"].as_u64().unwrap_or_default(),
        };
        let a = self.answer(&ask)?;
        let whole = match to.kind {
            Kind::Anthropic => {
                let block = |b: &Block| match b {
                    Block::Text(t) | Block::Thought(t) => json!({ "type": "text", "text": t }),
                    Block::Use(u) => json!({ "type": "tool_use", "id": u.id, "name": u.name, "input": u.input }),
                };
                json!({
                    "id": "msg_1", "type": "message", "role": "assistant", "model": body["model"],
                    "content": a.blocks.iter().map(block).collect::<Vec<_>>(),
                    "stop_reason": if a.stop == Stop::Use { "tool_use" } else { "end_turn" }, "stop_sequence": null,
                    "usage": { "input_tokens": a.used.input, "output_tokens": a.used.output },
                })
            }
            Kind::Compatible => {
                let mut message = json!({ "role": "assistant", "content": "" });
                for b in &a.blocks {
                    match b {
                        Block::Text(t) | Block::Thought(t) => message["content"] = json!(t),
                        Block::Use(u) => {
                            let f = json!({ "name": u.name, "arguments": u.input.to_string() });
                            message["tool_calls"] = json!([{ "id": u.id, "type": "function", "function": f }]);
                        }
                    }
                }
                let reason = if a.stop == Stop::Use { "tool_calls" } else { "stop" };
                json!({ "id": "c1", "choices": [{ "index": 0, "message": message, "finish_reason": reason }], "usage": {} })
            }
        };
        Ok((a, whole))
    }
}
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(all) => all.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}
fn system(body: &Value) -> String {
    let messages = body["messages"].as_array().into_iter().flatten();
    messages.filter(|m| m["role"] == "system").map(|m| text(&m["content"])).chain([text(&body["system"])]).collect()
}
fn turns(body: &Value) -> Vec<Turn> {
    let done = |id: &Value, v: &Value| Done {
        id: id.as_str().unwrap_or_default().into(),
        text: text(v),
        failed: false,
        picture: None,
    };
    let mut out = Vec::new();
    for m in body["messages"].as_array().into_iter().flatten() {
        let blocks = m["content"].as_array().into_iter().flatten();
        let results: Vec<Done> =
            blocks.filter(|b| b["type"] == "tool_result").map(|b| done(&b["tool_use_id"], &b["content"])).collect();
        match m["role"].as_str() {
            Some("tool") => out.push(Turn::Results(vec![done(&m["tool_call_id"], &m["content"])])),
            Some("user") if !results.is_empty() => out.push(Turn::Results(results)),
            Some("user") => out.push(Turn::Told(text(&m["content"]))),
            _ => {}
        }
    }
    out
}
